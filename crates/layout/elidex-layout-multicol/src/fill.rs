//! Column filling algorithms: sequential and balanced.
//!
//! CSS Multi-column Layout Level 1 §7.1 (column-fill) and §8.2 (overflow columns).

use elidex_ecs::{BoxFragment, ColumnFlowSlice, EcsDom, Entity, ImageData, Placement};
use elidex_layout_block::block::stack_block_children;
use elidex_layout_block::{
    BreakToken, BreakTokenData, FragmentainerContext, FragmentationType, LayoutEnv, LayoutInput,
};
use elidex_plugin::{
    ComputedStyle, CssSize, LayoutBox, Overflow, Point, Vector, WritingModeContext,
};

use crate::algo::ColumnGeometry;
use crate::ColumnLayoutCtx;

/// Shared environment for column fill algorithms.
pub struct ColumnFillEnv<'a> {
    pub input: &'a LayoutInput<'a>,
    pub geom: &'a ColumnGeometry,
    pub env: &'a LayoutEnv<'a>,
    pub parent_entity: Entity,
    pub col_ctx: &'a ColumnLayoutCtx,
}

/// Result of laying out content into a single column.
#[derive(Clone, Debug)]
pub struct ColumnFragment {
    /// The boxes that are broken at the start or at the end of this column, taken before the
    /// layout of the next column overwrites their `LayoutBox`.
    pub box_snapshots: Vec<FragmentSnapshot>,
    /// Whether the content of this column is larger than the column.
    pub overflows: bool,
    /// Where the content of this column ends, from the start of the column. `None` if a
    /// child that is broken here does not say where it ends.
    pub extent: Option<f32>,
}

/// What a broken box has in one column.
#[derive(Clone, Debug)]
pub struct FragmentSnapshot {
    pub entity: Entity,
    /// The index of its first child in this column, for a block container. `None` for a flex,
    /// grid or table container, which is painted as one box.
    pub first_child: Option<usize>,
    pub box_fragment: BoxFragment,
    /// The lines and the inline boxes of its runs that break.
    pub flow: ColumnFlowSlice,
}

/// The boxes that are broken at the start or at the end of a column of the container, with
/// [`FragmentSnapshot::first_child`]. Below the first level only block containers: a flex, grid
/// or table container has no fragments there, so that script and the painter read one box.
fn broken_boxes(
    start: Option<&BreakToken>,
    end: Option<&BreakToken>,
) -> Vec<(Entity, Option<usize>)> {
    // The first token of a chain is that of the container itself. The depth is the index.
    let below = |token: Option<&BreakToken>| {
        let tokens = token.into_iter().flat_map(|token| token.chain().skip(1));
        let boxes = tokens.enumerate().map(|(depth, token)| {
            let first_child = extract_child_index(Some(token));
            (first_child.is_some() || depth == 0).then_some((token.entity, first_child))
        });
        boxes.collect::<Vec<_>>()
    };
    let at_start = below(start);
    let mut at_end = below(end);
    // A box that is broken at both ends has the same depth in both chains. The others at the end
    // begin in this column.
    for (depth, broken) in at_end.iter_mut().enumerate() {
        let continued = at_start
            .get(depth)
            .copied()
            .flatten()
            .map(|(entity, _)| entity);
        *broken = broken
            .filter(|(entity, _)| continued != Some(*entity))
            .map(|(entity, child)| (entity, child.map(|_| 0)));
    }
    at_start.into_iter().chain(at_end).flatten().collect()
}

/// What this box has in the column that was just laid out. `None` if it has no box.
fn snapshot(
    dom: &mut EcsDom,
    entity: Entity,
    first_child: Option<usize>,
    placement: Placement,
) -> Option<FragmentSnapshot> {
    let box_fragment = BoxFragment::from(&*dom.output::<LayoutBox>(entity)?);
    let flow = dom.take_output::<ColumnFlowSlice>(entity, placement);
    Some(FragmentSnapshot {
        entity,
        first_child,
        box_fragment,
        flow: flow.unwrap_or_default(),
    })
}

/// Maximum number of binary search iterations for balanced fill.
const MAX_BALANCE_ITERATIONS: u32 = 10;

/// By how much content may be larger than a column and still be put in it. The specification
/// has no such rule. elidex chose it because a parent can hand back the height that was
/// measured for the columns, after adding and subtracting edges in `f32`: the rounding must
/// not send content to the next column.
const FIT_SLACK: f32 = 1.0 / 64.0;

/// Maximum number of overflow columns to prevent infinite loops.
const MAX_OVERFLOW_COLUMNS: u32 = 1000;

