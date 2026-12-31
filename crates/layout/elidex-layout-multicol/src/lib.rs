//! CSS Multi-column Layout Level 1 implementation.
//!
//! Computes column geometry, fills columns sequentially or with balanced
//! heights, handles `column-span: all` spanning elements, and attaches
//! [`MulticolInfo`] for column rule rendering.

pub mod algo;
mod fill;
mod intrinsic;

use elidex_ecs::{EcsDom, Entity, InColumn, InlineFlow, InlineFragment, Placement};
use elidex_layout_block::block::{
    inline_geometry, size_child_of_measured_cell, AxisSizing, InlineGeometry,
};
use elidex_layout_block::{
    clamp_min_max, composed_children_flat, helpers::is_text_node, resolve_gap, resolve_padding,
    sanitize_border, FormattingDispatch, LayoutInput, LayoutOutcome,
};
use elidex_plugin::{
    ColumnFill, ColumnSpan, ComputedStyle, CssSize, Display, Float, LayoutBox, MulticolInfo, Point,
    Position, Rect, Size, WritingModeContext,
};
use std::collections::HashMap;

pub use intrinsic::compute_multicol_intrinsic;

use algo::compute_column_geometry;
use fill::{fill_columns_balanced, fill_columns_sequential, ColumnFillEnv};

/// Segment of children between `column-span: all` elements.
pub enum Segment {
    /// Normal children to be laid out across columns.
    Normal(Vec<Entity>),
    /// A `column-span: all` element that spans the full container width.
    Spanner(Entity),
}

/// Shared layout context for column fill functions, reducing argument counts.
#[derive(Clone, Copy)]
pub(crate) struct ColumnLayoutCtx {
    pub(crate) content_origin: Point,
    pub(crate) block_offset: f32,
    pub(crate) wm: WritingModeContext,
    /// The flow the container gives a column as its children's containing block. `wm` places
    /// the columns and is the container's own.
    pub(crate) child_flow: WritingModeContext,
}

