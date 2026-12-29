//! Atomic inline-level boxes on a line, from markup to boxes and paint: each takes the
//! width of its own margin box (CSS 2 §10.3.2, §10.3.9, §10.3.10).

use super::{build_pipeline_interactive, PipelineResult};
use elidex_plugin::{Point, Rect};
use elidex_render::DisplayItem;

/// The default family `serif` has no font on the Linux CI, and text without a font is not painted.
const BASE: &str = "* { font-family: Arial, Liberation Sans, DejaVu Sans, Noto Sans } \
    body, p { margin: 0 } p { width: 400px } \
    span { display: inline-block; height: 10px }";

fn page(html: &str, css: &str) -> PipelineResult {
    build_pipeline_interactive(html, &format!("{BASE} {css}"))
}

#[track_caller]
fn rect(p: &PipelineResult, name: &str) -> Rect {
    let entity = p.dom.find_by_id(p.document, name).expect("an element");
    p.dom
        .screen_geometry()
        .expect("a completed layout")
        .union_border_boxes(entity)
        .expect("a box")
}

/// Where the painted text run of `glyphs` glyphs starts.
#[track_caller]
fn text_start(p: &PipelineResult, glyphs: usize) -> Point {
    let starts: Vec<Point> = p
        .display_list
        .ungrouped_items()
        .filter_map(|item| match item {
            DisplayItem::Text { glyphs: run, .. } if run.len() == glyphs => Some(run[0].position),
            _ => None,
        })
        .collect();
    assert_eq!(starts.len(), 1, "one run of {glyphs} glyphs: {starts:?}");
    starts[0]
}

#[track_caller]
fn assert_near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 0.01, "{actual}, not {expected}");
}

#[test]
fn a_control_stays_between_the_words_around_it() {
    for control in [
        "<button id='b'>x</button>",
        "<input id='b'>",
        "<input id='b' type='checkbox'>",
        "<select id='b'><option>x</option></select>",
        "<span id='b' style='width: 30px'></span>",
    ] {
        let p = page(&format!("<p>AA{control}CCC</p>"), "#b { margin: 0 }");
        let (before, after) = (text_start(&p, 2), text_start(&p, 3));
        assert_eq!(after.y, before.y, "{control}: one line");
        let control = rect(&p, "b");
        assert!(before.x < control.origin.x);
        assert_near(after.x, control.right());
    }
}

#[test]
fn boxes_with_a_set_width_follow_each_other() {
    let p = page(
        "<p><span id='a'></span><span id='b'></span><span id='c'></span></p>",
        "#a { width: 30px; margin: 0 7px 0 5px } #b { width: 25% } #c { width: 20px }",
    );
    assert_eq!(rect(&p, "a"), Rect::new(5., 0., 30., 10.));
    assert_eq!(rect(&p, "b"), Rect::new(42., 0., 100., 10.));
    assert_eq!(rect(&p, "c"), Rect::new(142., 0., 20., 10.));
}

#[test]
fn auto_margins_of_an_inline_level_box_are_zero() {
    let p = page(
        "<p><span id='a'></span><span id='b'></span></p><p id='block'></p>",
        "span { width: 30px; margin: 0 auto } #b { direction: rtl } \
         #block { width: 30px; height: 10px; margin: 0 auto }",
    );
    assert_eq!(rect(&p, "a").origin.x, 0.);
    assert_eq!(rect(&p, "b").origin.x, 30.);
    // A block-level box is still centred.
    let body = p.viewport.width;
    assert_eq!(rect(&p, "block").origin.x, (body - 30.) / 2.);
}

#[test]
fn a_box_that_does_not_fit_goes_to_the_next_line() {
    let p = page(
        "<p><span id='a'></span><span id='b'></span><span id='c'></span></p>",
        "p { width: 100px } span { width: 40px }",
    );
    let [a, b, c] = ["a", "b", "c"].map(|name| rect(&p, name).origin);
    assert_eq!((a, b), (Point::new(0., 0.), Point::new(40., 0.)));
    assert_eq!(c.x, 0.);
    assert!(c.y >= 10.);
}

#[test]
fn boxes_follow_each_other_down_a_vertical_line() {
    let p = page(
        "<p><span id='a'></span><span id='b'></span></p>",
        "p { writing-mode: vertical-lr; height: 300px } span { width: 10px; height: 30px }",
    );
    assert_eq!(rect(&p, "a"), Rect::new(0., 0., 10., 30.));
    assert_eq!(rect(&p, "b"), Rect::new(0., 30., 10., 30.));
}

