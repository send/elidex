//! CSS Tables 3 §2.2.1 fixup through `layout_tree`: every author node stays in the
//! flat tree exactly once, in source order, and an unchanged page is not written to.

use super::*;
use elidex_ecs::{ShadowInit, ShadowRootMode, SlotAssignmentMode};
use elidex_plugin::WhiteSpace;

const SIZE: Size = Size {
    width: 400.0,
    height: 400.0,
};

struct Page {
    dom: EcsDom,
    body: Entity,
    fonts: FontDatabase,
}

impl Page {
    fn new() -> Self {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        assert!(dom.append_child(root, body));
        let mut page = Self {
            dom,
            body,
            fonts: FontDatabase::new(),
        };
        page.style(body, Display::Block);
        page
    }

    fn style(&mut self, node: Entity, display: Display) {
        let mut style = ComputedStyle {
            display,
            ..Default::default()
        };
        if display == Display::TableCell {
            style.width = Dimension::Length(40.0);
            style.height = Dimension::Length(30.0);
        }
        self.dom.world_mut().insert_one(node, style).unwrap();
    }

    fn detached(&mut self, display: Display) -> Entity {
        let node = self
            .dom
            .create_element_ownerless_fixture("div", Attributes::default());
        self.style(node, display);
        node
    }

    fn add(&mut self, parent: Entity, display: Display) -> Entity {
        let node = self.detached(display);
        assert!(self.dom.append_child(parent, node));
        node
    }

    fn text(&mut self, parent: Entity, text: &str) -> Entity {
        let node = self.dom.create_text_ownerless_fixture(text);
        assert!(self.dom.append_child(parent, node));
        node
    }

    fn comment(&mut self, parent: Entity) {
        let node = self.dom.create_comment_ownerless_fixture("c");
        assert!(self.dom.append_child(parent, node));
    }

    fn layout(&mut self) {
        layout_tree(&mut self.dom, SIZE, &self.fonts);
    }

    /// The flat tree below `node`, in order.
    fn flat(&self, node: Entity) -> Vec<Entity> {
        let mut out = vec![node];
        for child in self.dom.composed_children(node) {
            out.extend(self.flat(child));
        }
        out
    }

    /// `nodes` are each in the document's flat tree once, in this order.
    #[track_caller]
    fn assert_order(&self, nodes: &[Entity]) {
        let seen: Vec<_> = self
            .flat(self.body)
            .into_iter()
            .filter(|node| nodes.contains(node))
            .collect();
        assert_eq!(seen, nodes);
    }

    fn origin(&self, node: Entity) -> (f32, f32) {
        let origin = get_layout(&self.dom, node).content.origin;
        (origin.x, origin.y)
    }
}

#[test]
fn cell_appended_to_a_laid_out_table_joins_the_existing_row() {
    let mut p = Page::new();
    let table = p.add(p.body, Display::Table);
    let x = p.add(table, Display::TableCell);
    p.layout();
    p.assert_order(&[x]);

    let y = p.add(table, Display::TableCell);
    p.layout();
    p.assert_order(&[x, y]);

    let w = p.detached(Display::TableCell);
    let first = p.dom.get_first_child(table).unwrap();
    assert!(p.dom.insert_before(table, w, first));
    p.layout();
    p.assert_order(&[w, x, y]);

    // The same answer as a page whose row is the author's.
    let mut control = Page::new();
    let table = control.add(control.body, Display::Table);
    let row = control.add(table, Display::TableRow);
    let expected = [(); 3].map(|()| control.add(row, Display::TableCell));
    control.layout();
    for (node, expected) in [w, x, y].into_iter().zip(expected) {
        assert_eq!(p.origin(node), control.origin(expected));
    }
}

#[test]
fn orphan_cell_appended_beside_a_wrapped_one_joins_its_row() {
    let mut p = Page::new();
    let x = p.add(p.body, Display::TableCell);
    p.layout();
    let y = p.add(p.body, Display::TableCell);
    p.layout();
    p.assert_order(&[x, y]);
    assert_eq!(p.origin(x).1, p.origin(y).1);
    assert!(p.origin(x).0 < p.origin(y).0);
}

#[test]
fn orphan_cell_in_a_contents_element_stays_between_its_neighbours() {
    let mut p = Page::new();
    let a = p.add(p.body, Display::Block);
    let contents = p.add(p.body, Display::Contents);
    let c = p.add(contents, Display::TableCell);
    let b = p.add(p.body, Display::Block);
    for _ in 0..2 {
        p.layout();
        p.assert_order(&[a, c, b]);
        assert_eq!(get_layout(&p.dom, c).content.size.height, 30.0);
    }
}

#[test]
fn orphan_cell_in_a_shadow_root_stays() {
    let mut p = Page::new();
    let host = p.add(p.body, Display::Block);
    let root = p.dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let cell = p.add(root, Display::TableCell);
    for _ in 0..2 {
        p.layout();
        p.assert_order(&[cell]);
        assert_eq!(get_layout(&p.dom, cell).content.size.height, 30.0);
    }
}

