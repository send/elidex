use super::column_flex_cross::Page;
use super::*;
use elidex_ecs::ScrollState;
use std::fmt::Write as _;

#[test]
fn a_negative_flex_margin_does_not_shrink_the_border_overflow() {
    let mut p = Page::new();
    let row = p.add(p.body, "display:flex;height:100px");
    let item = p.add(
        row,
        "width:20px;height:100px;border-bottom:200px solid;margin-bottom:-200px",
    );
    p.resolve_styles();
    layout_tree(&mut p.dom, Size::new(100., 100.), &FontDatabase::new());
    assert_eq!(get_layout(&p.dom, item).border_box().bottom(), 300.);
    assert_eq!(screen_content_extent(&p.dom).height, 300.);
}

fn state(p: &Page, node: Entity) -> ScrollState {
    (*p.dom.world().get::<&ScrollState>(node).unwrap()).clone()
}

#[test]
fn only_direct_flow_gets_end_padding() {
    for (css, grandchild, expected) in [
        ("height:300px", false, 310.),
        (
            "position:absolute;top:0;width:10px;height:300px",
            false,
            300.,
        ),
        ("height:20px", true, 300.),
        ("height:0", true, 300.),
    ] {
        let mut p = Page::new();
        let area = p.add(
            p.body,
            "position:relative;height:100px;padding-bottom:10px;overflow:auto",
        );
        let child = p.add(area, css);
        if grandchild {
            p.add(child, "height:300px");
        }
        p.layout();
        let range = state(&p, area);
        assert_eq!(range.scroll_size.height, expected, "{css}");
        assert_eq!(range.client_size.height, 110.);
        assert_eq!(screen_content_extent(&p.dom).height, 110.);
    }
}

#[test]
fn only_the_containing_scrollport_gets_positioned_overflow() {
    for (position, owner, page, area) in [
        ("absolute", "static", 5000., 100.),
        ("absolute", "relative", 100., 5000.),
        ("fixed", "relative", 100., 100.),
    ] {
        let mut p = Page::new();
        let outer = p.add(
            p.body,
            &format!("height:100px;overflow:auto;position:{owner}"),
        );
        p.add(
            outer,
            &format!("position:{position};top:0;width:10px;height:5000px"),
        );
        p.layout();
        assert_eq!(
            screen_content_extent(&p.dom).height,
            page,
            "{position} {owner}"
        );
        assert_eq!(state(&p, outer).scroll_size.height, area);
    }
}

#[test]
fn a_scroll_survives_only_uninterrupted_layout_and_ownership() {
    use elidex_ecs::{scroll_offset, scroll_to, ScrollRevision};
    use elidex_plugin::Vector;
    let mut p = Page::new();
    let area = p.add(p.body, "height:100px;overflow:hidden");
    p.add(area, "height:5000px");
    p.layout();
    let revision = |p: &Page| {
        p.dom
            .world()
            .get::<&ScrollRevision>(p.dom.document_root().unwrap())
            .unwrap()
            .0
    };
    assert!(scroll_to(&mut p.dom, area, Vector::new(0., 6000.)));
    let v = revision(&p);
    assert!(!scroll_to(&mut p.dom, area, Vector::new(0., 7000.)));
    assert_eq!(revision(&p), v);
    assert!(p.dom.remove_child(p.body, area));
    assert_eq!(scroll_offset(&p.dom, area).y, 0.);
    assert!(!scroll_to(&mut p.dom, area, Vector::new(0., 1.)));
    assert!(p.dom.append_child(p.body, area));
    p.layout();
    assert_eq!(state(&p, area).scroll_offset.y, 4900.);
    p.rules.push_str(".e2{height:150px}");
    p.layout();
    assert_eq!(state(&p, area).scroll_offset.y, 50.);
    assert_eq!(revision(&p), v + 1);
    p.rules.push_str(".e1{display:none}");
    p.layout();
    assert!(!p.dom.world().satisfies::<&ScrollState>(area));
    p.rules.push_str(".e1{display:block}");
    p.layout();
    assert_eq!(state(&p, area).scroll_offset.y, 0.);
    assert!(p.dom.remove_child(p.body, area));
    p.layout();
    assert!(!p.dom.world().satisfies::<&ScrollState>(area));
}

