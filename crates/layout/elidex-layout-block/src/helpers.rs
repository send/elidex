//! Shared layout helpers used across layout algorithm crates.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{
    AlignItems, AlignSelf, BorderCollapse, ComputedStyle, Dimension, Direction, Display, EdgeSizes,
    Size, WritingMode, WritingModeContext,
};

use crate::formatting::{formatting_context, FormattingContext};

/// CSS Display 3 §1 (anonymous boxes) and CSS 2 §17.2.1. Anonymous
/// flex/grid text items and table wrappers inherit the same properties.
/// Other properties take their initial values, including item sizing.
#[must_use]
pub fn inherit_for_anonymous(parent_style: &ComputedStyle, display: Display) -> ComputedStyle {
    ComputedStyle {
        display,
        // Inherited text properties
        color: parent_style.color,
        font_size: parent_style.font_size,
        font_weight: parent_style.font_weight,
        font_style: parent_style.font_style,
        font_family: parent_style.font_family.clone(),
        line_height: parent_style.line_height,
        text_transform: parent_style.text_transform,
        text_align: parent_style.text_align,
        text_indent: parent_style.text_indent.clone(),
        white_space: parent_style.white_space,
        list_style_type: parent_style.list_style_type,
        list_style_position: parent_style.list_style_position,
        writing_mode: parent_style.writing_mode,
        text_orientation: parent_style.text_orientation,
        direction: parent_style.direction,
        visibility: parent_style.visibility,
        pointer_events: parent_style.pointer_events,
        letter_spacing: parent_style.letter_spacing,
        word_spacing: parent_style.word_spacing,
        // Inherited table properties
        empty_cells: parent_style.empty_cells,
        border_collapse: parent_style.border_collapse,
        border_spacing_h: parent_style.border_spacing_h,
        border_spacing_v: parent_style.border_spacing_v,
        caption_side: parent_style.caption_side,
        // Inherited fragmentation properties
        orphans: parent_style.orphans,
        widows: parent_style.widows,
        // Inherited custom properties
        custom_properties: parent_style.custom_properties.clone(),
        ..Default::default()
    }
}

/// Whether adjacent unstyled text nodes contribute an anonymous item.
/// CSS Flexbox 1 §4 and CSS Grid 2 §6 discard whitespace-only sequences
/// regardless of the container's white-space property.
#[must_use]
pub fn text_sequence_has_content(dom: &EcsDom, text: &[Entity]) -> bool {
    text.iter().any(|&node| {
        dom.world()
            .get::<&elidex_ecs::TextContent>(node)
            .is_ok_and(|t| {
                !t.0.to_scalar()
                    .trim_matches([' ', '\t', '\r', '\n'])
                    .is_empty()
            })
    })
}

/// Replace non-finite f32 values (NaN, infinity) with 0.0.
#[must_use]
pub fn sanitize(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

/// Clamp a single value to non-negative: negative, NaN, and infinity become `0.0`.
#[must_use]
pub fn sanitize_non_negative(v: f32) -> f32 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        0.0
    }
}

/// Clamp edge values to non-negative: negative values become `0.0`,
/// zero and positive values are preserved as-is. NaN and infinity also become `0.0`.
#[must_use]
pub fn sanitize_edge_values(top: f32, right: f32, bottom: f32, left: f32) -> EdgeSizes {
    EdgeSizes {
        top: sanitize_non_negative(top),
        right: sanitize_non_negative(right),
        bottom: sanitize_non_negative(bottom),
        left: sanitize_non_negative(left),
    }
}

/// Whether the box of `style` is laid out as a table whose borders collapse. Its padding and
/// border are zero. Wrong for a replaced box (`#11-collapsed-border-half-used-inconsistently`).
fn is_collapsed_table(style: &ComputedStyle) -> bool {
    matches!(style.display, Display::Table | Display::InlineTable)
        && style.border_collapse == BorderCollapse::Collapse
}

