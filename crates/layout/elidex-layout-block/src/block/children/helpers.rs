//! Helper functions for block child stacking.

use std::collections::HashMap;

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{BoxSizing, Display, EdgeSizes, Float, LayoutBox, Point, WritingModeContext};

use crate::inline::IndentLine;
use crate::LayoutInput;

use super::super::float::FloatFrame;
use super::super::is_block_level;
use super::super::margin::resolve_margin;
use super::shift::shift_descendants;

/// Available inline space for lines and floats (CSS Writing Modes 4 §7.2).
/// A finite layout extent can coexist with an indefinite percentage basis.
pub(super) fn used_inline_size(input: &LayoutInput<'_>, wm: WritingModeContext) -> f32 {
    if wm.is_horizontal() {
        input.containing.width
    } else {
        input.available_height().unwrap_or(input.containing.width)
    }
}

/// Result of flushing an inline run.
pub(super) struct InlineRunResult {
    /// Block-axis extent consumed by the inline run.
    pub block_extent: f32,
    /// Whether the run has a line box. Collapsed white space between blocks has none.
    pub has_lines: bool,
    pub first_baseline: Option<f32>,
    /// If fragmentation was applied, the line index after which to break.
    pub continuation: Option<crate::source_progress::SourceProgress>,
}

/// Flush an inline run as an anonymous block box (CSS 2.1 §9.2.1.1).
///
/// Lays out consecutive inline/text children via the inline formatting
/// context and returns the block extent consumed and the first baseline.
/// Writing-mode-aware: uses inline-axis size for the line width and
/// positions the content origin based on the block cursor, which is the
/// distance from the parent's content start.
///
/// Resume from the committed source intervals for this run.
#[allow(clippy::too_many_arguments)]
pub(super) fn flush_inline_run(
    dom: &mut EcsDom,
    inline_children: &[Entity],
    parent_entity: Entity,
    input: &LayoutInput<'_>,
    floats: FloatFrame<'_>,
    known_block: Option<f32>,
    wm: WritingModeContext,
    cursor_block: f32,
    env: &crate::LayoutEnv<'_>,
    static_positions: &mut HashMap<Entity, Point>,
    progress: Option<crate::source_progress::SourceProgress>,
    column_runs: &mut elidex_ecs::ColumnFlowSlice,
    line: &mut crate::inline::IndentLine,
) -> InlineRunResult {
    let parent_style = crate::get_style(dom, parent_entity);
    let is_horizontal = wm.is_horizontal();

    let inline_size = used_inline_size(input, wm);

    let content_origin = input.offset + wm.block_vector(cursor_block);

    // Build fragmentation constraint for inline layout if fragmentainer is active.
    let frag_constraint = input.fragmentainer.map(|frag| {
        let consumed = cursor_block.max(0.0);
        crate::inline::InlineFragConstraint {
            available_block: (frag.available_block_size - consumed).max(0.0),
            orphans: parent_style.orphans,
            widows: parent_style.widows,
            progress,
            fragmentation_type: frag.fragmentation_type,
        }
    });

    let result = crate::inline::layout_styled_context(
        dom,
        inline_children,
        inline_size,
        input.basis.inline(),
        parent_entity,
        if is_horizontal {
            input.containing.height
        } else {
            input.basis.size.width
        },
        known_block,
        content_origin,
        env,
        frag_constraint.as_ref(),
        &parent_style,
        Some(floats.moved_by(0., cursor_block)),
        line,
    );
    // Collect each anonymous run's independently keyed groups before the next
    // flush uses the same block owner for its transient carrier.
    if let Some(slice) =
        dom.take_output::<elidex_ecs::ColumnFlowSlice>(parent_entity, env.placement())
    {
        column_runs.flow_groups.extend(slice.flow_groups);
        column_runs.laid_out.extend(slice.laid_out);
    }
    static_positions.extend(result.static_positions);

    // In vertical modes, layout_inline_context returns the total column width
    // (block-axis extent) as `height`, which is the block extent we need.
    InlineRunResult {
        block_extent: result.height,
        has_lines: result.line_count > 0,
        first_baseline: result.first_baseline,
        continuation: result.continuation,
    }
}

