//! Boxes that take the min-content width of text that does not wrap (CSS Sizing 3 §5.1, CSS
//! Text 3 §3): with too little room they are as wide as the text in one line.

use super::column_flex_cross::Page;
use super::*;

const FONTS: &str = "font-family:Arial,Helvetica,Liberation Sans,DejaVu Sans,Noto Sans";

/// Containers without room for their child, with the CSS of the child.
const NARROW: &[(&str, &str)] = &[
    ("width:1px", "display:inline-block"),
    ("display:flex;width:1px", ""),
];

fn text(page: &mut Page, parent: Entity, content: &str) {
    let text = page.dom.create_text_ownerless_fixture(content);
    assert!(page.dom.append_child(parent, text));
}

/// Each box is as wide as a float that holds `line` alone, and one line high.
#[track_caller]
fn check(white_space: &str, content: &str, line: &str, lines: f32) {
    let mut page = Page::new();
    let float = page.add(page.body, &format!("float:left;white-space:pre;{FONTS}"));
    text(&mut page, float, line);
    let boxes: Vec<_> = NARROW
        .iter()
        .map(|(container, css)| {
            let container = page.add(page.body, &format!("clear:both;{container}"));
            let css = format!("white-space:{white_space};{FONTS};{css}");
            let node = page.add(container, &css);
            text(&mut page, node, content);
            node
        })
        .collect();
    page.layout();
    let want = get_layout(&page.dom, float).content.size;
    assert!(want.width > 20., "{want:?}");
    let got: Vec<_> = boxes
        .iter()
        .map(|&node| get_layout(&page.dom, node).content.size)
        .collect();
    let same = |size: &Size| {
        (size.width - want.width).abs() < 0.05 && (size.height - lines * want.height).abs() < 0.05
    };
    assert!(
        got.iter().all(same),
        "{white_space} {content:?}: got {got:?}, want {want:?} with {lines} lines"
    );
}

#[test]
fn a_box_with_too_little_room_holds_text_that_does_not_wrap() {
    check("nowrap", "AA AA AA", "AA AA AA", 1.);
    check("nowrap", " AA AA AA ", "AA AA AA", 1.);
    check("pre", "A\nAA AA AA", "AA AA AA", 2.);
}

#[test]
fn a_box_with_too_little_room_is_as_wide_as_a_word_of_text_that_wraps() {
    check("normal", "AAAA AAAA AAAA", "AAAA", 3.);
}