/// Extract `child_index` from a break token's mode data.
fn extract_child_index(token: Option<&BreakToken>) -> Option<usize> {
    token
        .and_then(|bt| bt.mode_data.as_ref())
        .and_then(|md| match md {
            BreakTokenData::Block { child_index, .. } => Some(*child_index),
            _ => None,
        })
}

/// Fill columns sequentially (column-fill: auto).
///
/// Each column is filled to `column_height` before overflowing to the next.
/// Overflow columns beyond the nominal column-count are created, up to
/// `max_columns` (CSS §8).
///
/// `max_columns` is capped at [`MAX_OVERFLOW_COLUMNS`] (1000) as a safety
/// limit. Pass `u32::MAX` for "unlimited" (overflow columns allowed up to the
/// cap), as the auto path and the balanced *definitive* pass do: `column-count`
/// is a balance *target*, never a hard layout cap, so content that does not fit
/// spills into overflow columns (CSS Multicol L1 §8.2) rather than being
/// dropped. The balanced *search* probe instead passes `count + 1` — the
/// minimal cap that still decides whether the content needs more columns.
///
/// Uses `stack_block_children` with `FragmentainerContext` for proper
/// fragmentation. Break tokens are passed between columns so that
/// mid-child breaks (nested content) are correctly resumed.
pub fn fill_columns_sequential(
    dom: &mut EcsDom,
    children: &[Entity],
    env: &ColumnFillEnv<'_>,
    column_height: f32,
    max_columns: u32,
    probe: bool,
) -> Vec<ColumnFragment> {
    let mut fragments = Vec::new();
    let mut col_index: u32 = 0;
    let mut carry_break_token: Option<BreakToken> = None;
    // Safety limit to prevent infinite loops.
    let total_limit = max_columns.min(MAX_OVERFLOW_COLUMNS);

    // The containing block of the children. It does not have the slack.
    let column_size = if env.col_ctx.child_flow.is_horizontal() {
        elidex_plugin::Size::new(env.geom.width, column_height)
    } else {
        elidex_plugin::Size::new(column_height, env.geom.width)
    };

    loop {
        if col_index >= total_limit {
            break;
        }

        let frag_ctx = FragmentainerContext {
            available_block_size: column_height + FIT_SLACK,
            fragmentation_type: FragmentationType::Column,
        };

        let col_input = build_column_input(
            env.input,
            column_size,
            &frag_ctx,
            column_position(env.col_ctx, env.geom, col_index),
            env.col_ctx.child_flow,
            carry_break_token.as_ref(),
            probe,
        );

        let result = stack_block_children(
            dom,
            children,
            &col_input,
            None,
            env.env.dispatch,
            true, // Each column establishes a BFC
            env.parent_entity,
        );

        let broken = broken_boxes(carry_break_token.as_ref(), result.break_token.as_ref());
        let box_snapshots = broken
            .into_iter()
            .filter_map(|(entity, first_child)| {
                snapshot(dom, entity, first_child, col_input.placement())
            })
            .collect();

        fragments.push(ColumnFragment {
            box_snapshots,
            overflows: result.overflows,
            extent: result.extent,
        });

        carry_break_token = result.break_token;
        if carry_break_token.is_none() {
            break;
        }

        col_index += 1;
    }

    fragments
}

#[cfg(test)]
thread_local! {pub(crate) static BALANCE_LIMIT: std::cell::Cell<(bool, Option<f32>)> = const { std::cell::Cell::new((false, None)) };}