/// Lay out a multicol container.
///
/// CSS Multi-column Layout Level 1: computes column geometry, fills columns
/// (balanced or sequential), handles `column-span: all`, and attaches
/// [`MulticolInfo`] for column rule rendering.
#[allow(clippy::too_many_lines)]
pub fn layout_multicol(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
    dispatch: FormattingDispatch,
) -> LayoutOutcome {
    let style = elidex_layout_block::get_style(dom, entity);
    let input = &input.resolve_item(&style);
    let wm = WritingModeContext::new(style.writing_mode, style.direction);
    let is_horizontal = wm.is_horizontal();
    let child_flow = input.flow_for_children(dom, entity, &style);

    let assigned_block = input.assigned.axis(!is_horizontal);

    // --- Resolve box model ---
    let containing_inline = input.basis.inline().unwrap_or(0.0);
    let padding = resolve_padding(&style, containing_inline);
    let border = sanitize_border(&style);
    let i_pb = elidex_layout_block::inline_pb(&wm, &padding, &border);

    let InlineGeometry {
        size: content_inline,
        margin,
        ..
    } = inline_geometry(&style, input, i_pb, None);

    let content_origin = Point::new(
        input.offset.x + margin.left + border.left + padding.left,
        input.offset.y + margin.top + border.top + padding.top,
    );

    // --- Column geometry ---
    let column_gap = resolve_gap(&style.column_gap, Some(content_inline), style.font_size);
    let geom = compute_column_geometry(
        content_inline,
        style.column_count,
        &style.column_width,
        column_gap,
    );

    // --- Height determination ---
    let containing_block = if is_horizontal {
        input.basis.size.height
    } else {
        input.basis.size.width
    };
    let axis = AxisSizing::for_box(&style, input.assigned, !is_horizontal);
    let pb = elidex_layout_block::block_pb(&wm, &padding, &border);
    let (min_block, max_block_size) = axis.limits(containing_block, pb);
    let definite_height =
        assigned_block.reference_or_else(|| axis.definite_content_size(containing_block, pb));
    // The height that the columns are filled to, also where percentages do not resolve against it.
    let known_height = assigned_block.known_or_else(|| definite_height);

    // --- Collect children and split into segments ---
    let limited = elidex_layout_block::limit::reached(input.depth);
    let children = if limited {
        Vec::new()
    } else {
        composed_children_flat(dom, entity)
    };
    let segments = split_segments(dom, &children);

    // Collect static positions for absolutely positioned children.
    let static_positions = elidex_layout_block::positioned::collect_abspos_static_positions(
        dom,
        &children,
        content_origin,
    );

    // Before the first segment, not in each: every segment counts its columns from 0, and the
    // nodes of the ones before it must stay.
    if !input.probe.is_probe() {
        dom.fragment_tree_mut().remove_made_by(entity);
    }

    // --- Lay out segments ---
    let mut block_cursor: f32 = 0.0;
    let mut multicol_segments: Vec<(u32, f32, f32)> = Vec::new();

    // A known height is within its limits already. A minimum above the maximum wins.
    let limit = known_height.unwrap_or(max_block_size.max(min_block));

    for (index, segment) in segments.iter().enumerate() {
        match segment {
            Segment::Normal(seg_children) => {
                if seg_children.is_empty() {
                    continue;
                }
                let col_ctx = ColumnLayoutCtx {
                    content_origin,
                    block_offset: block_cursor,
                    wm,
                    child_flow,
                };
                // What the segments and spanners before this one left. The specification does not
                // say what columns without room do: elidex balances them without a limit, so that
                // no content is in columns of no height.
                let left = limit - block_cursor;
                let height = SegmentHeight {
                    limit: (left.is_finite() && (left > 0.0 || block_cursor <= 0.0))
                        .then_some(left),
                    // CSS Multicol 1 §7.1: `column-fill` is for the content "that does not
                    // immediately precede a spanner".
                    fill: known_height.is_some()
                        && style.column_fill == ColumnFill::Auto
                        && index + 1 == segments.len(),
                };
                let layout_env = elidex_layout_block::LayoutEnv::from_input(input, dispatch);
                let env = ColumnFillEnv {
                    input,
                    geom: &geom,
                    env: &layout_env,
                    parent_entity: entity,
                    col_ctx: &col_ctx,
                };
                let (frags, col_height) = layout_normal_segment(dom, seg_children, &env, height);

                #[allow(clippy::cast_possible_truncation)]
                let actual_count = frags.len().min(u32::MAX as usize) as u32;
                if actual_count > 0 {
                    multicol_segments.push((actual_count, block_cursor, col_height));
                }
                block_cursor += col_height;
            }
            Segment::Spanner(spanner_entity) => {
                // Lay out spanner at full container width.
                let mut spanner_input = LayoutInput {
                    available_height_if_indefinite: known_height
                        .filter(|_| is_horizontal)
                        .map(|height| (height, elidex_layout_block::SizeOrigin::Set)),
                    basis: elidex_layout_block::PercentageBasis::new(
                        if is_horizontal {
                            Some(content_inline)
                        } else {
                            definite_height
                        },
                        if is_horizontal {
                            definite_height
                        } else {
                            Some(content_inline)
                        },
                        child_flow,
                    ),
                    item_context: elidex_layout_block::ItemContext::NormalFlow,
                    assigned: elidex_layout_block::UsedAssignment::default(),
                    containing: CssSize {
                        width: if is_horizontal {
                            content_inline
                        } else {
                            known_height.unwrap_or(input.containing.width)
                        },
                        height: if is_horizontal {
                            definite_height
                        } else {
                            Some(content_inline)
                        },
                    },
                    offset: content_origin + wm.block_vector(block_cursor),
                    font_db: input.font_db,
                    depth: input.depth + 1,
                    float_ctx: None,
                    scroll_limits: input.scroll_limits,
                    viewport: input.viewport,
                    fragmentainer: None,
                    break_token: None,
                    subgrid: None,
                    layout_generation: input.layout_generation,
                    probe: input.probe,
                };
                if input.measures_cell() {
                    let style = elidex_layout_block::get_style(dom, *spanner_entity);
                    size_child_of_measured_cell(dom, *spanner_entity, &style, &mut spanner_input);
                }
                let outcome = dispatch.layout(dom, *spanner_entity, &spanner_input);
                // Use margin_box() for spanner block extent.
                let mb = outcome.layout_box.margin_box();
                let spanner_block_extent = if is_horizontal {
                    mb.size.height
                } else {
                    mb.size.width
                };
                block_cursor += spanner_block_extent;
            }
        }
    }

    // --- Resolve final block size ---
    let final_block = assigned_block
        .used
        .or(definite_height)
        .unwrap_or_else(|| clamp_min_max(block_cursor, min_block, max_block_size));

    // --- Build LayoutBox ---
    let (phys_width, phys_height) = if is_horizontal {
        (content_inline, final_block)
    } else {
        (final_block, content_inline)
    };

    let lb = LayoutBox {
        content: Rect::from_origin_size(content_origin, Size::new(phys_width, phys_height)),
        padding,
        border,
        margin,
        first_baseline: None,
        layout_generation: 0,
    };

    dom.put_output(entity, lb.clone(), input.placement());

    // Attach MulticolInfo for column rule rendering.
    let info = MulticolInfo {
        column_width: geom.width,
        column_gap: geom.gap,
        writing_mode: style.writing_mode,
        segments: multicol_segments,
    };
    dom.put_output(entity, info, input.placement());

    // --- Layout positioned descendants ---
    let is_root = dom.get_parent(entity).is_none();
    let cell = matches!(
        input.item_context,
        elidex_layout_block::ItemContext::TableCell
    );
    let is_cb = !input.probe.is_probe()
        && !cell
        && (is_root
            || elidex_layout_block::helpers::BoxTree::owns_positioned_descendants(
                dom, entity, &style,
            ));
    if is_cb && !limited {
        let pb = lb.padding_box();
        let pos_env = elidex_layout_block::LayoutEnv::from_input(input, dispatch);
        elidex_layout_block::positioned::layout_positioned_children(
            dom,
            entity,
            &pb,
            &static_positions,
            &pos_env,
        );
    }

    // The lines of a run directly in this container that breaks. `fill` takes the lines of the
    // broken boxes below the container only (`#11-multicol-direct-inline-flow`), and what is left
    // here would be moved and read as that of a block container.
    dom.take_output::<elidex_ecs::ColumnFlowSlice>(entity, input.placement());

    let mut outcome = LayoutOutcome::from(lb);
    if cell {
        outcome.static_positions = static_positions;
        outcome.natural_block_size = Some(block_cursor);
    }
    outcome
}