/// Resolve padding from a computed style against the containing block's inline size.
///
/// CSS Box Model L3 5.3: padding percentages (including block-axis sides) refer
/// to the **inline size** of the containing block. In `horizontal-tb` this equals
/// the physical width; in vertical writing modes it equals the physical height.
/// Callers must pass `containing_inline_size` (not necessarily physical width).
/// The result is clamped to non-negative. A table with collapsed borders has no padding
/// (CSS 2 §17.6.2).
#[must_use]
pub fn resolve_padding(style: &ComputedStyle, containing_width: f32) -> EdgeSizes {
    if is_collapsed_table(style) {
        return EdgeSizes::default();
    }
    EdgeSizes {
        top: sanitize_non_negative(resolve_dimension_value(
            &style.padding.top,
            containing_width,
            0.0,
        )),
        right: sanitize_non_negative(resolve_dimension_value(
            &style.padding.right,
            containing_width,
            0.0,
        )),
        bottom: sanitize_non_negative(resolve_dimension_value(
            &style.padding.bottom,
            containing_width,
            0.0,
        )),
        left: sanitize_non_negative(resolve_dimension_value(
            &style.padding.left,
            containing_width,
            0.0,
        )),
    }
}

/// Sanitize padding from a computed style (non-negative, finite).
///
/// Backward-compatible helper that resolves percentages against 0
/// (i.e. treats percentages as 0). Prefer [`resolve_padding`] when
/// the containing block width is available.
#[must_use]
pub fn sanitize_padding(style: &ComputedStyle) -> EdgeSizes {
    resolve_padding(style, 0.0)
}

/// Sanitize border widths from a computed style (non-negative, finite).
///
/// Zero for a table with collapsed borders. This is a gap: CSS 2 §17.6.2 counts half of the
/// collapsed borders in the table, and that half belongs here
/// (`#11-collapsed-border-half-used-inconsistently`).
#[must_use]
pub fn sanitize_border(style: &ComputedStyle) -> EdgeSizes {
    if is_collapsed_table(style) {
        return EdgeSizes::default();
    }
    sanitize_edge_values(
        style.border_top.width,
        style.border_right.width,
        style.border_bottom.width,
        style.border_left.width,
    )
}

/// Resolve all box model edges (padding, border, margin) for an element.
///
/// Returns `(padding, border, margin)` all resolved against `containing_inline_size`
/// per CSS Box Model L3 5.3.
#[must_use]
pub fn resolve_box_model(
    style: &ComputedStyle,
    containing_inline_size: f32,
) -> (EdgeSizes, EdgeSizes, EdgeSizes) {
    let padding = resolve_padding(style, containing_inline_size);
    let border = sanitize_border(style);
    (
        padding,
        border,
        resolve_margins(style, containing_inline_size),
    )
}

/// Resolve the physical margin edges against the containing inline size.
#[must_use]
pub fn resolve_margins(style: &ComputedStyle, containing_inline_size: f32) -> EdgeSizes {
    EdgeSizes::new(
        crate::block::resolve_margin(&style.margin_top, containing_inline_size),
        crate::block::resolve_margin(&style.margin_right, containing_inline_size),
        crate::block::resolve_margin(&style.margin_bottom, containing_inline_size),
        crate::block::resolve_margin(&style.margin_left, containing_inline_size),
    )
}

/// Sum of horizontal (left + right) padding and border.
#[must_use]
pub fn horizontal_pb(padding: &EdgeSizes, border: &EdgeSizes) -> f32 {
    padding.left + padding.right + border.left + border.right
}

/// Sum of vertical (top + bottom) padding and border.
#[must_use]
pub fn vertical_pb(padding: &EdgeSizes, border: &EdgeSizes) -> f32 {
    padding.top + padding.bottom + border.top + border.bottom
}

/// Sum of inline-axis (inline-start + inline-end) padding and border.
///
/// In `horizontal-tb` this equals `horizontal_pb`. In vertical writing modes
/// this equals `vertical_pb`.
#[must_use]
pub fn inline_pb(wm: &WritingModeContext, padding: &EdgeSizes, border: &EdgeSizes) -> f32 {
    if wm.is_horizontal() {
        horizontal_pb(padding, border)
    } else {
        vertical_pb(padding, border)
    }
}

