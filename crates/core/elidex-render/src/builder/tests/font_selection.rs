//! Block layout and paint must agree even when the first face lacks x and kana.
use super::*;
use crate::display_list::DisplayItem;
use elidex_ecs::{EcsDom, InlineFlow};
use elidex_plugin::Size;
use elidex_text::FontDatabase;

const LATIN: &[u8] = include_bytes!("../../../../../text/elidex-shaping/tests/fixtures/latin.ttf");
const KANA: &[u8] = include_bytes!("../../../../../text/elidex-shaping/tests/fixtures/kana.ttf");

#[test]
fn block_text_uses_the_measured_faces_and_pen() {
    let db = FontDatabase::from_fixtures(&[LATIN, KANA], "Straße Å");
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let text = dom.create_text_ownerless_fixture("Aあ漢B");
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    let next = dom.create_text_ownerless_fixture("A");
    for (parent, child) in [
        (doc, html),
        (html, div),
        (div, text),
        (div, span),
        (span, next),
    ] {
        assert!(dom.append_child(parent, child));
    }
    let viewport = Size::new(320., 200.);
    for (width, lines) in [(40, 1), (25, 2)] {
        let style = format!("font-family:serif;font-size:10px;letter-spacing:1px;width:{width}px");
        assert!(dom.set_attribute(div, "style", &style).did_set);
        elidex_style::resolve_styles(&mut dom, &[], viewport);
        elidex_layout::layout_tree(&mut dom, viewport, &db);
        let flow = dom.world().get::<&InlineFlow>(text).unwrap();
        let packed = &flow.fragments[0].lines;
        assert_eq!(packed.len(), lines);
        let dl = build_display_list(&dom, &db);
        let drawn: Vec<_> = dl
            .iter()
            .filter_map(|item| match item {
                DisplayItem::Text {
                    glyphs,
                    font_blob,
                    font_index,
                    ..
                } => {
                    assert_eq!(*font_index, 0);
                    Some((glyphs, font_blob.as_slice()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(drawn[0].1, LATIN);
        assert_eq!(drawn[1].1, KANA);
        assert_eq!(drawn[2].1, LATIN);
        assert_eq!(
            drawn[1].0.iter().map(|g| g.glyph_id).collect::<Vec<_>>(),
            [2, 3]
        );
        assert!(drawn
            .iter()
            .flat_map(|(glyphs, _)| glyphs.iter())
            .all(|g| g.glyph_id != 0));
        let origin = drawn[0].0[0].position;
        let last = drawn.last().unwrap().0[0].position;
        if lines == 1 {
            assert!((last.x - origin.x - 29.).abs() < 0.01);
            assert!(
                (packed[0].runs[1].inline_start() - packed[0].runs[0].inline_start() - 29.).abs()
                    < 0.01
            );
        } else {
            assert!(last.y > origin.y);
            assert_eq!(packed[0].runs[0].text(), Some("Aあ漢"));
        }
    }
}

#[test]
fn non_flow_text_uses_the_same_advances() {
    let db = FontDatabase::from_fixtures(&[LATIN, KANA], "Straße Å");
    let (mut dom, div) = setup_block_element(
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            font_family: vec!["serif".into()],
            font_size: 10.,
            ..Default::default()
        },
        elidex_plugin::LayoutBox {
            content: Rect::new(0., 0., 200., 30.),
            ..Default::default()
        },
    );
    let text = dom.create_text_ownerless_fixture("Aあ漢B");
    assert!(dom.append_child(div, text));
    let dl = build_display_list(&dom, &db);
    let xs: Vec<_> = dl
        .iter()
        .filter_map(|i| match i {
            DisplayItem::Text { glyphs, .. } => Some(glyphs[0].position.x),
            _ => None,
        })
        .collect();
    assert_eq!(xs.len(), 3);
    assert!((xs[2] - xs[0] - 21.).abs() < 0.01);
}

#[test]
fn cut_width_is_recomputed_on_both_sides_of_the_limit() {
    let db = FontDatabase::from_fixture(KANA);
    for (text, width, first) in [
        ("いう", 16, "い"),
        ("いあ", 14, "いあ"),
        ("あいう", 16, "あいう"),
        ("あ い", 8, "あ "),
    ] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let html = dom.create_element_ownerless_fixture("html", Attributes::default());
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let key = dom.create_text_ownerless_fixture(text);
        for (parent, child) in [(doc, html), (html, div), (div, key)] {
            assert!(dom.append_child(parent, child));
        }
        let css = format!("font-family:Kana;font-size:10px;width:{width}px");
        assert!(dom.set_attribute(div, "style", &css).did_set);
        let viewport = Size::new(320., 200.);
        elidex_style::resolve_styles(&mut dom, &[], viewport);
        elidex_layout::layout_tree(&mut dom, viewport, &db);
        let flow = dom.world().get::<&InlineFlow>(key).unwrap();
        assert_eq!(flow.fragments[0].lines[0].runs[0].text(), Some(first));
    }
}

#[test]
fn negative_tracking_uses_final_inline_rect() {
    let db = FontDatabase::from_fixture(KANA);
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    let text = dom.create_text_ownerless_fixture("いあ");
    for (p, c) in [(doc, html), (html, div), (div, span), (span, text)] {
        assert!(dom.append_child(p, c));
    }
    assert!(
        dom.set_attribute(
            span,
            "style",
            "font-family:Kana;font-size:10px;letter-spacing:-7px"
        )
        .did_set
    );
    let viewport = Size::new(320., 200.);
    elidex_style::resolve_styles(&mut dom, &[], viewport);
    elidex_layout::layout_tree(&mut dom, viewport, &db);
    let rect = dom.world().get::<&elidex_plugin::LayoutBox>(span).unwrap();
    assert!(
        (rect.content.size.width - 7.).abs() < 0.01,
        "{:?}",
        rect.content
    );
}

fn split_text_case(
    first: &str,
    second: &str,
    parent_css: &str,
    span_css: &str,
    nested: bool,
) -> (EcsDom, elidex_ecs::Entity, elidex_ecs::Entity) {
    let db = FontDatabase::from_fixtures(&[LATIN, KANA], "Straße Å");
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    let a = dom.create_text_ownerless_fixture(first);
    let b = dom.create_text_ownerless_fixture(second);
    for (p, c) in [
        (doc, html),
        (html, div),
        (if nested { span } else { div }, a),
        (div, span),
        (span, b),
    ] {
        assert!(dom.append_child(p, c));
    }
    assert!(dom.set_attribute(div, "style", parent_css).did_set);
    assert!(dom.set_attribute(span, "style", span_css).did_set);
    let viewport = Size::new(320., 200.);
    elidex_style::resolve_styles(&mut dom, &[], viewport);
    elidex_layout::layout_tree(&mut dom, viewport, &db);
    (dom, if nested { span } else { a }, span)
}

#[test]
fn adjacent_nodes_keep_measured_runs() {
    let (dom, key, span) = split_text_case(
        "い",
        "う",
        "width:16px",
        "font-family:Kana;font-size:10px",
        true,
    );
    let flow = dom.world().get::<&InlineFlow>(key).unwrap();
    let runs = &flow.fragments[0].lines[0].runs;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].text(), Some("い"));
    assert_eq!(runs[1].text(), Some("う"));
    assert!((runs[1].inline_start() - runs[0].inline_start() - 8.).abs() < 0.01);
    let rect = dom.world().get::<&elidex_plugin::LayoutBox>(span).unwrap();
    assert!((rect.content.size.width - 16.).abs() < 0.01);
}

#[test]
fn normal_parent_can_wrap_before_unbreakable_child() {
    for ws in ["nowrap", "pre"] {
        let (dom, key, _) = split_text_case(
            "A ",
            "BB",
            "width:10px;font-family:serif;font-size:10px",
            &format!("white-space:{ws}"),
            false,
        );
        let flow = dom.world().get::<&InlineFlow>(key).unwrap();
        let lines = &flow.fragments[0].lines;
        assert_eq!(lines.len(), 2, "{ws}");
        assert_eq!(lines[1].runs[0].text(), Some("BB"));
    }
}

#[test]
fn negative_run_moves_pen_back_but_orders_rect_edges() {
    let (dom, key, span) = split_text_case(
        "あ",
        "いあ",
        "font-family:Kana;font-size:10px",
        "letter-spacing:-16px",
        false,
    );
    let flow = dom.world().get::<&InlineFlow>(key).unwrap();
    let runs = &flow.fragments[0].lines[0].runs;
    let rect = dom.world().get::<&elidex_plugin::LayoutBox>(span).unwrap();
    assert!((rect.content.size.width - 2.).abs() < 0.01);
    assert!((rect.content.origin.x - runs[1].inline_start() + 2.).abs() < 0.01);
    let (other, other_key, _) = split_text_case(
        "いあ",
        "あ",
        "font-family:Kana;font-size:10px;letter-spacing:-16px",
        "letter-spacing:normal",
        false,
    );
    let flow = other.world().get::<&InlineFlow>(other_key).unwrap();
    let runs = &flow.fragments[0].lines[0].runs;
    assert!((runs[1].inline_start() - runs[0].inline_start() + 2.).abs() < 0.01);
}