#[test]
fn a_direct_line_contributes_after_alignment_and_translation() {
    let mut widths = Vec::new();
    for (left, align) in [(0, "left"), (-500, "left"), (0, "right")] {
        let mut p = Page::new();
        let area = p.add(
            p.body,
            &format!(
                "text-align:{align};margin-left:{left}px;width:10px;white-space:pre;overflow:auto;font-size:20px"
            ),
        );
        let text = p.dom.create_text_ownerless_fixture("123123123");
        assert!(p.dom.append_child(area, text));
        p.resolve_styles();
        let fonts = FontDatabase::from_fixture(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../core/elidex-render/tests/fixtures/digits.ttf"
        )));
        layout_tree(&mut p.dom, Size::new(800., 600.), &fonts);
        let width = state(&p, area).scroll_size.width;
        assert!(width > 10.);
        widths.push(width);
    }
    assert!(widths.iter().all(|w| approx_eq(widths[0], *w)));
}

#[test]
fn a_document_change_forgets_the_offset_before_layout() {
    let mut p = Page::new();
    let area = p.add(p.body, "height:100px;overflow:auto");
    p.add(area, "height:300px");
    p.layout();
    let doc = p.dom.document_root().unwrap();
    let other = p.dom.create_document_node();
    assert!(elidex_ecs::scroll_to(
        &mut p.dom,
        area,
        elidex_plugin::Vector::new(0., 50.)
    ));
    assert!(p.dom.adopt(area, other));
    assert!(!p.dom.world().satisfies::<&ScrollState>(area));
    assert!(p.dom.adopt(area, doc));
    assert!(p.dom.append_child(p.body, area));
    p.layout();
    assert_eq!(state(&p, area).scroll_offset.y, 0.);
}

#[test]
fn printing_does_not_reconcile_element_offsets() {
    let mut p = Page::new();
    let area = p.add(p.body, "height:100px;overflow:auto");
    p.add(area, "height:300px");
    p.layout();
    assert!(elidex_ecs::scroll_to(
        &mut p.dom,
        area,
        elidex_plugin::Vector::new(0., 50.)
    ));
    let before = state(&p, area);
    let pages = super::fragmentation::make_page_ctx(400., 400.);
    assert!(!layout_paged(&mut p.dom, &pages, &FontDatabase::new()).is_empty());
    assert_eq!(state(&p, area), before);
}

#[test]
fn wheel_availability_depends_on_visibility_and_axis() {
    for (css, expected) in [
        ("overflow:auto", [true, true]),
        ("overflow:hidden", [false, false]),
        ("overflow:auto;visibility:hidden", [false, false]),
        ("overflow-x:hidden;overflow-y:scroll", [false, true]),
        ("overflow-x:auto;overflow-y:hidden", [true, false]),
    ] {
        let mut p = Page::new();
        let area = p.add(p.body, &format!("width:100px;height:100px;{css}"));
        p.add(area, "width:400px;height:500px");
        p.layout();
        let doc = p.dom.document_root().unwrap();
        assert_eq!(
            p.dom.world().get::<&ScreenContentExtent>(doc).unwrap().1,
            expected,
            "{css}"
        );
        assert_eq!(state(&p, area).scroll_size, Size::new(400., 500.));
    }
}

#[test]
fn the_viewport_source_has_no_second_scrollport() {
    for (root, body, retained) in [
        ("visible", "visible", false),
        ("visible", "auto", false),
        ("hidden", "visible", false),
        ("hidden", "auto", true),
    ] {
        let mut p = Page::new();
        let document = p.dom.document_root().unwrap();
        let html = p
            .dom
            .create_element_ownerless_fixture("html", Attributes::default());
        assert!(p.dom.append_child(document, html));
        assert!(p.dom.append_child(html, p.body));
        write!(
            p.rules,
            "html{{display:block;overflow:{root}}}body{{height:100px;overflow:{body}}}"
        )
        .unwrap();
        p.add(p.body, "height:300px");
        p.layout();
        assert!(!p.dom.world().satisfies::<&ScrollState>(html));
        assert_eq!(
            p.dom.world().satisfies::<&ScrollState>(p.body),
            retained,
            "{root} {body}"
        );
    }
}

