//! A replaced element with `display: inline` is an atomic inline (CSS Display 3 §A,
//! *atomic inline*): one box on its line, sized as a replaced box (CSS 2 §10.3.2, §10.6.2)
//! and painted once.
//! The items stay at the line's top until baseline alignment (`#11-inline-baseline-alignment`).

use super::pipeline::build_paged_pipeline;
use super::{build_pipeline_interactive, re_render, PipelineResult};
use elidex_ecs::{Entity, ImageData};
use elidex_plugin::{EdgeSizes, PageGeometry, Point, Rect, Size};
use elidex_render::{DisplayItem, DisplayList};

/// The default family `serif` has no font on the Linux CI, and text without a font is not painted.
const BASE: &str = "* { font-family: Arial, Liberation Sans, DejaVu Sans, Noto Sans } \
    body, p { margin: 0 } p { width: 400px } iframe { border: 0 }";

fn node(p: &PipelineResult, name: &str) -> Entity {
    p.dom.find_by_id(p.document, name).expect("an element")
}

/// The page, with a decoded picture of `size` on each image named in `pictures`.
fn page(html: &str, css: &str, pictures: &[(&str, u32, u32)]) -> PipelineResult {
    let mut p = build_pipeline_interactive(html, &format!("{BASE} {css}"));
    for &(name, width, height) in pictures {
        let image = node(&p, name);
        let pixels = vec![255; usize::try_from(width * height * 4).unwrap()];
        let picture = ImageData {
            pixels: pixels.into(),
            width,
            height,
        };
        p.dom.set_image_fixture(image, Some(picture));
    }
    re_render(&mut p);
    p
}

fn rect_of(p: &PipelineResult, name: &str) -> Option<Rect> {
    p.dom
        .screen_geometry()
        .expect("a completed layout")
        .union_border_boxes(node(p, name))
}

#[track_caller]
fn rect(p: &PipelineResult, name: &str) -> Rect {
    rect_of(p, name).expect("a box")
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

/// The areas pictures are painted into.
fn pictures(list: &DisplayList) -> Vec<Rect> {
    list.ungrouped_items()
        .filter_map(|item| match item {
            DisplayItem::Image { painting_area, .. } => Some(*painting_area),
            _ => None,
        })
        .collect()
}

#[track_caller]
fn assert_near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 0.01, "{actual}, not {expected}");
}

/// The element `name` sits between the runs `AA` and `CCC` on one line, at its top.
#[track_caller]
fn assert_between_the_words(p: &PipelineResult, name: &str, line_top: f32) {
    let (before, after) = (text_start(p, 2), text_start(p, 3));
    assert_eq!(after.y, before.y, "{name}: one line");
    let found = rect(p, name);
    assert!(before.x < found.origin.x, "{name}: {found:?} after AA");
    assert_near(after.x, found.right());
    assert_eq!(found.origin.y, line_top, "{name}: at the line's top");
}

#[test]
fn an_image_stays_between_the_words_around_it() {
    let p = page(
        "<p>AA<img id='i' width='20' height='10'>CCC</p>",
        "",
        &[("i", 40, 20)],
    );
    assert_between_the_words(&p, "i", 0.);
    let image = rect(&p, "i");
    assert_eq!(image.size, Size::new(20., 10.));
    assert_eq!(pictures(&p.display_list), vec![image]);
    let hit = elidex_layout::hit_test(&p.dom, image.center()).expect("a hit");
    assert_eq!(hit.target.entity(), node(&p, "i"));
}

#[test]
fn an_image_is_sized_by_attributes_by_css_and_by_its_ratio() {
    for (attributes, css, size) in [
        ("", "", Size::new(40., 20.)),
        ("width='20' height='5'", "", Size::new(20., 5.)),
        (
            "width='20' height='5'",
            "#i { width: 30px; height: 12px }",
            Size::new(30., 12.),
        ),
        ("width='20'", "", Size::new(20., 10.)),
        ("", "#i { height: 10px }", Size::new(20., 10.)),
    ] {
        let p = page(
            &format!("<p><img id='i' {attributes}></p>"),
            css,
            &[("i", 40, 20)],
        );
        assert_eq!(
            rect(&p, "i"),
            Rect::from_origin_size(Point::ZERO, size),
            "{attributes} {css}"
        );
    }
}

