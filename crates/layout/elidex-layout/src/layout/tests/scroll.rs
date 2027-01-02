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
        assert_eq!(range.scroll_size().height, expected, "{css}");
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
        assert_eq!(state(&p, outer).scroll_size().height, area);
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
        let width = state(&p, area).scroll_size().width;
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
        assert_eq!(state(&p, area).scroll_size(), Size::new(400., 500.));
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
    assert_eq!(state(&p, area).scroll_size().height, 500.);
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
            state(&p, area).scroll_size(),
            Size::new(width, height),
            "{overflow}"
        );
        if overflow == "auto" {
            assert_eq!(state(&p, inner).scroll_size(), Size::new(400., 500.));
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

#[test]
fn a_transform_can_bring_an_offscreen_box_back_into_view() {
    for (parent, child, expected) in [
        ("", "", 0.),
        ("", "transform:translateX(150px)", 2100.),
        ("transform:translateX(150px)", "", 2100.),
    ] {
        let mut p = Page::new();
        let ancestor = p.add(p.body, parent);
        p.add(
            ancestor,
            &format!(
                "position:absolute;top:2000px;left:-100px;width:20px;\
                 height:100px;background:red;{child}"
            ),
        );
        p.layout();
        assert_eq!(
            screen_content_extent(&p.dom).height,
            expected,
            "{parent} / {child}"
        );
    }
}

#[test]
fn a_short_last_column_does_not_hide_the_first_fragments_bottom() {
    let mut p = Page::new();
    let columns = p.add(
        p.body,
        "columns:2;column-fill:auto;column-gap:0;width:200px;height:100px",
    );
    let item = p.add(columns, "position:relative;top:200px");
    for height in [50, 50, 20] {
        p.add(item, &format!("width:0;height:{height}px"));
    }
    p.layout();
    let bottoms: Vec<_> = p
        .dom
        .fragment_tree()
        .fragments_for(item)
        .map(|f| f.border_box().bottom())
        .collect();
    assert_eq!(bottoms, [300., 220.]);
    assert_eq!(screen_content_extent(&p.dom).height, 300.);
}

#[test]
fn direct_floats_and_grid_item_margins_reach_the_end_padding() {
    for (display, css) in [
        ("block", "float:left;width:10px;height:300px"),
        ("grid", "height:250px;margin-bottom:50px"),
    ] {
        let mut p = Page::new();
        let area = p.add(
            p.body,
            &format!("display:{display};height:100px;overflow:auto;padding-bottom:10px"),
        );
        p.add(area, css);
        p.layout();
        assert_eq!(state(&p, area).scroll_size().height, 310., "{display}");
    }
}

fn line_fonts() -> FontDatabase {
    FontDatabase::from_fixtures(
        &[include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../text/elidex-shaping/tests/fixtures/latin.ttf"
        ))],
        "A ",
    )
}

#[test]
fn a_line_counts_preserved_spaces_along_its_inline_axis() {
    let fonts = line_fonts();
    // latin.ttf advances both A and space by 0.5em horizontally and 1em vertically.
    for (mode, ws, expected) in [
        ("horizontal-tb", "normal", 40.),
        ("horizontal-tb", "pre", 60.),
        ("vertical-lr", "normal", 80.),
        ("vertical-lr", "pre", 120.),
    ] {
        let mut p = Page::new();
        let area = p.add(
            p.body,
            &format!(
                "writing-mode:{mode};white-space:{ws};width:10px;height:10px;\
                 overflow:auto;font:20px/20px serif"
            ),
        );
        let text = p.dom.create_text_ownerless_fixture("AAAA  ");
        assert!(p.dom.append_child(area, text));
        p.resolve_styles();
        layout_tree(&mut p.dom, Size::new(800., 600.), &fonts);
        let size = state(&p, area).scroll_size();
        let inline = if mode == "horizontal-tb" {
            size.width
        } else {
            size.height
        };
        assert!(approx_eq(inline, expected), "{mode} {ws} {size:?}");
    }
}

