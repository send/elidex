//! The `auto` size of a float with margins, borders and padding (CSS 2 §10.3.5): the available
//! size is that of the containing block less the edges, and they are taken once.

use super::column_flex_cross::Page;
use super::*;
use std::fmt::Write as _;

const BLOCK_40: &str = "width:40px;height:20px";

/// The border box of a float with the declarations `css` that holds a 40px wide block, from the
/// content start of its container.
fn float(container: &str, css: &str) -> [f32; 4] {
    let mut page = Page::new();
    let container = page.add(page.body, container);
    let float = page.add(container, &format!("float:left;{css}"));
    page.add(float, BLOCK_40);
    page.layout();
    let start = get_layout(&page.dom, container).content.origin;
    let border = get_layout(&page.dom, float).border_box();
    let (x, y) = (border.origin.x - start.x, border.origin.y - start.y);
    [x, y, border.size.width, border.size.height]
}

#[track_caller]
fn check(cases: &[(&str, &str, [f32; 4])]) {
    let mut wrong = String::new();
    for (container, css, want) in cases {
        let got = float(container, css);
        if got.iter().zip(want).any(|(a, b)| (a - b).abs() > 0.01) {
            write!(
                wrong,
                "\n  {css:?} in {container:?}: got {got:?}, want {want:?}"
            )
            .unwrap();
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn the_edges_of_a_float_do_not_narrow_its_content() {
    check(&[
        ("", "", [0., 0., 40., 20.]),
        ("", "margin-right:10px", [0., 0., 40., 20.]),
        ("", "margin-left:10px", [10., 0., 40., 20.]),
        ("", "margin:0 -10px", [-10., 0., 40., 20.]),
        ("", "padding:0 5px", [0., 0., 50., 20.]),
        (
            "",
            "border-left:3px solid;border-right:4px solid",
            [0., 0., 47., 20.],
        ),
        ("width:200px", "padding:0 5%", [0., 0., 60., 20.]),
        (
            "",
            "box-sizing:border-box;padding:0 5px;min-width:60px",
            [0., 0., 60., 20.],
        ),
        ("", "padding:0 5px;max-width:30px", [0., 0., 40., 20.]),
        (
            "",
            "width:50px;padding:0 5px;margin-left:10px",
            [10., 0., 60., 20.],
        ),
        (
            "",
            "box-sizing:border-box;width:50px;padding:0 5px",
            [0., 0., 50., 20.],
        ),
    ]);
}

#[test]
fn the_edges_of_a_float_on_a_vertical_inline_axis() {
    const VERTICAL: &str = "writing-mode:vertical-rl;width:300px;height:200px";
    let mut page = Page::new();
    let container = page.add(page.body, VERTICAL);
    let float = page.add(
        container,
        "writing-mode:vertical-rl;float:left;padding:5px 0",
    );
    page.add(float, "writing-mode:vertical-rl;width:20px;height:40px");
    page.layout();
    let content = get_layout(&page.dom, float).content.size;
    assert_eq!(content, Size::new(20., 40.));
}

/// Two floats of 40px and a margin between them are on one line in 90px.
#[test]
fn a_margin_between_floats_leaves_both_their_width() {
    let mut page = Page::new();
    let container = page.add(page.body, "width:90px");
    let floats = ["margin-right:10px", ""].map(|css| {
        let float = page.add(container, &format!("float:left;{css}"));
        page.add(float, BLOCK_40);
        float
    });
    page.layout();
    let boxes = floats.map(|float| get_layout(&page.dom, float).content);
    let found = boxes.map(|b| [b.origin.x, b.origin.y, b.size.width]);
    assert_eq!(found, [[0., 0., 40.], [50., 0., 40.]]);
}