/// Sum of block-axis (block-start + block-end) padding and border.
///
/// In `horizontal-tb` this equals `vertical_pb`. In vertical writing modes
/// this equals `horizontal_pb`.
#[must_use]
pub fn block_pb(wm: &WritingModeContext, padding: &EdgeSizes, border: &EdgeSizes) -> f32 {
    if wm.is_horizontal() {
        vertical_pb(padding, border)
    } else {
        horizontal_pb(padding, border)
    }
}

/// Resolve a CSS dimension to a pixel value.
/// - Length: use directly
/// - Percentage: relative to `containing`
/// - Auto: returns `auto_value`
#[must_use]
pub fn resolve_dimension_value(dim: &Dimension, containing: f32, auto_value: f32) -> f32 {
    dim.used_value(Some(containing)).unwrap_or(auto_value)
}

/// Resolve a `Dimension` to a pixel value for min/max constraints.
///
/// `Auto` returns `default_value` (0.0 for min-*, infinity for max-*).
/// Percentages against indefinite or negative containing sizes return
/// `default_value`. Negative results are clamped to 0.
#[must_use]
pub fn resolve_min_max(
    dim: &Dimension,
    containing: impl Into<Option<f32>>,
    default_value: f32,
) -> f32 {
    let basis = containing
        .into()
        .filter(|n| (0.0..f32::MAX / 2.).contains(n));
    dim.used_value(basis)
        .filter(|x| x.is_finite())
        .map_or(default_value, |x| x.max(0.))
}

/// Clamp `value` between `min` and `max`, with `min` winning on conflict.
///
/// Equivalent to `value.max(min).min(max).max(min)`.
#[must_use]
pub fn clamp_min_max(value: f32, min: f32, max: f32) -> f32 {
    value.max(min).min(max).max(min)
}

/// CSS Gaps 1 §2.3 and CSS Sizing 3 §5.2.1: a cyclic percentage contributes
/// zero, but the fixed term still separates adjacent tracks or items.
#[must_use]
pub fn resolve_gap(gap: &elidex_plugin::Gap, axis_size: Option<f32>, normal: f32) -> f32 {
    let elidex_plugin::Gap::Value(value) = gap else {
        return normal;
    };
    value
        .used_value(Some(axis_size.unwrap_or_default()))
        .unwrap_or_default()
        .max(0.)
}

/// Compute total gap size for `count` items with `gap` between each pair.
///
/// Returns `gap * (count - 1)` when `count > 1`, otherwise `0.0`.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn total_gap(count: usize, gap: f32) -> f32 {
    if count > 1 {
        gap * (count - 1) as f32
    } else {
        0.0
    }
}

/// Adjust min/max constraint values for `box-sizing: border-box`.
///
/// Subtracts `pb` (padding + border sum on the relevant axis) from both
/// `min` and `max`, clamping to 0. `max` is only adjusted when finite
/// (infinity means no constraint).
pub fn adjust_min_max_for_border_box(min: &mut f32, max: &mut f32, pb: f32) {
    *min = (*min - pb).max(0.0);
    if *max < f32::INFINITY {
        *max = (*max - pb).max(0.0);
    }
}

/// Whether two boxes with first-baseline preference can share a baseline (CSS Align 3 §9.2): they
/// have the same block flow direction. Boxes of opposite directions can only with opposite
/// preferences.
#[must_use]
pub fn baseline_compatible(a: WritingMode, b: WritingMode) -> bool {
    let block_flow = |mode| {
        let flow = WritingModeContext::new(mode, Direction::Ltr);
        (flow.is_horizontal(), flow.is_block_reversed())
    };
    block_flow(a) == block_flow(b)
}

/// Resolve the effective cross-axis alignment for an item.
///
/// `AlignSelf::Auto` inherits from the container's `align-items`.
#[must_use]
pub fn effective_align(item_align: AlignSelf, container_align: AlignItems) -> AlignItems {
    match item_align {
        AlignSelf::Auto => container_align,
        AlignSelf::Normal => AlignItems::Normal,
        AlignSelf::SelfStart => AlignItems::SelfStart,
        AlignSelf::SelfEnd => AlignItems::SelfEnd,
        AlignSelf::Start => AlignItems::Start,
        AlignSelf::End => AlignItems::End,
        AlignSelf::Stretch => AlignItems::Stretch,
        AlignSelf::FlexStart => AlignItems::FlexStart,
        AlignSelf::FlexEnd => AlignItems::FlexEnd,
        AlignSelf::Center => AlignItems::Center,
        AlignSelf::FlowStart => AlignItems::FlowStart,
        AlignSelf::FlowEnd => AlignItems::FlowEnd,
        AlignSelf::Baseline => AlignItems::Baseline,
        AlignSelf::LastBaseline => AlignItems::LastBaseline,
    }
}

