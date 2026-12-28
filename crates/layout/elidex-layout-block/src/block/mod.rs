//! Block formatting context layout algorithm.
//!
//! Computes the CSS box model (content, padding, border, margin) for
//! block-level elements, handling width/height resolution, margin auto
//! centering, and vertical stacking of child blocks.

pub(crate) mod children;
pub mod float;
pub mod fragmentation;
mod inline_geometry;
mod margin;
mod replaced;
mod sizing;
pub use sizing::AxisSizing;
pub use sizing::{fit_inline_content, size_child_of_measured_cell, GridItemSizing};

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{
    CssSize, Display, EdgeSizes, Float, LayoutBox, LogicalEdges, Overflow, Point, Position, Rect,
    WritingModeContext,
};
use elidex_text::FontDatabase;

use crate::{sanitize_border, LayoutInput, MAX_LAYOUT_DEPTH};

pub use children::{flow_child, shift_descendants, stack_block_children, FlowChild, StackResult};
pub use inline_geometry::{inline_geometry, InlineGeometry};
pub use margin::resolve_margin;

use children::shift_block_children;
use margin::collapse_margins;
pub(crate) use replaced::{used_replaced_size, ContentAxis};

/// Returns `true` if the display value establishes a block-level box.
///
/// Atomic inline-level boxes (`inline-block`, `inline-flex`, `inline-grid`,
/// `inline-table`) are NOT block-level — they participate in inline
/// formatting context (CSS 2.1 §9.2.2) and are laid out as atomic units
/// within inline flow.
pub fn is_block_level(display: Display) -> bool {
    matches!(
        display,
        Display::Block
            | Display::FlowRoot
            | Display::Flex
            | Display::Grid
            | Display::ListItem
            | Display::Table
            | Display::TableCaption
            | Display::TableRowGroup
            | Display::TableHeaderGroup
            | Display::TableFooterGroup
            | Display::TableRow
            | Display::TableCell
            | Display::TableColumn
            | Display::TableColumnGroup
    )
}

/// Returns `true` if any child is block-level (block formatting context).
///
/// When this returns `true` and inline children are also present,
/// [`stack_block_children`] wraps consecutive inline runs in anonymous
/// block boxes (CSS 2.1 §9.2.1.1).
#[must_use]
pub fn children_are_block(dom: &EcsDom, children: &[Entity]) -> bool {
    children
        .iter()
        .any(|&child| crate::try_get_style(dom, child).is_some_and(|s| is_block_level(s.display)))
}

/// Layout a block-level element, inserting `LayoutBox` on it and all descendants.
pub fn layout_block(
    dom: &mut EcsDom,
    entity: Entity,
    containing_width: f32,
    offset: Point,
    font_db: &FontDatabase,
) -> LayoutBox {
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: crate::PercentageBasis::horizontal(CssSize::width_only(containing_width)),
        item_context: crate::ItemContext::NormalFlow,
        assigned: crate::UsedAssignment::default(),
        containing: CssSize::width_only(containing_width),
        offset,
        font_db,
        depth: 0,
        float_ctx: None,
        scroll_limits: crate::ScrollLimits::default(),
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        is_probe: false,
    };
    layout_block_inner(dom, entity, &input, crate::BLOCK_ONLY).layout_box
}

/// Layout a block-level element with an explicit containing height.
///
/// Used when the parent has a definite height (e.g. `height: 500px`) so that
/// children with `height: 50%` can be resolved.
pub fn layout_block_with_height(
    dom: &mut EcsDom,
    entity: Entity,
    containing_width: f32,
    containing_height: Option<f32>,
    offset: Point,
    font_db: &FontDatabase,
) -> LayoutBox {
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: crate::PercentageBasis::horizontal(CssSize {
            width: containing_width,
            height: containing_height,
        }),
        item_context: crate::ItemContext::NormalFlow,
        assigned: crate::UsedAssignment::default(),
        containing: CssSize {
            width: containing_width,
            height: containing_height,
        },
        offset,
        font_db,
        depth: 0,
        float_ctx: None,
        scroll_limits: crate::ScrollLimits::default(),
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        is_probe: false,
    };
    layout_block_inner(dom, entity, &input, crate::BLOCK_ONLY).layout_box
}

