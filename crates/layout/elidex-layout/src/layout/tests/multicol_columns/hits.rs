//! What is hit in a box with inline content that breaks. All values are derived.

use super::*;

fn paragraph(css: &str, content: &[Tree]) -> Page {
    let mut page = Page::new(&div("M", &filled(2), div("P", css, content.concat())));
    page.lay_out();
    page
}

#[test]
fn a_box_in_an_atomic_is_turned_with_its_column() {
    let css = "display:inline-block;width:20px;height:20px";
    let inner = div("Q", "position:relative;height:20px", Tree::new());
    let content = [text("1\n"), span("A", css, inner), text("\n"), lines(8)];
    let content = [span("S", "", content.concat())];
    let page = paragraph("transform:rotate(180deg)", &content);
    assert_eq!(page.hit(190.0, 70.0), "hit 190,70: Q");
    assert_eq!(page.hit(190.0, 50.0), "hit 190,50: P");
}

/// The box of `S` or `D` is in the last part, its text in the first.
#[test]
fn a_box_in_a_line_is_hit_where_it_is_painted() {
    let rest = [text("\n"), lines(9)].concat();
    let inline = span("S", "position:relative", text("1"));
    let page = paragraph("overflow:hidden", &[inline, rest.clone()]);
    assert_eq!(page.hit(205.0, 10.0), "hit 205,10: S");
    assert_eq!(page.hit(5.0, 10.0), "hit 5,10: P");
    let moved = "position:relative;transform:translateX(5px)";
    let block = span("S", "", div("D", moved, text("123")));
    let page = paragraph("overflow:hidden", &[block, rest]);
    assert_eq!(page.hit(234.0, 10.0), "hit 234,10: D");
    assert_eq!(page.hit(204.0, 10.0), "hit 204,10: P");
}