/// Compute the max-content width of an element for shrink-to-fit sizing.
///
/// Recursively walks block and inline children. Block children contribute
/// their own max-content width (or explicit width if set). Inline children
/// contribute the sum of text widths without line breaking.
/// Capped at [`crate::MAX_LAYOUT_DEPTH`] recursion depth.
pub(crate) fn max_content_width(
    dom: &EcsDom,
    entity: Entity,
    font_db: &elidex_text::FontDatabase,
    depth: u32,
) -> f32 {
    if crate::limit::reached(depth) {
        return 0.0;
    }
    let style = crate::get_style(dom, entity);
    // #11-intrinsic-contribution-producer: positioned sizing misses an empty grid’s own tracks.
    let children = crate::composed_children_flat(dom, entity);
    if children.is_empty() {
        return 0.0;
    }

    let has_block = children
        .iter()
        .any(|&c| crate::try_get_style(dom, c).is_some_and(|s| is_block_level(s.display)));

    let mut line = IndentLine::First;
    if has_block {
        // Mixed or all-block children: take max of each child's contribution.
        let mut max_w = 0.0_f32;
        let mut inline_run: Vec<Entity> = Vec::new();

        for &child in &children {
            let child_style = crate::try_get_style(dom, child);
            if child_style
                .as_ref()
                .is_some_and(|s| s.display == Display::None)
            {
                continue;
            }
            let child_is_block = child_style
                .as_ref()
                .is_some_and(|s| is_block_level(s.display));
            if !child_is_block {
                inline_run.push(child);
                continue;
            }
            // Flush inline run before block child.
            if !inline_run.is_empty() {
                let inline_w =
                    run_max_content(dom, &inline_run, &style, entity, font_db, &mut line);
                max_w = max_w.max(inline_w);
                inline_run.clear();
            }
            if super::flow_child(child_style.as_ref()) == super::FlowChild::InFlow {
                line = IndentLine::AfterForcedBreak;
            }
            let cs = child_style.unwrap();
            let cp = crate::sanitize_padding(&cs);
            let cb = crate::sanitize_border(&cs);
            let child_h_pb = crate::horizontal_pb(&cp, &cb);
            let child_w = match cs.width.used_value(None) {
                Some(px) if px.is_finite() => {
                    if cs.box_sizing == BoxSizing::BorderBox {
                        px.max(0.0)
                    } else {
                        px + child_h_pb
                    }
                }
                _ => max_content_width(dom, child, font_db, depth + 1) + child_h_pb,
            };
            max_w = max_w.max(child_w);
        }
        // Flush trailing inline run.
        if !inline_run.is_empty() {
            let inline_w = run_max_content(dom, &inline_run, &style, entity, font_db, &mut line);
            max_w = max_w.max(inline_w);
        }
        max_w
    } else {
        // All inline children — sum of text widths without line breaking.
        run_max_content(dom, &children, &style, entity, font_db, &mut line)
    }
}

/// The max-content of `children` as one inline run of `entity`, with atomics counted zero:
/// `max_content_width` holds no `&mut EcsDom` to measure them, so an absolutely positioned box
/// whose only content is an atomic is 0 wide (`#11-intrinsic-contribution-producer`, PR 3b
/// deletes `max_content_width`).
fn run_max_content(
    dom: &EcsDom,
    children: &[Entity],
    style: &elidex_plugin::ComputedStyle,
    entity: Entity,
    font_db: &elidex_text::FontDatabase,
    line: &mut IndentLine,
) -> f32 {
    let (items, ..) =
        crate::inline::collect_inline_items(dom, children, style, entity, None, false);
    let axis = elidex_text::ShapeAxis::from_mode(style.writing_mode, style.text_orientation);
    let wanted = crate::inline::Wanted::Max;
    let wanted = crate::inline::wanted_of_run(&items, wanted, &style.text_indent, |_| false);
    crate::inline::inline_content_sizes(
        &items,
        font_db,
        axis,
        wanted,
        &style.text_indent,
        line,
        &mut |_| crate::intrinsic::ContentSizes::ZERO,
    )
    .max
}

/// Lay out a floated child and place it: [`measure_float`], then [`put_float`].
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_float(
    dom: &mut EcsDom,
    child: Entity,
    float_side: Float,
    floats: FloatFrame<'_>,
    input: &LayoutInput<'_>,
    wm: WritingModeContext,
    cursor_block: f32,
    dispatch: crate::FormattingDispatch,
) {
    let float = measure_float(dom, child, input, wm, dispatch);
    put_float(
        dom,
        child,
        float_side,
        &float,
        floats,
        input,
        wm,
        cursor_block,
    );
}