/// The height that the columns of a segment can take.
#[derive(Clone, Copy)]
struct SegmentHeight {
    limit: Option<f32>,
    /// Whether the columns are filled to the limit one after the other, not balanced.
    fill: bool,
}

/// Lay out a normal (non-spanner) segment across columns.
///
/// Returns the column fragments and the resolved column height.
fn layout_normal_segment(
    dom: &mut EcsDom,
    children: &[Entity],
    env: &ColumnFillEnv<'_>,
    height: SegmentHeight,
) -> (Vec<fill::ColumnFragment>, f32) {
    let (frags, height) = match height.limit.filter(|_| height.fill) {
        Some(limit) => {
            let frags = fill_columns_sequential(dom, children, env, limit, u32::MAX, false);
            (frags, limit)
        }
        None => fill_columns_balanced(dom, children, env, height.limit),
    };
    // Not in a probe of a box around this container: the next layout that is not a probe has
    // the last word. The probes of the balanced fill do not come here.
    if !env.input.probe.is_probe() {
        commit_columns(dom, env.parent_entity, &frags, env.input.layout_generation);
    }
    (frags, height)
}

/// Write what the columns have of the boxes and runs that break between them: a fragment for
/// each column of a box, the column of each child of a broken block container and of each box in
/// a broken run ([`InColumn`]), and the lines of the runs. Everything is at its place already.
fn commit_columns(
    dom: &mut EcsDom,
    container: Entity,
    frags: &[fill::ColumnFragment],
    layout_generation: u32,
) {
    let snapshots: Vec<_> = (0_u32..)
        .zip(frags)
        .flat_map(|(column, frag)| frag.box_snapshots.iter().map(move |snap| (column, snap)))
        .collect();
    // From the last column back: a child is in the column that begins at or before it, and the
    // last column has all that are left, also what is past the cap on the number of columns.
    let mut owners = elidex_ecs::ColumnBoxOwners::default();
    let mut left: HashMap<Entity, Vec<Entity>> = HashMap::new();
    for &(column, snap) in snapshots.iter().rev() {
        let Some(first) = snap.first_child else {
            continue;
        };
        let children = left
            .entry(snap.entity)
            .or_insert_with(|| composed_children_flat(dom, snap.entity));
        for child in children.drain(first.min(children.len())..) {
            let text = is_text_node(dom, child);
            if !text {
                dom.put_output(child, InColumn(column), Placement::Definitive);
            }
            if let Some(mut flow) = dom.output_mut::<InlineFlow>(child, Placement::Definitive) {
                // Only an ordinary run awaiting its first column assignment
                // contributes here. A previous split can still be on a child.
                if flow.column_vertical.is_some()
                    || !matches!(flow.fragments.as_slice(), [part] if part.generation == layout_generation && part.column.is_none())
                {
                    continue;
                }
                owners.whole(&flow);
                if !text {
                    continue;
                }
                // A whole run that begins here. That of a run that breaks is written below.
                for lines in &mut flow.fragments {
                    lines.column = Some(column);
                }
            }
        }
    }
    let mut flows: HashMap<Entity, (bool, Vec<InlineFragment>)> = HashMap::new();
    for (column, snap) in snapshots {
        // A box that broke as a block container is painted in each of its fragments.
        dom.fragment_tree_mut().push_box(
            snap.entity,
            container,
            column,
            snap.box_fragment.clone(),
            snap.first_child.is_some(),
        );
        // After the children: the first child of a run that breaks begins no later than the run,
        // and the run knows in which column each of its boxes is.
        for &entity in &snap.flow.laid_out {
            dom.put_output(entity, InColumn(column), Placement::Definitive);
        }
        for (run_start, lines) in &snap.flow.flow_groups {
            flows
                .entry(*run_start)
                .or_insert_with(|| {
                    (
                        dom.world()
                            .get::<&ComputedStyle>(snap.entity)
                            .is_ok_and(|s| !s.writing_mode.is_horizontal()),
                        Vec::new(),
                    )
                })
                .1
                .push(InlineFragment {
                    heads: HashMap::new(),
                    generation: layout_generation,
                    column: Some(column),
                    lines: lines.clone(),
                });
        }
    }
    for (run_start, (vertical, fragments)) in flows {
        let mut flow = InlineFlow {
            fragments,
            column_vertical: None,
        };
        owners.split(run_start, &mut flow, vertical);
        dom.put_output(run_start, flow, Placement::Definitive);
    }
    owners.register(dom);
}

