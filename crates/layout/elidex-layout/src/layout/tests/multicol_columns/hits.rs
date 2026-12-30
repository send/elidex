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
    // The digit on this line occupies [0, 10) before the half turn.
    // Its trailing edge is inside the wider union but outside the line.
    assert_eq!(page.hit(195.0, 50.0), "hit 195,50: S");
    assert_eq!(page.hit(190.0, 50.0), "hit 190,50: P");
}

/// The box of `S` or `D` is in the first part, with its text.
#[test]
fn a_box_in_a_line_is_hit_where_it_is_painted() {
    let rest = [text("\n"), lines(9)].concat();
    let inline = span("S", "position:relative", text("1"));
    let page = paragraph("overflow:hidden", &[inline, rest.clone()]);
    assert_eq!(page.hit(205.0, 10.0), "hit 205,10: P");
    assert_eq!(page.hit(5.0, 10.0), "hit 5,10: S");
    let moved = "position:relative;transform:translateX(5px)";
    let block = span("S", "", div("D", moved, text("123")));
    let page = paragraph("overflow:hidden", &[block, rest]);
    assert_eq!(page.hit(234.0, 10.0), "hit 234,10: P");
    assert_eq!(page.hit(34.0, 10.0), "hit 34,10: D");
    assert_eq!(page.hit(4.0, 10.0), "hit 4,10: P");
}

/// A text has no box, so the box around it is hit. A `::before` holds its text itself, but is a
/// box.
#[test]
fn a_click_on_text_hits_the_box_around_it() {
    let content = [text("11"), span("S", "", text("11")), text("11")].concat();
    let mut page = Page::new(&div("P", "", content));
    let css = "div::before{content:'1';display:block;height:20px}";
    let sheet = elidex_css::parse_stylesheet(css, elidex_css::Origin::Author);
    elidex_style::resolve_styles(&mut page.dom, &[&sheet], VIEWPORT);
    layout_tree(&mut page.dom, VIEWPORT, &page.fonts);
    let before = page.dom.get_first_child(page.named("P"));
    let hit = crate::hit_test(&page.dom, Point::new(5.0, 10.0));
    assert_eq!(hit.map(|hit| hit.box_entity), before);
    assert_eq!(hit.map(|hit| hit.target.entity()), Some(page.named("P")));
    assert_eq!(page.hit(5.0, 30.0), "hit 5,30: P");
    assert_eq!(page.hit(25.0, 30.0), "hit 25,30: S");
    assert_eq!(page.hit(45.0, 30.0), "hit 45,30: P");
}