/// Fill columns with balanced heights (column-fill: balance).
///
/// Uses binary search to find the minimum column height at which the content
/// fits into `geom.count` columns. `geom.count` is the balance *target* the
/// feasibility test compares the number of columns against, never a hard
/// layout cap: when even `max_height` cannot fit the content in `geom.count`
/// columns, the resolved height saturates at `max_height` and the surplus spills
/// into overflow columns in the inline direction (CSS Multicol L1 §8.2) — the
/// content is laid out, never dropped. The search probe is capped at `count + 1`
/// (the minimal cap that decides feasibility); the definitive final pass is
/// uncapped (`u32::MAX`) so it lays out the *full* child set.
///
/// The definitive pass must also reach every child because the probes write boxes: a
/// `LayoutBox` that it does not write anew stays where the last probe put it. A probe writes
/// no `InlineFlow` and no fragment. This holds up to the [`MAX_OVERFLOW_COLUMNS`]
/// runaway-safety cap (shared with the auto path): pathological content needing more columns
/// than that is truncated, the same deliberate tradeoff that path already makes.
///
/// Returns `(fragments, resolved_column_height)`. The height is that of the tallest content
/// where all of it fits in `geom.count` columns: the columns before a spanner are "shortened
/// to fit their content" (CSS Multicol L1 §2), and elidex does the same without a spanner.
/// The search also has [`FIT_SLACK`], so that height can be a little above the one it ended
/// at, but never above `max_height`. A broken child that stands out of its column by more
/// than the slack, or that does not say where it ends, keeps the height of the search.
pub fn fill_columns_balanced(
    dom: &mut EcsDom,
    children: &[Entity],
    env: &ColumnFillEnv<'_>,
    max_height: Option<f32>,
) -> (Vec<ColumnFragment>, f32) {
    #[cfg(test)]
    BALANCE_LIMIT.set((true, max_height));
    if children.is_empty() {
        return (Vec::new(), 0.0);
    }

    // Step 1: Unconstrained probe to get total content height.
    // Content of no height still needs the definitive pass below: its text has lines and
    // its descendants have boxes, which overflow. The search then has no range, and the
    // columns are 0 high.
    let total_height = probe_total_height(dom, children, env).max(0.0);

    let tallest_monolithic = find_tallest_monolithic(dom, children, env.col_ctx.wm);

    // Step 2: Binary search bounds.
    #[allow(clippy::cast_precision_loss)]
    let mut low = (total_height / env.geom.count as f32)
        .max(tallest_monolithic)
        .max(1.0);
    let mut high = if let Some(max_h) = max_height {
        total_height.min(max_h)
    } else {
        total_height
    };

    if low > high {
        low = high;
    }

    // Step 3: Binary search — converge `high` toward the minimum fitting height.
    //
    // Feasibility of a height `mid` is "does the content fit in `<= count`
    // columns, none of them with content larger than `mid`?". A column whose
    // content overflows with nothing after it makes no further column, so the
    // number of columns does not answer the second part. The probe is capped at
    // `count + 1` — the minimal cap that answers the first: exactly `count + 1`
    // ⇒ needs more than `count` columns, infeasible (raise `low`).
    // Capping at `count` instead would make `used_columns <= count` vacuously
    // true and collapse the search to `low`; capping higher (e.g. `u32::MAX`)
    // just lays out overflow columns the feasibility test ignores. (The
    // definitive final pass below uses `u32::MAX` — it alone must lay out the
    // full child set.)
    let probe_cap = env.geom.count.saturating_add(1);
    for _ in 0..MAX_BALANCE_ITERATIONS {
        if (high - low).abs() < 1.0 {
            break;
        }

        let mid = f32::midpoint(low, high);
        // Search probe = a throwaway feasibility pass; mark probe=true so a nested
        // multicol suppresses its store write (P1).
        let frags = fill_columns_sequential(dom, children, env, mid, probe_cap, true);

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let used_columns = frags.len() as u32;

        // Content after the columns starts at their end, so it must not find any of
        // their content there.
        if used_columns <= env.geom.count && !frags.iter().any(|frag| frag.overflows) {
            high = mid;
        } else {
            low = mid;
        }
    }

    // Definitive pass at converged `high` to produce the final fragments and
    // ensure children's LayoutBoxes match. Unlike the bounded search probe, this
    // is uncapped (`u32::MAX`) because it must lay out the *full* child set: when
    // `high` (saturated at `max_height`) cannot fit the content in `geom.count`
    // columns, the surplus spills into overflow columns (§8.2) instead of being
    // dropped, and no child keeps the box of a probe (see the function doc).
    // Definitive pass: probe=false. (It still inherits an ANCESTOR's probe via
    // `env.input.is_probe` inside `build_column_input` — this `false` only says
    // "not a balanced search probe of THIS multicol".)
    let best_frags = fill_columns_sequential(dom, children, env, high, u32::MAX, false);

    #[allow(clippy::cast_possible_truncation)]
    let fits =
        best_frags.len() as u32 <= env.geom.count && !best_frags.iter().any(|frag| frag.overflows);
    let tallest = best_frags
        .iter()
        .try_fold(0.0_f32, |tallest, frag| Some(tallest.max(frag.extent?)));
    let height = tallest
        .filter(|&tallest| fits && tallest <= high + FIT_SLACK)
        .map_or(high, |tallest| {
            max_height.map_or(tallest, |max| tallest.min(max))
        });

    (best_frags, height)
}

