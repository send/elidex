//! CSS value resolution: relative units → absolute pixels.
//!
//! Converts parsed [`CssValue`]s into concrete values for [`ComputedStyle`]
//! fields, resolving relative lengths, font-size keywords, `currentcolor`,
//! and the border-width/border-style interaction.

mod box_model;
mod flex;
mod font;
mod grid;
pub(crate) mod helpers;
mod var_resolution;

use elidex_plugin::{
    Clear, ComputedStyle, ContentValue, CssValue, Dimension, Direction, Display, Float, LengthUnit,
    Position, TextOrientation, UnicodeBidi, VerticalAlign, Visibility, WritingMode,
};

pub(crate) use helpers::PropertyMap;

#[cfg(test)]
pub(crate) use var_resolution::resolve_candidates;
pub(crate) use var_resolution::resolve_in_context;

pub(crate) use font::resolve_font_size;
use font::{resolve_background_color, resolve_color, resolve_font_and_text_properties};

use box_model::{
    resolve_border_properties, resolve_box_dimensions, resolve_box_model_extras, resolve_content,
    resolve_display, resolve_gap_properties, resolve_overflow, resolve_position,
    resolve_position_offsets, resolve_table_properties,
};

use flex::resolve_flex_properties;
use grid::resolve_grid_properties;

/// Context for resolving relative CSS values (re-exported from elidex-plugin).
pub(crate) type ResolveContext = elidex_plugin::ResolveContext;

/// Project an explicit initial value using the target's computed dependencies.
#[must_use]
pub fn get_computed_initial(
    property: &str,
    target: &ComputedStyle,
    defaults: &ComputedStyle,
    registry: &elidex_plugin::CssPropertyRegistry,
    ctx: &elidex_plugin::ResolveContext,
) -> CssValue {
    if property == "column-rule-width" {
        use elidex_plugin::css_resolve::line_width;
        return CssValue::Length(
            line_width::compute(&line_width::MEDIUM, ctx),
            LengthUnit::Px,
        );
    }
    if let Some(width) = box_model::initial_border_width(property, target, ctx) {
        return CssValue::Length(width, LengthUnit::Px);
    }
    if registry.resolve(property).is_some_and(|handler| matches!(handler.initial_value(property), CssValue::Keyword(k) if k == "currentcolor")) {
        return CssValue::Color(target.color);
    }
    get_computed_with_registry(property, defaults, registry)
}

/// Extract a property's computed value using the CSS property registry.
///
/// Delegates to the registered `CssPropertyHandler::get_computed` for known
/// properties. Custom properties and the `border-spacing` compound shorthand
/// are handled inline. Falls back to the initial value for unregistered
/// properties.
#[must_use]
pub fn get_computed_with_registry(
    property: &str,
    style: &ComputedStyle,
    registry: &elidex_plugin::CssPropertyRegistry,
) -> CssValue {
    use crate::inherit::get_initial_value;

    // Custom properties are not handled by plugin handlers.
    if property.starts_with("--") {
        return match style.custom_properties.get(property) {
            Some(elidex_plugin::component_values::ComputedCustom::Value(seq)) => {
                CssValue::Custom(seq.clone())
            }
            _ => CssValue::RawTokens(String::new()),
        };
    }
    // Compound shorthand: border-spacing (two longhands → single/pair value).
    if property == "border-spacing" {
        if (style.border_spacing_h - style.border_spacing_v).abs() < f32::EPSILON {
            return CssValue::Length(style.border_spacing_h, LengthUnit::Px);
        }
        return CssValue::List(vec![
            CssValue::Length(style.border_spacing_h, LengthUnit::Px),
            CssValue::Length(style.border_spacing_v, LengthUnit::Px),
        ]);
    }
    if let Some(handler) = registry.resolve(property) {
        return handler.get_computed(property, style);
    }
    get_initial_value(property)
}

// Display, Position, and BorderStyle implement AsRef<str> in elidex-plugin,
// so enum-to-string conversion is handled via .as_ref() directly.

