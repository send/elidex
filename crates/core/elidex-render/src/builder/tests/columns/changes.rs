//! The tree changes after layout, without a new layout. The child lists that layout prepared are
//! then out of date, and painting and hit testing must not use them.

use super::*;

impl Page {
    /// What is painted, then what is hit in each square of 10px.
    fn answers(&self) -> Vec<String> {
        let mut out = report(&self.paint());
        for y in 0..12_u8 {
            let hits = (0..80_u8).map(|x| self.hit(middle(x), middle(y)));
            out.push(hits.collect::<Vec<_>>().join(" "));
        }
        out
    }

    /// Whether the parent of this node is looked up in a current list.
    fn has_list(&self, child: Entity) -> bool {
        let lookups = || self.dom.checked_membership_work_fixture(child)[2];
        let before = lookups();
        let _ = self.dom.flat_tree_parent(child);
        lookups() > before
    }

    fn parent(&self, child: Entity) -> &str {
        let parent = self.dom.flat_tree_parent(child);
        let node = self.nodes.iter().find(|node| Some(node.1) == parent);
        node.map_or("-", |node| &node.0)
    }
}

fn middle(square: u8) -> f32 {
    f32::from(square) * 10.0 + 5.0
}

/// `P` is broken over two columns and turned, with `A` in line 1 and `B` in line 5 of the first.
/// `X` is after the multicol. `change` gets `P`, `A`, `B` and `X`; then come the parents of the
/// last three and what is hit where they were.
#[track_caller]
fn check(change: impl Fn(&mut EcsDom, [Entity; 4]), parents: [&str; 3], hits: [&str; 3]) {
    let line = |name| atomic(name, "", Tree::new());
    let content = [
        line("A"),
        text("\n"),
        lines(3),
        text("\n"),
        line("B"),
        text("\n"),
        lines(4),
    ];
    let multicol = div("M", &filled(2), div("P", TURNED, content.concat()));
    let after = div("X", "height:20px", Tree::new());
    let mut page = Page::new(&[multicol, after].concat());
    page.lay_out();
    let places = [(190.0, 90.0), (190.0, 10.0), (705.0, 110.0)];
    assert_eq!(places.map(|(x, y)| page.hit(x, y)), ["A", "B", "X"]);
    let nodes = ["P", "A", "B", "X"].map(|name| page.named(name));
    let [_, a, b, x] = nodes;
    assert!(page.has_list(a), "layout prepared the list of P");

    change(&mut page.dom, nodes);
    assert!(!page.has_list(a), "the list of P is out of date");
    assert_eq!([a, b, x].map(|node| page.parent(node)), parents);
    assert_eq!(places.map(|(x, y)| page.hit(x, y)), hits);
    let answers = page.answers();
    page.dom.clear_checked_membership_fixture();
    assert_eq!(answers, page.answers());
}

/// `X` turns with `P` then, so it is no longer at its place.
#[test]
fn a_child_added_after_layout() {
    let add = |dom: &mut EcsDom, [p, _, _, x]: [Entity; 4]| assert!(dom.append_child(p, x));
    check(add, ["P", "P", "P"], ["A", "B", "-"]);
}

#[test]
fn a_child_removed_after_layout() {
    let remove = |dom: &mut EcsDom, [p, _, b, _]: [Entity; 4]| assert!(dom.remove_child(p, b));
    check(remove, ["P", "-", "-"], ["A", "P", "X"]);
}

#[test]
fn a_child_moved_after_layout() {
    let to_the_end = |dom: &mut EcsDom, [p, a, _, _]: [Entity; 4]| assert!(dom.append_child(p, a));
    check(to_the_end, ["P", "P", "-"], ["A", "B", "X"]);
}
