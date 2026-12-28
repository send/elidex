//! A replaced element with a `display` that has an inner type. It has no formatting context of
//! its own (CSS Display 3 §2.2 gives one "assuming it is a non-replaced element"; CSS Tables 3
//! §2.1: with `table` or `inline-table` it behaves "according to [its] outer display type"), so
//! it has the size of the same image with `display: block`.

use super::column_flex_cross::Page;
use super::*;
use std::fmt::Write as _;

const DISPLAYS: [&str; 8] = [
    "display:table",
    "display:inline-table",
    "display:flex",
    "display:inline-flex",
    "display:grid",
    "display:inline-grid",
    "display:block;column-count:2",
    "display:inline-block;column-count:2",
];

/// The border box of an image of 60 by 30 with a border of 3, in `parent`, 600 wide.
fn border_box(parent: &str, css: &str) -> [f32; 2] {
    let mut page = Page::new();
    let around = page.add(page.body, "width:600px");
    let holder = page.add(around, parent);
    let image = page
        .dom
        .create_element_ownerless_fixture("img", Attributes::default());
    assert!(page.dom.append_child(holder, image));
    write!(page.rules, "img{{border:3px solid;{css}}}").unwrap();
    let pixels = elidex_ecs::ImageData {
        width: 60,
        height: 30,
        pixels: vec![0; 60 * 30 * 4].into(),
    };
    page.dom.set_image_fixture(image, Some(pixels));
    page.layout();
    let size = get_layout(&page.dom, image).border_box().size;
    [size.width, size.height]
}

/// Each parent and the size the image has in it with every `display`.
#[track_caller]
fn check(cases: &[(&str, [f32; 2])]) {
    let mut wrong = String::new();
    for &(parent, want) in cases {
        for css in ["display:block"].iter().chain(&DISPLAYS) {
            let got = border_box(parent, css);
            if got != want {
                write!(wrong, "\n  {css} in {parent}: got {got:?}, want {want:?}").unwrap();
            }
        }
    }
    assert!(wrong.is_empty(), "border boxes:{wrong}");
}

/// 60 by 30 and the border. A grid item with a natural size is not stretched by `normal` (CSS
/// Grid 2 §6.2), and the line of a flex container is as high as the image.
#[test]
fn a_replaced_element_has_its_natural_size_with_every_display() {
    check(&[
        ("display:block", [66., 36.]),
        ("display:inline-block", [66., 36.]),
        ("display:grid", [66., 36.]),
        ("display:inline-grid", [66., 36.]),
        ("display:flex", [66., 36.]),
        ("display:inline-flex", [66., 36.]),
        (
            "display:flex;flex-direction:column;align-items:flex-start",
            [66., 36.],
        ),
    ]);
}

/// Stretched, the image fills its area (CSS Grid 2 §6.2), and the other axis follows the ratio
/// of 2 to 1: 594 by 297 and 188 by 94 inside the border.
#[test]
fn a_stretched_replaced_element_with_every_display() {
    check(&[
        ("display:grid;justify-items:stretch", [600., 303.]),
        (
            "display:grid;height:100px;align-items:stretch",
            [194., 100.],
        ),
        ("display:flex;height:100px", [194., 100.]),
        ("display:flex;flex-direction:column", [600., 303.]),
    ]);
}