/// Split children into segments around `column-span: all` elements.
///
/// CSS Multi-column L1 §5: `column-span: all` only applies to in-flow
/// block-level elements. Out-of-flow and inline-level are excluded.
///
/// Absolutely/fixedly positioned children are excluded from column content
/// entirely — they are laid out separately via `layout_positioned_children`.
#[must_use]
pub fn split_segments(dom: &EcsDom, children: &[Entity]) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut current_normal: Vec<Entity> = Vec::new();

    for &child in children {
        let child_style = dom.world().get::<&ComputedStyle>(child).ok();

        // Skip display:none children — they generate no boxes.
        if child_style
            .as_ref()
            .is_some_and(|s| s.display == Display::None)
        {
            continue;
        }

        // Skip absolutely/fixedly positioned children — they're out-of-flow.
        let is_out_of_flow = child_style
            .as_ref()
            .is_some_and(|s| matches!(s.position, Position::Absolute | Position::Fixed));
        if is_out_of_flow {
            continue;
        }

        let is_spanner = child_style.is_some_and(|style| {
            style.column_span == ColumnSpan::All
                && style.display != Display::Inline
                && style.float == Float::None
        });

        if is_spanner {
            if !current_normal.is_empty() {
                segments.push(Segment::Normal(std::mem::take(&mut current_normal)));
            }
            segments.push(Segment::Spanner(child));
        } else {
            current_normal.push(child);
        }
    }

    if !current_normal.is_empty() {
        segments.push(Segment::Normal(current_normal));
    }

    segments
}

#[cfg(test)]
mod tests;