#[test]
fn an_image_that_does_not_fit_goes_to_the_next_line() {
    let p = page(
        "<p><img id='a'><img id='b'><img id='c'></p>",
        "p { width: 100px }",
        &[("a", 40, 10), ("b", 40, 10), ("c", 40, 10)],
    );
    let [a, b, c] = ["a", "b", "c"].map(|name| rect(&p, name).origin);
    assert_eq!((a, b), (Point::new(0., 0.), Point::new(40., 0.)));
    assert_eq!(c.x, 0.);
    assert!(c.y >= 10., "{c:?}");
}

#[test]
fn an_image_in_a_span_a_link_and_a_table_cell() {
    for html in [
        "<p>AA<span><img id='i'></span>CCC</p>",
        "<p>AA<a href='#x'><img id='i'></a>CCC</p>",
        "<table><tr><td>AA<img id='i'>CCC</td></tr></table>",
    ] {
        let p = page(
            html,
            "table, td { border-spacing: 0; padding: 0 }",
            &[("i", 20, 10)],
        );
        let line_top = rect(&p, "i").origin.y;
        assert_between_the_words(&p, "i", line_top);
        assert_eq!(rect(&p, "i").size, Size::new(20., 10.), "{html}");
        assert_eq!(pictures(&p.display_list), vec![rect(&p, "i")], "{html}");
    }
}

#[test]
fn a_relatively_positioned_image_moves_from_its_place_on_the_line() {
    let html = "<p>AA<img id='i'>CCC</p>";
    let control = page(html, "", &[("i", 20, 10)]);
    let p = page(
        html,
        "#i { position: relative; left: 3px; top: 5px }",
        &[("i", 20, 10)],
    );
    let (placed, moved) = (rect(&control, "i"), rect(&p, "i"));
    assert_eq!(
        moved,
        Rect::new(placed.origin.x + 3., placed.origin.y + 5., 20., 10.)
    );
    // The words keep the place the image leaves.
    assert_eq!(text_start(&p, 3), text_start(&control, 3));
    assert_eq!(pictures(&p.display_list), vec![moved]);
}

#[test]
fn images_follow_each_other_down_a_vertical_line() {
    let p = page(
        "<p><img id='a'><img id='b'></p>",
        "p { writing-mode: vertical-lr; height: 300px }",
        &[("a", 10, 30), ("b", 10, 30)],
    );
    assert_eq!(rect(&p, "a"), Rect::new(0., 0., 10., 30.));
    assert_eq!(rect(&p, "b"), Rect::new(0., 30., 10., 30.));
}

/// The value of a script expression, as a string.
fn read(p: &mut PipelineResult, expression: &str) -> String {
    let script =
        format!("document.documentElement.setAttribute('data-answer', String({expression}))");
    let result = p.eval_script(&script);
    assert!(result.error.is_none(), "{expression}: {:?}", result.error);
    let root = p.dom.query_by_tag("html")[0];
    p.dom
        .get_attribute(root, "data-answer")
        .expect("an answer")
        .to_scalar()
        .into_owned()
}

/// A script reads the image's box: the resolved `width` of a replaced element is its used
/// width (CSSOM §9, `resolved_value_for_element`).
#[test]
fn a_script_reads_the_used_width_of_an_inline_image() {
    let mut p = page("<p>AA<img id='i'>CCC</p>", "", &[("i", 20, 10)]);
    let width = read(
        &mut p,
        "getComputedStyle(document.getElementById('i')).width",
    );
    assert_eq!(width, "20px");
}

