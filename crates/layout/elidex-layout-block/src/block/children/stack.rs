//! Block child stacking along the block axis with margin collapse.

use std::cell::RefCell;
use std::collections::HashMap;

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{BreakValue, Clear, Display, Float, LogicalEdges, Point, WritingModeContext};

use crate::inline::makes_line_box;
use crate::{BreakToken, BreakTokenData, LayoutInput};

use super::super::float::{FloatContext, FloatFrame};
use super::super::fragmentation;
use super::super::is_block_level;
use super::super::margin::{collapse_margins, resolve_margin};
use super::helpers::{flush_inline_run, layout_float};
use super::{make_block_break_token, StackResult};
use crate::BlockContinuation;

/// What a child of a block container is to [`stack_block_children`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowChild {
    /// `display: none`: no box.
    Hidden,
    /// Absolutely positioned: out of flow, laid out by its containing block.
    OutOfFlow,
    /// Text or an inline-level element: part of an inline run.
    Inline,
    /// A floated block-level box.
    Float,
    /// An in-flow block-level box.
    InFlow,
}

impl FlowChild {
    /// Whether this child terminates the preceding anonymous block's inline run.
    /// Hidden and out-of-flow children do not create a boundary.
    #[must_use]
    pub fn ends_inline_run(self) -> bool {
        matches!(self, Self::Float | Self::InFlow)
    }
}

/// How [`stack_block_children`] treats a child with this style (`None` for a text node).
#[must_use]
pub fn flow_child(style: Option<&elidex_plugin::ComputedStyle>) -> FlowChild {
    match style {
        None => FlowChild::Inline,
        Some(style) if style.display == Display::None => FlowChild::Hidden,
        Some(style) if crate::positioned::is_absolutely_positioned(style) => FlowChild::OutOfFlow,
        Some(style) if !is_block_level(style.display) => FlowChild::Inline,
        Some(style) if style.float != Float::None => FlowChild::Float,
        Some(_) => FlowChild::InFlow,
    }
}

/// Whether any of these siblings puts content in the flow, so that a break before them
/// has something after it. An inline-level one does if it makes a line box; `reference` is as
/// in [`makes_line_box`].
fn has_flow_content(
    dom: &EcsDom,
    parent: Entity,
    siblings: &[Entity],
    reference: Option<f32>,
) -> bool {
    siblings.iter().any(
        |sibling| match flow_child(crate::try_get_style(dom, *sibling).as_ref()) {
            FlowChild::Hidden | FlowChild::OutOfFlow => false,
            FlowChild::Float | FlowChild::InFlow => true,
            FlowChild::Inline => {
                makes_line_box(dom, parent, std::slice::from_ref(sibling), reference)
            }
        },
    )
}