#[test]
fn closed_select_paints_only_its_selected_label() {
    use elidex_plugin::CssColor;
    let mut p = page(
        "<select id=control><option id='a'>Choice</option><option id='b'>Other</option></select>",
        "select { color: rgb(200,0,1); font-size: 20px } option { color: rgb(1,2,200) }",
    );
    let geometry = p.dom.screen_geometry().unwrap();
    for id in ["a", "b"] {
        let option = p.dom.find_by_id(p.document, id).unwrap();
        assert!(geometry.union_border_boxes(option).is_none(), "{id}");
    }
    let text: Vec<_> = p
        .display_list
        .ungrouped_items()
        .filter_map(|item| match item {
            DisplayItem::Text { color, glyphs, .. } => Some((*color, glyphs.len())),
            _ => None,
        })
        .collect();
    let control = CssColor::new(200, 0, 1, 255);
    // The control draws its label and the drop-down arrow in its own color.
    assert_eq!(text, [(control, 6), (control, 1)]);

    let select = p.dom.find_by_id(p.document, "control").unwrap();
    let hit = elidex_layout::hit_test(&p.dom, rect(&p, "control").center()).unwrap();
    assert_eq!(hit.entity, select);
    let items = elidex_layout::rendered_text_items(&mut p.dom, select).unwrap();
    for label in ["Choice", "Other"] {
        assert!(items.contains(&elidex_layout::RenderedTextItem::Text(label.into())));
    }
}

#[test]
fn closed_select_excludes_descendants_from_item_and_positioned_layout() {
    for display in ["block", "flex", "grid"] {
        let p = page(
            "<select size=1><optgroup id=g><option id=a>A</option><option selected id=b>BB</option></optgroup></select>",
            &format!("select {{ display: {display} }} option {{ display: block; color: blue }} #a {{ position: absolute; z-index: 2 }}"),
        );
        let geometry = p.dom.screen_geometry().unwrap();
        for id in ["g", "a", "b"] {
            let child = p.dom.find_by_id(p.document, id).unwrap();
            assert!(
                geometry.union_border_boxes(child).is_none(),
                "{display} {id}"
            );
        }
        text_start(&p, 2);
        assert!(!p.display_list.ungrouped_items().any(|item| matches!(
            item, DisplayItem::Text { color, .. } if *color == elidex_plugin::CssColor::BLUE
        )));
    }
}

#[test]
fn closed_select_stops_exposing_previous_list_box_items() {
    for attr in ["multiple", "size"] {
        let mut p = page(
            &format!("<select id=s {attr}=3><option id=o>Choice</option></select>"),
            "select { display: flex; height: 32px } option { display: block; color: blue; height: 2000px }",
        );
        let select = p.dom.find_by_id(p.document, "s").unwrap();
        let option = p.dom.find_by_id(p.document, "o").unwrap();
        let has_bounds = |p: &PipelineResult| {
            let update = elidex_a11y::build_tree_update(&p.dom, p.document, None);
            let id = elidex_a11y::entity_to_node_id(option);
            let (_, node) = update
                .nodes
                .iter()
                .find(|(key, _)| *key == id)
                .expect("option stays in the accessibility tree");
            node.bounds().is_some()
        };
        assert!(has_bounds(&p));
        let before = elidex_layout::screen_content_extent(&p.dom);
        let mut point = rect(&p, "o").center();
        point.y = rect(&p, "o").origin.y + 5.0;
        assert_eq!(
            elidex_layout::hit_test(&p.dom, point).unwrap().entity,
            option
        );
        p.dom.remove_attribute(select, attr);
        elidex_layout::layout_tree(&mut p.dom, p.viewport, &p.font_db);
        assert!(!has_bounds(&p));
        assert!(p
            .dom
            .screen_geometry()
            .unwrap()
            .union_border_boxes(option)
            .is_none());
        assert!(elidex_layout::screen_content_extent(&p.dom).height < before.height);
        let list = elidex_render::build_display_list(&p.dom, &p.font_db);
        assert!(!list.ungrouped_items().any(|item| matches!(
            item, DisplayItem::Text { color, .. } if *color == elidex_plugin::CssColor::BLUE
        )));
        assert!(elidex_layout::hit_test(&p.dom, point).is_none_or(|hit| hit.entity != option));
    }
}

#[test]
fn list_item_body_matches_the_parent_edge_but_justify_ends_at_its_own_start() {
    let p = page(
        "<!doctype html><ul><li>AA</li><li id=i>BBB</li></ul>",
        "ul { padding:0; margin:0 } li { direction:rtl; width:400px; list-style-type:none }
         #i { text-align:inherit }",
    );
    assert!(text_start(&p, 2).x < 50.);
    assert!(text_start(&p, 3).x > 300.);
    // A word gap gives justification a chance to spread the last line.
    let justified = page(
        "<!doctype html><ul><li>CC CC</li></ul>",
        "ul { padding:0; margin:0; text-align:justify }
         li { direction:rtl; width:400px; list-style-type:none }",
    );
    let mut count = 0;
    for item in justified.display_list.ungrouped_items() {
        if let DisplayItem::Text { glyphs, .. } = item {
            count += glyphs.len();
            assert!(glyphs.iter().all(|g| g.position.x > 300.));
        }
    }
    assert!(count >= 4);
}