/// Resolve an explicit height (Length or Percentage) to content-box pixels.
///
/// Returns `None` for `auto`. For `border-box`, subtracts vertical padding + border.
/// Used by both block and flex layout for height resolution.
#[must_use]
pub fn resolve_explicit_height(
    style: &ComputedStyle,
    containing_height: Option<f32>,
    padding: &EdgeSizes,
    border: &EdgeSizes,
) -> Option<f32> {
    crate::block::AxisSizing::new(style, false)
        .specified(containing_height, vertical_pb(padding, border))
}

pub use elidex_ecs::containing_box::box_parent_of_reached_child;
pub use elidex_form::BoxTree;

/// Children for box generation, painting and hit testing. A drop-down
/// substitutes its label for the options (HTML §15.5.16). Even an inline
/// option without a box would otherwise contribute text to a paint run.
#[must_use]
pub fn composed_children_flat(dom: &EcsDom, entity: Entity) -> Vec<Entity> {
    let raw = box_children(dom, entity);
    flatten_contents_impl(dom, &raw, 0)
}

/// Composed children before flattening, for walks that need inline wrappers.
#[must_use]
pub fn box_children(dom: &EcsDom, entity: Entity) -> Vec<Entity> {
    if elidex_form::is_drop_down_select(dom, entity) {
        Vec::new()
    } else {
        dom.composed_children(entity)
    }
}

/// Flatten `display: contents` entities in a child list.
///
/// CSS Display Level 3 §2.5: `display: contents` elements do not generate
/// a box -- their children participate in the parent's formatting context
/// as if the element did not exist.
///
/// This function replaces each `display: contents` child with its own
/// `composed_children`, recursively expanding nested `display: contents`.
/// Expansion stops at [`crate::MAX_LAYOUT_DEPTH`].
#[must_use]
pub fn flatten_contents(dom: &EcsDom, children: &[Entity]) -> Vec<Entity> {
    flatten_with(dom, children, 0, EcsDom::composed_children)
}

// Layout omits drop-down descendants at any depth. DOM text collection
// above still visits them when a display: contents wrapper is flattened.
pub(crate) fn flatten_contents_impl(dom: &EcsDom, children: &[Entity], depth: u32) -> Vec<Entity> {
    flatten_with(dom, children, depth, box_children)
}

pub(crate) fn flatten_with(
    dom: &EcsDom,
    children: &[Entity],
    depth: u32,
    children_of: impl Fn(&EcsDom, Entity) -> Vec<Entity>,
) -> Vec<Entity> {
    let mut result = Vec::with_capacity(children.len());
    let _ = visit_contents(dom, children, depth, children_of, |child| {
        let expand = try_get_style(dom, child).is_some_and(|s| s.display == Display::Contents);
        if !expand {
            result.push(child);
        }
        expand
    });
    result
}

/// Visit children in tree order, expanding the ones for which `visit` returns
/// true (CSS Display 3 §2.5). Return the nodes whose nonempty child lists
/// were skipped, in visit order. Fixup must not join runs across them.
#[must_use]
pub fn visit_contents(
    dom: &EcsDom,
    children: &[Entity],
    depth: u32,
    children_of: impl Fn(&EcsDom, Entity) -> Vec<Entity>,
    mut visit: impl FnMut(Entity) -> bool,
) -> Vec<Entity> {
    let mut skipped = Vec::new();
    if children.is_empty() || crate::limit::depth_reached(depth) {
        return skipped;
    }
    // The common case of direct children needs no extra allocation.
    let mut pending = Vec::new();
    let mut roots = children.iter().map(|&node| (node, depth));
    while let Some((node, level)) = pending.pop().or_else(|| roots.next()) {
        if !visit(node) {
            continue;
        }
        let nested = children_of(dom, node);
        if nested.is_empty() {
            continue;
        }
        if crate::limit::depth_reached(level + 1) {
            skipped.push(node);
            continue;
        }
        pending.extend(nested.into_iter().rev().map(|child| (child, level + 1)));
    }
    skipped
}