/// A float that is laid out and has no place yet.
pub(super) struct MeasuredFloat {
    /// The box as its layout left it, with the edges its container resolved.
    layout_box: LayoutBox,
    /// The size of its margin box on the axes of its container.
    inline: f32,
    block: f32,
}

/// Lay out a float. Where it goes has no part in this: [`put_float`] moves it there.
///
/// Floated elements use shrink-to-fit inline-size: they do not expand to
/// fill the containing block (CSS 2.1 §10.3.5).
#[allow(clippy::too_many_lines)]
pub(super) fn measure_float(
    dom: &mut EcsDom,
    child: Entity,
    input: &LayoutInput<'_>,
    wm: WritingModeContext,
    dispatch: crate::FormattingDispatch,
) -> MeasuredFloat {
    let child_style = crate::get_style(dom, child);
    let is_horizontal = wm.is_horizontal();

    // Resolve margins for the float's margin box.
    // CSS Box Model Level 3 §5.3: margin % refers to containing block's inline size.
    let containing_inline = input.basis.inline().unwrap_or(0.0);
    let margin_top = resolve_margin(&child_style.margin_top, containing_inline);
    let margin_right = resolve_margin(&child_style.margin_right, containing_inline);
    let margin_bottom = resolve_margin(&child_style.margin_bottom, containing_inline);
    let margin_left = resolve_margin(&child_style.margin_left, containing_inline);

    let padding = crate::resolve_padding(&child_style, containing_inline);
    let border = crate::sanitize_border(&child_style);

    // Inline-axis padding+border for shrink-to-fit sizing.
    let i_pb = crate::inline_pb(&wm, &padding, &border);
    let b_pb = crate::block_pb(&wm, &padding, &border);

    // Inline-axis margins.
    let (margin_inline_start, margin_inline_end) = if is_horizontal {
        (margin_left, margin_right)
    } else {
        (margin_top, margin_bottom)
    };
    // Block-axis margins.
    let (margin_block_start, margin_block_end) = if is_horizontal {
        (margin_top, margin_bottom)
    } else if wm.is_block_reversed() {
        (margin_right, margin_left)
    } else {
        (margin_left, margin_right)
    };

    // CSS 2 §10.3.5: resolve specified floats once, shrink auto floats to fit. The fit is on the
    // inline axis of the float itself, which can be the block axis of its container.
    let axis = super::super::AxisSizing::new(&child_style, is_horizontal);
    let reference = input.basis.inline();
    let specified = axis.definite_content_size(reference, i_pb);
    let child_wm = WritingModeContext::new(child_style.writing_mode, child_style.direction);
    let child_horizontal = child_wm.is_horizontal();
    let (child_margins, child_reference) = if child_horizontal {
        (margin_left + margin_right, input.basis.size.width)
    } else {
        (margin_top + margin_bottom, input.basis.size.height)
    };
    let child_pb = crate::inline_pb(&child_wm, &padding, &border);
    let edges = child_margins + child_pb;
    let child_axis = super::super::AxisSizing::new(&child_style, child_horizontal);
    let own = child_axis.definite_content_size(child_reference, child_pb);
    let shrink_inline = own.unwrap_or_else(|| {
        let available = (used_inline_size(input, child_wm) - edges).max(0.);
        let mut env = crate::LayoutEnv::from_input(input, dispatch);
        if input.probe == crate::Probe::ForMeasure {
            // The measure lays out what is across the writing mode. In a layout that a measure
            // asked for it does not, or the layouts would double at each level of such floats.
            env.no_probe = crate::NoProbe::Definite;
        }
        let max = crate::intrinsic::max_content_size(dom, child, input.basis.size, &env);
        // The preferred minimum width is no lower limit yet: the measure finds breaks only at white
        // space (`#11-float-width-without-min-content-floor`).
        max.min(available)
    });
    // The float takes its own edges from the space it is given.
    let space = shrink_inline + edges;
    let mut assigned = crate::UsedAssignment {
        margin: EdgeSizes {
            top: Some(margin_top),
            right: Some(margin_right),
            bottom: Some(margin_bottom),
            left: Some(margin_left),
        },
        ..Default::default()
    };
    if is_horizontal {
        assigned.content.width = specified;
    } else {
        assigned.content.height = specified;
    }

    // Layout the float's contents at a temporary position.
    let mut temp_input = LayoutInput {
        available_height_if_indefinite: if is_horizontal {
            input.available_height_if_indefinite
        } else {
            None
        },
        basis: input.basis,
        item_context: crate::ItemContext::NormalFlow,
        assigned,
        containing: elidex_plugin::CssSize {
            width: if child_horizontal {
                space
            } else {
                input.containing.width
            },
            height: if child_horizontal {
                input.containing.height
            } else {
                Some(space)
            },
        },
        offset: elidex_plugin::Point::ZERO,
        font_db: input.font_db,
        depth: input.depth + 1,
        float_ctx: None,
        scroll_limits: input.scroll_limits,
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: input.layout_generation,
        probe: input.probe,
    };
    if input.measures_cell() {
        super::super::size_child_of_measured_cell(dom, child, &child_style, &mut temp_input);
    }
    let child_box = dispatch.layout(dom, child, &temp_input).layout_box;
    let content_width = child_box.content.size.width;
    let content_height = child_box.content.size.height;

    // Physical → inline/block extents for float placement.
    let (content_inline, content_block) = if is_horizontal {
        (content_width, content_height)
    } else {
        (content_height, content_width)
    };

    MeasuredFloat {
        layout_box: LayoutBox {
            padding,
            border,
            margin: EdgeSizes::new(margin_top, margin_right, margin_bottom, margin_left),
            layout_generation: input.layout_generation,
            ..child_box
        },
        inline: content_inline + i_pb + margin_inline_start + margin_inline_end,
        block: content_block + b_pb + margin_block_start + margin_block_end,
    }
}

