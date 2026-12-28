use super::*;
use elidex_ecs::Attributes;
use elidex_plugin::{Dimension, Point, WritingMode};

mod baseline;
mod contents_box;
mod inline_flow;
mod relpos_subflow;
mod text_height;

/// Collect only text runs from inline items (for tests that don't need atomics).
fn collect_styled_runs(
    dom: &EcsDom,
    children: &[Entity],
    parent_style: &ComputedStyle,
    parent_entity: Entity,
) -> Vec<StyledRun> {
    let (items, ..) = collect_inline_items(dom, children, parent_style, parent_entity, None, false);
    items
        .into_iter()
        .filter_map(|item| match item {
            InlineItem::Text(run) => Some(run),
            InlineItem::Atomic { .. } | InlineItem::Placeholder(_) => None,
        })
        .collect()
}

/// Measure the natural (single-line, no extra spacing) advance of `text` in the
/// test font — used by `text-align: justify` tests to pick a container width that
/// forces a wrap with a known amount of free space (the system font's exact glyph
/// metrics are not knowable at write-time).
fn measure_width(font_db: &FontDatabase, text: &str) -> f32 {
    let params = TextMeasureParams {
        families: TEST_FAMILIES,
        font_size: ComputedStyle::default().font_size,
        weight: 400,
        style: elidex_text::FontStyle::Normal,
        letter_spacing: 0.0,
        word_spacing: 0.0,
    };
    measure_text(font_db, &params, text).map_or(0.0, |m| m.width)
}

const TEST_FAMILIES: &[&str] = &[
    "Arial",
    "Helvetica",
    "Liberation Sans",
    "DejaVu Sans",
    "Noto Sans",
    "Hiragino Sans",
];

/// Setup a DOM with a `<p>` parent and a text child, a default `ComputedStyle`
/// with test font families, and a `FontDatabase`. Returns `None` if no font is available.
fn setup_inline_test(text_content: &str) -> Option<(EcsDom, Entity, ComputedStyle, FontDatabase)> {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
    let text = dom.create_text_ownerless_fixture(text_content);
    dom.append_child(parent, text);

    let style = ComputedStyle {
        font_family: TEST_FAMILIES.iter().map(|&s| s.to_string()).collect(),
        ..Default::default()
    };
    let font_db = FontDatabase::new();
    let params = TextMeasureParams {
        families: TEST_FAMILIES,
        font_size: style.font_size,
        weight: 400,
        style: elidex_text::FontStyle::Normal,
        letter_spacing: 0.0,
        word_spacing: 0.0,
    };
    measure_text(&font_db, &params, "x")?;
    let _ = dom.world_mut().insert_one(parent, style.clone());
    Some((dom, parent, style, font_db))
}

/// An edge on a generated box adds a run and leaves the source positions of its text alone.
#[test]
fn source_positions_of_generated_text_do_not_depend_on_an_edge() {
    let text_runs = |content: &str, edge: f64| {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        let pseudo = dom.create_element_ownerless_fixture("span", Attributes::default());
        dom.append_child(parent, pseudo);
        let mut style = ComputedStyle::default();
        style.padding.left = Dimension::Length(edge);
        let text = elidex_ecs::TextContent(content.into());
        dom.world_mut()
            .insert(
                pseudo,
                (style, elidex_ecs::PseudoElementMarker::Before, text),
            )
            .unwrap();
        let style = ComputedStyle::default();
        let (items, ..) = collect_inline_items(&dom, &[pseudo], &style, parent, Some(100.0), true);
        let mut runs = Vec::new();
        let mut empty_boxes = 0;
        for item in items {
            let InlineItem::Text(run) = item else {
                panic!("only text runs");
            };
            assert_eq!(run.source_item, pseudo);
            if run.empty_box.is_some() {
                assert!(run.text.is_empty());
                empty_boxes += 1;
            } else {
                runs.push((run.text, run.source_len, run.source_positions));
            }
        }
        (runs, empty_boxes)
    };
    for (content, empty_boxes) in [("", 1), (" ", 1), (" 1  1 ", 0)] {
        let (expected, none) = text_runs(content, 0.0);
        assert_eq!((expected.len(), none), (1, 0));
        assert_eq!(text_runs(content, 1.0), (expected, empty_boxes));
    }
}
