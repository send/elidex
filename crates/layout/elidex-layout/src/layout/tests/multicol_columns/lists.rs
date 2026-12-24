//! Painting and hit testing ask for the parent of each part of a broken box. Without a checked
//! child list each question reads all siblings, so layout prepares the lists when it ends.

use super::*;

impl Page {
    /// Whether the parent of this node is looked up in a current list. Only that counts as a
    /// lookup, reading the siblings does not.
    fn has_list(&self, child: Entity) -> bool {
        let lookups = || self.dom.checked_membership_work_fixture(child)[2];
        let before = lookups();
        assert!(self.dom.flat_tree_parent(child).is_some());
        lookups() > before
    }

    /// The nodes below this box whose parent has no current list.
    fn without_list(&self, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut open = vec![self.named(name)];
        while let Some(parent) = open.pop() {
            for child in self.dom.composed_children(parent) {
                if !self.has_list(child) {
                    let entry = self.entries.iter().find(|entry| entry.entity == child);
                    out.push(entry.unwrap().label.clone());
                }
                open.push(child);
            }
        }
        out
    }

    fn is_broken(&self, name: &str) -> bool {
        let fragments = self.dom.fragment_tree().fragments_for(self.named(name));
        fragments.count() > 1
    }

    /// How many lists were built for the parents of all nodes.
    fn builds(&self) -> Vec<usize> {
        let parents = self.entries.iter().map(|entry| {
            let parent = self.dom.get_parent(entry.entity).unwrap();
            self.dom.checked_membership_work_fixture(parent)[0]
        });
        parents.collect()
    }
}

/// `P` breaks and has a line, an inline box, and an absolute box deeper in a block.
fn paragraph() -> Tree {
    let inline = span("S", "", [inline_block("A", ""), text("1\n")].concat());
    let absolute = "position:absolute;width:20px;height:20px";
    let absolute = div("X", absolute, div("Y", "height:20px", Tree::new()));
    let block = div("K", "position:relative", div("L", "", absolute));
    div("P", "", [inline, lines(8), block].concat())
}

/// `C` breaks, and `Q` in it, over the columns of `N`.
fn nested() -> Tree {
    let inner = "columns:2;column-gap:0;column-fill:auto;height:40px";
    let inner = div("N", inner, div("Q", "", lines(4)));
    div("C", "", [blocks(5), inner].concat())
}

#[test]
fn layout_prepares_the_lists_in_broken_boxes() {
    let mut without = Vec::new();
    for (content, broken) in [(paragraph(), vec!["P"]), (nested(), vec!["C", "Q"])] {
        let mut page = Page::new(&div("M", &filled(2), content));
        page.lay_out();
        for &name in &broken {
            assert!(page.is_broken(name), "{name} on the screen");
        }
        without.push(("screen", page.without_list(broken[0])));
    }
    for (content, broken) in [(paragraph(), vec!["P"]), (nested(), vec!["C", "Q"])] {
        // The multicol is on the first of two pages.
        let tree = [div("M", &filled(2), content), blocks(15)].concat();
        let mut page = Page::new(&tree);
        assert!(page.paged(200.0).len() > 1);
        for &name in &broken {
            assert!(page.is_broken(name), "{name} on paper");
        }
        without.push(("paper", page.without_list(broken[0])));
    }
    without.retain(|(_, nodes)| !nodes.is_empty());
    assert!(without.is_empty(), "no list for the parent of {without:?}");
}

#[test]
fn a_page_without_columns_has_no_lists() {
    for is_paged in [false, true] {
        let mut page = Page::new(&div("M", "", paragraph()));
        let before = page.builds();
        if is_paged {
            page.paged(320.0);
        } else {
            page.lay_out();
        }
        assert_eq!(page.builds(), before);
        assert!(!page.entries.iter().any(|entry| page.has_list(entry.entity)));
    }
}

/// The first child of `P` is then its `::before`, which is not in the list.
#[test]
fn a_box_with_a_before_has_a_list() {
    let broken = node(Kind::Element("p"), "P", "display:block", lines(8));
    let mut page = Page::new(&div("M", &filled(2), broken));
    let css = "p::before{content:'1';display:block;height:20px}";
    let sheet = elidex_css::parse_stylesheet(css, elidex_css::Origin::Author);
    elidex_style::resolve_styles(&mut page.dom, &[&sheet], VIEWPORT);
    layout_tree(&mut page.dom, VIEWPORT, &page.fonts);
    assert!(page.is_broken("P"));
    let children = page.dom.composed_children(page.named("P"));
    assert_eq!(children.len(), 2);
    assert_eq!(
        [0, 1].map(|index| page.has_list(children[index])),
        [false, true]
    );
}