#[test]
fn a_printed_inline_image_is_painted_in_its_place() {
    let mut p = page("<p>AA<img id='i'>CCC</p>", "", &[("i", 20, 10)]);
    let on_screen = rect(&p, "i");
    let device = PageGeometry {
        sheet: Size::new(400., 300.),
        margins: EdgeSizes::uniform(0.),
    };
    let sheets = p.print_sheets();
    let (printed, _) = build_paged_pipeline(&mut p.dom, &sheets, &p.font_db, device, p.engine_mode);
    assert_eq!(printed.pages.len(), 1);
    assert_eq!(pictures(&printed.pages[0]), vec![on_screen]);
}

#[test]
fn an_iframe_stays_between_the_words_with_its_page() {
    let p = page(
        "<p>AA<iframe id='f'></iframe>CCC</p>",
        "p { width: 600px }",
        &[],
    );
    let frame = node(&p, "f");
    let id = p.dom.iframe_navigable(frame).expect("a connected frame");
    assert_between_the_words(&p, "f", 0.);
    let found = rect(&p, "f");
    assert_eq!(found.size, Size::new(300., 150.));
    let lists: Vec<Rect> = p
        .display_list
        .ungrouped_items()
        .filter_map(|item| match item {
            DisplayItem::Frame {
                navigable, clip, ..
            } if *navigable == id => Some(*clip),
            _ => None,
        })
        .collect();
    assert_eq!(lists, vec![found]);
}

#[test]
fn a_drawn_canvas_stays_between_the_words_with_its_bitmap() {
    let mut p = page(
        "<p>AA<canvas id='c' width='20' height='10'></canvas>CCC</p>",
        "",
        &[],
    );
    read(
        &mut p,
        "document.getElementById('c').getContext('2d').fillRect(0, 0, 20, 10)",
    );
    p.sync_dirty_canvases();
    re_render(&mut p);
    assert_between_the_words(&p, "c", 0.);
    let canvas = rect(&p, "c");
    assert_eq!(canvas.size, Size::new(20., 10.));
    assert_eq!(pictures(&p.display_list), vec![canvas]);
}

#[test]
fn a_form_control_set_to_display_inline_stays_between_the_words() {
    let p = page(
        "<p>AA<input id='b' style='display: inline; width: 30px; margin: 0'>CCC</p>",
        "",
        &[],
    );
    assert_between_the_words(&p, "b", 0.);
}

/// Unchanged by the atomic inline: an image without a picture has no box
/// (`#11-img-alt-text-rendering`).
#[test]
fn an_image_without_a_picture_has_no_box() {
    let p = page(
        "<p>AA<img id='i' alt='x' width='20' height='10'>CCC</p>",
        "",
        &[],
    );
    assert_eq!(rect_of(&p, "i"), None);
    assert!(pictures(&p.display_list).is_empty());
}

#[test]
fn layout_metrics_distinguish_atomic_and_ordinary_inlines() {
    let mut p = page(
        "<p><input id='i'><img id='m'><span id='s'>text</span></p>",
        "input,img,span { display:inline; border:3px solid; padding:0; width:30px; height:20px; box-sizing:content-box }",
        &[("m", 30, 20)],
    );
    assert_eq!(
        super::render_constructs_effects::read(&mut p,
            "['i','m','s'].map(id=>{let e=document.getElementById(id);return [e.clientLeft,e.clientTop,e.clientWidth,e.clientHeight].join(',')}).join('|')"),
        "3,3,30,20|3,3,30,20|0,0,0,0"
    );
}

#[test]
fn layout_metrics_use_computed_row_borders() {
    let mut p = page(
        "<table><tr id='r'><td>x</td></tr></table>",
        "table { border-collapse:collapse } tr { border:4px solid }",
        &[],
    );
    assert_eq!(super::render_constructs_effects::read(&mut p,
        "[document.getElementById('r').clientTop,document.getElementById('r').clientLeft].join(',')"), "4,4");
}

#[test]
fn layout_metrics_find_a_boxless_body_and_round_to_positive_zero() {
    let mut p = page(
        "<div id='d'><div id='a'></div></div>",
        "body { display:contents } #d { position:relative } #a { position:absolute; left:-0.25px; width:10px; height:10px }",
        &[],
    );
    assert_eq!(super::render_constructs_effects::read(&mut p,
        "[document.getElementById('d').offsetParent===document.body,1/document.getElementById('a').offsetLeft].join(',')"), "true,Infinity");
}