#[test]
fn wrapped_slotted_cell_keeps_its_place_among_assigned_nodes() {
    for manual in [false, true] {
        let mut p = Page::new();
        let host = p.add(p.body, Display::Block);
        let init = ShadowInit {
            slot_assignment: if manual {
                SlotAssignmentMode::Manual
            } else {
                SlotAssignmentMode::Named
            },
            ..Default::default()
        };
        let root = p.dom.attach_shadow_with_init(host, init).unwrap();
        let slot = p
            .dom
            .create_element_ownerless_fixture("slot", Attributes::default());
        p.style(slot, Display::Contents);
        assert!(p.dom.append_child(root, slot));
        let nodes = [Display::Block, Display::TableCell, Display::Block].map(|d| p.add(host, d));
        if manual {
            p.dom.slot_assign(slot, nodes.to_vec()).unwrap();
        } else {
            p.dom.set_attribute(slot, "name", "s");
            for node in nodes {
                p.dom.set_attribute(node, "slot", "s");
            }
        }
        p.dom.prepare_slot_projections();
        p.assert_order(&nodes);
        for _ in 0..2 {
            p.layout();
            p.assert_order(&nodes);
            assert_eq!(get_layout(&p.dom, nodes[1]).content.size.height, 30.0);
            // A script sees the assignment it made, not the wrapper.
            for flatten in [false, true] {
                assert_eq!(p.dom.assigned_nodes(slot, flatten), nodes);
                assert_eq!(p.dom.assigned_nodes_exclusive(slot, flatten), nodes);
            }
            assert_eq!(p.dom.current_assigned_slot(nodes[1], true), Some(slot));
        }
        // So the next unrelated change signals nothing, and a real one does.
        let ((), changes) = p.dom.with_slot_changes(|dom| {
            let comment = dom.create_comment_ownerless_fixture("c");
            assert!(dom.append_child(host, comment));
        });
        assert_eq!(changes, []);
        let parent = p.dom.get_parent(nodes[1]).unwrap();
        let (removed, changes) = p
            .dom
            .with_slot_changes(|dom| dom.remove_child(parent, nodes[1]));
        assert!(removed);
        assert_eq!(changes, [slot]);
        assert_eq!(p.dom.assigned_nodes(slot, false), [nodes[0], nodes[2]]);
    }
}

/// A row formed across two slots of one host. The cell of the second slot shares the
/// wrapper of the first, so its own slot does not list it until
/// `#11-render-constructs-in-dom-tree` (BX-4); no slot lists a node that is not its own.
#[test]
fn row_across_two_slots_puts_no_cell_in_the_wrong_slot() {
    let mut p = Page::new();
    let host = p.add(p.body, Display::Block);
    let root = p.dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let [(a, x), (b, y)] = ["a", "b"].map(|name| {
        let slot = p
            .dom
            .create_element_ownerless_fixture("slot", Attributes::default());
        p.dom.set_attribute(slot, "name", name);
        p.style(slot, Display::Contents);
        assert!(p.dom.append_child(root, slot));
        let cell = p.add(host, Display::TableCell);
        p.dom.set_attribute(cell, "slot", name);
        (slot, cell)
    });
    for _ in 0..2 {
        p.layout();
        p.assert_order(&[x, y]);
        assert_eq!(p.origin(x).1, p.origin(y).1);
        for flatten in [false, true] {
            assert_eq!(p.dom.assigned_nodes(a, flatten), [x]);
            assert_eq!(p.dom.assigned_nodes(b, flatten), []);
        }
        assert_eq!(p.dom.current_assigned_slot(x, true), Some(a));
        assert_eq!(p.dom.current_assigned_slot(y, true), None);
    }
}

#[test]
fn anonymous_parts_take_the_place_of_the_children_they_wrap() {
    let mut p = Page::new();
    let table = p.add(p.body, Display::Table);
    let cell = p.add(table, Display::TableCell);
    let row = p.add(table, Display::TableRow);
    let loose = p.add(row, Display::Block);
    let second = p.add(row, Display::TableCell);
    p.layout();
    p.assert_order(&[cell, row, loose, second]);
    assert!(p.origin(cell).1 < p.origin(second).1);
    assert!(p.origin(loose).0 < p.origin(second).0);
}

#[derive(Clone, Copy, PartialEq)]
enum Gap {
    Nothing,
    Space,
    Comment,
    DisplayNone,
    All,
}

#[test]
fn white_space_between_parts_makes_no_cell() {
    let expected = spaced_cells(Gap::Nothing, WhiteSpace::Normal);
    for white_space in [WhiteSpace::Normal, WhiteSpace::Pre] {
        // §2.2.1 step 1.3 asks only what the text contains, not whether it collapses.
        assert_eq!(spaced_cells(Gap::Space, white_space), expected);
    }
}

#[test]
fn comment_between_parts_makes_no_cell() {
    let expected = spaced_cells(Gap::Nothing, WhiteSpace::Normal);
    for gap in [Gap::Comment, Gap::DisplayNone, Gap::All] {
        assert_eq!(spaced_cells(gap, WhiteSpace::Normal), expected);
    }
}