/// Probe total content height by laying out with infinite available block size.
fn probe_total_height(dom: &mut EcsDom, children: &[Entity], env: &ColumnFillEnv<'_>) -> f32 {
    let is_horizontal = env.col_ctx.wm.is_horizontal();
    let col_pos = column_position(env.col_ctx, env.geom, 0);

    let col_input = LayoutInput {
        containing: CssSize {
            width: if is_horizontal {
                env.geom.width
            } else {
                env.input.containing.width
            },
            height: if is_horizontal {
                None
            } else {
                Some(env.geom.width)
            },
        },
        offset: col_pos,
        item_context: env.input.item_context,
        viewport: env.input.viewport,
        ..LayoutInput::probe(
            env.env,
            elidex_layout_block::PercentageBasis::new(
                is_horizontal.then_some(env.geom.width),
                (!is_horizontal).then_some(env.geom.width),
                env.col_ctx.child_flow,
            ),
            env.geom.width,
        )
    };

    let result = stack_block_children(
        dom,
        children,
        &col_input,
        None,
        env.env.dispatch,
        true,
        env.parent_entity,
    );
    result.height
}

/// Find the tallest monolithic child (lower bound for balanced column height).
///
/// Returns the largest block-axis extent among monolithic children.
/// Monolithic elements: overflow != visible, replaced elements (`ImageData`).
///
/// Note: absolute/fixed children are already excluded by `split_segments`
/// before reaching this function.
fn find_tallest_monolithic(dom: &EcsDom, children: &[Entity], wm: WritingModeContext) -> f32 {
    let is_horizontal = wm.is_horizontal();
    let mut tallest: f32 = 0.0;
    for &child in children {
        let is_monolithic = dom.world().get::<&ComputedStyle>(child).is_ok_and(|style| {
            style.overflow_x != Overflow::Visible || style.overflow_y != Overflow::Visible
        }) || dom.world().get::<&ImageData>(child).is_ok();

        if is_monolithic {
            if let Some(lb) = dom.output::<LayoutBox>(child) {
                let block_extent = if is_horizontal {
                    lb.content.size.height
                } else {
                    lb.content.size.width
                };
                tallest = tallest.max(block_extent);
            }
        }
    }
    tallest
}

/// The physical start of a column, where its content is laid out.
fn column_position(ctx: &ColumnLayoutCtx, geom: &ColumnGeometry, column: u32) -> Point {
    #[allow(clippy::cast_precision_loss)]
    let inline = column as f32 * (geom.width + geom.gap);
    let inline = if ctx.wm.is_horizontal() {
        Vector::x_only(inline)
    } else {
        Vector::y_only(inline)
    };
    ctx.content_origin + ctx.wm.block_vector(ctx.block_offset) + inline
}

/// Build a `LayoutInput` for a single column.
///
/// `probe` marks a balanced-fill **search** probe (a throwaway feasibility pass);
/// it is OR'd with the ancestor's `input.is_probe` so a multicol nested in this
/// column inherits the throwaway flag and suppresses its own fragment-tree store
/// write (P1).
fn build_column_input<'a>(
    input: &LayoutInput<'a>,
    column_size: elidex_plugin::Size,
    frag_ctx: &'a FragmentainerContext,
    col_pos: Point,
    child_flow: WritingModeContext,
    break_token: Option<&'a BreakToken>,
    probe: bool,
) -> LayoutInput<'a> {
    // The columns of a cell that is measured at `auto` have no height for percentages.
    let horizontal = child_flow.is_horizontal();
    let basis = |inline, size| (inline || !input.measures_cell()).then_some(size);
    let (width, height) = (
        basis(horizontal, column_size.width),
        basis(!horizontal, column_size.height),
    );
    LayoutInput {
        available_height_if_indefinite: height
            .is_none()
            .then_some((column_size.height, elidex_layout_block::SizeOrigin::Content)),
        basis: elidex_layout_block::PercentageBasis::new(width, height, child_flow),
        item_context: input.item_context,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing: CssSize {
            width: if horizontal {
                column_size.width
            } else {
                input.containing.width
            },
            // The column box forms the containing block for its non-positioned
            // children (CSS Multicol §2).
            height,
        },
        offset: col_pos,
        font_db: input.font_db,
        depth: input.depth + 1,
        float_ctx: None, // Each column establishes an independent block formatting context (§2).
        scroll_limits: input.scroll_limits,
        viewport: input.viewport,
        fragmentainer: Some(frag_ctx),
        break_token,
        subgrid: None,
        layout_generation: input.layout_generation,
        // Throwaway iff this is a search probe OR an ancestor is already probing
        // — so a nested multicol suppresses its store write (P1).
        is_probe: probe || input.is_probe,
    }
}