/// Inner recursive implementation with depth tracking.
///
/// Writing-mode-aware: resolves inline-size and block-size based on the
/// element's `writing-mode`, stacks children along the block axis, and
/// produces a physical `LayoutBox` at the end.
///
/// Children are laid out through `dispatch`, which allows the orchestrator to
/// route flex/grid containers to their respective layout algorithms.
#[allow(clippy::too_many_lines)]
// Sequential algorithm phases sharing extensive local state; splitting would add indirection without improving clarity.
pub fn layout_block_inner(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
    dispatch: crate::FormattingDispatch,
) -> crate::LayoutOutcome {
    let containing_width = input.containing.width;
    let width_reference = input.basis.size.width;
    let containing_height = input.basis.size.height;
    let offset_x = input.offset.x;
    let offset_y = input.offset.y;
    let font_db = input.font_db;
    let depth = input.depth;

    let style = crate::get_style(dom, entity);
    let input = &input.resolve_item(&style);
    let wm = WritingModeContext::new(style.writing_mode, style.direction);
    let is_horizontal = wm.is_horizontal();

    // --- Containing dimensions for inline and block axes ---
    // `containing_inline` is for margin/padding % (CSS Box Model L3 §5.3),
    // determined by the **containing block's** writing mode.
    let containing_inline = input.basis.inline().unwrap_or(0.0);
    let containing_block: Option<f32> = if is_horizontal {
        containing_height
    } else {
        width_reference
    };

    // --- Resolve padding and border (protect against NaN/infinity/negative) ---
    // CSS Box Model Level 3 §5.3: padding/margin percentages refer to the
    // containing block's **inline size** (containing_inline_size).
    let padding = crate::resolve_padding(&style, containing_inline);
    let border = sanitize_border(&style);
    let i_pb = crate::inline_pb(&wm, &padding, &border);
    let l_padding = LogicalEdges::from_physical(padding, wm);
    let l_border = LogicalEdges::from_physical(border, wm);

    // --- Check for replaced element (e.g. <img> with decoded ImageData) ---
    let established = input
        .assigned
        .content
        .width
        .zip(input.assigned.content.height)
        .map(|(w, h)| elidex_plugin::Size::new(w, h));
    let intrinsic = crate::helpers::replaced_size(dom, entity, established);
    // CSS 2.1 §10.3.2: the replaced sizing algorithm resolves an auto inline
    // dimension from the opposite axis. An intrinsic fit is only an available size.
    let mut sizing = input.assigned;
    if intrinsic.is_some() && matches!(sizing.fit, crate::FitTarget::ShrinkToFit(_)) {
        sizing.fit = crate::FitTarget::None;
    }
    let inline_assignment = sizing.axis(is_horizontal);
    let block_assignment = sizing.axis(!is_horizontal);
    let assigned_block = block_assignment.used;
    let reference = elidex_plugin::Size {
        width: width_reference,
        height: containing_height,
    };
    let solve = |natural, content_axis| {
        used_replaced_size(
            &style,
            natural,
            sizing,
            reference,
            &padding,
            &border,
            content_axis,
        )
    };
    let replaced = intrinsic.map(|natural| established.unwrap_or_else(|| solve(natural, None)));

    // --- Resolve the inline size and the margins ---
    // CSS: `width` and `height` are physical properties. In vertical modes,
    // physical height = inline-size, physical width = block-size.
    let inline_size_dim = if is_horizontal {
        &style.width
    } else {
        &style.height
    };
    let inline_reference = if is_horizontal {
        width_reference
    } else {
        containing_height
    };
    let solved = replaced.map(|size| {
        if is_horizontal {
            size.width
        } else {
            size.height
        }
    });
    let InlineGeometry {
        size: content_inline,
        margin,
        ..
    } = inline_geometry(&style, input, i_pb, solved);

    // Block-axis margins (for collapse). Physical: top/bottom in horizontal,
    // left/right (depending on block direction) in vertical.
    let (margin_block_start, margin_block_end) = if is_horizontal {
        (margin.top, margin.bottom)
    } else if wm.is_block_reversed() {
        (margin.right, margin.left)
    } else {
        (margin.left, margin.right)
    };

    // --- Compute physical content position ---
    let content_x = offset_x + margin.left + border.left + padding.left;
    let content_y = offset_y + margin.top + border.top + padding.top;

    // --- Layout children (stop recursion at depth limit) ---
    let children = crate::composed_children_flat(dom, entity);
    let mut collapsed_margin_block_start = margin_block_start;
    let mut collapsed_margin_block_end = margin_block_end;

    // Compute definite block-size for children's percentage resolution.
    // In horizontal: explicit height. In vertical: explicit width.
    let axis = AxisSizing::for_box(&style, input.assigned, !is_horizontal);
    let pb = crate::block_pb(&wm, &padding, &border);
    let child_containing_block =
        block_assignment.reference_or_else(|| axis.definite_content_size(containing_block, pb));
    let known_block = block_assignment.known_or_else(|| child_containing_block);

    // Keep available space for layout independent of the reference used by percentages.
    let inline_definite = inline_assignment
        .reference_or_else(|| {
            (inline_size_dim.used_value(None).is_some() || inline_reference.is_some())
                .then_some(content_inline)
        })
        .is_some();
    let (child_phys_width, child_width_definite, child_phys_height) = if is_horizontal {
        (content_inline, inline_definite, child_containing_block)
    } else {
        (
            assigned_block
                .or(child_containing_block)
                .unwrap_or(containing_width),
            child_containing_block.is_some(),
            inline_definite.then_some(content_inline),
        )
    };

    let mut static_positions_stash = std::collections::HashMap::new();
    let mut block_first_baseline: Option<f32> = None;
    let mut child_break_token: Option<crate::BreakToken> = None;
    let mut overflows = false;
    // Where the content laid out here ends, from the content start.
    let mut content_end: Option<f32> = None;
    let mut propagated_break_before: Option<elidex_plugin::BreakValue> = None;
    let mut propagated_break_after: Option<elidex_plugin::BreakValue> = None;
    // Direct inline layout can interrupt inside its single local run.
    let mut inline_progress = None;
    let mut inline_content_block: f32 = 0.0;

    // --- Fragmentation: compute child fragmentainer context ---
    let is_first_fragment = input.break_token.is_none();
    let block_start_pb = l_border.block_start + l_padding.block_start;
    let block_end_pb = l_border.block_end + l_padding.block_end;

    let child_fragmentainer = input.fragmentainer.map(|frag| {
        let pb_consumed = match style.box_decoration_break {
            elidex_plugin::BoxDecorationBreak::Slice if is_first_fragment => block_start_pb,
            elidex_plugin::BoxDecorationBreak::Slice => 0.0,
            elidex_plugin::BoxDecorationBreak::Cloned => block_start_pb + block_end_pb,
        };
        crate::FragmentainerContext {
            available_block_size: (frag.available_block_size - pb_consumed).max(0.0),
            fragmentation_type: frag.fragmentation_type,
        }
    });

    // A `<button>` is sized as a replaced box but lays out its children inside that size
    // (`NaturalSize::lays_out_children`); any other replaced box lays out none.
    let lays_out_children = intrinsic.is_some_and(|natural| natural.lays_out_children);
    let block_extent = |size: elidex_plugin::Size| {
        if is_horizontal {
            size.height
        } else {
            size.width
        }
    };
    let replaced_block = replaced.map(block_extent);
    let content_block = if let Some(size) = replaced_block.filter(|_| !lays_out_children) {
        size
    } else if children.is_empty() || depth >= MAX_LAYOUT_DEPTH {
        0.0
    } else if children_are_block(dom, &children) {
        let child_bt_for_stack = input.break_token;
        let child_input = LayoutInput {
            available_height_if_indefinite: if child_phys_height.is_some() {
                None
            } else if is_horizontal {
                let set = known_block.map(|size| (size, crate::SizeOrigin::Set));
                set.or(assigned_block.map(|size| (size, crate::SizeOrigin::Content)))
            } else {
                Some((content_inline, crate::SizeOrigin::Content))
            },
            basis: crate::PercentageBasis::new(
                child_width_definite.then_some(child_phys_width),
                child_phys_height,
                input.flow_for_children(dom, entity, &style),
            ),
            item_context: input.item_context,
            assigned: crate::UsedAssignment::default(),
            containing: CssSize {
                width: child_phys_width,
                height: child_phys_height,
            },
            offset: Point::new(content_x, content_y),
            font_db,
            depth: depth + 1,
            float_ctx: input.float_ctx.map(|floats| {
                // From the physical start, the side `content_x` and `content_y` are
                // measured from, also in vertical-rl.
                let left = margin.left + border.left + padding.left;
                let top = margin.top + border.top + padding.top;
                if is_horizontal {
                    floats.moved_by(left, top)
                } else {
                    floats.moved_by(top, left)
                }
            }),
            scroll_limits: input.scroll_limits,
            viewport: input.viewport,
            fragmentainer: child_fragmentainer.as_ref(),
            break_token: child_bt_for_stack,
            subgrid: None,
            layout_generation: input.layout_generation,
            is_probe: input.is_probe,
        };
        // HTML §15.5.3: a button establishes a new formatting context for its contents.
        let is_bfc = matches!(input.item_context, crate::ItemContext::Independent)
            || establishes_bfc(&style, input.basis.flow.writing_mode)
            || lays_out_children;
        let mut result = stack_block_children(
            dom,
            &children,
            &child_input,
            known_block,
            dispatch,
            is_bfc,
            entity,
        );

        // Capture fragmentation results from stack_block_children.
        child_break_token = result.break_token.take();
        overflows = result.overflows;
        content_end = result.extent;
        propagated_break_before = result.propagated_break_before;
        propagated_break_after = result.propagated_break_after;

        // Parent-child margin collapse (CSS 2.1 §8.3.1):
        // First child's block-start margin collapses with parent's block-start margin
        // when parent has no block-start border/padding and doesn't establish BFC.
        // CSS Fragmentation L3 §5.2: suppress in continuation fragments.
        let suppress_parent_child_collapse = input.break_token.is_some();
        let block_start_border = if is_horizontal {
            border.top
        } else {
            l_border.block_start
        };
        let block_start_padding = if is_horizontal {
            padding.top
        } else {
            l_padding.block_start
        };
        if block_start_border == 0.0
            && block_start_padding == 0.0
            && !is_bfc
            && !suppress_parent_child_collapse
        {
            if let Some(first_mbs) = result.first_child_margin_top {
                let new_mbs = collapse_margins(margin_block_start, first_mbs);
                let delta = (new_mbs - collapsed_margin_block_start) - first_mbs;
                shift_block_children(dom, &children, delta, wm, input.is_probe);
                collapsed_margin_block_start = new_mbs;
                // That margin is now outside the content.
                content_end = content_end.map(|end| end - first_mbs);
            }
        }
        // Last child's block-end margin collapses with parent's block-end margin.
        let block_end_border = if is_horizontal {
            border.bottom
        } else {
            l_border.block_end
        };
        let block_end_padding = if is_horizontal {
            padding.bottom
        } else {
            l_padding.block_end
        };
        let block_size_dim = if is_horizontal {
            &style.height
        } else {
            &style.width
        };
        if block_end_border == 0.0
            && block_end_padding == 0.0
            && block_size_dim.is_auto()
            && !is_bfc
        {
            if let Some(last_mbe) = result.last_child_margin_bottom {
                collapsed_margin_block_end = collapse_margins(margin_block_end, last_mbe);
            }
        }

        static_positions_stash = result.static_positions;
        block_first_baseline = if block_start_border == 0.0 && block_start_padding == 0.0 && !is_bfc
        {
            if let Some(first_mbs) = result.first_child_margin_top {
                result.first_baseline.map(|bl| bl - first_mbs)
            } else {
                result.first_baseline
            }
        } else {
            result.first_baseline
        };

        result.height
    } else {
        // Inline context: the first argument is the available inline-axis space.
        let inline_size = if is_horizontal {
            content_inline
        } else {
            // CSS Writing Modes Level 3 §3.1: In vertical modes, the inline axis
            // is vertical (height). Use containing height when known.
            child_phys_height.unwrap_or(content_inline)
        };
        let progress = input
            .break_token
            .and_then(|token| match token.mode_data.as_ref() {
                Some(crate::BreakTokenData::Block {
                    continuation: crate::BlockContinuation::LocalRun { first, progress },
                    ..
                }) if children.first() == Some(first) => Some(progress.clone()),
                _ => None,
            });
        // Build fragmentation constraint for inline layout if fragmentainer is active.
        let inline_frag_constraint =
            child_fragmentainer
                .as_ref()
                .map(|frag| crate::inline::InlineFragConstraint {
                    available_block: frag.available_block_size,
                    orphans: style.orphans,
                    widows: style.widows,
                    progress,
                    fragmentation_type: frag.fragmentation_type,
                });
        let env = crate::LayoutEnv::from_input(input, dispatch);
        let inline_result = crate::inline::layout_inline_context_fragmented(
            dom,
            &children,
            inline_size,
            inline_definite.then_some(content_inline),
            entity,
            child_containing_block,
            known_block,
            Point::new(content_x, content_y),
            &env,
            inline_frag_constraint.as_ref(),
        );
        static_positions_stash = inline_result.static_positions;
        block_first_baseline = inline_result.first_baseline;
        // Record inline break for later (handled after LayoutBox is built,
        // without going through the child_break_token wrapping path).
        inline_progress = inline_result
            .continuation
            .map(|progress| (children[0], progress));
        inline_content_block = inline_result.height;
        content_end = Some(inline_content_block);
        overflows = child_fragmentainer
            .is_some_and(|frag| inline_content_block > frag.available_block_size);
        // inline_result.height is always the block-axis extent:
        // horizontal-tb: physical height (line boxes stacked vertically)
        // vertical-rl/lr: physical width (column widths stacked horizontally)
        inline_result.height
    };
    // The children of a `<button>` may overflow its replaced size; the box keeps that size.
    let content_block = replaced_block.unwrap_or(content_block);

    // --- Resolve block-size ---
    let block_size = assigned_block.unwrap_or_else(|| {
        if replaced.is_some() {
            return content_block;
        }
        let size = child_containing_block
            .unwrap_or_else(|| axis.constrained(content_block, containing_block, pb));
        // CSS Fragmentation 3 §5.3: a box that breaks extends to the end of the
        // fragmentainer, and the rest of a stated or minimum size is for the next ones.
        match child_fragmentainer {
            Some(frag) if child_break_token.is_some() || inline_progress.is_some() => {
                size.min(content_block.max(frag.available_block_size))
            }
            _ => size,
        }
    });

    // --- Build physical LayoutBox ---
    // Convert inline/block sizes and positions to physical (x, y, width, height).
    let (phys_width, phys_height) = if is_horizontal {
        (content_inline, block_size)
    } else {
        (block_size, content_inline)
    };

    // Build physical margin EdgeSizes. Block-axis margins may have been collapsed.
    let margin = if is_horizontal {
        EdgeSizes::new(
            collapsed_margin_block_start,
            margin.right,
            collapsed_margin_block_end,
            margin.left,
        )
    } else {
        // Vertical: block-axis = left/right, inline-axis = top/bottom.
        let (phys_left, phys_right) = if wm.is_block_reversed() {
            // vertical-rl: block-start = right, block-end = left
            (collapsed_margin_block_end, collapsed_margin_block_start)
        } else {
            // vertical-lr: block-start = left, block-end = right
            (collapsed_margin_block_start, collapsed_margin_block_end)
        };
        EdgeSizes::new(margin.top, phys_right, margin.bottom, phys_left)
    };

    let final_x = offset_x + margin.left + border.left + padding.left;
    let final_y = offset_y + margin.top + border.top + padding.top;
    let lb = LayoutBox {
        content: Rect::new(final_x, final_y, phys_width, phys_height),
        padding,
        border,
        margin,
        first_baseline: block_first_baseline,
        layout_generation: 0,
    };

    dom.put_output(entity, lb.clone(), input.placement());

    if let Some(natural) = intrinsic {
        let mut outcome = crate::LayoutOutcome::from(lb);
        // CSS Sizing 3 §5.1 and Flexbox §4.5. A stated block size is
        // the flex base, not the content size suggestion. Solve with
        // that axis open, retaining the inline size and natural ratio.
        if !lays_out_children && assigned_block.is_none() {
            outcome.natural_block_size = Some(if axis.specified(containing_block, pb).is_some() {
                let content_axis = if is_horizontal {
                    ContentAxis::Height
                } else {
                    ContentAxis::Width
                };
                block_extent(solve(natural, Some(content_axis)))
            } else {
                content_block
            });
        }
        return outcome;
    }

    // Layout positioned descendants owned by this containing block.
    // Screen and paged document entries with a viewport finish in the
    // orchestrator. A width-only block entry has no such caller.
    let root = input.depth == 0 && dom.get_parent(entity).is_none();
    let document = root && dom.is_document_root(entity);
    let standalone = root && (!document || input.viewport.is_none());
    if !input.is_probe
        && !matches!(input.item_context, crate::ItemContext::TableCell)
        && (standalone
            || (!document && elidex_ecs::containing_box::owns_positioned_descendants(&style)))
    {
        let pb = if document {
            Rect::new(
                input.offset.x,
                input.offset.y,
                input.containing.width,
                input
                    .containing
                    .height
                    .unwrap_or(lb.padding_box().size.height),
            )
        } else {
            lb.padding_box()
        };
        let pos_env = crate::LayoutEnv::from_input(input, dispatch);
        crate::positioned::layout_positioned_children(
            dom,
            entity,
            &pb,
            &static_positions_stash,
            &pos_env,
        );
        static_positions_stash = std::collections::HashMap::new();
    }

    // If there is a break: where this box ends before it. A cloned edge is repeated there.
    // A continued box counts its start edges again, because layout places them again. For
    // `slice` that is a defect, `#11-continued-box-repeats-its-start-edge`: "no border and no
    // padding are inserted at a break" (css-break-3 §5.4).
    let block_end_at_break = match style.box_decoration_break {
        elidex_plugin::BoxDecorationBreak::Slice => 0.0,
        elidex_plugin::BoxDecorationBreak::Cloned => block_end_pb,
    };
    let extent = content_end
        .map(|end| collapsed_margin_block_start + block_start_pb + end + block_end_at_break);

    // Inline-only fragmentation break: return directly without wrapping
    // (no child_break_token nesting — mode_data goes on the top-level token).
    if let Some((first, progress)) = inline_progress {
        return crate::LayoutOutcome {
            layout_box: lb,
            natural_block_size: Some(content_block),
            static_positions: static_positions_stash,
            break_token: Some(crate::BreakToken {
                entity,
                consumed_block_size: inline_content_block + block_start_pb,
                mode_data: Some(crate::BreakTokenData::Block {
                    child_index: 0,
                    continuation: crate::BlockContinuation::LocalRun { first, progress },
                }),
            }),
            overflows,
            extent,
            propagated_break_before,
            propagated_break_after,
        };
    }

    // The stack token already belongs to this block. Include its leading decoration.
    if let Some(mut child_bt) = child_break_token {
        child_bt.consumed_block_size += block_start_pb;
        return crate::LayoutOutcome {
            layout_box: lb,
            natural_block_size: Some(content_block),
            static_positions: static_positions_stash,
            break_token: Some(child_bt),
            overflows,
            extent,
            propagated_break_before,
            propagated_break_after,
        };
    }

    crate::LayoutOutcome {
        layout_box: lb,
        natural_block_size: Some(content_block),
        static_positions: static_positions_stash,
        break_token: None,
        overflows,
        extent: None,
        propagated_break_before,
        propagated_break_after,
    }
}

/// CSS 2.1 §9.4.1: Does this element establish a new block formatting context?
///
/// Elements that establish a BFC prevent margin collapse with children.
/// CSS Multi-column L1 §3.1: multicol containers also establish a BFC.
/// CSS Writing Modes 4 §3.2: so does a block container whose `writing-mode` value is not
/// that of its parent box, `parent_mode`. So the boxes that share a BFC share a block axis.
pub(crate) fn establishes_bfc(
    style: &elidex_plugin::ComputedStyle,
    parent_mode: elidex_plugin::WritingMode,
) -> bool {
    style.writing_mode != parent_mode
        || style.float != Float::None
        || matches!(style.position, Position::Absolute | Position::Fixed)
        || style.overflow_x != Overflow::Visible
        || style.overflow_y != Overflow::Visible
        || matches!(
            style.display,
            // CSS Display 3 §2.2. A flow-root always establishes a BFC.
            Display::FlowRoot
                | Display::InlineBlock
                | Display::Flex
                | Display::InlineFlex
                | Display::Grid
                | Display::InlineGrid
                | Display::Table
                | Display::InlineTable
                | Display::TableCell
        )
        || elidex_plugin::is_multicol(style)
}
