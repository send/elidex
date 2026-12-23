//! CSS Flexbox layout algorithm (CSS Flexbox Level 1, simplified).
//!
//! Implements the core flexbox algorithm: item collection, line splitting,
//! flexible length resolution, and cross/main axis alignment.

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    block::{inline_geometry, AxisSizing, InlineGeometry},
    horizontal_pb, sanitize_border, total_gap, vertical_pb, BreakTokenData, EmptyContainerParams,
    FormattingDispatch, LayoutInput, MAX_LAYOUT_DEPTH,
};
use elidex_plugin::{
    AlignContent, AlignItems, AlignmentSafety, BoxSizing, ComputedStyle, Direction, EdgeSizes,
    FlexDirection, FlexWrap, JustifyContent, LayoutBox, Point, Rect, WritingMode,
    WritingModeContext,
};
// Re-export for test modules that use `use super::*`.
#[cfg(test)]
use elidex_plugin::{CssSize, Dimension, Display, FlexBasis, Visibility};

mod algo;
mod align;
mod baseline;
mod fragment;
mod helpers;
mod main_size;

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;

// ---------------------------------------------------------------------------
// Axis helpers
// ---------------------------------------------------------------------------

/// Returns `true` if the flex main axis is horizontal.
///
/// In `horizontal-tb`, row = horizontal main axis; in vertical writing modes,
/// row = vertical main axis (CSS Flexbox §9.1, CSS Writing Modes §6.3).
fn is_main_horizontal(dir: FlexDirection, wm: WritingMode) -> bool {
    let horizontal_wm = wm.is_horizontal();
    match dir {
        FlexDirection::Row | FlexDirection::RowReverse => horizontal_wm,
        FlexDirection::Column | FlexDirection::ColumnReverse => !horizontal_wm,
    }
}

/// Returns `true` if the main axis direction is reversed.
pub(crate) fn is_reversed(dir: FlexDirection) -> bool {
    matches!(
        dir,
        FlexDirection::RowReverse | FlexDirection::ColumnReverse
    )
}

impl FlexContext {
    /// CSS Flexbox §9.2: the flex content box owns item percentages even
    /// when an intrinsic probe uses a different available width.
    fn item_basis(&self) -> elidex_layout_block::PercentageBasis {
        elidex_layout_block::PercentageBasis::new(
            self.resolved_width,
            self.resolved_height,
            self.item_flow,
        )
    }

    /// Whether the cross axis is the inline axis of a horizontal writing mode (a column).
    fn cross_is_inline_width(&self) -> bool {
        !self.horizontal && self.writing_mode.is_horizontal()
    }

    /// Whether the inline-start edge is the right edge of a column's cross axis.
    fn cross_is_rtl(&self) -> bool {
        self.cross_is_inline_width() && self.css_direction == Direction::Rtl
    }

    /// Whether the lines are placed from the right or bottom edge: `wrap-reverse` swaps
    /// cross-start and cross-end (CSS Flexbox 1 §5.2).
    fn reversed_cross(&self) -> bool {
        (self.wrap == FlexWrap::WrapReverse) ^ self.cross_is_rtl()
    }

    fn reversed_main(&self) -> bool {
        let row = matches!(
            self.direction,
            FlexDirection::Row | FlexDirection::RowReverse
        );
        let reversed_flow = if row {
            self.css_direction == Direction::Rtl
        } else {
            self.writing_mode == WritingMode::VerticalRl
        };
        is_reversed(self.direction) ^ reversed_flow
    }
}

/// CSS Flexbox §9.2: percentages use the physical inner main size.
/// An unresolved percentage needs content sizing even when iteration uses a finite bound.
fn resolve_flex_basis(
    style: &ComputedStyle,
    horizontal: bool,
    reference: Option<f32>,
    pb: f32,
) -> Option<f32> {
    if style.flex_basis.is_auto() {
        return AxisSizing::new(style, horizontal).specified(reference, pb);
    }
    let size = style.flex_basis.used_value(reference)?;
    Some(if style.box_sizing == BoxSizing::BorderBox {
        (size - pb).max(0.)
    } else {
        size
    })
}