/// Whether this is a text node. It has no style and no box; its text is in the lines of the box
/// around it. A `::before` or `::after` holds its text itself, but has a style and can have a box.
#[must_use]
pub fn is_text_node(dom: &EcsDom, entity: Entity) -> bool {
    let world = dom.world();
    world.satisfies::<&elidex_ecs::TextContent>(entity)
        && !world.satisfies::<&ComputedStyle>(entity)
}

/// Get the computed style for an entity, or a default if none is attached.
#[must_use]
pub fn get_style(dom: &EcsDom, entity: Entity) -> ComputedStyle {
    try_get_style(dom, entity).unwrap_or_default()
}

/// Try to get the computed style for an entity. Returns `None` for text nodes
/// or entities without a style component.
#[must_use]
pub fn try_get_style(dom: &EcsDom, entity: Entity) -> Option<ComputedStyle> {
    dom.world()
        .get::<&ComputedStyle>(entity)
        .ok()
        .map(|s| (*s).clone())
}

/// Natural dimensions of an element sized as a replaced box (`replaced_size`).
///
/// Returns `Some(Size)` for an image, an iframe, a drawn canvas, a control the engine draws
/// and a `<button>`, `None` otherwise. A `<button>` for which [`is_button_with_formatter`] holds
/// has one too, but is not sized by it.
#[must_use]
pub fn get_intrinsic_size(dom: &EcsDom, entity: Entity) -> Option<Size> {
    replaced_size(dom, entity, None).map(|natural| natural.size)
}

enum ReplacedContent<'a> {
    Image((u32, u32)),
    /// `substitutes` is false for a `<button>`: sized from its natural size, but its children
    /// are laid out and painted ([`ControlBox::Button`]).
    Control {
        control: &'a elidex_form::FormControlState,
        substitutes: bool,
    },
    Iframe(&'a elidex_ecs::IframeData),
}

impl ReplacedContent<'_> {
    /// Whether layout substitutes this content for the element's children ([`is_replaced`]).
    fn substitutes(&self) -> bool {
        !matches!(
            self,
            Self::Control {
                substitutes: false,
                ..
            }
        )
    }
}

/// How layout treats the box of a form control.
enum ControlBox {
    /// The engine draws the control in a replaced box sized from its natural size
    /// (`elidex_form::form_intrinsic_size`) and lays out no children: an `<input>` (an
    /// `<input>` button's label is its `value`, HTML §15.5.12; a hidden `<input>` has natural
    /// size zero and paints nothing), a `<select>` and a `<textarea>`.
    Drawn,
    /// A `<button>`: sized as a replaced box from its natural size, like [`Self::Drawn`], but
    /// it lays out and paints its children, which may overflow the box. Its `value` is the
    /// submission value, not a label, so it is never painted. The natural size is
    /// engine-defined until button layout (HTML §15.5.3–4) sizes the box from its children
    /// (`#11-button-layout`). A flex, grid, table or multicol formatter does so already
    /// ([`is_button_with_formatter`]).
    Button,
    /// An ordinary box that lays out its children: `<meter>` and `<progress>` until their
    /// gauge is drawn (`#11-meter-progress-not-painted`), and `<output>` (HTML §4.10.12).
    Ordinary,
}

fn control_box(
    dom: &EcsDom,
    entity: Entity,
    control: &elidex_form::FormControlState,
) -> ControlBox {
    use elidex_form::FormControlKind as Kind;
    match control.kind {
        Kind::Output | Kind::Meter | Kind::Progress => ControlBox::Ordinary,
        Kind::SubmitButton | Kind::ResetButton | Kind::Button
            if dom.matches_element_name(entity, elidex_ecs::ElementNameQuery::Html("button")) =>
        {
            ControlBox::Button
        }
        _ => ControlBox::Drawn,
    }
}