#[test]
fn a_clipped_axis_has_no_range_or_offset() {
    use elidex_plugin::Vector;
    for (overflow, width, height) in [("clip scroll", 100., 500.), ("scroll clip", 400., 100.)] {
        let mut p = Page::new();
        let area = p.add(
            p.body,
            &format!("width:100px;height:100px;overflow:{overflow}"),
        );
        p.add(area, "width:400px;height:500px");
        p.layout();
        assert_eq!(
            state(&p, area).scroll_size(),
            Size::new(width, height),
            "{overflow}"
        );
        assert!(elidex_ecs::scroll_to(
            &mut p.dom,
            area,
            Vector::new(500., 500.)
        ));
        assert_eq!(
            state(&p, area).scroll_offset,
            Vector::new(width - 100., height - 100.),
            "{overflow}"
        );
    }
}

#[test]
fn a_transform_on_the_scroll_container_does_not_move_its_contents_relative_to_it() {
    for nested in [false, true] {
        for (child, height) in [("", 100.), ("transform:translateX(150px)", 2100.)] {
            let mut p = Page::new();
            let outer = p.add(p.body, "position:relative;overflow:auto;width:100px;height:100px;transform:translateX(1px)");
            let area = if nested {
                p.add(
                    outer,
                    "position:relative;overflow:auto;width:100px;height:100px",
                )
            } else {
                outer
            };
            p.add(
                area,
                &format!(
                    "position:absolute;top:2000px;left:-100px;width:20px;height:100px;{child}"
                ),
            );
            p.layout();
            assert_eq!(
                state(&p, area).scroll_size().height,
                height,
                "{nested} {child}"
            );
        }
    }
}

// Known defect: #11-line-end-space-in-align-justify-decoration. The span
// still includes one collapsed trailing space. Its end should be 40px.
#[test]
fn a_span_still_extends_past_the_trimmed_line() {
    let mut p = Page::new();
    let area = p.add(
        p.body,
        "width:40px;height:20px;overflow:auto;font:20px/20px serif",
    );
    let span = p
        .dom
        .create_element_ownerless_fixture("span", Attributes::default());
    assert!(p.dom.append_child(area, span));
    let text = p.dom.create_text_ownerless_fixture("AAAA  ");
    assert!(p.dom.append_child(span, text));
    p.resolve_styles();
    layout_tree(&mut p.dom, Size::new(800., 600.), &line_fonts());
    let start = get_layout(&p.dom, area).content.origin.x;
    let flow = [span, text]
        .into_iter()
        .find_map(|node| p.dom.output::<elidex_ecs::InlineFlow>(node))
        .unwrap();
    assert_eq!(flow.fragments[0].lines[0].inline_end - start, 40.);
    assert_eq!(get_layout(&p.dom, span).border_box().right() - start, 50.);
    assert_eq!(state(&p, area).scroll_size().width, 50.);
}

#[test]
fn an_unreachable_line_does_not_extend_the_other_axis() {
    let fonts = line_fonts();
    for (left, top, expected) in [
        (-100, 2000, Size::new(100., 100.)),
        (2000, -100, Size::new(100., 100.)),
        (-5, 2000, Size::new(100., 2020.)),
        (2000, -5, Size::new(2020., 100.)),
    ] {
        let mut p = Page::new();
        let area = p.add(
            p.body,
            "position:relative;overflow:auto;width:100px;height:100px",
        );
        let child = p.add(
            area,
            &format!("position:absolute;left:{left}px;top:{top}px;width:20px;height:20px;font:20px/20px serif"),
        );
        let text = p.dom.create_text_ownerless_fixture("A");
        assert!(p.dom.append_child(child, text));
        p.resolve_styles();
        layout_tree(&mut p.dom, Size::new(800., 600.), &fonts);
        assert_eq!(state(&p, area).scroll_size(), expected, "{left} {top}");
    }
}