// ---------------------------------------------------------------------------
// Flex line info (bundle for fragmentation helpers)
// ---------------------------------------------------------------------------

/// Bundles the flex layout results that fragmentation helpers need.
///
/// `items`, `line_ranges`, and `line_cross_sizes` are always passed together
/// to fragmentation functions. This struct avoids passing them as separate
/// parameters.
struct FlexLineInfo<'a> {
    items: &'a [FlexItem],
    line_ranges: &'a [(usize, usize)],
    line_cross_sizes: &'a [f32],
}

// ---------------------------------------------------------------------------
// Flex item
// ---------------------------------------------------------------------------

/// A flex item with resolved metrics.
#[allow(clippy::struct_excessive_bools)] // auto margin + collapsed flags are spec-mandated
pub(crate) struct FlexItem {
    pub(crate) entity: Entity,
    pub(crate) source_order: usize,
    pub(crate) order: i32,
    /// Flex base size before min/max clamping (CSS Flexbox §9.2 step 3).
    pub(crate) flex_base_size: f32,
    /// Hypothetical main size: flex base size clamped by min/max (§9.5 step 5).
    pub(crate) hypo_main: f32,
    /// Max-content contribution (§9.9.3) without edges, where the container's size needs it.
    pub(crate) main_contribution: f32,
    pub(crate) grow: f32,
    pub(crate) shrink: f32,
    /// Physical edges before auto margin distribution.
    pub(crate) margin: EdgeSizes,
    /// Total margin on the main axis (start + end).
    pub(crate) margin_main: f32,
    /// Total margin on the cross axis (start + end).
    pub(crate) margin_cross: f32,
    pub(crate) pb_main: f32,
    pub(crate) pb_cross: f32,
    pub(crate) final_main: f32,
    pub(crate) final_cross: f32,
    pub(crate) align: AlignItems,
    /// Whether the item's own inline axis is the cross axis of the container.
    pub(crate) cross_is_own_inline: bool,
    /// Whether the item's cross-size dimension is `auto` (stretch only applies when true).
    pub(crate) cross_size_auto: bool,
    /// A definite preferred content size lets the cross pass skip measurement.
    pub(crate) preferred_cross: Option<f32>,
    /// Minimum content size on the main axis (from min-width/min-height).
    pub(crate) min_main: f32,
    pub(crate) min_cross: f32,
    pub(crate) max_cross: f32,
    /// Maximum content size on the main axis (from max-width/max-height).
    pub(crate) max_main: f32,
    /// Flex §8.1: auto margin flags for free-space distribution.
    pub(crate) margin_main_start_auto: bool,
    pub(crate) margin_main_end_auto: bool,
    pub(crate) margin_cross_start_auto: bool,
    pub(crate) margin_cross_end_auto: bool,
    /// Flex §4.4: visibility:collapse — item participates in sizing but renders at zero main size.
    pub(crate) collapsed: bool,
    /// First baseline offset from the item's margin-box cross-start edge.
    ///
    /// Populated after `layout_items_cross` by reading the child's `LayoutBox`.
    /// Used for baseline alignment (CSS Flexbox §9.4, §9.6).
    pub(crate) first_baseline: Option<f32>,
    /// Cross-start margin (top for row, left for column).
    ///
    /// Needed to compute the baseline offset from the margin-box edge.
    pub(crate) margin_cross_start: f32,
}

impl FlexItem {
    fn stretches(&self) -> bool {
        matches!(self.align, AlignItems::Normal | AlignItems::Stretch)
            && self.cross_size_auto
            && !self.margin_cross_start_auto
            && !self.margin_cross_end_auto
    }

