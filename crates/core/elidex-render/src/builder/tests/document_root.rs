//! Paint and print start from the Document root and from nothing else.

use super::*;
use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{ComputedStyle, CssColor, Dimension, Display, LayoutBox};

const PAGE: CssColor = CssColor::new(0, 0, 255, 255);
const UNRENDERED: CssColor = CssColor::new(255, 0, 0, 255);

fn give_box(dom: &mut EcsDom, e: Entity, color: CssColor, height: f32) {
    let style = ComputedStyle {
        display: Display::Block,
        height: Dimension::Length(height.into()),
        background_color: color,
        ..Default::default()
    };
    dom.world_mut().insert_one(e, style).unwrap();
    let layout_box = LayoutBox {
        content: Rect::new(0.0, 0.0, 50.0, height),
        ..Default::default()
    };
    assert!(dom.put_output(e, layout_box, elidex_ecs::Placement::Definitive));
}

fn unrendered(dom: &mut EcsDom) {
    for e in dom.create_unrendered_trees_fixture() {
        give_box(dom, e, UNRENDERED, 20.0);
    }
}

fn page(dom: &mut EcsDom, height: f32) {
    let document = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(document, div));
    give_box(dom, div, PAGE, height);
}

fn paints(list: &DisplayList, wanted: CssColor) -> bool {
    list.iter()
        .any(|item| matches!(item, DisplayItem::SolidRect { color, .. } if *color == wanted))
}

#[test]
fn only_the_document_root_is_painted() {
    let fonts = elidex_text::FontDatabase::new();
    for rendered in [true, false] {
        let mut dom = EcsDom::new();
        unrendered(&mut dom);
        if rendered {
            page(&mut dom, 20.0);
        }
        let fragment = elidex_layout::PageFragment {
            layout_box: LayoutBox::default(),
            page_number: 1,
            matched_selectors: Vec::new(),
            is_blank: false,
        };
        let pages = elidex_style::page::fixture(400.0, 600.0, 0.0, "");
        let printed = build_paged_display_lists(&dom, &fonts, &[fragment], &pages);
        assert_eq!(printed.page_count(), 1);
        for list in [&build_display_list(&dom, &fonts), &printed.pages[0]] {
            assert_eq!(paints(list, PAGE), rendered);
            assert!(!paints(list, UNRENDERED), "{rendered}");
        }
    }
}

/// The page counts of `layout_paged` and of the print entry, for a World that `build` fills
/// after the trees that are not rendered.
fn printed_pages(build: impl Fn(&mut EcsDom)) -> (usize, usize) {
    let fonts = elidex_text::FontDatabase::new();
    let pages = elidex_style::page::fixture(400.0, 100.0, 0.0, "");
    let world = || {
        let mut dom = EcsDom::new();
        unrendered(&mut dom);
        build(&mut dom);
        dom
    };
    let printed = build_paged_display_lists_interleaved(&mut world(), &fonts, &pages);
    assert!(!printed.pages.iter().any(|list| paints(list, UNRENDERED)));
    let laid_out = elidex_layout::layout_paged(&mut world(), &pages, &fonts);
    (laid_out.len(), printed.page_count())
}

#[test]
fn only_a_document_root_with_a_child_is_printed() {
    assert_eq!(printed_pages(|_| ()), (0, 0), "no Document");
    let empty = |dom: &mut EcsDom| {
        dom.create_document_root();
    };
    assert_eq!(printed_pages(empty), (0, 0), "no children");
    let comment = |dom: &mut EcsDom| {
        let document = dom.create_document_root();
        let comment = dom.create_comment_ownerless_fixture("c");
        assert!(dom.append_child(document, comment));
    };
    assert_eq!(printed_pages(comment), (1, 1), "a comment only");
    let three = |dom: &mut EcsDom| {
        page(dom, 80.0);
        let document = dom.document_root().unwrap();
        for _ in 0..2 {
            let div = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(document, div));
            give_box(dom, div, PAGE, 80.0);
        }
    };
    assert_eq!(printed_pages(three), (3, 3), "three pages");
}
