//! CSS Flexbox layout algorithm (CSS Flexbox Level 1, simplified).
//!
//! Implements the core flexbox algorithm: item collection, line splitting,
//! flexible length resolution, and cross/main axis alignment.

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    block::{inline_geometry, AxisSizing, InlineGeometry},
    horizontal_pb, sanitize_border, vertical_pb, BreakTokenData, EmptyContainerParams,
    FormattingDispatch, LayoutInput,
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
mod flexible_lengths;
mod fragment;
mod helpers;
mod main_size;
mod rounds;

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

/// Whether the cross-axis start of this box is at the right or bottom.
fn cross_start_is_far(main_horizontal: bool, mode: WritingMode, direction: Direction) -> bool {
    WritingModeContext::new(mode, direction).start_is_far(!main_horizontal)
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

    /// Logical start follows the writing mode, independently of wrapping.
    fn cross_start_is_far(&self) -> bool {
        cross_start_is_far(self.horizontal, self.writing_mode, self.css_direction)
    }

    /// Whether the lines are placed from the right or bottom edge: `wrap-reverse` swaps
    /// cross-start and cross-end (CSS Flexbox 1 §5.2).
    fn reversed_cross(&self) -> bool {
        (self.wrap == FlexWrap::WrapReverse) ^ self.cross_start_is_far()
    }

    /// CSS Align 3 §4.1: rows use line-left/right, horizontal columns
    /// use physical left/right. Only a vertical column has neither.
    fn main_alignment_direction(&self) -> Option<Direction> {
        match self.direction {
            FlexDirection::Row | FlexDirection::RowReverse => Some(self.css_direction),
            FlexDirection::Column | FlexDirection::ColumnReverse => match self.writing_mode {
                WritingMode::HorizontalTb => None,
                WritingMode::VerticalLr | WritingMode::SidewaysLr => Some(Direction::Ltr),
                WritingMode::VerticalRl | WritingMode::SidewaysRl => Some(Direction::Rtl),
            },
        }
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
/// The content-box size is not floored at zero, so `border-box` edges can make it negative.
fn resolve_flex_basis(
    style: &ComputedStyle,
    horizontal: bool,
    reference: Option<f32>,
    pb: f32,
) -> Option<f32> {
    if style.flex_basis.is_auto() {
        return AxisSizing::new(style, horizontal).specified_without_floor(reference, pb);
    }
    let size = style.flex_basis.used_value(reference)?;
    Some(if style.box_sizing == BoxSizing::BorderBox {
        size - pb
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
    items: &'a [FlexItem<'a>],
    line_ranges: &'a [(usize, usize)],
    line_cross_sizes: &'a [f32],
}

// ---------------------------------------------------------------------------
// Flex item
// ---------------------------------------------------------------------------

/// A flex item with resolved metrics.
#[allow(clippy::struct_excessive_bools)] // auto margin + collapsed flags are spec-mandated
pub(crate) struct FlexItem<'a> {
    text: Option<Box<elidex_layout_block::items::TextItem<'a>>>,
    pub(crate) entity: Entity,
    pub(crate) source_order: usize,
    pub(crate) order: i32,
    /// Flex base size before min/max clamping (CSS Flexbox §9.2 step 3). It is negative where
    /// `border-box` edges are larger than the specified size.
    pub(crate) flex_base_size: f32,
    /// Whether the flex basis is a size, and not that of the content (CSS Flexbox 1 §9.8 item 2).
    pub(crate) basis_is_definite: bool,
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
    pub(crate) align_safety: Option<AlignmentSafety>,
    pub(crate) self_start_is_far: bool,
    pub(crate) writing_mode: WritingMode,
    /// Whether the item's own inline axis is the cross axis of the container.
    pub(crate) cross_is_own_inline: bool,
    /// Whether the item's cross-size dimension is `auto` (stretch only applies when true).
    pub(crate) cross_size_auto: bool,
    /// A definite preferred content size lets the cross pass skip the measurement of an item
    /// whose baseline is not used.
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
    /// Flex §4.4: visibility:collapse — the item takes part in the first round only.
    pub(crate) collapsed: bool,
    /// First baseline offset from the item's margin-box cross-start edge.
    ///
    /// What the item answered in `layout_items_cross`, if it is aligned by its baseline (CSS
    /// Flexbox §9.4, §9.6).
    pub(crate) first_baseline: Option<f32>,
    /// The main size with which an item of a stated cross size was asked for its baseline. That
    /// request is the one that places the item, but for the place.
    pub(crate) asked_main: Option<f32>,
    /// Cross-start margin (top for row, left for column).
    ///
    /// Needed to compute the baseline offset from the margin-box edge.
    pub(crate) margin_cross_start: f32,
}

impl FlexItem<'_> {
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
    pub(crate) align_items_safety: Option<AlignmentSafety>,
    pub(crate) align_content: AlignContent,
    pub(crate) main_sizing: main_size::ContainerSizing,
    pub(crate) cross_sizing: main_size::ContainerSizing,
    /// The container's own definite height (for children's percentage height resolution).
    pub(crate) resolved_height: Option<f32>,
    /// The container's own height as the space of its items, also where it is no reference for
    /// percentages.
    pub(crate) known_height: Option<f32>,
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
    let known_height = height.known_or_else(|| own_height);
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
    // CSS Flexbox 1 §9.6 (#cross-alignment) step 3: the formatting context of the container
    // gives its used cross size. An inline-axis width is the width of the content box also when
    // it is `auto`; an `auto` block size is the sum of the lines and the gaps between them (for
    // the width in a vertical writing mode, `#11-vertical-flex-auto-block-size`). An `auto`
    // height is limited by `min-height` and `max-height`.
    let cross_sizing = if horizontal {
        height_sizing
    } else if style.writing_mode.is_horizontal() || width.used.is_some() || !style.width.is_auto() {
        main_size::ContainerSizing::Known(content_width)
    } else {
        main_size::ContainerSizing::Content {
            min: 0.0,
            max: f32::INFINITY,
        }
    };

    // A probe without an assigned height also asks for the content's size under a stated height.
    let needs_content_height =
        !horizontal && (used_height.is_none() || (input.probe.is_probe() && height.used.is_none()));

    // --- Early return for empty containers ---
    let children = elidex_layout_block::items::layout_children(dom, entity, input.placement());
    if children.is_empty() || elidex_layout_block::limit::reached(depth) {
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
            input.placement(),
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
    let column_gap = elidex_layout_block::resolve_gap(&style.column_gap, inline, 0.0);
    let row_gap = elidex_layout_block::resolve_gap(&style.row_gap, block, 0.0);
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
        align_items_safety: style.align_items_safety,
        align_content: style.align_content,
        main_sizing,
        cross_sizing,
        resolved_height,
        known_height,
        gap_main,
        gap_cross,
        css_direction: style.direction,
        justify_content_safety: style.justify_content_safety.unwrap_or_default(),
        align_content_safety: style.align_content_safety.unwrap_or_default(),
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
    let mut items = helpers::collect_flex_items(dom, entity, &style, &children, &ctx, &env);
    #[cfg(test)]
    if let Some(item) = items.first() {
        tests::references::observe(item);
    }
    items.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then(a.source_order.cmp(&b.source_order))
    });

    let mut round = rounds::layout_lines(dom, &mut items, &[], &ctx, &env);
    let mut collapsed = Vec::new();
    if items.iter().any(|item| item.collapsed) {
        let struts;
        (collapsed, struts) = rounds::take_collapsed(&mut items, &round.lines, &ctx);
        round = rounds::layout_lines(dom, &mut items, &struts, &ctx, &env);
    }
    let lines = &round.lines;

    // Stretch items using effective line sizes (includes align-content stretch extra).
    algo::stretch_items(&mut items, &lines.line_ranges, &lines.line_cross_sizes);
    let placements = algo::item_placements(&items, lines, &ctx);
    // A probe owes the container's baseline, but no descendant positions.
    // Collapsed items supply struts only and cannot be baseline sources.
    let skip_placement = env.probe.is_probe();
    #[cfg(test)]
    let skip_placement = skip_placement && !tests::probe::PLACE_ALL.get();
    let mut asked = 0;
    let mut first_baseline = if skip_placement {
        baseline::container_baseline(&items, &placements, lines, &ctx, |i, top| {
            debug_assert!(items[i].asked_main.is_none());
            asked += 1;
            let _at = elidex_plugin::tally::at(("flex baseline source", 0), true);
            let outcome = algo::layout_at_position(
                dom,
                &items[i],
                &placements[i],
                &ctx,
                &env,
                #[cfg(test)]
                tests::probe::Purpose::Source,
            );
            baseline::answered_baseline(top, &outcome)
        })
    } else {
        let outcomes = algo::place_items(dom, &items, &placements, &ctx, &env);
        if !collapsed.is_empty() {
            rounds::place_collapsed(dom, &mut collapsed, &round, &ctx, &env);
        }
        baseline::container_baseline(&items, &placements, lines, &ctx, |i, top| {
            baseline::answered_baseline(top, &outcomes[i])
        })
    };

    if skip_placement {
        let unmeasured = items
            .iter()
            .chain(&collapsed)
            .filter(|item| item.asked_main.is_none());
        for _ in asked..unmeasured.count() {
            let _at = elidex_plugin::tally::at(("flex item not placed", 0), true);
        }
    }

    // --- Fragmentation (CSS Flexbox L1 §12) ---
    // If inside a fragmentainer, check whether flex lines overflow the available
    // block size and produce a break token to resume in the next fragment.
    let (result_break_token, propagated_break_before, propagated_break_after) =
        if let Some(&frag) = input.fragmentainer {
            fragment::compute_flex_fragmentation(
                dom,
                entity,
                &items,
                &lines.line_ranges,
                &lines.line_cross_sizes,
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
        lines.container_cross
    } else {
        lines.container_main
    };

    // If fragmentation produced a break, clamp content height to consumed size.
    let content_height = if let Some(ref bt) = result_break_token {
        content_height.min(bt.consumed_block_size)
    } else {
        content_height
    };

    if style.overflow_x.is_scroll_container() || style.overflow_y.is_scroll_container() {
        // CSS Align 3 §9.1: that of a scroll container is not outside its border edges.
        first_baseline = first_baseline.map(|baseline| {
            baseline
                .min(content_height + padding.bottom + border.bottom)
                .max(-padding.top - border.top)
        });
    }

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
    dom.put_output(entity, lb.clone(), input.placement());

    // Layout positioned descendants owned by this containing block.
    // CSS Flexbox §4.1: the flex container establishes a CB for absolute children
    // when it is itself positioned (or is the root).
    // CSS Transforms L1 §2: transform establishes CB for all descendants.
    let is_root = dom.get_parent(entity).is_none();
    let is_cb = !input.probe.is_probe()
        && (is_root
            || elidex_layout_block::helpers::BoxTree::owns_positioned_descendants(
                dom, entity, &style,
            ));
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
        Some(round.content_cross)
    } else {
        round.content_main
    };
    elidex_layout_block::LayoutOutcome {
        layout_box: lb,
        natural_block_size,
        static_positions,
        break_token: result_break_token,
        overflows: false,
        extent: None,
        propagated_break_before,
        propagated_break_after,
    }
}