/// Convert a [`Dimension`] back into a [`CssValue`] for CSS serialization.
///
/// Delegates to [`elidex_plugin::css_resolve::dimension_to_css_value`].
pub fn dimension_to_css_value(d: Dimension) -> CssValue {
    elidex_plugin::css_resolve::dimension_to_css_value(d)
}

/// Build a [`ComputedStyle`] from the cascade winner map.
///
/// Resolution order: font-size first (dependencies), then color,
/// then all remaining properties.
#[must_use]
pub(crate) fn build_computed_style(
    winners: &PropertyMap<'_>,
    parent_style: &ComputedStyle,
    ctx: &ResolveContext,
) -> ComputedStyle {
    build_style_for_subject(winners, parent_style, ctx, StyleSubject::Element, None)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum StyleSubject {
    Element,
    DocumentElement,
    SuppressedContents,
    BeforeOrAfter,
}

impl StyleSubject {
    /// CSS Values 4 §6.1.1: only the root's own font-size uses the initial
    /// rem basis. Its other properties, pseudos and children share this context.
    pub(crate) fn after_font_size(self, ctx: &ResolveContext, size: f32) -> ResolveContext {
        if self == Self::DocumentElement {
            ctx.with_em_and_root(size, size)
        } else {
            ctx.with_em_base(size)
        }
    }
}

pub(crate) fn build_style_for_subject(
    winners: &PropertyMap<'_>,
    parent_style: &ComputedStyle,
    ctx: &ResolveContext,
    subject: StyleSubject,
    effective_parent: Option<Display>,
) -> ComputedStyle {
    let mut style = ComputedStyle::default();
    // Phase 3: Font-size first (em units in all other properties depend on it).
    let element_font_size = resolve_font_size(winners, parent_style, ctx);
    style.font_size = element_font_size;
    let elem_ctx = subject.after_font_size(ctx, element_font_size);

    // Phase 4: Font, text, and color properties.
    resolve_font_and_text_properties(&mut style, winners, parent_style, &elem_ctx, subject);
    style.color = resolve_color(winners, parent_style);
    resolve_background_color(&mut style, winners, parent_style);

    // Phase 5: Display, positioning, overflow.
    resolve_display(&mut style, winners, parent_style);
    resolve_position(&mut style, winners, parent_style);
    resolve_position_offsets(&mut style, winners, parent_style, &elem_ctx);
    resolve_overflow(&mut style, winners, parent_style);

    // Phase 6: Box model — dimensions, margin, padding, border, extras.
    resolve_box_dimensions(&mut style, winners, parent_style, &elem_ctx);
    resolve_border_properties(&mut style, winners, parent_style, &elem_ctx);
    resolve_box_model_extras(&mut style, winners, parent_style, &elem_ctx);

    // Phase 7: Flex, grid, and gap properties.
    resolve_flex_properties(&mut style, winners, parent_style, &elem_ctx);
    resolve_grid_properties(&mut style, winners, parent_style, &elem_ctx);
    resolve_gap_properties(&mut style, winners, parent_style, &elem_ctx);

    // Phase 8: Content property (non-inherited).
    resolve_content(&mut style, winners, parent_style);
    // CSS Content 3 §1 (The content property): apply the computed-value
    // rule after defaulting and explicit inheritance, including omitted content.
    if subject == StyleSubject::BeforeOrAfter && style.content == ContentValue::Normal {
        style.content = ContentValue::None;
    }

    // Phase 9: Table properties.
    resolve_table_properties(&mut style, winners, parent_style, &elem_ctx);

    // Phase 10: Writing mode / BiDi properties.
    resolve_writing_mode_properties(&mut style, winners, parent_style);

    // Phase 11: Float, clear, visibility, vertical-align.
    resolve_float_visibility_properties(&mut style, winners, parent_style, &elem_ctx);

    adjust_display(&mut style, subject, effective_parent);

    // Phase 12: Background layers (CSS Backgrounds Level 3).
    resolve_background_lists(winners, parent_style, &elem_ctx, &mut style);

    // Phase 13: Transform properties (CSS Transforms L1/L2, will-change).
    resolve_transform_properties(&mut style, winners, parent_style, &elem_ctx);

    style
}

fn adjust_display(
    style: &mut ComputedStyle,
    subject: StyleSubject,
    effective_parent: Option<Display>,
) {
    // CSS Display §2.8 and Appendix B, before choosing the child box context.
    if style.display == Display::Contents {
        style.display = match subject {
            StyleSubject::DocumentElement => Display::Block,
            StyleSubject::SuppressedContents => Display::None,
            StyleSubject::Element | StyleSubject::BeforeOrAfter => Display::Contents,
        };
    }
    // CSS 2 §9.7; CSS Flexbox §4 and Grid §6.1.
    let positioned = matches!(style.position, Position::Absolute | Position::Fixed);
    if positioned {
        style.float = Float::None;
    }
    if positioned
        || style.float != Float::None
        || subject == StyleSubject::DocumentElement
        || effective_parent.is_some_and(is_item_container)
    {
        style.display = blockify_display(style.display);
    }
}

/// CSS Flexbox §4 and Grid §6.1. In-flow child boxes become items.
pub(super) fn is_item_container(display: Display) -> bool {
    matches!(
        display,
        Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
    )
}

/// Resolve float, clear, visibility, and vertical-align properties.
fn resolve_float_visibility_properties(
    style: &mut ComputedStyle,
    winners: &PropertyMap<'_>,
    parent_style: &ComputedStyle,
    ctx: &ResolveContext,
) {
    use helpers::{
        get_resolved_winner, resolve_inherited_keyword_enum, resolve_keyword_enum, resolve_length,
    };

    // CSS UI 4 §6.2. Descendants can opt back into hit testing.
    style.pointer_events = resolve_inherited_keyword_enum(
        "pointer-events",
        winners,
        parent_style,
        parent_style.pointer_events,
        elidex_plugin::PointerEvents::from_keyword,
    );

    // visibility — inherited
    style.visibility = resolve_inherited_keyword_enum(
        "visibility",
        winners,
        parent_style,
        parent_style.visibility,
        Visibility::from_keyword,
    );

    // float — non-inherited
    if let Some(f) = resolve_keyword_enum("float", winners, parent_style, Float::from_keyword) {
        style.float = f;
    }

    // clear — non-inherited
    if let Some(c) = resolve_keyword_enum("clear", winners, parent_style, Clear::from_keyword) {
        style.clear = c;
    }

    // vertical-align — non-inherited, accepts keywords + length + percentage + calc()
    if let Some(value) = get_resolved_winner("vertical-align", winners, parent_style) {
        style.vertical_align = match &value {
            CssValue::Keyword(kw) => {
                VerticalAlign::from_keyword(kw).unwrap_or(VerticalAlign::Baseline)
            }
            CssValue::Length(v, unit) => VerticalAlign::Length(resolve_length(*v, *unit, ctx)),
            CssValue::Percentage(pct) => VerticalAlign::Percentage(*pct),
            CssValue::Calc(expr) => {
                // CSS 2.1 §10.8.1: percentages in vertical-align refer to
                // the element's own line-height.
                let lh_base = computed_line_height_px(style);
                VerticalAlign::Length(helpers::resolve_calc_expr(expr, lh_base, ctx))
            }
            _ => VerticalAlign::Baseline,
        };
    }
}

/// CSS Display Level 3 §2.7 / CSS 2.1 §9.7: Map inline-level display values
/// to their block-level equivalents when the element is floated or absolutely
/// positioned.
///
/// `display: contents` is excluded — it generates no box, so blockification
/// does not apply (browsers preserve `contents` when combined with `float`).
fn blockify_display(display: Display) -> Display {
    display.blockify()
}

/// Compute the element's line-height in pixels for percentage resolution.
///
/// CSS 2.1 §10.8.1: `vertical-align` percentages refer to the element's
/// computed `line-height`. Delegates to `LineHeight::resolve_px`.
fn computed_line_height_px(style: &ComputedStyle) -> f32 {
    style.line_height.resolve_px(style.font_size)
}

/// Resolve writing mode and bidi properties.
///
/// Uses `resolve_inherited_keyword_enum` / `resolve_keyword_enum` to
/// correctly handle `initial`, `unset`, and `inherit` global keywords
/// via `get_resolved_winner`.
fn resolve_writing_mode_properties(
    style: &mut ComputedStyle,
    winners: &PropertyMap<'_>,
    parent_style: &ComputedStyle,
) {
    use helpers::{resolve_inherited_keyword_enum, resolve_keyword_enum};

    // direction — inherited
    style.direction = resolve_inherited_keyword_enum(
        "direction",
        winners,
        parent_style,
        parent_style.direction,
        Direction::from_keyword,
    );

    // unicode-bidi — non-inherited
    if let Some(u) = resolve_keyword_enum(
        "unicode-bidi",
        winners,
        parent_style,
        UnicodeBidi::from_keyword,
    ) {
        style.unicode_bidi = u;
    }

    // writing-mode — inherited
    style.writing_mode = resolve_inherited_keyword_enum(
        "writing-mode",
        winners,
        parent_style,
        parent_style.writing_mode,
        WritingMode::from_keyword,
    );

    // text-orientation — inherited
    style.text_orientation = resolve_inherited_keyword_enum(
        "text-orientation",
        winners,
        parent_style,
        parent_style.text_orientation,
        TextOrientation::from_keyword,
    );
}

/// Resolve CSS Transforms L1/L2 and will-change properties.
///
/// Delegates to `TransformHandler::resolve()` for each of the 7 transform
/// properties that have cascade winners.
fn resolve_transform_properties(
    style: &mut ComputedStyle,
    winners: &PropertyMap<'_>,
    parent_style: &ComputedStyle,
    ctx: &ResolveContext,
) {
    use elidex_plugin::CssPropertyHandler;

    const TRANSFORM_PROPS: &[&str] = &[
        "transform",
        "transform-origin",
        "perspective",
        "perspective-origin",
        "transform-style",
        "backface-visibility",
        "will-change",
    ];

    let handler = elidex_css_transform::TransformHandler;
    for &prop in TRANSFORM_PROPS {
        if let Some(value) = helpers::get_resolved_winner(prop, winners, parent_style) {
            handler.resolve(prop, &value, ctx, style);
        }
    }
}

/// CSS Backgrounds 3 §2.1 retains every computed value before layer matching.
fn resolve_background_lists(
    winners: &PropertyMap<'_>,
    parent: &ComputedStyle,
    ctx: &ResolveContext,
    style: &mut ComputedStyle,
) {
    use elidex_css_background::{
        resolve_bg_attachment, resolve_bg_image, resolve_bg_position, resolve_bg_repeat,
        resolve_bg_size, resolve_box_area_keyword,
    };
    use elidex_plugin::background::{BackgroundList, BackgroundLists};

    fn list<T: Clone + PartialEq>(
        value: Option<&&CssValue>,
        initial: &BackgroundList<T>,
        parent: &BackgroundList<T>,
        resolve: impl Fn(&CssValue) -> T,
    ) -> BackgroundList<T> {
        match value.copied() {
            None | Some(CssValue::Initial | CssValue::Unset) => initial.clone(),
            Some(CssValue::Inherit) => parent.clone(),
            Some(CssValue::List(items)) => BackgroundList::from_values(items.iter().map(resolve))
                .unwrap_or_else(|| initial.clone()),
            Some(v) => {
                let item = resolve(v);
                if initial.values() == std::slice::from_ref(&item) {
                    initial.clone()
                } else {
                    BackgroundList::single(item)
                }
            }
        }
    }
    if !winners
        .keys()
        .any(|name| name.starts_with("background-") && *name != "background-color")
    {
        return;
    }
    let initial = BackgroundLists::initial();
    let inherited = parent.backgrounds();
    let lists = BackgroundLists {
        images: list(
            winners.get("background-image"),
            &initial.images,
            &inherited.images,
            |v| resolve_bg_image(v, ctx),
        ),
        positions: list(
            winners.get("background-position"),
            &initial.positions,
            &inherited.positions,
            |v| resolve_bg_position(v, ctx),
        ),
        sizes: list(
            winners.get("background-size"),
            &initial.sizes,
            &inherited.sizes,
            |v| resolve_bg_size(v, ctx),
        ),
        repeats: list(
            winners.get("background-repeat"),
            &initial.repeats,
            &inherited.repeats,
            resolve_bg_repeat,
        ),
        origins: list(
            winners.get("background-origin"),
            &initial.origins,
            &inherited.origins,
            resolve_box_area_keyword,
        ),
        clips: list(
            winners.get("background-clip"),
            &initial.clips,
            &inherited.clips,
            resolve_box_area_keyword,
        ),
        attachments: list(
            winners.get("background-attachment"),
            &initial.attachments,
            &inherited.attachments,
            resolve_bg_attachment,
        ),
    };
    if &lists != initial {
        style.background_lists = Some(std::sync::Arc::new(lists));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    use elidex_plugin::{CssValue, Display, LineHeight};

    #[test]
    fn get_computed_display() {
        let style = ComputedStyle {
            display: Display::Flex,
            ..ComputedStyle::default()
        };
        let val = crate::get_computed("display", &style);
        assert_eq!(val, CssValue::Keyword("flex".to_string()));
    }

    #[test]
    fn get_computed_custom_property() {
        let style = ComputedStyle {
            custom_properties: {
                let mut m = HashMap::new();
                m.insert(
                    "--my-color".to_string(),
                    elidex_plugin::component_values::ComputedCustom::Value(
                        elidex_plugin::component_values::ComponentValues::capture("red").unwrap(),
                    ),
                );
                m.into()
            },
            ..ComputedStyle::default()
        };
        let val = crate::get_computed("--my-color", &style);
        assert_eq!(val.to_css_string(), "red");
    }

    #[test]
    fn get_computed_custom_property_undefined() {
        let style = ComputedStyle::default();
        let val = crate::get_computed("--undefined", &style);
        assert_eq!(val, CssValue::RawTokens(String::new()));
    }

    #[test]
    fn get_computed_font_family() {
        let style = ComputedStyle {
            font_family: vec!["Arial".to_string(), "sans-serif".to_string()],
            ..ComputedStyle::default()
        };
        let val = crate::get_computed("font-family", &style);
        assert_eq!(
            val,
            CssValue::List(vec![
                CssValue::Keyword("Arial".to_string()),
                CssValue::Keyword("sans-serif".to_string()),
            ])
        );
    }

    // --- CSS 2.1 §9.7: blockify_display tests ---

    #[test]
    fn blockify_inline_to_block() {
        assert_eq!(blockify_display(Display::Inline), Display::Block);
        assert_eq!(blockify_display(Display::InlineBlock), Display::Block);
    }

    #[test]
    fn blockify_inline_flex_to_flex() {
        assert_eq!(blockify_display(Display::InlineFlex), Display::Flex);
    }

    #[test]
    fn blockify_inline_grid_to_grid() {
        assert_eq!(blockify_display(Display::InlineGrid), Display::Grid);
    }

    #[test]
    fn blockify_inline_table_to_table() {
        assert_eq!(blockify_display(Display::InlineTable), Display::Table);
    }

    #[test]
    fn blockify_block_unchanged() {
        assert_eq!(blockify_display(Display::Block), Display::Block);
        assert_eq!(blockify_display(Display::Flex), Display::Flex);
        assert_eq!(blockify_display(Display::Table), Display::Table);
    }

    #[test]
    fn blockify_contents_unchanged() {
        // CSS Display Level 3 §2.5: display:contents generates no box,
        // so blockification does not apply — value is preserved.
        assert_eq!(blockify_display(Display::Contents), Display::Contents);
    }

    #[test]
    fn blockify_table_internal_to_block() {
        assert_eq!(blockify_display(Display::TableRow), Display::Block);
        assert_eq!(blockify_display(Display::TableCell), Display::Block);
        assert_eq!(blockify_display(Display::TableCaption), Display::Block);
    }

    // CSS 2.1 §9.7 step 2: position:absolute/fixed forces float to none.
    #[test]
    fn absolute_position_forces_float_none() {
        use elidex_plugin::Float;

        let winners = HashMap::new();
        let parent = ComputedStyle::default();
        let ctx = ResolveContext {
            viewport: elidex_plugin::Size::new(1920.0, 1080.0),
            em_base: 16.0,
            root_font_size: 16.0,
            resolution_dppx: 1.,
        };

        // Simulate: float:left + position:absolute → float becomes none, display blockified
        let mut style = ComputedStyle {
            float: Float::Left,
            position: Position::Absolute,
            display: Display::Inline,
            ..ComputedStyle::default()
        };
        resolve_float_visibility_properties(&mut style, &winners, &parent, &ctx);
        adjust_display(&mut style, StyleSubject::Element, None);
        assert_eq!(
            style.float,
            Float::None,
            "position:absolute should force float:none"
        );
        assert_eq!(
            style.display,
            Display::Block,
            "display should be blockified"
        );
    }

    #[test]
    fn computed_line_height_px_variants() {
        let base = ComputedStyle {
            font_size: 16.0,
            ..ComputedStyle::default()
        };

        let s1 = ComputedStyle {
            line_height: LineHeight::Px(24.0),
            ..base.clone()
        };
        assert_eq!(computed_line_height_px(&s1), 24.0);

        let s2 = ComputedStyle {
            line_height: LineHeight::Number(1.5),
            ..base.clone()
        };
        assert_eq!(computed_line_height_px(&s2), 24.0);

        let s3 = ComputedStyle {
            line_height: LineHeight::Normal,
            ..base
        };
        assert!((computed_line_height_px(&s3) - 19.2).abs() < 0.01);
    }

    #[test]
    fn resolve_transform_from_cascade() {
        use elidex_plugin::{BackfaceVisibility, TransformFunction};

        let mut winners = HashMap::new();
        let transform_val = CssValue::TransformList(vec![TransformFunction::Rotate(45.0)]);
        winners.insert("transform", &transform_val);
        let backface_val = CssValue::Keyword("hidden".to_string());
        winners.insert("backface-visibility", &backface_val);

        let parent = ComputedStyle::default();
        let ctx = ResolveContext {
            viewport: elidex_plugin::Size::new(800.0, 600.0),
            em_base: 16.0,
            root_font_size: 16.0,
            resolution_dppx: 1.,
        };
        let style = build_computed_style(&winners, &parent, &ctx);
        assert!(style.has_transform);
        assert_eq!(style.transform.len(), 1);
        assert!(
            matches!(style.transform[0], TransformFunction::Rotate(deg) if (deg - 45.0).abs() < f32::EPSILON)
        );
        assert_eq!(style.backface_visibility, BackfaceVisibility::Hidden);
    }

    #[test]
    fn resolve_perspective_from_cascade() {
        let mut winners = HashMap::new();
        let perspective_val = CssValue::Length(800.0, LengthUnit::Px);
        winners.insert("perspective", &perspective_val);

        let parent = ComputedStyle::default();
        let ctx = ResolveContext {
            viewport: elidex_plugin::Size::new(800.0, 600.0),
            em_base: 16.0,
            root_font_size: 16.0,
            resolution_dppx: 1.,
        };
        let style = build_computed_style(&winners, &parent, &ctx);
        assert!(style.has_perspective);
        assert_eq!(style.perspective, Some(800.0));
    }

    #[test]
    fn resolve_will_change_sets_stacking() {
        let mut winners = HashMap::new();
        let wc_val = CssValue::List(vec![CssValue::Keyword("transform".to_string())]);
        winners.insert("will-change", &wc_val);

        let parent = ComputedStyle::default();
        let ctx = ResolveContext {
            viewport: elidex_plugin::Size::new(800.0, 600.0),
            em_base: 16.0,
            root_font_size: 16.0,
            resolution_dppx: 1.,
        };
        let style = build_computed_style(&winners, &parent, &ctx);
        assert!(style.will_change_stacking);
        assert_eq!(style.will_change, vec!["transform".to_string()]);
    }
}