/// The content boxes of the cells of an HTML-shaped table and of orphans after it.
fn spaced_cells(kind: Gap, white_space: WhiteSpace) -> Vec<(Point, Size)> {
    let mut p = Page::new();
    let gap = |p: &mut Page, parent| {
        p.dom
            .world()
            .get::<&mut ComputedStyle>(parent)
            .unwrap()
            .white_space = white_space;
        if matches!(kind, Gap::Space | Gap::All) {
            p.text(parent, "\n  ");
        }
        if matches!(kind, Gap::Comment | Gap::All) {
            p.comment(parent);
        }
        if matches!(kind, Gap::DisplayNone | Gap::All) {
            p.add(parent, Display::None);
        }
        if matches!(kind, Gap::Space | Gap::All) {
            p.text(parent, "\t");
        }
    };
    let table = p.add(p.body, Display::Table);
    gap(&mut p, table);
    let group = p.add(table, Display::TableRowGroup);
    gap(&mut p, table);
    let body = p.body;
    let mut cells = Vec::new();
    gap(&mut p, group);
    for _ in 0..2 {
        let row = p.add(group, Display::TableRow);
        gap(&mut p, group);
        gap(&mut p, row);
        for _ in 0..2 {
            cells.push(p.add(row, Display::TableCell));
            gap(&mut p, row);
        }
    }
    // Orphans: the white space between two cells does not end their row.
    for _ in 0..2 {
        cells.push(p.add(p.body, Display::TableCell));
        gap(&mut p, body);
    }
    p.layout();
    p.assert_order(&cells);
    cells
        .iter()
        .map(|&cell| {
            let content = get_layout(&p.dom, cell).content;
            (content.origin, content.size)
        })
        .collect()
}

#[test]
fn white_space_beside_loose_content_stays_in_its_cell() {
    let mut p = Page::new();
    let table = p.add(p.body, Display::Table);
    let row = p.add(table, Display::TableRow);
    let cell = p.add(row, Display::TableCell);
    let space = p.text(row, " ");
    let loose = p.add(row, Display::Inline);
    p.layout();
    p.assert_order(&[cell, space, loose]);
    assert_eq!(p.dom.get_parent(space), p.dom.get_parent(loose));
}

#[test]
fn unchanged_page_is_not_written_to() {
    let mut p = Page::new();
    let contents = p.add(p.body, Display::Contents);
    p.add(contents, Display::TableCell);
    p.add(p.body, Display::Block);
    let table = p.add(p.body, Display::Table);
    p.add(table, Display::TableCell);
    p.text(table, "t");
    let group = p.add(table, Display::TableRowGroup);
    p.add(group, Display::TableCell);
    let row = p.add(group, Display::TableRow);
    for display in [Display::Block, Display::TableCell, Display::Block] {
        p.add(row, display);
    }
    p.layout();
    let tree = p.flat(p.body);
    let version = p.dom.inclusive_descendants_version(p.body);
    for _ in 0..2 {
        p.layout();
        assert_eq!(p.flat(p.body), tree);
        assert_eq!(p.dom.inclusive_descendants_version(p.body), version);
    }
}

#[test]
fn author_rule_for_the_wrapper_tag_does_not_reach_the_wrapper() {
    let mut p = Page::new();
    let table = p.add(p.body, Display::Table);
    let x = p.add(table, Display::TableCell);
    p.layout();
    // What a restyle does under `tr { display: block }`.
    let wrapper = p.dom.get_parent(x).unwrap();
    assert_ne!(wrapper, table);
    p.style(wrapper, Display::Block);
    let tree = p.flat(p.body);
    let y = p.add(table, Display::TableCell);
    p.layout();
    p.assert_order(&[x, y]);
    assert_eq!(p.dom.get_parent(y), Some(wrapper));
    assert_eq!(p.flat(p.body).len(), tree.len() + 1);
}

#[test]
fn child_that_no_longer_needs_a_wrapper_leaves_it_in_place() {
    let mut p = Page::new();
    let nodes = [(); 3].map(|()| p.add(p.body, Display::TableCell));
    p.layout();
    p.style(nodes[1], Display::Block);
    p.layout();
    p.assert_order(&nodes);
    assert_eq!(p.dom.get_parent(nodes[1]), Some(p.body));
    let tops = nodes.map(|node| p.origin(node).1);
    assert!(tops[0] < tops[2], "{tops:?}");

    // With no orphan left, no wrapper is left either.
    for node in nodes {
        p.style(node, Display::Block);
    }
    p.layout();
    assert_eq!(p.dom.composed_children(p.body), nodes);
}

#[test]
fn wrapper_goes_when_its_content_is_removed() {
    let mut p = Page::new();
    let cell = p.add(p.body, Display::TableCell);
    p.layout();
    let parent = p.dom.get_parent(cell).unwrap();
    assert!(p.dom.remove_child(parent, cell));
    p.layout();
    assert!(p.dom.composed_children(p.body).is_empty());
}