/// Reads the content of an element sized as a replaced box, if any: the one place that
/// answers both [`replaced_size`] (sized from a natural size) and [`is_replaced`] (the content
/// is substituted for the children).
fn with_replaced_content<T>(
    dom: &EcsDom,
    entity: Entity,
    read: impl FnOnce(ReplacedContent<'_>) -> T,
) -> Option<T> {
    if let Some(img) = dom.image_dimensions(entity) {
        Some(read(ReplacedContent::Image(img)))
    } else if let Ok(control) = dom.world().get::<&elidex_form::FormControlState>(entity) {
        let substitutes = match control_box(dom, entity, &control) {
            ControlBox::Drawn => true,
            ControlBox::Button => false,
            ControlBox::Ordinary => return None,
        };
        Some(read(ReplacedContent::Control {
            control: &control,
            substitutes,
        }))
    } else {
        dom.world()
            .get::<&elidex_ecs::IframeData>(entity)
            .ok()
            .map(|frame| read(ReplacedContent::Iframe(&frame)))
    }
}

/// Whether a child of a flex or grid container with this style (`None` for a text
/// node) is laid out as one of its items: an element that has a box and is in flow.
#[must_use]
pub fn is_container_item(style: Option<&elidex_plugin::ComputedStyle>) -> bool {
    style.is_some_and(|style| {
        style.display != elidex_plugin::Display::None
            && !crate::positioned::is_absolutely_positioned(style)
    })
}

/// Whether layout substitutes the element's content instead of laying out its children:
/// an image with its picture and a drawn canvas (HTML §15.4.1–2, `ImageData`), an iframe
/// (`IframeData`), and a control the engine draws (`ControlBox::Drawn`). Such an element is
/// sized as a replaced box (CSS 2 §10.3.2, §10.6.2) and no box is made below it. A `<button>`
/// is sized as a replaced box too (`replaced_size`) but is not replaced in this sense.
#[must_use]
pub fn is_replaced(dom: &EcsDom, entity: Entity) -> bool {
    with_replaced_content(dom, entity, |content| content.substitutes()).unwrap_or(false)
}

/// Whether the element is a replaced element (CSS Display 3 §A): an image with its picture, a
/// drawn canvas or an iframe. Unlike [`is_replaced`] this leaves out the controls that the engine
/// draws.
#[must_use]
pub fn is_replaced_element(dom: &EcsDom, entity: Entity) -> bool {
    with_replaced_content(dom, entity, |content| {
        !matches!(content, ReplacedContent::Control { .. })
    })
    .unwrap_or(false)
}

/// Whether this inline element occupies one item on its line.
#[must_use]
pub fn is_atomic_inline_element(dom: &EcsDom, entity: Entity) -> bool {
    elidex_form::BoxTree::is_atomic_inline_element(dom, entity)
}

/// CSS Transforms 1 #transformable-element, using the same atomic
/// inline classification as line layout and column selection.
#[must_use]
pub fn transformable_box(dom: &EcsDom, entity: Entity, style: &ComputedStyle) -> bool {
    BoxTree::transformable_box(dom, entity, style)
}

/// Whether rule 3 of CSS Sizing 3 §5.2.1 (*compressible replaced elements*) applies to the
/// element: its min-content contribution under a cyclic percentage preferred or maximum size
/// is zero. That is an image or a drawn canvas (`ImageData`), an iframe (`IframeData`), and
/// the controls §5.2.2 lists as "considered to be replaced elements for the purpose of the
/// percentage-sized replaced element rule": an `<input>` of a type that is not button-like,
/// a `<select>`, a `<textarea>`, a `<progress>` and a `<meter>`. It does not imply that
/// `replaced_size` answers for the box (a `<meter>` and a `<progress>` lay out their
/// children, `ControlBox::Ordinary`). Button-like inputs, a `<button>` and an `<output>`
/// are not listed; a hidden `<input>` is left out (engine-defined: HTML gives it no box,
/// `#11-ua-sheet-hidden-elements-incomplete`).
#[must_use]
pub fn is_compressible_replaced(dom: &EcsDom, entity: Entity) -> bool {
    use elidex_form::FormControlKind as Kind;
    if let Ok(control) = dom.world().get::<&elidex_form::FormControlState>(entity) {
        return match control.kind {
            Kind::TextInput
            | Kind::Password
            | Kind::Email
            | Kind::Url
            | Kind::Tel
            | Kind::Search
            | Kind::Number
            | Kind::Range
            | Kind::Date
            | Kind::DatetimeLocal
            | Kind::Time
            | Kind::Week
            | Kind::Month
            | Kind::File
            | Kind::Checkbox
            | Kind::Radio
            | Kind::TextArea
            | Kind::Select
            | Kind::Meter
            | Kind::Progress => true,
            Kind::SubmitButton
            | Kind::ResetButton
            | Kind::Button
            | Kind::Color
            | Kind::Output
            | Kind::Hidden => false,
        };
    }
    dom.image_dimensions(entity).is_some()
        || dom.world().get::<&elidex_ecs::IframeData>(entity).is_ok()
}

/// Whether the element's box is a non-replaced inline box: `display: inline` and not an
/// atomic inline ([`is_atomic_inline_element`]).
fn is_non_replaced_inline_box(dom: &EcsDom, entity: Entity, style: &ComputedStyle) -> bool {
    style.display == Display::Inline && !is_atomic_inline_element(dom, entity)
}

/// Whether `width` applies to the element's box (CSS 2 §10.2, "Applies to: all elements but
/// non-replaced inline elements, table rows, and row groups"). The resolved value of `width`
/// is the used value only where it applies (CSSOM §9, [`geometry_applies`]).
#[must_use]
pub fn width_applies(dom: &EcsDom, entity: Entity) -> bool {
    dom.world()
        .get::<&ComputedStyle>(entity)
        .is_ok_and(|style| {
            !matches!(
                style.display,
                Display::TableRow
                    | Display::TableRowGroup
                    | Display::TableHeaderGroup
                    | Display::TableFooterGroup
            ) && !is_non_replaced_inline_box(dom, entity, &style)
        })
}

/// Whether the element is a *transformable element* (CSS Transforms 1 §1.2): an element with
/// a CSS box, "except for non-replaced inline boxes, table-column boxes, and table-column-group
/// boxes" — so table rows, row groups and atomic inlines are included. `transform-origin`
/// applies to transformable elements (CSS Transforms 1 §4), and its resolved value is the used
/// value only where it applies (CSSOM §9, [`geometry_applies`]).
#[must_use]
pub fn transform_origin_applies(dom: &EcsDom, entity: Entity) -> bool {
    dom.world()
        .get::<&ComputedStyle>(entity)
        .is_ok_and(|style| {
            !matches!(
                style.display,
                Display::TableColumn | Display::TableColumnGroup
            ) && !is_non_replaced_inline_box(dom, entity, &style)
        })
}

/// Whether `property` applies to the element's box, for a property whose resolved value is a
/// used value read from layout (CSSOM §9; `elidex_style::needs_screen_geometry`): `width`
/// asks [`width_applies`] and `transform-origin` asks [`transform_origin_applies`]. Any other
/// property has no used value here.
#[must_use]
pub fn geometry_applies(dom: &EcsDom, entity: Entity, property: &str) -> bool {
    match property {
        "width" => width_applies(dom, entity),
        "transform-origin" => transform_origin_applies(dom, entity),
        _ => false,
    }
}

/// Natural dimensions of an element sized as a replaced box.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NaturalSize {
    pub size: Size,
    /// Width over height, for content that has a ratio: an image. The size of a form
    /// control or an `<iframe>` is a default, not a ratio to keep.
    pub ratio: Option<f32>,
    /// Whether the box lays out its children inside the replaced size (a `<button>`,
    /// [`ControlBox::Button`]) instead of having its content substituted ([`is_replaced`]).
    pub lays_out_children: bool,
}