/// Stack block-level children along the block axis with margin collapse.
///
/// Writing-mode-aware: the block axis is vertical in `horizontal-tb` and
/// horizontal in vertical writing modes. Children are stacked along the
/// block axis, with margin collapse applied on block-axis margins.
///
/// Shared by block children layout and document-root layout. Returns
/// the total block extent consumed and first/last child margin info for
/// parent-child collapse (CSS 2.1 §8.3.1).
///
/// Floated children (CSS 2.1 §9.5) are removed from normal flow and
/// placed via the float context. Cleared children advance past floats.
///
/// Consecutive non-block children (text nodes and inline elements) are
/// wrapped in anonymous block boxes per CSS 2.1 §9.2.1.1 — their inline
/// content is laid out via [`layout_inline_context`](crate::inline::layout_inline_context).
///
/// `known_block` is the block size of the content box if it is known, also where `input` has no
/// percentage reference for it: the space of the atomic inline-level boxes in those anonymous
/// boxes.
#[allow(clippy::too_many_lines)]
pub fn stack_block_children(
    dom: &mut EcsDom,
    children: &[Entity],
    input: &LayoutInput<'_>,
    known_block: Option<f32>,
    dispatch: crate::FormattingDispatch,
    is_bfc: bool,
    parent_entity: Entity,
) -> StackResult {
    let env = crate::LayoutEnv::from_input(input, dispatch);
    let parent_style = crate::get_style(dom, parent_entity);
    let wm = WritingModeContext::new(parent_style.writing_mode, parent_style.direction);
    let is_horizontal = wm.is_horizontal();

    // Block-axis cursor: the distance from this container's content start. The start is
    // added only where a position is written, so that sizes and breaks are not rounded
    // at the size of the position.
    let mut cursor_block = 0.0_f32;

    let mut prev_margin_block_end: Option<f32> = None;
    let mut first_child_margin_block_start: Option<f32> = None;
    let mut last_child_margin_block_end: Option<f32> = None;

    // CSS 2.1 §9.5: BFC-establishing elements create their own FloatContext.
    // FloatContext works in abstract 2D space: "x" and "y" positions are inline-axis and
    // block-axis distances from the content start of the box that owns it.
    let inline_containing = input.basis.inline().unwrap_or(0.0);
    let local_ctx = RefCell::new(FloatContext::default());
    let floats = input
        .float_ctx
        .filter(|_| !is_bfc)
        .unwrap_or_else(|| FloatFrame::new(&local_ctx));
    let mut inline_run: Vec<Entity> = Vec::new();
    // Array index of the first child in the current inline run.
    // Used for break token child_index when an inline run is fragmented.
    let mut column_runs = elidex_ecs::ColumnFlowSlice::default();
    let mut inline_run_start_idx: Option<usize> = None;
    let mut static_positions: HashMap<Entity, Point> = HashMap::new();
    let mut first_baseline: Option<f32> = None;

    // --- Fragmentation: resume from break token ---
    let (start_index, resume_child_break_token, resume_run) =
        match input.break_token.and_then(|bt| bt.mode_data.as_ref()) {
            Some(BreakTokenData::Block {
                child_index,
                continuation,
            }) => match continuation {
                BlockContinuation::LocalRun { first, progress } => {
                    (*child_index, None, Some((*first, progress)))
                }
                BlockContinuation::InterruptedChild(token) => {
                    (*child_index, Some(token.as_ref()), None)
                }
                BlockContinuation::ChildBoundary => (*child_index, None, None),
            },
            _ => (0, None, None),
        };
    let is_continuation = input.break_token.is_some();
    // Whether the break before the next box is the one that ended the previous fragment.
    // A break point is between two siblings (CSS Fragmentation L3 §4.1), so a forced break
    // (§4.3) at that point has already occurred. A run that goes over the break is itself
    // the content before the next box, so the break before that box is still to come.
    let mut resumes_at_break = matches!(
        input.break_token.and_then(|bt| bt.mode_data.as_ref()),
        Some(BreakTokenData::Block {
            continuation: BlockContinuation::ChildBoundary | BlockContinuation::InterruptedChild(_),
            ..
        })
    );
    let frag_ctx = input.fragmentainer;

    // CSS Fragmentation L3 §5.2: margins not collapsed across a fragmentation break.
    // In continuation fragments, suppress collapse with "previous" content.
    if is_continuation {
        prev_margin_block_end = None;
        first_child_margin_block_start = Some(0.0);
    }

    debug_assert!(
        start_index <= children.len(),
        "BreakToken child_index ({start_index}) exceeds children count ({})",
        children.len()
    );

    // Break candidates for overflow-based break selection.
    let mut break_candidates: Vec<fragmentation::BreakCandidate> = Vec::new();
    // The floats placed before each candidate, and `content_end` there.
    let mut before_candidates: Vec<((usize, usize), Option<f32>)> = Vec::new();
    let mut propagated_break_before: Option<BreakValue> = None;
    let mut propagated_break_after: Option<BreakValue> = None;
    let mut result_break_token: Option<BreakToken> = None;
    // Whether the child that the break is in is larger than its space, up to the break.
    let mut child_overflows = false;
    // Where the content of that child ends.
    let mut broken_child_end = 0.0_f32;
    // The largest `cursor_block` after content that stays before the break.
    let mut content_end = Some(0.0_f32);

    // Track previous block child's break-after for avoid penalty (CSS Frag §4.5).
    let mut prev_break_after: Option<BreakValue> = None;
    // Track whether we've seen any block children (for break candidate recording).
    let mut seen_block_child = false;

    let mut line = crate::inline::IndentLine::before_run(
        dom,
        parent_entity,
        &parent_style,
        &children[..start_index.min(children.len())],
        input.basis.inline(),
    );
    for (idx, &child) in children.iter().enumerate() {
        // Skip children before the resume point.
        if idx < start_index {
            continue;
        }
        let child_style = crate::try_get_style(dom, child);
        let kind = flow_child(child_style.as_ref());

        // Skip display: none entirely.
        if kind == FlowChild::Hidden {
            continue;
        }

        // CSS 2.1 §9.3.1/§9.6: absolutely positioned elements are removed from flow.
        // Record static position before skipping (CSS 2.1 §10.3.7 / §10.6.4).
        if kind == FlowChild::OutOfFlow {
            static_positions.insert(child, input.offset + wm.block_vector(cursor_block));
            continue;
        }

        if !kind.ends_inline_run() {
            // Text node or inline element — collect for anonymous block box.
            if inline_run.is_empty() {
                inline_run_start_idx = Some(idx);
            }
            inline_run.push(child);
            continue;
        }

        // Flush any pending inline run before this block child (CSS 2.1 §9.2.1.1).
        if !inline_run.is_empty() {
            let progress = resume_run
                .filter(|(first, _)| Some(first) == inline_run.first())
                .map(|(_, p)| p.clone());
            let run_result = flush_inline_run(
                dom,
                &inline_run,
                parent_entity,
                input,
                floats,
                known_block,
                wm,
                cursor_block,
                &env,
                &mut static_positions,
                progress,
                &mut column_runs,
                &mut line,
            );
            if first_baseline.is_none() {
                first_baseline = run_result.first_baseline.map(|bl| cursor_block + bl);
            }
            cursor_block += run_result.block_extent;
            content_end = content_end.map(|end| end.max(cursor_block));
            resumes_at_break &= !run_result.has_lines;
            // Anonymous block box has zero margins.
            if first_child_margin_block_start.is_none() {
                first_child_margin_block_start = Some(0.0);
            }
            prev_margin_block_end = Some(0.0);
            last_child_margin_block_end = Some(0.0);
            // Handle inline fragmentation break.
            if let Some(progress) = run_result.continuation {
                result_break_token = Some(make_block_break_token(
                    parent_entity,
                    cursor_block.max(0.0),
                    inline_run_start_idx.unwrap_or(idx),
                    BlockContinuation::LocalRun {
                        first: inline_run[0],
                        progress,
                    },
                ));
                inline_run.clear();
                inline_run_start_idx = None;
                break;
            }
            inline_run.clear();
            inline_run_start_idx = None;
        }

        if kind == FlowChild::InFlow {
            line = crate::inline::IndentLine::AfterForcedBreak;
        }
        let child_style = child_style.unwrap();
        let child_float = child_style.float;
        let child_clear = child_style.clear;

        // --- Fragmentation: forced break-before (§3.1) ---
        let break_before_taken = std::mem::take(&mut resumes_at_break);
        if let Some(frag) = frag_ctx.filter(|_| !break_before_taken) {
            let effective_break_before = child_style.break_before;
            if fragmentation::is_forced_break(effective_break_before, frag.fragmentation_type) {
                // First child's forced break-before propagates to parent (§3.1.1).
                if idx == start_index {
                    propagated_break_before = Some(effective_break_before);
                }
                result_break_token = Some(make_block_break_token(
                    parent_entity,
                    cursor_block.max(0.0),
                    idx,
                    BlockContinuation::ChildBoundary,
                ));
                break;
            }
        }

        // Block-start margin of the child (for collapse).
        // CSS WM: block-start = top (horizontal), right (vertical-rl), left (vertical-lr).
        let child_margin_block_start_dim = if is_horizontal {
            &child_style.margin_top
        } else if wm.is_block_reversed() {
            &child_style.margin_right
        } else {
            &child_style.margin_left
        };

        // --- Clear: advance past floats (CSS 2.1 §9.5.2) ---
        let cleared = if child_clear == Clear::None {
            None
        } else {
            floats.clear(child_clear, cursor_block)
        };
        let has_clearance = cleared.is_some();
        cursor_block = cleared.unwrap_or(cursor_block);

        // --- Floated children: out of normal flow (CSS 2.1 §9.5) ---
        // TODO(G9): Float fragmentation — push float to next fragmentainer if it
        // overflows. Requires fragmentainer-aware float placement (CSS Frag §4.1).
        if kind == FlowChild::Float {
            layout_float(
                dom,
                child,
                child_float,
                floats,
                input,
                wm,
                cursor_block,
                dispatch,
            );
            prev_break_after = Some(child_style.break_after);
            continue;
        }

        // Margin collapse between adjacent block siblings (CSS 2.1 §8.3.1).
        let child_margin_block_start = resolve_margin(
            child_margin_block_start_dim,
            input.basis.inline().unwrap_or(0.0),
        );
        if first_child_margin_block_start.is_none() && !has_clearance {
            first_child_margin_block_start = Some(child_margin_block_start);
        }
        if let Some(prev_mbe) = prev_margin_block_end {
            if !has_clearance {
                let collapsed = collapse_margins(prev_mbe, child_margin_block_start);
                cursor_block -= prev_mbe + child_margin_block_start - collapsed;
            }
        }

        // --- Fragmentation: record Class A break candidate between siblings ---
        if let Some(frag) = frag_ctx {
            if seen_block_child {
                // §4.5: penalty from parent's break-inside, this child's break-before,
                // AND the previous child's break-after.
                let violates_avoid = fragmentation::is_avoid_break_inside(
                    parent_style.break_inside,
                    frag.fragmentation_type,
                ) || fragmentation::is_avoid_break_value(
                    child_style.break_before,
                    frag.fragmentation_type,
                ) || prev_break_after.is_some_and(|ba| {
                    fragmentation::is_avoid_break_value(ba, frag.fragmentation_type)
                });
                break_candidates.push(fragmentation::BreakCandidate {
                    child_index: idx,
                    class: fragmentation::BreakClass::A,
                    cursor_block: cursor_block.max(0.0),
                    violates_avoid,
                    orphan_widow_penalty: false,
                });
                before_candidates.push((floats.counts(), content_end));
            }
        }

        // --- Fragmentation: check monolithic overflow before layout ---
        if let Some(frag) = frag_ctx {
            let child_has_intrinsic = crate::get_intrinsic_size(dom, child).is_some();
            if fragmentation::is_monolithic(
                &child_style,
                child_has_intrinsic,
                crate::helpers::transformable_box(dom, child, &child_style),
            ) {
                let consumed = cursor_block.max(0.0);
                // CSS Frag §4: if prior content exists and no remaining space,
                // defer monolithic child to next fragmentainer.
                if consumed > 0.0 && consumed >= frag.available_block_size {
                    result_break_token = Some(make_block_break_token(
                        parent_entity,
                        consumed,
                        idx,
                        BlockContinuation::ChildBoundary,
                    ));
                    break;
                }
            }
        }

        // Dispatch child layout via callback.
        // Place the child, and its view of the floats, at the cursor.
        // Pass child break token only to the first child being resumed.
        let child_bt = if idx == start_index {
            resume_child_break_token
        } else {
            None
        };
        let child_start = wm.block_vector(cursor_block);
        let mut child_input = LayoutInput {
            offset: input.offset + child_start,
            float_ctx: Some(floats.moved_by(0.0, cursor_block)),
            break_token: child_bt,
            item_context: crate::ItemContext::NormalFlow,
            ..*input
        };
        if input.measures_cell() {
            crate::block::size_child_of_measured_cell(dom, child, &child_style, &mut child_input);
        }
        // Resolve both physical axes together before handing the box to its formatter.
        let natural = crate::helpers::sizing_natural_size(dom, child, &child_style, None);
        if let Some(natural) = natural {
            let padding = crate::resolve_padding(&child_style, inline_containing);
            let border = crate::sanitize_border(&child_style);
            let used = crate::block::used_replaced_size(
                &child_style,
                natural,
                child_input.assigned,
                child_input.basis.size,
                &padding,
                &border,
                None,
            );
            child_input.assigned.content = elidex_plugin::Size {
                width: Some(used.width),
                height: Some(used.height),
            };
        }
        let child_outcome = dispatch.layout(dom, child, &child_input);
        let mut pending = child_outcome.static_positions;
        if pending.len() > static_positions.len() {
            std::mem::swap(&mut static_positions, &mut pending);
        }
        if !pending.is_empty() {
            static_positions.extend(pending);
        }
        let child_box = child_outcome.layout_box;

        // --- Fragmentation: propagate child's break token upward ---
        // If the child itself was fragmented, produce a break at this child_index
        // wrapping the child's break token.
        if let Some(child_bt) = child_outcome.break_token {
            // Track propagated break-before from first child.
            if idx == start_index {
                if let Some(bp) = child_outcome.propagated_break_before {
                    propagated_break_before = Some(bp);
                }
            }
            child_overflows = child_outcome.overflows;
            content_end = content_end
                .zip(child_outcome.extent)
                .map(|(end, child)| end.max(cursor_block + child));
            broken_child_end = cursor_block
                + child_outcome.extent.unwrap_or_else(|| {
                    let start = |edges| LogicalEdges::from_physical(edges, wm).block_start;
                    let size = child_box.content.size;
                    start(child_box.margin)
                        + start(child_box.border)
                        + start(child_box.padding)
                        + if is_horizontal {
                            size.height
                        } else {
                            size.width
                        }
                });
            // Note: propagated_break_after from a fragmented child is NOT propagated
            // here — the child hasn't finished, so its last-child break info is premature.
            result_break_token = Some(make_block_break_token(
                parent_entity,
                cursor_block.max(0.0) + child_bt.consumed_block_size,
                idx,
                BlockContinuation::InterruptedChild(Box::new(child_bt)),
            ));
            break;
        }

        // Capture baseline from first in-flow block child (CSS 2.1 §10.8.1).
        if first_baseline.is_none() {
            if let Some(child_bl) = child_box.first_baseline {
                // The content of a box starts at its offset plus these edges. Both axes
                // take the edges at the physical start, the side `offset` is on.
                let (margin, border, padding) = if is_horizontal {
                    (
                        child_box.margin.top,
                        child_box.border.top,
                        child_box.padding.top,
                    )
                } else {
                    (
                        child_box.margin.left,
                        child_box.border.left,
                        child_box.padding.left,
                    )
                };
                first_baseline = Some(cursor_block + margin + border + padding + child_bl);
            }
        }

        // Advance cursor by the child's block extent (margin box).
        let child_block_extent = if is_horizontal {
            child_box.margin_box().size.height
        } else {
            child_box.margin_box().size.width
        };
        cursor_block += child_block_extent;
        content_end = content_end.map(|end| end.max(cursor_block));

        // --- Fragmentation: overflow detection ---
        if let Some(frag) = frag_ctx {
            let consumed = cursor_block.max(0.0);
            if consumed > frag.available_block_size {
                // Select best break from candidates.
                if let Some(best_idx) =
                    fragmentation::find_best_break(&break_candidates, frag.available_block_size)
                {
                    let best = &break_candidates[best_idx];
                    let (float_counts, end) = before_candidates[best_idx];
                    floats.forget_after(float_counts);
                    content_end = end;
                    result_break_token = Some(make_block_break_token(
                        parent_entity,
                        best.cursor_block,
                        best.child_index,
                        BlockContinuation::ChildBoundary,
                    ));
                    break;
                }
                // No candidates: break after current child (overflow accepted). Without
                // content after it there is no break point (CSS Fragmentation L3 §4.1):
                // the children are finished, and the parent checks its own overflow.
                if has_flow_content(
                    dom,
                    parent_entity,
                    &children[idx + 1..],
                    input.basis.inline(),
                ) {
                    result_break_token = Some(make_block_break_token(
                        parent_entity,
                        consumed,
                        idx + 1,
                        BlockContinuation::ChildBoundary,
                    ));
                    break;
                }
            }
        }

        // Track block-end margin for collapse with next sibling.
        let child_margin_block_end = if is_horizontal {
            child_box.margin.bottom
        } else if wm.is_block_reversed() {
            child_box.margin.left
        } else {
            child_box.margin.right
        };
        prev_margin_block_end = Some(child_margin_block_end);
        last_child_margin_block_end = Some(child_margin_block_end);

        // --- Fragmentation: forced break-after (§3.1) ---
        if let Some(frag) = frag_ctx {
            if fragmentation::is_forced_break(child_style.break_after, frag.fragmentation_type) {
                // §3.1.1: Only propagate break-after if this is the last content child.
                if !has_flow_content(
                    dom,
                    parent_entity,
                    &children[idx + 1..],
                    input.basis.inline(),
                ) {
                    propagated_break_after = Some(child_style.break_after);
                }
                result_break_token = Some(make_block_break_token(
                    parent_entity,
                    cursor_block.max(0.0),
                    idx + 1,
                    BlockContinuation::ChildBoundary,
                ));
                break;
            }
        }

        prev_break_after = Some(child_style.break_after);
        seen_block_child = true;
    }

    // Flush trailing inline run (CSS 2.1 §9.2.1.1) — only if no break was produced.
    if result_break_token.is_none() && !inline_run.is_empty() {
        let progress = resume_run
            .filter(|(first, _)| Some(first) == inline_run.first())
            .map(|(_, p)| p.clone());
        let run_result = flush_inline_run(
            dom,
            &inline_run,
            parent_entity,
            input,
            floats,
            known_block,
            wm,
            cursor_block,
            &env,
            &mut static_positions,
            progress,
            &mut column_runs,
            &mut line,
        );
        if first_baseline.is_none() {
            first_baseline = run_result.first_baseline.map(|bl| cursor_block + bl);
        }
        cursor_block += run_result.block_extent;
        content_end = content_end.map(|end| end.max(cursor_block));
        if first_child_margin_block_start.is_none() {
            first_child_margin_block_start = Some(0.0);
        }
        last_child_margin_block_end = Some(0.0);
        // Handle inline fragmentation break from trailing run.
        if let Some(progress) = run_result.continuation {
            result_break_token = Some(make_block_break_token(
                parent_entity,
                cursor_block.max(0.0),
                inline_run_start_idx.unwrap_or(children.len()),
                BlockContinuation::LocalRun {
                    first: inline_run[0],
                    progress,
                },
            ));
        }
    }

    // CSS Fragmentation L3 §5.2: margins not collapsed at fragment end.
    if result_break_token.is_some() {
        last_child_margin_block_end = Some(0.0);
    }

    // Where the children end that stay before the break. The cursor may have gone past the
    // break to find an overflow.
    let mut height = match &result_break_token {
        Some(token) => token.consumed_block_size.min(cursor_block),
        None => cursor_block,
    };
    // CSS 2 §10.6.7: only a box that establishes a BFC is made higher to contain floats.
    if is_bfc {
        height = height.max(floats.bottom());
    }

    // The part of the child that the break is in counts for `height`, but not here: that
    // child was given all the space of the fragmentainer and not what is left after the
    // children before it, and it reports its own overflow.
    let overflows =
        frag_ctx.is_some_and(|frag| child_overflows || height > frag.available_block_size);
    height = height.max(broken_child_end);

    if is_bfc {
        content_end = content_end.map(|end| end.max(floats.bottom()));
    }

    if !column_runs.flow_groups.is_empty() || !column_runs.laid_out.is_empty() {
        dom.put_output(parent_entity, column_runs, input.placement());
    }

    StackResult {
        height,
        first_child_margin_top: first_child_margin_block_start,
        last_child_margin_bottom: last_child_margin_block_end,
        static_positions,
        first_baseline,
        break_token: result_break_token,
        overflows,
        extent: content_end,
        propagated_break_before,
        propagated_break_after,
    }
}
