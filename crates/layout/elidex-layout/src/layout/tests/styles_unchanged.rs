//! Layout reads computed styles and writes none: they are the cascade's (CSS Cascade 5 §4.4).
//! The exception is a table wrapper of table fixup, which has no style before layout.

use super::column_flex_cross::{Page, VIEWPORT};
use super::*;
use elidex_ecs::ShadowRootMode;

/// Containers whose layout measures its content, by probes among others.
const KINDS: [&str; 10] = [
    "display:grid;grid-template-columns:auto min-content 1fr",
    "display:inline-grid;grid-template-columns:auto auto",
    "display:flex",
    "display:flex;flex-direction:column;align-items:center",
    "display:inline-flex",
    "display:table",
    "display:inline-block",
    "display:block;float:left",
    "display:block;position:absolute",
    "display:block;columns:2",
];

/// Children of `parent` that are not block boxes by themselves: an inline box with text, a
/// child of a `contents` element, a loose table cell, a shadow host with a slotted child.
fn content(p: &mut Page, parent: Entity) {
    let inline = p.add(parent, "display:inline;width:30px");
    let text = p.dom.create_text_ownerless_fixture("two words");
    assert!(p.dom.append_child(inline, text));
    let contents = p.add(parent, "display:contents");
    p.add(contents, "display:inline-table;width:10%");
    p.add(parent, "display:table-cell;padding:1px");
    let host = p.add(parent, "display:inline-flex");
    p.add(host, "display:inline;height:7px");
    let root = p.dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let slot = p
        .dom
        .create_element_ownerless_fixture("slot", Attributes::default());
    assert!(p.dom.append_child(root, slot));
}

fn styles(dom: &EcsDom) -> Vec<(Entity, ComputedStyle)> {
    dom.world()
        .query::<(Entity, &ComputedStyle)>()
        .iter()
        .map(|(node, style)| (node, style.clone()))
        .collect()
}

#[test]
fn layout_leaves_every_computed_style_as_it_was() {
    let fonts = FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../text/elidex-shaping/tests/fixtures/latin.ttf"
    )));
    for outer in KINDS {
        for inner in KINDS {
            let mut p = Page::new();
            p.rules.push_str("div::before{content:\"x\"}");
            let outer_box = p.add(p.body, outer);
            let inner_box = p.add(outer_box, inner);
            content(&mut p, inner_box);
            content(&mut p, outer_box);
            p.resolve_styles();
            let before = styles(&p.dom);
            assert!(before.len() > 20, "{}", before.len());
            for pass in 0..2 {
                layout_tree(&mut p.dom, VIEWPORT, &fonts);
                for (node, style) in &before {
                    let now = p.dom.world().get::<&ComputedStyle>(*node).unwrap();
                    assert!(*now == *style, "{outer} > {inner}, pass {pass}: {node:?}");
                }
            }
        }
    }
}