#[test]
fn unassigning_a_slot_retires_the_scrollport() {
    let mut p = Page::new();
    let host = p.add(p.body, "");
    let area = p.add(host, "height:100px;overflow:auto");
    p.add(area, "height:500px");
    let root = p
        .dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let slot = p
        .dom
        .create_element_ownerless_fixture("slot", Attributes::default());
    assert!(p.dom.append_child(root, slot));
    p.layout();
    assert_eq!(state(&p, area).scroll_size.height, 500.);
    p.dom.set_attribute(area, "slot", "other");
    p.layout();
    assert!(!p.dom.world().satisfies::<&ScrollState>(area));
}

#[test]
fn a_table_can_hide_overflow_but_its_rows_cannot_scroll() {
    for (overflow, scrolls) in [("auto", false), ("scroll", false), ("hidden", true)] {
        let mut p = Page::new();
        let table = p.add(p.body, &format!("display:table;overflow:{overflow}"));
        let row = p.add(table, "display:table-row;overflow:hidden");
        let cell = p.add(row, "display:table-cell;width:20px;height:20px");
        let span = p.add(cell, "display:inline;overflow:auto");
        let text = p.dom.create_text_ownerless_fixture("a");
        p.dom.append_child(span, text);
        p.layout();
        assert_eq!(
            p.dom.world().satisfies::<&ScrollState>(table),
            scrolls,
            "{overflow}"
        );
        for node in [row, span] {
            assert!(!p.dom.world().satisfies::<&ScrollState>(node));
        }
    }
}

#[test]
fn only_visible_axes_propagate_through_a_child() {
    for (overflow, width, height) in [
        ("auto", 100., 100.),
        ("clip visible", 100., 500.),
        ("visible clip", 400., 100.),
    ] {
        let mut p = Page::new();
        let area = p.add(p.body, "width:100px;height:100px;overflow:auto");
        let inner = p.add(area, &format!("width:80px;height:80px;overflow:{overflow}"));
        p.add(inner, "width:400px;height:500px");
        p.layout();
        assert_eq!(
            state(&p, area).scroll_size,
            Size::new(width, height),
            "{overflow}"
        );
        if overflow == "auto" {
            assert_eq!(state(&p, inner).scroll_size, Size::new(400., 500.));
        } else {
            assert!(!p.dom.world().satisfies::<&ScrollState>(inner));
        }
    }
}

#[test]
fn losing_the_root_retires_detached_scrollports() {
    let mut p = Page::new();
    let area = p.add(p.body, "height:100px;overflow:auto");
    p.add(area, "height:500px");
    p.layout();
    assert!(p.dom.remove_child(p.body, area));
    let doc = p.dom.document_root().unwrap();
    assert!(p.dom.destroy_entity(doc));
    assert!(p.dom.world().satisfies::<&ScrollState>(area));
    layout_tree(&mut p.dom, Size::new(100., 100.), &FontDatabase::new());
    assert!(!p.dom.world().satisfies::<&ScrollState>(area));
}

#[test]
fn a_box_that_stops_scrolling_loses_its_state() {
    for change in [
        ".e1{overflow:visible}",
        ".e1{display:contents}",
        "body{display:none}",
    ] {
        let mut p = Page::new();
        let area = p.add(p.body, "height:100px;overflow:auto");
        p.add(area, "height:500px");
        p.layout();
        assert!(p.dom.world().satisfies::<&ScrollState>(area));
        p.rules.push_str(change);
        p.layout();
        assert!(!p.dom.world().satisfies::<&ScrollState>(area), "{change}");
    }
}