    /// Returns the item's baseline for alignment, or a synthesized baseline
    /// at the border-box bottom (CSS Flexbox §9.4) when no intrinsic baseline exists.
    pub(crate) fn baseline_or_synthesized(&self) -> f32 {
        self.first_baseline
            .unwrap_or(self.margin_cross_start + self.final_cross)
    }
}

// ---------------------------------------------------------------------------
// Container context — shared state for the layout pass
// ---------------------------------------------------------------------------

pub(crate) struct FlexContext {
    pub(crate) content_origin: Point,
    pub(crate) content_width: f32,
    pub(crate) resolved_width: Option<f32>,
    pub(crate) horizontal: bool,
    /// Whether the size of the content on a vertical main axis is needed.
    pub(crate) needs_content_height: bool,
    pub(crate) main_reference: Option<f32>,
    pub(crate) direction: FlexDirection,
    pub(crate) wrap: FlexWrap,
    pub(crate) justify: JustifyContent,
    pub(crate) align_items: AlignItems,
    pub(crate) align_content: AlignContent,
    /// The container's own definite height (for children's percentage height resolution).
    pub(crate) resolved_height: Option<f32>,
    /// Gap between items on the main axis.
    pub(crate) gap_main: f32,
    /// Gap between lines on the cross axis.
    pub(crate) gap_cross: f32,
    /// CSS `direction` property (LTR/RTL) — affects main-axis order for row layouts.
    pub(crate) css_direction: Direction,
    /// CSS Box Alignment L3: safe/unsafe modifier for justify-content.
    pub(crate) justify_content_safety: AlignmentSafety,
    /// CSS Box Alignment L3: safe/unsafe modifier for align-content.
    pub(crate) align_content_safety: AlignmentSafety,
    /// Container's writing mode (CSS Writing Modes §6.3).
    pub(crate) writing_mode: WritingMode,
    /// The flow the container has as its items' containing block. `css_direction` orders the
    /// lines and is the container's own.
    pub(crate) item_flow: WritingModeContext,
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Layout a flex container and return its `LayoutBox`.
#[allow(clippy::too_many_lines)]
// Sequential algorithm phases sharing extensive local state; splitting would add indirection without improving clarity.
pub fn layout_flex(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
    dispatch: FormattingDispatch,
) -> elidex_layout_block::LayoutOutcome {
    let depth = input.depth;
    let style = elidex_layout_block::get_style(dom, entity);
    let input = &input.resolve_item(&style);

    let inline_containing = input.basis.inline().unwrap_or(0.0);
    let padding = elidex_layout_block::resolve_padding(&style, inline_containing);
    let border = sanitize_border(&style);
    let h_pb = horizontal_pb(&padding, &border);
    let v_pb = vertical_pb(&padding, &border);
    let horizontal_mode = style.writing_mode.is_horizontal();
    let inline_pb = if horizontal_mode { h_pb } else { v_pb };
    let InlineGeometry {
        size: inline_size,
        margin,
        in_block_flow,
    } = inline_geometry(&style, input, inline_pb, None);

    let width = input.assigned.axis(true);
    let height = input.assigned.axis(false);
    let content_width = width.used.unwrap_or_else(|| {
        if horizontal_mode {
            return inline_size;
        }
        // The block size of a vertical container. An `auto` one is the available width, not
        // that of the lines (`#11-vertical-flex-auto-block-size`).
        AxisSizing::for_box(&style, input.assigned, true)
            .definite_content_size(input.basis.size.width, h_pb)
            .unwrap_or_else(|| (input.containing.width - margin.horizontal() - h_pb).max(0.))
    });
    let content_x = input.offset.x + margin.left + border.left + padding.left;
    let content_y = input.offset.y + margin.top + border.top + padding.top;
    let horizontal = is_main_horizontal(style.flex_direction, style.writing_mode);
    let resolved_width = width.reference_or_else(|| Some(content_width));

    let height_reference = input.basis.size.height;
    let height_axis = AxisSizing::for_box(&style, input.assigned, false);
    let own_height = if horizontal_mode {
        height_axis.definite_content_size(height_reference, v_pb)
    } else {
        // The inline size of a vertical container. An `auto` one fills the containing block
        // only in block flow, and where the extent of that block is known; else it is the size
        // of the content (`#11-orthogonal-flow-auto-margins-and-size`).
        let fills = in_block_flow && input.available_height().is_some();
        (fills || height_axis.specified(height_reference, v_pb).is_some()).then_some(inline_size)
    };
    let resolved_height = height.reference_or_else(|| {
        own_height.filter(|_| height_reference.is_some() || style.height.used_value(None).is_some())
    });
    let main_reference = if horizontal {
        resolved_width
    } else {
        resolved_height
    };
    let used_height = height.used.or(own_height);
    let height_sizing = used_height.map_or_else(
        || {
            let (min, max) = height_axis.limits(height_reference, v_pb);
            main_size::ContainerSizing::Content { min, max }
        },
        main_size::ContainerSizing::Known,
    );
    let main_sizing = if horizontal {
        main_size::ContainerSizing::Known(content_width)
    } else {
        height_sizing
    };

    // A probe without an assigned height also asks for the content's size under a stated height.
    let needs_content_height =
        !horizontal && (used_height.is_none() || (input.is_probe && height.used.is_none()));

    // --- Early return for empty containers ---
    let children = elidex_layout_block::composed_children_flat(dom, entity);
    if children.is_empty() || depth >= MAX_LAYOUT_DEPTH {
        let layout_box = elidex_layout_block::empty_container_box(
            dom,
            entity,
            &EmptyContainerParams {
                content_origin: Point::new(content_x, content_y),
                content_width,
                resolved_height: Some(height_sizing.used(|| 0.0)),
                padding,
                border,
                margin,
                layout_generation: input.layout_generation,
            },
        );
        return elidex_layout_block::LayoutOutcome {
            natural_block_size: style.writing_mode.is_horizontal().then_some(0.0),
            ..layout_box.into()
        };
    }

    // CSS Gaps 1 §2.3: column and row gaps use the inline and block
    // references respectively, independent of the flex direction.
    let (inline, block) = if style.writing_mode.is_horizontal() {
        (resolved_width, resolved_height)
    } else {
        (resolved_height, resolved_width)
    };
    let column_gap = elidex_layout_block::resolve_gap(&style.column_gap, inline);
    let row_gap = elidex_layout_block::resolve_gap(&style.row_gap, block);
    let (gap_main, gap_cross) = if matches!(
        style.flex_direction,
        FlexDirection::Row | FlexDirection::RowReverse
    ) {
        (column_gap, row_gap)
    } else {
        (row_gap, column_gap)
    };

    let ctx = FlexContext {
        resolved_width,
        content_origin: Point::new(content_x, content_y),
        content_width,
        horizontal,
        needs_content_height,
        main_reference,
        direction: style.flex_direction,
        wrap: style.flex_wrap,
        justify: style.justify_content,
        align_items: style.align_items,
        align_content: style.align_content,
        resolved_height,
        gap_main,
        gap_cross,
        css_direction: style.direction,
        justify_content_safety: style.justify_content_safety,
        align_content_safety: style.align_content_safety,
        writing_mode: style.writing_mode,
        item_flow: input.flow_for_children(dom, entity, &style),
    };

    let env = algo::LayoutEnv::from_input(input, dispatch);

    // --- Parse break token for resumption ---
    let (resume_line, resume_item, resume_child_bt) = match input.break_token {
        Some(bt) => match &bt.mode_data {
            Some(BreakTokenData::Flex {
                line_index,
                item_index,
                child_break_token,
            }) => (*line_index, *item_index, child_break_token.clone()),
            _ => (0, 0, None),
        },
        None => (0, 0, None),
    };
    debug_assert!(
        resume_line == 0 || input.break_token.is_some(),
        "resume_line > 0 without break token"
    );

    // --- Collect, sort, flex-resolve, layout, position ---
    let mut items = helpers::collect_flex_items(dom, &children, &ctx, &env);
    #[cfg(test)]
    if let Some(item) = items.first() {
        tests::references::observe(item);
    }
    items.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then(a.source_order.cmp(&b.source_order))
    });

    let mut content_main =
        needs_content_height.then(|| main_size::max_content_size(&items, ctx.gap_main));
    let mut container_main = main_sizing.used(|| content_main.unwrap_or_default());
    let line_ranges = algo::build_line_ranges(&items, container_main, ctx.wrap, ctx.gap_main);
    for &(start, end) in &line_ranges {
        algo::resolve_flexible_lengths(&mut items[start..end], container_main, ctx.gap_main);
    }

    // Flex §4.4: After flexible length resolution, collapsed items have their
    // main size and main-axis margins zeroed so they occupy no main-axis space,
    // but they still participate in cross-size computation (act as a strut).
    for item in items.iter_mut().filter(|i| i.collapsed) {
        item.final_main = 0.0;
        item.margin_main = 0.0;
        // Clear auto margin flags so collapsed items don't participate
        // in auto margin free-space distribution in position_items.
        item.margin_main_start_auto = false;
        item.margin_main_end_auto = false;
    }
    // The items flexed next to the collapsed ones. The container is sized again from their
    // final sizes: it has no space for the collapsed items, and its other items still fit
    // (§9.4 step 4 flexes again instead: `#11-flex-collapsed-item-strut-second-round`).
    if items.iter().any(|item| item.collapsed) {
        let line = main_size::longest_line(&items, &line_ranges, ctx.gap_main);
        container_main = main_sizing.used(|| line);
        if used_height.is_none() {
            content_main = Some(line);
        }
    }

    algo::layout_items_cross(dom, &mut items, &ctx, &env);

    // Read baselines from children after cross-size layout.
    baseline::read_item_baselines(dom, &mut items, &ctx);

    let line_baselines = baseline::compute_line_baselines(&items, &line_ranges, horizontal);
    let (mut line_cross_sizes, total_line_cross) =
        algo::compute_line_cross_sizes(&items, &line_ranges, &line_baselines);

    // CSS Flexbox 1 §9.6 (#cross-alignment) step 3: the formatting context of the container
    // gives its used cross size. An inline-axis width is the width of the content box also when
    // it is `auto`; an `auto` block size is the sum of the lines and the gaps between them (for
    // the width in a vertical writing mode, `#11-vertical-flex-auto-block-size`). An `auto`
    // height is limited by `min-height` and `max-height`.
    let content_cross = total_line_cross + total_gap(line_ranges.len(), gap_cross);
    let container_cross = if horizontal {
        height_sizing.used(|| content_cross)
    } else if style.writing_mode.is_horizontal() || width.used.is_some() || !style.width.is_auto() {
        content_width
    } else {
        content_cross
    };
    // CSS Flexbox §9.4 (#cross-sizing) step 2: a single line takes the definite container cross
    // size, or is limited by the container's minimum and maximum.
    if ctx.wrap == FlexWrap::Nowrap && line_cross_sizes.len() == 1 {
        line_cross_sizes[0] = container_cross;
    }
    #[cfg(test)]
    tests::LINE_SIZES.with_borrow_mut(|sizes| sizes.clone_from(&line_cross_sizes));
    let align_content = align::apply_align_content_safety(
        ctx.align_content,
        container_cross,
        &line_cross_sizes,
        ctx.gap_cross,
        ctx.align_content_safety,
    );
    let align_result = align::compute_align_content_offsets(
        &line_cross_sizes,
        container_cross,
        align_content,
        ctx.wrap,
        ctx.gap_cross,
    );

    // Stretch items using effective line sizes (includes align-content stretch extra).
    algo::stretch_items(&mut items, &line_ranges, &align_result.effective_line_sizes);

    let lines = algo::LineGeometry {
        line_ranges: &line_ranges,
        line_cross_sizes: &align_result.effective_line_sizes,
        line_offsets: &align_result.offsets,
        line_baselines: &line_baselines,
        container_main,
        container_cross,
    };
    algo::position_items(dom, &items, &lines, &ctx, &env);

    // --- Fragmentation (CSS Flexbox L1 §12) ---
    // If inside a fragmentainer, check whether flex lines overflow the available
    // block size and produce a break token to resume in the next fragment.
    let (result_break_token, propagated_break_before, propagated_break_after) =
        if let Some(&frag) = input.fragmentainer {
            fragment::compute_flex_fragmentation(
                dom,
                entity,
                &items,
                &line_ranges,
                &align_result.effective_line_sizes,
                &ctx,
                frag,
                resume_line,
                resume_item,
                resume_child_bt,
            )
        } else {
            (None, None, None)
        };

    // --- Container LayoutBox ---
    let content_height = if horizontal {
        container_cross
    } else {
        container_main
    };

    // Flex container baseline (CSS Flexbox §9.4): first line's max baseline.
    let wrap_reverse = matches!(ctx.wrap, FlexWrap::WrapReverse);
    let first_baseline = if !line_baselines.is_empty() && line_baselines[0] > 0.0 {
        // First logical line's max baseline, content-box relative.
        // wrap-reverse mirrors cross positions: visual offset = container_cross - off - line_cross.
        align_result.offsets.first().map(|&off| {
            let cross_off = if wrap_reverse {
                container_cross - off - align_result.effective_line_sizes[0]
            } else {
                off
            };
            cross_off + line_baselines[0]
        })
    } else if !items.is_empty() {
        // Fallback: first item's own baseline.
        let first_item = &items[0];
        dom.world()
            .get::<&LayoutBox>(first_item.entity)
            .ok()
            .and_then(|lb| {
                lb.first_baseline
                    .map(|bl| lb.content.origin.y - ctx.content_origin.y + bl)
            })
    } else {
        None
    };

    // If fragmentation produced a break, clamp content height to consumed size.
    let content_height = if let Some(ref bt) = result_break_token {
        content_height.min(bt.consumed_block_size)
    } else {
        content_height
    };

    let lb = LayoutBox {
        content: Rect::new(
            ctx.content_origin.x,
            ctx.content_origin.y,
            content_width,
            content_height,
        ),
        padding,
        border,
        margin,
        first_baseline,
        layout_generation: 0,
    };
    dom.set_layout_box(entity, lb.clone());

    // Layout positioned descendants owned by this containing block.
    // CSS Flexbox §4.1: the flex container establishes a CB for absolute children
    // when it is itself positioned (or is the root).
    // CSS Transforms L1 §2: transform establishes CB for all descendants.
    let is_root = dom.get_parent(entity).is_none();
    let is_cb = !input.is_probe
        && (is_root || elidex_layout_block::positioned::owns_positioned_descendants(&style));
    let mut static_positions = elidex_layout_block::positioned::collect_abspos_static_positions(
        dom,
        &children,
        ctx.content_origin,
    );
    if is_cb {
        let pb = lb.padding_box();
        let pos_env = elidex_layout_block::LayoutEnv::from_input(input, dispatch);
        elidex_layout_block::positioned::layout_positioned_children(
            dom,
            entity,
            &pb,
            &static_positions,
            &pos_env,
        );
        static_positions = std::collections::HashMap::new();
    }

    let natural_block_size = if !style.writing_mode.is_horizontal() {
        None
    } else if horizontal {
        Some(content_cross)
    } else {
        content_main
    };
    elidex_layout_block::LayoutOutcome {
        layout_box: lb,
        natural_block_size,
        static_positions,
        break_token: result_break_token,
        overflows: false,
        propagated_break_before,
        propagated_break_after,
    }
}
