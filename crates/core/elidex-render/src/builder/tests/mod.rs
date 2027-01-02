use super::*;
use crate::display_list::viewport_items;
use elidex_ecs::Attributes;
use elidex_plugin::{EdgeSizes, Rect};

mod basic;
mod canvas;
mod columns;
mod counter;
mod display_types;
mod document_root;
mod empty_cells;
mod font_selection;
mod fragment_walk;
mod inline_flow;
mod input_button;
mod paged;
mod positioned_order;
mod styling;
mod transform;

/// Font families used across tests. Covers common system fonts on
/// Linux, macOS, and Windows so that at least one is available on CI.
const TEST_FONT_FAMILIES: &[&str] = &[
    "Arial",
    "Helvetica",
    "Liberation Sans",
    "DejaVu Sans",
    "Noto Sans",
    "Hiragino Sans",
];

/// Build a `Vec<String>` from [`TEST_FONT_FAMILIES`] for `ComputedStyle`.
fn test_font_family_strings() -> Vec<String> {
    TEST_FONT_FAMILIES
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

/// The baseline of a horizontal run in a flow made by hand: the ascent of
/// [`TEST_FONT_FAMILIES`] at the default size. 0 without a font; then no text is painted.
fn run_ascent() -> f32 {
    static ASCENT: std::sync::LazyLock<f32> = std::sync::LazyLock::new(|| {
        let params = elidex_text::TextMeasureParams {
            families: TEST_FONT_FAMILIES,
            font_size: elidex_plugin::ComputedStyle::default().font_size,
            weight: 400,
            style: fontdb::Style::Normal,
            letter_spacing: 0.0,
            word_spacing: 0.0,
        };
        elidex_text::measure_text(&elidex_text::FontDatabase::new(), &params, "")
            .map_or(0.0, |metrics| metrics.ascent)
    });
    *ASCENT
}

/// Common test setup: creates a DOM with a root, one block element with a
/// [`ComputedStyle`] and [`LayoutBox`], and returns `(dom, element)`.
///
/// `style_fn` receives a default `ComputedStyle` with `display: Block` and
/// `test_font_family_strings()` pre-filled; callers can override fields.
fn setup_block_element(
    style: elidex_plugin::ComputedStyle,
    layout: elidex_plugin::LayoutBox,
) -> (elidex_ecs::EcsDom, elidex_ecs::Entity) {
    let mut dom = elidex_ecs::EcsDom::new();
    let root = dom.create_document_root();
    let elem = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(root, elem);
    let _ = dom.world_mut().insert_one(elem, style);
    let _ = dom.world_mut().insert_one(elem, layout);
    (dom, elem)
}

fn make_segment(text: &str) -> StyledTextSegment {
    StyledTextSegment {
        owner: None,
        text: text.to_string(),
        color: elidex_plugin::CssColor::BLACK,
        font_family: vec!["serif".to_string()],
        font_size: 16.0,
        font_weight: 400,
        font_style: elidex_plugin::FontStyle::Normal,
        text_transform: elidex_plugin::TextTransform::None,
        text_decoration_line: elidex_plugin::TextDecorationLine::default(),
        text_decoration_style: elidex_plugin::TextDecorationStyle::Solid,
        text_decoration_color: None,
        letter_spacing: 0.0,
        word_spacing: 0.0,
    }
}