/// The natural size of an element sized as a replaced box (CSS 2 §10.3.2, §10.6.2): an image,
/// an iframe, a drawn canvas, a control the engine draws and a `<button>`. `established` is a
/// size already assigned by the formatting context, which replaces the natural one.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn replaced_size(
    dom: &EcsDom,
    entity: Entity,
    established: Option<Size>,
) -> Option<NaturalSize> {
    with_replaced_content(dom, entity, |content| {
        let is_image = matches!(content, ReplacedContent::Image(_));
        let lays_out_children = !content.substitutes();
        let size = established.unwrap_or_else(|| match content {
            ReplacedContent::Image((width, height)) => Size::new(width as f32, height as f32),
            ReplacedContent::Iframe(frame) => Size::new(frame.width as f32, frame.height as f32),
            ReplacedContent::Control { control, .. } => {
                let size = elidex_form::form_intrinsic_size(dom, entity, control);
                Size::new(size.width.max(0.0), size.height.max(0.0))
            }
        });
        let ratio =
            (is_image && size.width > 0.0 && size.height > 0.0).then(|| size.width / size.height);
        NaturalSize {
            size,
            ratio,
            lays_out_children,
        }
    })
}

/// Whether the element is a `<button>` whose `display` or columns give its contents another
/// formatting context than block flow. HTML §15.5.3: "The type of this formatting context is
/// determined by its 'display' value, as usual", and an `auto` inline size is the fit-content
/// size. For `table` and `inline-table` it asks for `flow-root` and `inline-block`, but layout
/// hands the box to the table formatter (`#11-button-layout`).
#[must_use]
pub fn is_button_with_formatter(dom: &EcsDom, entity: Entity, style: &ComputedStyle) -> bool {
    formatting_context(style, false) != FormattingContext::Block
        && with_replaced_content(dom, entity, |content| !content.substitutes()).unwrap_or(false)
}