/// Place a measured float among the others, at or below `cursor_block`, and move its box and what
/// is in it there.
///
/// Writing-mode-aware: `float: left` = inline-start, `float: right` = inline-end
/// (CSS Writing Modes Level 3 §3.3). `FloatContext` operates in abstract
/// inline/block space; this function converts to physical coordinates
/// for the final `LayoutBox`.
#[allow(clippy::too_many_arguments)]
pub(super) fn put_float(
    dom: &mut EcsDom,
    child: Entity,
    float_side: Float,
    float: &MeasuredFloat,
    floats: FloatFrame<'_>,
    input: &LayoutInput<'_>,
    wm: WritingModeContext,
    cursor_block: f32,
) {
    let float_pos = floats.place(
        float_side,
        float.inline,
        float.block,
        cursor_block,
        used_inline_size(input, wm),
    );

    // Convert float position from inline/block to physical coordinates.
    // Both are relative to the start edges of the containing block's content.
    let LayoutBox {
        content,
        padding,
        border,
        margin,
        ..
    } = float.layout_box;
    let l_padding = elidex_plugin::LogicalEdges::from_physical(padding, wm);
    let l_border = elidex_plugin::LogicalEdges::from_physical(border, wm);
    let (margin_inline_start, margin_block_start) = if wm.is_horizontal() {
        (margin.left, margin.top)
    } else if wm.is_block_reversed() {
        (margin.top, margin.right)
    } else {
        (margin.top, margin.left)
    };

    let final_inline =
        float_pos.x + margin_inline_start + l_border.inline_start + l_padding.inline_start;
    let final_block =
        float_pos.y + margin_block_start + l_border.block_start + l_padding.block_start;

    // Convert to physical. In vertical modes, the inline position maps to Y, block to X.
    let final_origin = input.offset
        + if wm.is_horizontal() {
            elidex_plugin::Vector::new(final_inline, final_block)
        } else {
            elidex_plugin::Vector::new(final_block, final_inline)
        };

    // Overwrite the LayoutBox that the float's layout wrote at a temporary position.
    let lb = LayoutBox {
        content: elidex_plugin::Rect::from_origin_size(final_origin, content.size),
        ..float.layout_box
    };
    dom.put_output(child, lb, input.placement());

    // Reposition descendants relative to the new origin.
    let delta = final_origin - content.origin;
    if delta.x.abs() > f32::EPSILON || delta.y.abs() > f32::EPSILON {
        let grandchildren = dom.composed_children(child);
        shift_descendants(dom, &grandchildren, delta, input.probe.is_probe());
    }
}
