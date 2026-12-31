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
    text_start_in_group(p, glyphs, &[])
}

#[track_caller]
fn text_start_in_group(p: &PipelineResult, glyphs: usize, expected: &[f32]) -> Point {
    let starts: Vec<Point> = p
        .display_list
        .grouped_items()
        .filter_map(|(item, groups)| {
            if expected.is_empty() || matches!(item, DisplayItem::Text { .. }) {
                assert_eq!(groups, expected);
            }
            match item {
                DisplayItem::Text { glyphs: run, .. } if run.len() == glyphs => {
                    Some(run[0].position)
                }
                _ => None,
            }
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
    assert_eq!(hit.target.entity(), select);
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
            elidex_layout::hit_test(&p.dom, point)
                .unwrap()
                .target
                .entity(),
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
        assert!(
            elidex_layout::hit_test(&p.dom, point).is_none_or(|hit| hit.target.entity() != option)
        );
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

// CSS Flexbox 1 §4 and CSS Grid 2 §6. Compare two container sizes so the
// expected displacement does not depend on the selected font's metrics.
#[test]
fn direct_text_alignment() {
    for display in ["flex", "flex; flex-direction:column", "grid"] {
        for (alignment, factor) in [("start", 0.), ("center", 0.5), ("end", 1.)] {
            let start = |width: u32, height: u32| {
                let p = page(
                    "<div>Text</div>",
                    &format!(
                        "div {{ display: {display}; width: {width}px; height: {height}px;
                         align-items: {alignment}; justify-content: {alignment}; justify-items: {alignment} }}"
                    ),
                );
                text_start(&p, 4)
            };
            let small = start(200, 60);
            let large = start(300, 100);
            assert_near(large.x - small.x, 100.0 * factor);
            assert_near(large.y - small.y, 40.0 * factor);
        }
    }
}

#[test]
fn direct_text_gaps_count_boundaries_before_filtering() {
    for display in ["flex", "grid"] {
        for stacking in ["", "opacity: 0.8"] {
            for (separator, gaps) in [
                ("<!-- ignored -->", 0.),
                ("<i style='display:none'></i>", 1.),
                ("<i style='position:absolute'></i>", 1.),
                ("<i style='position:relative;width:20px'></i>", 2.),
            ] {
                let measure = |gap| {
                    let p = page(&format!("<div id='box'>A{separator}BB</div>"),
                        &format!("div {{ display: {display}; grid-auto-flow: column; justify-content: start; column-gap: {gap}px; {stacking} }}"));
                    let box_id = p.dom.find_by_id(p.document, "box").unwrap();
                    let key = p.dom.children(box_id)[0];
                    assert!(p
                        .dom
                        .screen_geometry()
                        .unwrap()
                        .union_border_boxes(key)
                        .is_none());
                    let expected: &[f32] = if stacking.is_empty() { &[] } else { &[0.8] };
                    let x = text_start_in_group(&p, 2, expected).x;
                    assert!(x > text_start_in_group(&p, 1, expected).x);
                    x
                };
                assert_near(measure(10) - measure(0), gaps * 10.);
            }
        }
    }
}

#[test]
fn direct_text_and_neighbor_share_grid_page_and_row_offset() {
    use super::pipeline::build_paged_pipeline;
    use elidex_plugin::{EdgeSizes, PageGeometry, Size};
    let mut p = page(
        "<div>A<b>BB</b>CCC<b>DDDD</b></div>",
        "div { display:grid; grid-template-columns:100px 100px; grid-auto-rows:50px; row-gap:10px }
         div,b { font-size:16px; line-height:24px; font-weight:normal }
         b:first-of-type { break-after: page; height:50px }",
    );
    let device = PageGeometry {
        sheet: Size::new(300., 90.),
        margins: EdgeSizes::uniform(0.),
    };
    let sheets = p.print_sheets();
    let (printed, _) = build_paged_pipeline(&mut p.dom, &sheets, &p.font_db, device, p.engine_mode);
    assert!(printed.pages.len() >= 2);
    let mut runs = [const { Vec::new() }; 4];
    for (index, list) in printed.pages.iter().enumerate() {
        for item in list.ungrouped_items() {
            if let DisplayItem::Text { glyphs, .. } = item {
                runs[glyphs.len() - 1].push((index, glyphs[0].position));
            }
        }
    }
    for pair in runs.as_chunks::<2>().0 {
        assert!(!pair[0].is_empty(), "{runs:?}");
        assert_eq!(pair[0].len(), pair[1].len());
        for ((a, text), (b, neighbor)) in pair[0].iter().zip(&pair[1]) {
            assert_eq!(a, b);
            assert_near(neighbor.y, text.y);
            assert_near(neighbor.x - text.x, 100.);
        }
    }
}

#[test]
fn direct_text_starts_at_the_same_baseline_as_an_element() {
    // Paint currently places glyphs at line top + ascent without half-leading
    // (InlineFlowLine::block_size). Compare against the equivalent element
    // item with the same font rather than inferring layout from two fonts.
    for display in ["flex", "grid"] {
        let measure = |small: &str| {
            let p = page(&format!("<div>{small}<b>BB</b></div>"),&format!(
                "div {{ display:{display}; grid-auto-flow:column; align-items:baseline; font-size:16px }}
                 b {{ font-size:32px; font-weight:normal }}"));
            text_start(&p, 1).y - text_start(&p, 2).y
        };
        let expected = measure("<strong style='font-weight:normal'>A</strong>");
        assert_near(measure("A"), expected);
    }
}

#[test]
fn direct_text_order_and_writing_direction() {
    for (css, reversed, vertical) in [
        ("", false, false),
        ("flex-direction:row-reverse", true, false),
        ("direction:rtl", true, false),
        ("writing-mode:vertical-rl", false, true),
    ] {
        let p = page(
            "<div>A<span id='before'></span>BB<span id='after'></span></div>",
            &format!(
                "div {{display:flex;gap:10px;width:300px;height:300px;{css}}}
            span {{width:20px;height:20px}} #before {{order:-1}} #after {{order:1}}"
            ),
        );
        let along = |pt: Point| if vertical { pt.y } else { pt.x };
        let positions = [
            along(rect(&p, "before").center()),
            along(text_start(&p, 1)),
            along(text_start(&p, 2)),
            along(rect(&p, "after").center()),
        ];
        assert!(
            positions
                .windows(2)
                .all(|w| if reversed { w[0] > w[1] } else { w[0] < w[1] }),
            "{css}: {positions:?}"
        );
    }
}

#[test]
fn direct_text_wrapping_uses_the_whole_sequence_in_one_cell() {
    for display in ["flex", "grid"] {
        let measure = |content: &str| {
            let p=page(&format!("<div id='box'>{content}<span id='next'></span></div>"),
                &format!("div {{display:{display};width:70px;grid-template-columns:50px 20px;line-height:24px}}
                span {{width:20px;flex:none}}"));
            (rect(&p, "box").size.height, rect(&p, "next").origin.x)
        };
        let single = measure("word word word");
        assert!(single.0 >= 48.);
        assert_near(single.1, 50.);
        assert_eq!(measure(" <!-- -->word <!-- -->word word"), single);
    }
}

#[test]
fn direct_text_form_feed_takes_a_slot_but_preformatted_spaces_do_not() {
    for display in ["flex", "grid"] {
        for (text, gaps) in [("\x0c", 2.), (" \t\r\n", 1.)] {
            let measure = |gap| {
                let p = page(
                    &format!("<div><span></span>{text}<span id='end'></span></div>"),
                    &format!("div {{ display:{display}; grid-auto-flow:column; justify-content:start; white-space:pre; column-gap:{gap}px }} span {{width:20px}}"),
                );
                rect(&p, "end").origin.x
            };
            assert_near(measure(10) - measure(0), 10. * gaps);
        }
    }
}

#[test]
fn direct_text_link_size_and_hit_area() {
    let mut unpadded = None;
    for display in [
        "inline-flex",
        "inline-grid",
        "flex;float:left",
        "grid;float:left",
    ] {
        let measure = |padding: f32| {
            let p = page(
                "<p>A<a href='#' id='link'>Text</a>BB</p>",
                &format!("a {{display:{display}; padding:{padding}px; line-height:24px}}"),
            );
            let link = rect(&p, "link");
            assert_near(link.size.height, 24. + 2. * padding);
            assert_near(text_start(&p, 4).x, link.origin.x + padding);
            let hit = elidex_layout::hit_test(&p.dom, link.center()).unwrap();
            assert_eq!(
                hit.target.entity(),
                p.dom.find_by_id(p.document, "link").unwrap()
            );
            if display.starts_with("inline") {
                assert!(text_start(&p, 1).x < link.origin.x);
                assert!(text_start(&p, 2).x >= link.origin.x + link.size.width - 0.01);
            }
            link.size.width
        };
        let width = measure(0.);
        assert!(width > 0.);
        assert_near(width, *unpadded.get_or_insert(width));
        let padded = measure(4.);
        // The float width still uses max_content_width (intrinsic plan §8).
        if display.starts_with("inline") {
            assert_near(padded - width, 8.);
        }
    }
}

#[test]
fn direct_text_vertical_column_reserves_all_wrapped_lines() {
    let p = page(
        "<div id='box'>A A A A A A A A A A<i id='next'></i></div>",
        "div { display:flex; writing-mode:vertical-lr; flex-direction:column;
               width:300px; height:50px; line-height:24px; align-items:stretch }
         i { width:20px }",
    );
    let used = rect(&p, "next").origin.x - rect(&p, "box").origin.x;
    assert!(used >= 48., "reserved {used}px");
}

#[test]
fn direct_text_wraps_as_an_item() {
    for (wrap, y) in [("nowrap", 0.), ("wrap", 24.)] {
        let p=page("<div id='box'>A<i id='next'></i></div>",
            &format!("div {{display:flex;width:80px;line-height:24px;flex-wrap:{wrap}}} i {{flex:none;width:80px;height:10px}}"));
        assert_near(rect(&p, "next").origin.y - rect(&p, "box").origin.y, y);
    }
}

#[test]
fn direct_text_keeps_its_paint_layer_among_overlapping_boxes() {
    for display in ["flex", "grid"] {
        for float in ["none", "left"] {
            for (stacking, expected) in [("", "RTR"), ("opacity:0.8", "RRT")] {
                let p = page("<div><i></i>A<i></i></div>", &format!(
                    "div {{display:{display};grid-auto-flow:column;justify-content:start;{stacking}}}
                    i {{width:30px;height:20px;background:red;float:{float}}}
                    i:first-child {{margin-right:-10px}} i:last-child {{margin-left:-10px}}"));
                let order: String = p
                    .display_list
                    .grouped_items()
                    .filter_map(|(item, _)| match item {
                        DisplayItem::SolidRect { color, .. }
                            if *color == elidex_plugin::CssColor::RED =>
                        {
                            Some('R')
                        }
                        DisplayItem::Text { .. } => Some('T'),
                        _ => None,
                    })
                    .collect();
                assert_eq!(order, expected, "{display} {float} {stacking}");
            }
        }
    }
}

#[test]
fn direct_text_inherits_the_contents_ancestors_font() {
    for display in ["flex", "grid"] {
        let measure = |css: &str| {
            let p=page("<div><b>AAAA</b><i id='next'></i></div>", &format!(
                "div {{display:{display};grid-auto-flow:column;justify-content:start;font-size:12px}} b {{display:contents;font-weight:normal}} i {{width:10px}} {css}"));
            rect(&p, "next").origin.x - text_start(&p, 4).x
        };
        let big = measure("b {font-size:32px}");
        assert!(big > measure(""));
        assert_near(big, measure("div {font-size:32px}"));
    }
}

#[test]
fn direct_text_inherits_collapse_without_leaving_a_gap() {
    let position = |content: &str, visibility: &str| {
        let p=page(&format!("<div>{content}<i id='next'></i></div>"),
        &format!("div {{display:flex;visibility:{visibility};gap:18px;font-size:20px}} i {{visibility:visible;width:30px;height:20px}}"));
        rect(&p, "next").origin.x
    };
    let wrapped = position("<span>ABC</span>", "collapse");
    assert_near(wrapped, position("", "collapse"));
    assert_near(position("ABC", "collapse"), wrapped);
    assert!(position("ABC", "hidden") > wrapped + 18.);
}

// CSS 2 §9.5. The two first lines intersect the float. The third touches its bottom.
#[test]
fn float_beside_lines_releases_the_width_at_the_bottom_edge() {
    let p = page(
        "<div id='box'><i></i>A<br>BB<br>CCC</div>",
        "#box { width:100px; font-size:12px; line-height:16px } i { float:left; width:30px; height:32px }",
    );
    let x = rect(&p, "box").origin.x;
    for (glyphs, dx) in [(1, 30.0), (2, 30.0), (3, 0.0)] {
        assert_near(text_start(&p, glyphs).x, x + dx);
    }
}

#[test]
fn float_beside_lines_leaves_room_for_an_indivisible_box_below() {
    let p = page(
        "<div id='box'><i></i><span id='atom'></span></div>",
        "#box { width:100px; font-size:12px; line-height:16px } i { float:left; width:30px; height:32px } #atom { width:80px; height:16px; vertical-align:top }",
    );
    let parent = rect(&p, "box");
    let atom = rect(&p, "atom");
    assert_near(atom.origin.x, parent.origin.x);
    assert_near(atom.origin.y, parent.origin.y + 32.0);
    assert_near(parent.size.height, 48.0);
}

#[test]
fn float_beside_lines_keeps_the_containing_block_as_percentage_basis() {
    let p = page(
        "<div id='box'><i></i><span id='atom'></span></div>",
        "#box { width:100px } i { float:left; width:30px; height:32px } #atom { width:50% }",
    );
    let atom = rect(&p, "atom");
    assert_near(atom.size.width, 50.0);
    assert_near(atom.origin.x, rect(&p, "box").origin.x + 30.0);
}

#[test]
fn float_beside_lines_hits_individual_inline_fragments() {
    let p = page("<div><i id='f'></i><em id='e'>A<br>BB<br>CCC</em></div>",
        "div { width:100px; font-size:12px; line-height:16px } i { float:left; width:30px; height:32px } em {font-style:normal}");
    let id = |name| p.dom.find_by_id(p.document, name).unwrap();
    let hit = |x, y| {
        elidex_layout::hit_test(&p.dom, Point::new(x, y))
            .unwrap()
            .target
            .entity()
    };
    let lines = p.dom.inline_rects(id("e"), None).unwrap();
    assert_eq!(lines.len(), 3);
    assert_eq!(hit(5., 8.), id("f"));
    assert_eq!(hit(31., 8.), id("e"));
    assert_eq!(hit(5., 40.), id("e"));
}

#[test]
fn float_beside_lines_moves_the_frame_once_and_isolates_a_new_context() {
    for (extra, x) in [("", 30.), ("display:flow-root", 10.)] {
        let p=page("<div><i></i><section>AA</section></div>",
            &format!("div {{width:100px}} i {{float:left;width:30px;height:32px}} section {{margin-left:10px;{extra}}}"));
        assert_near(text_start(&p, 2).x, x);
    }
}

#[test]
fn float_beside_lines_drops_a_box_wider_than_the_parent_only_once() {
    let p = page(
        "<div><i></i><span id='atom'></span></div>",
        "div {width:100px} i {float:left;width:30px;height:32px} span {width:110px;height:16px}",
    );
    assert_eq!(rect(&p, "atom").origin, Point::new(0., 32.));
}

#[test]
fn float_beside_lines_centers_a_short_prefix_after_a_tall_suffix_wraps() {
    let p=page("<div><header></header><i></i><section><span id='a'></span><span id='b'></span></section></div>",
        "div {width:100px;text-align:center} header {height:20px} section {margin-top:-20px} i {float:left;width:40px;height:32px} span {width:40px;height:16px} #b {height:32px}");
    assert_near(rect(&p, "a").origin.x, 30.);
    assert_near(rect(&p, "b").origin.y, 16.);
}

#[test]
fn float_beside_lines_uses_line_left_coordinates_for_start_and_end() {
    for (direction, alignment, expected) in [
        ("ltr", "start", 30.),
        ("rtl", "end", 30.),
        ("rtl", "start", 60.),
        ("ltr", "end", 60.),
        ("rtl", "center", 45.),
    ] {
        let p = page(
            "<div><i></i><b></b><span id='atom'></span></div>",
            &format!(
                "div {{width:100px;direction:{direction};text-align:{alignment}}}
            i {{float:left;width:30px;height:32px}} b {{float:right;width:20px;height:32px}}
            span {{width:20px;height:16px}}"
            ),
        );
        assert_near(rect(&p, "atom").origin.x, expected);
    }
}

#[test]
fn float_beside_lines_keeps_all_short_boxes_before_the_tall_suffix() {
    let p=page("<div><header></header><i></i><section><span id='a'></span><span id='b'></span><span id='c'></span></section></div>",
        "div {width:100px} header {height:20px} section {margin-top:-20px} i {float:left;width:70px;height:32px} span {width:30px;height:16px} #c {height:32px}");
    assert_eq!(rect(&p, "b").origin, Point::new(30., 0.));
    assert_eq!(rect(&p, "c").origin, Point::new(70., 16.));
}

#[test]
fn float_beside_lines_long_distinct_words_keep_the_final_line() {
    use std::fmt::Write;
    let mut words = String::new();
    for n in 0..400 {
        write!(words, "{n:09} ").unwrap();
    }
    let measure = |float: &str, width: usize| {
        let p=page(&format!("<div><i></i><section id='words'>{words}</section></div>"),
        &format!("div {{width:{width}px;font-family:monospace;font-size:16px;line-height:20px}} i {{float:left;width:40px;{float}}}"));
        rect(&p, "words").size.height
    };
    let plain = measure("display:none", 960);
    assert_near(measure("height:2000px", 1000), plain);
    assert_near(measure("height:20px;margin-top:-20px", 960), plain);
}

#[test]
fn float_beside_lines_matches_ordinary_wraps_above_a_distant_float() {
    for content in [
        "<span id='wide'></span><span id='end'></span>",
        "unbreakableword    <br><span id='end'></span>",
        "<b></b>A <br><br><span id='end'></span>",
    ] {
        let geometry = |display: &str| {
            let p=page(&format!("<div><header></header><i></i><section id='box'>{content}</section></div>"),
            &format!("div {{width:80px;font-size:16px;line-height:20px}} header {{height:500px}} section {{margin-top:-500px}} i {{display:{display};float:left;width:40px;height:20px}} span {{width:0;height:16px}} #wide {{width:120px}} b {{padding:2px}}"));
            (rect(&p, "box"), rect(&p, "end"))
        };
        assert_eq!(geometry("block"), geometry("none"), "{content}");
    }
}

#[test]
fn float_beside_lines_reports_the_same_end_in_a_normal_child() {
    // Fragment placement (including a 40px remainder) belongs to the
    // block break selector. Test only the end it gets from the line.
    for content in ["<span></span>", "<section><span></span></section>"] {
        let p = page(
            &format!("<div id='box'><i></i>{content}</div>"),
            "div {width:100px} i {float:left;width:30px;height:32px} span {width:80px;height:16px}",
        );
        assert_near(rect(&p, "box").size.height, 48.);
    }
}

#[test]
fn float_beside_lines_measures_only_the_available_width_from_the_first_word() {
    use std::fmt::Write;
    let mut words = String::new();
    for n in 0..40 {
        write!(words, "{n:09} ").unwrap();
    }
    let render = |width: usize, float: usize| {
        let p=page(&format!("<div><i></i><section id='box'>{words}</section></div>"),
            &format!("div {{width:{width}px;font-family:monospace,Arial,Liberation Sans,DejaVu Sans,Noto Sans;font-size:16px;line-height:20px}}
             i {{float:left;width:{float}px;height:200px}}"));
        let lengths: Vec<_> = p
            .display_list
            .ungrouped_items()
            .filter_map(|item| match item {
                DisplayItem::Text { glyphs, .. } => Some(glyphs.len()),
                _ => None,
            })
            .collect();
        assert!(lengths[0] > 80);
        (lengths, rect(&p, "box").size.height)
    };
    assert_eq!(render(3840, 2880), render(960, 0));
}

#[test]
fn float_beside_lines_includes_the_height_of_a_joined_atomic() {
    let p=page("<div><header></header><i></i><section><span id='small'></span><span id='tall'></span></section></div>",
        "div {width:100px} header {height:20px} section {margin-top:-20px;white-space:nowrap}
        i {float:left;width:70px;height:32px} span {width:25px;height:16px} #tall {height:32px}");
    assert_eq!(rect(&p, "small").origin, Point::new(0., 52.));
    assert_eq!(rect(&p, "tall").origin, Point::new(25., 52.));
}

#[test]
fn float_band_regression_break_height_moves_the_preceding_box() {
    for width in [80, 0] {
        let p=page("<div><header></header><i></i><section><span id='a'></span><br></section></div>",
            &format!("div {{width:100px}} header {{height:20px}} section {{margin-top:-20px}} i {{float:left;width:70px;height:32px}} span {{width:{width}px;height:16px}} br {{line-height:32px}}"));
        let expected = if width == 0 {
            Point::new(70., 0.)
        } else {
            Point::new(0., 52.)
        };
        assert_eq!(rect(&p, "a").origin, expected);
    }
}

#[test]
fn float_band_regression_removed_space_does_not_narrow_the_band() {
    let p=page("<div><header></header><i></i><section><span id='a'></span><b> </b></section></div>",
        "div {width:100px} header {height:20px} section {margin-top:-20px} i {float:left;width:70px;height:32px} span {width:80px;height:16px} b {line-height:32px}");
    assert_eq!(rect(&p, "a").origin, Point::ZERO);
}

#[test]
fn float_band_regression_fractional_origin_releases_the_float() {
    let p=page("<div><i></i><section><span id='a'></span></section></div>",
        "div {width:100px} i {float:left;width:30px;height:20.4px} section {padding-top:4.3px} span {width:80px;height:16px}");
    let a = rect(&p, "a");
    assert_near(a.origin.y, 20.4);
    assert_near(a.origin.x, 0.);
}

#[test]
fn float_band_regression_leading_space_only_counts_with_its_word() {
    for (width, x) in [(5, 70.), (80, 0.)] {
        let p=page("<div><header></header><i></i><section><span id='a'></span><b> a</b></section></div>",
            &format!("div {{width:100px;font-size:10px}} header {{height:20px}} section {{margin-top:-20px}} i {{float:left;width:70px;height:32px}} span {{width:{width}px;height:16px}} b {{line-height:32px}}"));
        assert_near(rect(&p, "a").origin.x, x);
    }
}

#[test]
fn text_indent_anonymous_flex_and_grid_items_and_forced_lines() {
    for display in ["flex", "grid"] {
        let p = page(
            "<div>Text</div>",
            &format!("div {{display:{display};text-indent:20px;width:200px}}"),
        );
        assert_near(text_start(&p, 4).x, 20.);
    }
    for (flags, first, second) in [
        ("", 20., 0.),
        ("each-line", 20., 20.),
        ("hanging", 0., 20.),
        ("hanging each-line", 0., 0.),
    ] {
        let p = page("<p>A<br>BB</p>", &format!("p {{text-indent: {flags} 5%}}"));
        assert_near(text_start(&p, 1).x, first);
        assert_near(text_start(&p, 2).x, second);
    }
}

#[test]
fn text_indent_button_clips_its_label_and_keeps_background_and_hit() {
    for amount in [0., -200.] {
        let p=page("<button id='b'>Text</button>",&format!("button {{width:100px; height:40px; padding:0; border:none; background:red; overflow:hidden; text-align:start; text-indent:{amount}px}}"));
        let button = rect(&p, "b");
        assert_eq!(
            elidex_layout::hit_test(&p.dom, button.center())
                .unwrap()
                .target
                .entity(),
            p.dom.find_by_id(p.document, "b").unwrap()
        );
        let mut clips = Vec::new();
        let (mut background, mut label) = (false, false);
        for (item, _) in p.display_list.grouped_items() {
            match item {
                DisplayItem::PushClip { rect, .. } => clips.push(*rect),
                DisplayItem::PopClip => {
                    clips.pop();
                }
                DisplayItem::SolidRect { color, .. } if *color == elidex_plugin::CssColor::RED => {
                    background = true;
                }
                DisplayItem::Text { glyphs, .. } if glyphs.len() == 4 => {
                    label = true;
                    let x = glyphs[0].position.x;
                    assert_near(x, button.origin.x + amount);
                    assert!(clips
                        .iter()
                        .any(|clip| clip.origin.x >= button.origin.x
                            && clip.right() <= button.right()));
                }
                _ => {}
            }
        }
        assert!(background && label);
    }
}

// Element.prototype exposes the bounding rectangle but not getClientRects.
// Exercise the registered DOM handler for the list and JS for the other metrics.
pub(crate) fn link_rects(p: &mut PipelineResult) -> Vec<[f64; 4]> {
    use elidex_script_session::{DomApiHandler, SessionCore};
    let link = p.dom.find_by_id(p.document, "link").unwrap();
    let elidex_plugin::JsValue::String(rows) = elidex_dom_api::GetClientRects
        .invoke(link, &[], &mut SessionCore::new(), &mut p.dom)
        .unwrap()
    else {
        panic!("expected encoded client rectangles")
    };
    rows.to_scalar()
        .lines()
        .map(|row| {
            row.split(',')
                .map(|n| n.parse::<f64>().unwrap())
                .collect::<Vec<_>>()
                .try_into()
                .unwrap()
        })
        .collect()
}

#[test]
fn the_first_retained_link_line_changes_after_a_script_edit() {
    let mut p = page(
        "<div><p><a id='link' href='#end'>\nA</a></p></div>",
        "div{width:220px;columns:2;column-gap:20px;height:20px;column-fill:auto} \
         p{width:auto;white-space:pre;line-height:20px;orphans:1;widows:1}",
    );
    let read = |p: &mut PipelineResult| {
        let rows = link_rects(p);
        let result = p.eval_script("var a=document.getElementById('link');a.setAttribute('data-observed',String(a.offsetLeft));");
        assert!(result.error.is_none(), "{:?}", result.error);
        let owner = p.dom.find_by_id(p.document, "link").unwrap();
        let offset = p.dom.get_attribute(owner, "data-observed").unwrap();
        format!("{},{},{}", rows.len(), rows[0][0], offset.to_scalar())
    };
    // Main and C-3 include the leading zero-width fragment ("2,0,0").
    // C-1 intentionally does not mix it into the retained list.
    assert_eq!(read(&mut p), "1,120,120");
    let result = p.eval_script("document.getElementById('link').textContent='A\\nA'");
    assert!(result.error.is_none());
    super::re_render(&mut p);
    assert_eq!(read(&mut p), "2,0,0");
}

/// Repeat definitive layout before publishing a single screen pass. A fresh
/// layout_tree for each height would sweep the very key under test.
#[test]
fn same_pass_link_reflows_from_split_to_whole_and_back() {
    use elidex_layout::{dispatch_layout_child, hit_test, principal_flow, LayoutInput};
    use elidex_layout_block::{ItemContext, PercentageBasis, ScrollLimits, UsedAssignment};
    use elidex_plugin::{ComputedStyle, CssSize, Dimension, JsValue};
    use elidex_script_session::{DomApiHandler, SessionCore};

    let mut p = page(
        "<div id='cols'><p><a id='link' href='#end'>AAA\nAAA</a></p></div>",
        "div{width:220px;columns:2;column-gap:20px;height:20px;column-fill:auto} \
         p{width:auto;white-space:pre;line-height:20px;orphans:1;widows:1}",
    );
    let cols = p.dom.find_by_id(p.document, "cols").unwrap();
    let link = p.dom.find_by_id(p.document, "link").unwrap();
    let root = p.dom.get_parent(p.dom.get_parent(cols).unwrap()).unwrap();
    let containing = CssSize::definite(p.viewport.width, p.viewport.height);
    let fonts = p.font_db.clone();
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: PercentageBasis::from_size(containing, principal_flow(&p.dom)),
        item_context: ItemContext::default(),
        assigned: UsedAssignment::default(),
        containing,
        offset: Point::ZERO,
        font_db: &fonts,
        depth: 0,
        float_ctx: None,
        scroll_limits: ScrollLimits::default(),
        viewport: Some(p.viewport),
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        is_probe: false,
    };
    for split in [false, true] {
        p.dom.screen_layout_pass(|dom| {
            for &height in if split {
                &[20., 100., 20.][..]
            } else {
                &[20., 100.][..]
            } {
                dom.world().get::<&mut ComputedStyle>(cols).unwrap().height =
                    Dimension::Length(height);
                let _ = dispatch_layout_child(dom, root, &input);
                assert_eq!(dom.inline_rects(link, Some(0)).unwrap().len(), 2);
            }
        });
        let rows = link_rects(&mut p);
        assert_eq!(rows.len(), 2);
        let (x, y) = if split { (120., 0.) } else { (0., 20.) };
        assert_eq!([rows[1][0], rows[1][1]], [x, y]);
        for (point, expected) in [
            (Point::new(125., 10.), split),
            (Point::new(5., 30.), !split),
        ] {
            assert_eq!(
                hit_test(&p.dom, point).is_some_and(|hit| hit.target.entity() == link),
                expected
            );
        }
        let width = elidex_dom_api::GetOffsetWidth
            .invoke(link, &[], &mut SessionCore::new(), &mut p.dom)
            .unwrap();
        assert_eq!(width, JsValue::Number((x + rows[1][2]).round()));
    }
}
