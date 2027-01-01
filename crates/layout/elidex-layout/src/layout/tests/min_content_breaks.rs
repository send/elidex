//! Boxes that take the min-content width of text without spaces (CSS Sizing 3 §2.1, CSS Text 3
//! §5). Every character is 10px wide.

use super::column_flex_cross::{Page, VIEWPORT};
use super::*;

const FONT: &str = "font-family:Elidex Test Digits;font-size:20px;line-height:20px";

fn text(page: &mut Page, parent: Entity, content: &str) {
    let text = page.dom.create_text_ownerless_fixture(content);
    assert!(page.dom.append_child(parent, text));
}

fn sizes(page: &mut Page, nodes: &[Entity]) -> Vec<(f32, f32)> {
    let fonts = FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )));
    page.resolve_styles();
    layout_tree(&mut page.dom, VIEWPORT, &fonts);
    let size = |&node: &Entity| {
        let size = get_layout(&page.dom, node).content.size;
        (size.width, size.height)
    };
    nodes.iter().map(size).collect()
}

/// The automatic minimum size of an item (CSS Flexbox 1 §4.5) is one character, not a sentence.
#[test]
fn a_flex_item_shrinks_to_the_widest_piece() {
    let mut page = Page::new();
    let items = ["日本語", "foo-bar"].map(|content| {
        let container = page.add(page.body, "display:flex;width:1px;align-items:start");
        let item = page.add(container, FONT);
        text(&mut page, item, content);
        item
    });
    assert_eq!(sizes(&mut page, &items), [(10., 60.), (40., 40.)]);
}

/// A column is not narrower than the min-content of its cells (CSS Tables 3 §3.8.3).
#[test]
fn a_table_column_shrinks_to_the_widest_piece() {
    let mut page = Page::new();
    let table = page.add(page.body, "display:table;width:1px;border-spacing:0");
    let row = page.add(table, "display:table-row");
    let cells = ["日本語", "foo-bar"].map(|content| {
        let cell = page.add(row, &format!("display:table-cell;{FONT}"));
        text(&mut page, cell, content);
        cell
    });
    let widths: Vec<_> = sizes(&mut page, &cells).iter().map(|s| s.0).collect();
    assert_eq!(widths, [10., 40.]);
}