#[test]
fn layout_metrics_distinguish_wrapped_lines_and_boxless_elements() {
    let mut p = page(
        "<p><span id='w'>a<br>b</span><span id='b'></span><span id='c'>contents</span><span id='n'>none</span></p>",
        "span { border:2px solid } #b { display:inline-block; width:25px; height:12px } #c { display:contents } #n { display:none }",
        &[],
    );
    assert!(rect(&p, "w").size.height > 0.);
    assert_eq!(super::render_constructs_effects::read(&mut p,
        "['w','b','c','n'].map(id=>{let e=document.getElementById(id);return [e.clientLeft,e.clientTop,e.clientWidth,e.clientHeight].join(',')}).join('|')"),
        "0,0,0,0|2,2,25,12|0,0,0,0|0,0,0,0");
    super::render_constructs_effects::eval(
        &mut p,
        "document.getElementById('w').style.display='inline-block'",
    );
    re_render(&mut p);
    assert_eq!(
        super::render_constructs_effects::read(&mut p, "document.getElementById('w').clientLeft"),
        "2"
    );
}

#[test]
fn bounding_rect_of_multiline_and_transformed_elements() {
    let mut p = page(
        "<div id=p><span id=x>one<br>two</span><div id=y></div></div>",
        "#p{transform:scale(2);transform-origin:0 0;line-height:20px}#y{width:10.25px;height:10px}",
        &[],
    );
    assert_eq!(
        read(
            &mut p,
            "document.getElementById('y').getBoundingClientRect().width"
        ),
        "20.5"
    );
    assert_eq!(
        read(
            &mut p,
            "document.getElementById('x').getBoundingClientRect().height>40"
        ),
        "true"
    );
}

#[test]
fn bounding_rect_uses_the_css_boxes_available_for_svg_and_tables() {
    let svg = "<svg><rect id='r' x='10' width='30' height='20'/></svg>";
    for (css, expected) in [
        ("", "0"),
        ("svg,rect{display:block;width:30px;height:20px}", "30"),
    ] {
        let mut p = page(svg, css, &[]);
        assert_eq!(
            read(
                &mut p,
                "document.getElementById('r').getBoundingClientRect().width"
            ),
            expected
        );
    }
    let mut p = page(
        "<table id='t'><caption id='c'>title</caption><tr><td>body</td></tr></table>",
        "table{border-spacing:0}caption{height:25px}td{height:40px}",
        &[],
    );
    assert_eq!(
        read(
            &mut p,
            "document.getElementById('t').getBoundingClientRect().height>=65"
        ),
        "true"
    );
    assert_eq!(
        read(
            &mut p,
            "document.getElementById('c').getBoundingClientRect().height"
        ),
        "25"
    );
}

#[test]
fn large_translation_preserves_bounding_rect_sizes() {
    let mut p = page(
        "<div id=d></div><div id=p><span id=x>a<br>long</span></div><div><span id=y>a<br>long</span></div>",
        "#d,#p{transform:matrix(1,0,0,1,1e20,0)}#d{width:10px;height:10px}",
        &[],
    );
    assert_eq!(
        read(
            &mut p,
            "document.getElementById('d').getBoundingClientRect().width"
        ),
        "10"
    );
    assert_eq!(read(&mut p, "((w)=>w('x')===w('y') && w('y')>0)(id=>document.getElementById(id).getBoundingClientRect().width)"),"true");
}

#[test]
fn large_vertical_translation_preserves_multiline_height() {
    let mut p = page(
        "<div id=p><span id=x>a<br>a</span></div><div><span id=y>a<br>a</span></div>",
        "div{line-height:20px}#p{transform:matrix(1,0,0,1,0,1e20)}",
        &[],
    );
    assert_eq!(read(&mut p,"((h)=>h('x')===h('y') && h('y')>20)(id=>document.getElementById(id).getBoundingClientRect().height)"),"true");
}