/// The natural size of a box that is sized by it: [`replaced_size`], and `None` for a `<button>`
/// that its formatter sizes ([`is_button_with_formatter`]). Layout and the measure both ask this.
///
/// A control that the engine draws (`ControlBox::Drawn`) answers with its natural size whatever
/// its `display`, since its content is substituted. That is a known difference: layout still
/// hands an `<input>` with `display: flex` to the flex formatter.
pub(crate) fn sizing_natural_size(
    dom: &EcsDom,
    entity: Entity,
    style: &ComputedStyle,
    established: Option<Size>,
) -> Option<NaturalSize> {
    if is_button_with_formatter(dom, entity, style) {
        return None;
    }
    replaced_size(dom, entity, established)
}

#[cfg(test)]
mod slot_tests {
    use super::*;
    #[test]
    fn flattened_layout_shares_one_projection_across_sibling_slots() {
        for n in [16, 32] {
            let mut dom = EcsDom::new();
            let element = |dom: &mut EcsDom, tag| {
                dom.create_element_ownerless_fixture(tag, elidex_ecs::Attributes::default())
            };
            let host = element(&mut dom, "section");
            let root = dom
                .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
                .unwrap();
            let mut expected = Vec::new();
            for i in 0..n {
                let slot = element(&mut dom, "slot");
                let child = element(&mut dom, "span");
                dom.set_attribute(slot, "name", i.to_string());
                dom.set_attribute(child, "slot", i.to_string());
                dom.world_mut()
                    .insert_one(
                        slot,
                        ComputedStyle {
                            display: Display::Contents,
                            ..Default::default()
                        },
                    )
                    .unwrap();
                assert!(dom.append_child(root, slot));
                assert!(dom.append_child(host, child));
                expected.push(child);
            }
            dom.prepare_slot_projections();
            let before = dom.slot_work_fixture();
            let readers = dom.slot_reader_work_fixture();
            assert_eq!(composed_children_flat(&dom, host), expected);
            let after = dom.slot_work_fixture();
            assert_eq!(after[1], before[1]);
            assert_eq!(dom.slot_reader_work_fixture(), readers);
            assert_eq!(after[2], before[2]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CSS Align 3 §9.2, over all pairs.
    #[test]
    fn baselines_are_shared_in_one_block_flow_direction() {
        use WritingMode::{HorizontalTb, SidewaysLr, SidewaysRl, VerticalLr, VerticalRl};
        let flows = [
            (HorizontalTb, "down"),
            (VerticalRl, "left"),
            (SidewaysRl, "left"),
            (VerticalLr, "right"),
            (SidewaysLr, "right"),
        ];
        for (a, flow_a) in flows {
            for (b, flow_b) in flows {
                assert_eq!(baseline_compatible(a, b), flow_a == flow_b, "{a:?} {b:?}");
            }
        }
    }
}
