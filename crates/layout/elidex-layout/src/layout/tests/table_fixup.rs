//! CSS Tables 3 §2.2.1 fixup through `layout_tree`: every author node stays in the
//! flat tree exactly once, in source order, and an unchanged page is not written to.
//!
//! Cells that are not siblings get a row of their own, or none when they are slotted;
//! the shape the specification asks for comes with `#11-render-constructs-in-dom-tree`
//! (BX-4). No test here states that shape as right.

use super::*;
use elidex_ecs::{ElementState, ShadowInit, ShadowRootMode, SlotAssignmentMode};
use elidex_plugin::WhiteSpace;

const SIZE: Size = Size {
    width: 400.0,
    height: 400.0,
};

pub(super) struct Page {
    pub(super) dom: EcsDom,
    pub(super) body: Entity,
    fonts: FontDatabase,
}

impl Page {
    pub(super) fn new() -> Self {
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

    pub(super) fn style(&mut self, node: Entity, display: Display) {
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

    pub(super) fn detached(&mut self, display: Display) -> Entity {
        let node = self
            .dom
            .create_element_ownerless_fixture("div", Attributes::default());
        self.style(node, display);
        node
    }

    pub(super) fn add(&mut self, parent: Entity, display: Display) -> Entity {
        let node = self.detached(display);
        assert!(self.dom.append_child(parent, node));
        node
    }

    pub(super) fn text(&mut self, parent: Entity, text: &str) -> Entity {
        let node = self.dom.create_text_ownerless_fixture(text);
        assert!(self.dom.append_child(parent, node));
        node
    }

    fn comment(&mut self, parent: Entity) {
        let node = self.dom.create_comment_ownerless_fixture("c");
        assert!(self.dom.append_child(parent, node));
    }

    pub(super) fn layout(&mut self) {
        layout_tree(&mut self.dom, SIZE, &self.fonts);
    }

    /// The flat tree below `node`, in order.
    pub(super) fn flat(&self, node: Entity) -> Vec<Entity> {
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

    /// `nodes` are painted side by side, in this order.
    #[track_caller]
    pub(super) fn assert_one_row(&self, nodes: &[Entity]) {
        self.assert_order(nodes);
        for pair in nodes.windows(2) {
            let (a, b) = (self.origin(pair[0]), self.origin(pair[1]));
            assert!(a.1 == b.1 && a.0 < b.0, "{a:?} {b:?}");
        }
        for &node in nodes {
            assert_eq!(get_layout(&self.dom, node).content.size.height, 30.0);
        }
    }

    /// A `contents` slot with this name in `parent`.
    pub(super) fn slot(&mut self, parent: Entity, name: &str) -> Entity {
        let slot = self
            .dom
            .create_element_ownerless_fixture("slot", Attributes::default());
        self.dom.set_attribute(slot, "name", name);
        self.style(slot, Display::Contents);
        assert!(self.dom.append_child(parent, slot));
        slot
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
    p.assert_one_row(&[x, y]);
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
fn orphan_cells_across_a_contents_element_keep_their_parents() {
    for contents_first in [true, false] {
        let mut p = Page::new();
        let displays = if contents_first {
            [Display::Contents, Display::TableCell]
        } else {
            [Display::TableCell, Display::Contents]
        };
        let outer = displays.map(|display| p.add(p.body, display));
        let contents = outer[usize::from(!contents_first)];
        let inner = p.add(contents, Display::TableCell);
        let order = if contents_first {
            [contents, inner, outer[1]]
        } else {
            [outer[0], contents, inner]
        };
        for _ in 0..2 {
            p.layout();
            p.assert_order(&order);
            for cell in [inner, outer[usize::from(contents_first)]] {
                assert_eq!(get_layout(&p.dom, cell).content.size.height, 30.0);
            }
        }
        // The inner cell goes with the element, the neighbour does not.
        assert!(p.dom.remove_child(p.body, contents));
        p.layout();
        let seen = p.flat(p.body);
        assert!(seen.contains(&outer[usize::from(contents_first)]));
        assert!(!seen.contains(&inner));
    }
}

#[test]
fn wrapped_cell_that_becomes_contents_keeps_its_children() {
    for display in [Display::Block, Display::TableCell] {
        let mut p = Page::new();
        let x = p.add(p.body, Display::TableCell);
        let child = p.add(x, display);
        p.layout();
        p.style(x, Display::Contents);
        for _ in 0..2 {
            p.layout();
            p.assert_order(&[x, child]);
            assert_eq!(p.flat(x), [x, child]);
        }
    }
}

#[test]
fn slotted_orphan_cell_stays_assigned() {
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
        let slot = p.slot(root, "s");
        let fallback = p.add(slot, Display::Block);
        let nodes = [Display::Block, Display::TableCell, Display::Block].map(|d| p.add(host, d));
        if !manual {
            for node in nodes {
                p.dom.set_attribute(node, "slot", "s");
            }
        }
        for _ in 0..2 {
            // The same assignment again changes nothing.
            if manual {
                p.dom.slot_assign(slot, nodes.to_vec()).unwrap();
            }
            p.dom.prepare_slot_projections();
            p.layout();
            p.assert_order(&nodes);
            assert_eq!(p.dom.children(host), nodes);
            assert_eq!(get_layout(&p.dom, nodes[1]).content.size.height, 30.0);
            for flatten in [false, true] {
                assert_eq!(p.dom.assigned_nodes(slot, flatten), nodes);
            }
            assert_eq!(p.dom.current_assigned_slot(nodes[1], true), Some(slot));
        }
        for node in nodes {
            assert!(p.dom.remove_child(host, node));
        }
        assert_eq!(p.dom.assigned_nodes(slot, true), [fallback]);
        p.layout();
        p.assert_order(&[fallback]);
    }
}

#[test]
fn orphan_cells_of_two_slots_stay_in_their_slots() {
    let mut p = Page::new();
    let host = p.add(p.body, Display::Block);
    let root = p.dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let pairs = ["a", "b"].map(|name| {
        let slot = p.slot(root, name);
        let cell = p.add(host, Display::TableCell);
        p.dom.set_attribute(cell, "slot", name);
        (slot, cell)
    });
    for _ in 0..2 {
        p.layout();
        p.assert_order(&pairs.map(|(_, cell)| cell));
        for (slot, cell) in pairs {
            assert_eq!(get_layout(&p.dom, cell).content.size.height, 30.0);
            assert_eq!(p.dom.assigned_nodes(slot, true), [cell]);
        }
    }
}

/// Inside a table a loose child without a wrapper has no box, so these are wrapped in
/// the table (`Run::foreign`). Only the painting is pinned: that the cells leave their
/// slot or their `contents` element is a loss that BX-4 ends.
#[test]
fn cells_of_a_table_that_are_not_siblings_are_painted_in_one_row() {
    // Slotted into a table of the shadow tree.
    let mut p = Page::new();
    let host = p.add(p.body, Display::Block);
    let root = p.dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let table = p.add(root, Display::Table);
    p.slot(table, "");
    let cells = [(); 2].map(|()| p.add(host, Display::TableCell));
    for _ in 0..2 {
        p.layout();
        p.assert_one_row(&cells);
    }

    // On both sides of the edge of a `contents` element.
    for contents_first in [true, false] {
        let mut p = Page::new();
        let table = p.add(p.body, Display::Table);
        let mut cells = Vec::new();
        for in_contents in [contents_first, !contents_first] {
            let parent = if in_contents {
                p.add(table, Display::Contents)
            } else {
                table
            };
            cells.push(p.add(parent, Display::TableCell));
        }
        for _ in 0..2 {
            p.layout();
            p.assert_one_row(&cells);
        }
        let tree = p.flat(p.body);
        p.layout();
        assert_eq!(p.flat(p.body), tree);
    }
}

#[test]
fn slotted_text_in_a_table_is_kept() {
    let mut p = Page::new();
    let host = p.add(p.body, Display::Block);
    let root = p.dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let table = p.add(root, Display::Table);
    p.slot(table, "");
    let text = p.text(host, "hello");
    for _ in 0..2 {
        p.layout();
        p.assert_order(&[text]);
        let cell = p.dom.get_parent(text).unwrap();
        let display = p.dom.world().get::<&ComputedStyle>(cell).unwrap().display;
        assert_eq!(display, Display::TableCell);
        let _ = get_layout(&p.dom, cell);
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

/// `::before { content: ""; display: table-cell }`, in a table and in a row.
#[test]
fn generated_cell_without_text_is_a_cell() {
    for in_row in [false, true] {
        for content in ["", " "] {
            let mut page = Page::new();
            let table = page.add(page.body, Display::Table);
            let parent = if in_row {
                page.add(table, Display::TableRow)
            } else {
                table
            };
            let before = page.text(parent, content);
            page.style(before, Display::TableCell);
            page.dom
                .world_mut()
                .insert_one(before, elidex_ecs::PseudoElementMarker::Before)
                .unwrap();
            let cell = page.add(parent, Display::TableCell);
            page.layout();
            page.assert_one_row(&[before, cell]);
        }
    }
}

#[test]
fn comment_between_parts_makes_no_cell() {
    let expected = spaced_cells(Gap::Nothing, WhiteSpace::Normal);
    for gap in [Gap::Comment, Gap::DisplayNone, Gap::All] {
        assert_eq!(spaced_cells(gap, WhiteSpace::Normal), expected);
    }
}

/// The content boxes of the cells of an HTML-shaped table.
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
    let authors = p.flat(p.body);
    p.layout();
    p.assert_order(&authors);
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
    let reset = elidex_layout_block::get_style(&p.dom, wrapper);
    assert_eq!(reset.display, Display::TableRow);
    let restyled = ComputedStyle {
        display: Display::Block,
        height: Dimension::Length(99.0),
        ..Default::default()
    };
    p.dom.world_mut().insert_one(wrapper, restyled).unwrap();
    let tree = p.flat(p.body);
    let y = p.add(table, Display::TableCell);
    p.layout();
    assert_eq!(p.dom.get_parent(y), Some(wrapper));
    assert_eq!(p.flat(p.body).len(), tree.len() + 1);
    let style = elidex_layout_block::get_style(&p.dom, wrapper);
    assert_eq!((style.display, style.height), (reset.display, reset.height));
    p.assert_one_row(&[x, y]);
}

/// What a page did with the content of a cell survives a change beside it.
#[test]
fn change_of_one_wrapped_cell_moves_no_other() {
    let mut p = Page::new();
    let nodes = [(); 3].map(|()| p.add(p.body, Display::TableCell));
    p.layout();
    let row = p.dom.get_parent(nodes[2]).unwrap();
    let input = p.add(nodes[2], Display::Block);
    let mut focused = ElementState::default();
    focused.insert(ElementState::FOCUS);
    p.dom.world_mut().insert_one(input, focused).unwrap();
    for display in [Display::Block, Display::None, Display::TableCell] {
        p.style(nodes[1], display);
        for _ in 0..2 {
            p.layout();
            p.assert_order(&nodes);
            assert_eq!(p.dom.get_parent(nodes[0]), Some(row));
            assert_eq!(p.dom.get_parent(nodes[2]), Some(row));
            let state = p.dom.world().get::<&ElementState>(input).unwrap();
            assert!(state.contains(ElementState::FOCUS));
        }
    }
}

/// A page can hold the row, so it stays in its place when it is empty, and is used again.
#[test]
fn emptied_wrapper_stays() {
    let mut p = Page::new();
    let table = p.add(p.body, Display::Table);
    let cell = p.add(table, Display::TableCell);
    p.layout();
    let row = p.dom.get_parent(cell).unwrap();
    assert!(p.dom.remove_child(row, cell));
    p.layout();
    assert_eq!(p.dom.composed_children(table), [row]);
    let cell = p.add(table, Display::TableCell);
    p.layout();
    assert_eq!(p.dom.get_parent(cell), Some(row));
}

#[test]
fn hidden_child_is_not_moved() {
    // Between two cells slotted into a table: it stays assigned.
    let mut p = Page::new();
    let host = p.add(p.body, Display::Block);
    let root = p.dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let table = p.add(root, Display::Table);
    let slot = p.slot(table, "");
    let [x, hidden, y] =
        [Display::TableCell, Display::None, Display::TableCell].map(|d| p.add(host, d));
    for _ in 0..2 {
        p.layout();
        p.assert_one_row(&[x, y]);
        assert_eq!(p.dom.get_parent(hidden), Some(host));
        assert_eq!(p.dom.assigned_nodes(slot, false), [hidden]);
    }

    // Between siblings, in every kind of container.
    for (container, loose) in [
        (Display::Block, Display::TableCell),
        (Display::Table, Display::TableCell),
        (Display::TableRowGroup, Display::TableCell),
        (Display::TableRow, Display::Block),
    ] {
        let mut p = Page::new();
        let table = if matches!(container, Display::Block | Display::Table) {
            p.body
        } else {
            p.add(p.body, Display::Table)
        };
        let parent = p.add(table, container);
        let nodes = [loose, Display::None, loose].map(|d| p.add(parent, d));
        p.layout();
        assert_eq!(p.dom.get_parent(nodes[1]), Some(parent), "{container:?}");
        assert_ne!(p.dom.get_parent(nodes[2]), Some(parent), "{container:?}");
    }
}

#[test]
fn foreign_run_stays_below_the_row_before_it() {
    let mut p = Page::new();
    let table = p.add(p.body, Display::Table);
    let contents = p.add(table, Display::Contents);
    let row = p.add(contents, Display::TableRow);
    let first = p.add(row, Display::TableCell);
    let cells = [contents, table].map(|parent| p.add(parent, Display::TableCell));
    for _ in 0..2 {
        p.layout();
        p.assert_one_row(&cells);
        assert!(p.origin(first).1 < p.origin(cells[0]).1);
    }
}

/// The grid is cut to 4000 rows, and the second group begins after the cut.
#[test]
fn row_group_past_the_last_row_of_the_grid_is_skipped() {
    let mut p = Page::new();
    let table = p.add(p.body, Display::Table);
    p.dom
        .world()
        .get::<&mut ComputedStyle>(table)
        .unwrap()
        .border_collapse = elidex_plugin::BorderCollapse::Collapse;
    let group = p.add(table, Display::TableRowGroup);
    let row = p.add(group, Display::TableRow);
    let cell = p.add(row, Display::TableCell);
    p.dom.set_attribute(cell, "colspan", "250");
    for _ in 1..4001 {
        p.add(group, Display::TableRow);
    }
    let group = p.add(table, Display::TableRowGroup);
    p.add(group, Display::TableRow);
    p.layout();
    assert_eq!(get_layout(&p.dom, cell).content.size.height, 30.0);
}

// Slots that are table parts. Fixup moves their assigned nodes into anonymous wrappers
// among the slot's own children, out of the flat tree; the fixup walk leaves such a table
// to the fixup calls inside layout (`walk_leaves_out` in elidex-layout-table), so each test
// here pins the values that layout gives without the walk.

/// A slot that is a table part, in a shadow root whose host has `children`, with a block
/// after it to measure its height by.
fn slot_part(p: &mut Page, display: Display, in_table: bool) -> (Entity, Entity, Entity) {
    let host = p.add(p.body, Display::Block);
    let root = p.dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let parent = if in_table {
        p.add(root, Display::Table)
    } else {
        root
    };
    let slot = p.slot(parent, "");
    p.style(slot, display);
    let after = p.add(root, Display::Block);
    (host, slot, after)
}

/// The height of the box before `after` in its shadow root, in each of two layouts.
fn heights_in_two_layouts(p: &mut Page, before: Entity, after: Entity) -> Vec<f32> {
    (0..2)
        .map(|_| {
            p.layout();
            p.origin(after).1 - p.origin(before).1
        })
        .collect()
}

/// Whether `node` is in the document's flat tree.
fn seen(p: &Page, node: Entity) -> bool {
    p.flat(p.body).contains(&node)
}

#[test]
fn slot_that_is_the_table_has_the_height_of_its_cells_at_once() {
    // Main's value; the right one comes with BX-4 (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let host = p.add(p.body, Display::Block);
    let root = p.dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let table = p.slot(root, "");
    p.style(table, Display::Table);
    let after = p.add(root, Display::Block);
    p.add(host, Display::TableCell);
    p.add(host, Display::None);
    p.layout();
    assert_eq!(p.origin(after).1 - p.origin(table).1, 30.0);
}

/// The anonymous row of a slot that is the table sits among the slot's own children,
/// which are out of the flat tree while the slot has assigned nodes.
#[test]
fn slot_that_is_the_table_has_the_height_of_its_cells_in_two_layouts_as_on_main() {
    // Main's value; the right one comes with BX-4 (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let (host, table, after) = slot_part(&mut p, Display::Table, false);
    p.add(host, Display::TableCell);
    p.add(host, Display::None);
    let heights = heights_in_two_layouts(&mut p, table, after);
    assert_eq!(heights, [30.0, 0.0]);
}

/// The row that fixup made for the fallback cell of a slot that is the table stays among
/// the slot's own children when nodes are assigned later.
#[test]
fn slot_that_is_the_table_with_a_fallback_row_then_an_assigned_cell_as_on_main() {
    // Main's value; the right one comes with BX-4 (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let (host, table, after) = slot_part(&mut p, Display::Table, false);
    p.add(table, Display::TableCell);
    p.layout();
    p.add(host, Display::TableCell);
    p.add(host, Display::None);
    let heights = heights_in_two_layouts(&mut p, table, after);
    assert_eq!(heights, [30.0, 0.0]);
}

/// A slot that is the table, with fallback text, gets its only assigned cell moved into
/// a row, and then has no assigned nodes.
#[test]
fn slot_that_is_the_table_after_its_only_cell_moves_as_on_main() {
    // Main's value; the right one comes with BX-4 (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let (host, table, after) = slot_part(&mut p, Display::Table, false);
    let fallback = p.text(table, "F");
    let x = p.add(host, Display::TableCell);
    let heights = heights_in_two_layouts(&mut p, table, after);
    // The second layout adds the fallback as a cell: a line of text, whose height depends
    // on the font found, so only "taller than the first" is stated.
    assert_eq!(heights[0], 30.0);
    assert!(heights[1] > 30.0, "{heights:?}");
    assert!(seen(&p, fallback) && seen(&p, x));
}

/// A cell assigned to a slot that is the table after a layout, beside the cell moved
/// into a row before.
#[test]
fn cell_assigned_later_to_a_slot_that_is_the_table_as_on_main() {
    // Main's value; the right one comes with BX-4 (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let (host, table, after) = slot_part(&mut p, Display::Table, false);
    p.add(host, Display::None);
    let x = p.add(host, Display::TableCell);
    p.layout();
    let y = p.add(host, Display::TableCell);
    let heights = heights_in_two_layouts(&mut p, table, after);
    let got = (
        heights,
        p.dom.get_parent(x) == p.dom.get_parent(y),
        seen(&p, x),
        seen(&p, y),
    );
    assert_eq!(got, (vec![30.0, 0.0], false, false, false));
}

/// A slot that is a row group, with an assigned cell that fixup moves into a row.
#[test]
fn slot_that_is_a_row_group_with_an_assigned_cell_as_on_main() {
    // Main's value; the right one comes with BX-4 (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let (host, group, after) = slot_part(&mut p, Display::TableRowGroup, true);
    let table = p.dom.get_parent(group).unwrap();
    p.add(host, Display::None);
    let x = p.add(host, Display::TableCell);
    let heights = heights_in_two_layouts(&mut p, table, after);
    let got = (heights, seen(&p, x));
    assert_eq!(got, (vec![0.0, 0.0], false));
}

/// A slot that is a row, with an assigned block that fixup moves into a cell.
#[test]
fn slot_that_is_a_row_with_an_assigned_block_as_on_main() {
    // Main's value; the right one comes with BX-4 (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let (host, row, after) = slot_part(&mut p, Display::TableRow, true);
    let table = p.dom.get_parent(row).unwrap();
    p.add(host, Display::None);
    let x = p.add(host, Display::Block);
    p.dom
        .world_mut()
        .get::<&mut ComputedStyle>(x)
        .unwrap()
        .height = Dimension::Length(30.0);
    let heights = heights_in_two_layouts(&mut p, table, after);
    let got = (heights, seen(&p, x));
    assert_eq!(got, (vec![0.0, 0.0], false));
}

/// A slot that is the table gets cell X; then a row R of one cell and a cell Y are
/// assigned after it. Each cell: whether it is in the flat tree, and its offset from the
/// table's top if it has a box.
#[test]
fn row_and_cell_assigned_after_a_moved_cell_to_a_slot_that_is_the_table_as_on_main() {
    // Main's value; the right one comes with BX-4 (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let (host, table, after) = slot_part(&mut p, Display::Table, false);
    let x = p.add(host, Display::TableCell);
    p.layout();
    let row = p.add(host, Display::TableRow);
    let r = p.add(row, Display::TableCell);
    let y = p.add(host, Display::TableCell);
    let heights = heights_in_two_layouts(&mut p, table, after);
    let top = p.origin(table).1;
    let cells: Vec<(bool, Option<f32>)> = [x, r, y]
        .iter()
        .map(|&cell| {
            let layout_box = p.dom.world().get::<&LayoutBox>(cell);
            let offset = layout_box.ok().map(|lb| lb.content.origin.y - top);
            (seen(&p, cell), offset)
        })
        .collect();
    assert_eq!(
        (heights, cells),
        (
            vec![60.0, 30.0],
            vec![(false, None), (true, Some(0.0)), (false, None)]
        )
    );
}

/// A slot that is the table, with a fallback cell F, gets cell X; X is then removed from
/// the host, so nothing is assigned.
#[test]
fn slot_that_is_the_table_after_its_moved_cell_is_removed_as_on_main() {
    // Main's value; the right one comes with BX-4 (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let (host, table, after) = slot_part(&mut p, Display::Table, false);
    let f = p.add(table, Display::TableCell);
    let x = p.add(host, Display::TableCell);
    p.layout();
    let first = p.origin(after).1 - p.origin(table).1;
    let home = p.dom.get_parent(x).unwrap();
    assert!(p.dom.remove_child(home, x));
    let heights = heights_in_two_layouts(&mut p, table, after);
    let got = (first, heights, seen(&p, f));
    assert_eq!(got, (30.0, vec![30.0, 30.0], true));
}

/// A slot that is a row group gets a hidden node and cell X, and then becomes a
/// `contents` element.
#[test]
fn slot_row_group_that_becomes_contents_after_its_cell_moves_as_on_main() {
    // Main's value; the right one comes with BX-4 (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let (host, group, after) = slot_part(&mut p, Display::TableRowGroup, true);
    let table = p.dom.get_parent(group).unwrap();
    p.add(host, Display::None);
    let x = p.add(host, Display::TableCell);
    p.layout();
    let first = p.origin(after).1 - p.origin(table).1;
    p.dom
        .world_mut()
        .get::<&mut ComputedStyle>(group)
        .unwrap()
        .display = Display::Contents;
    let heights = heights_in_two_layouts(&mut p, table, after);
    let got = (first, heights, seen(&p, x));
    assert_eq!(got, (0.0, vec![0.0, 0.0], false));
}

/// A slot that is the table, in a relatively positioned block of its shadow root, gets
/// cell X, and its fallback is an absolutely positioned block A holding an orphan cell C.
/// Fixup inside layout moves X into a row, so the fallback shows; A's containing block is
/// outside the table and lays A out after it. In each of two layouts: whether A and C are
/// in the flat tree, and C's offset from the table's top.
#[test]
fn positioned_fallback_keeps_its_static_position_after_slot_table_fixup() {
    // On the second layout the anonymous cell forwards A's static position
    // to the outer block. The fallback's visibility is still a BX-4 issue
    // (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let host = p.add(p.body, Display::Block);
    let root = p.dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let block = p.add(root, Display::Block);
    p.dom
        .world_mut()
        .get::<&mut ComputedStyle>(block)
        .unwrap()
        .position = Position::Relative;
    let table = p.slot(block, "");
    p.style(table, Display::Table);
    let a = p.add(table, Display::Block);
    p.dom
        .world_mut()
        .get::<&mut ComputedStyle>(a)
        .unwrap()
        .position = Position::Absolute;
    let c = p.add(a, Display::TableCell);
    p.add(host, Display::TableCell);
    let got: Vec<(bool, bool, (f32, f32))> = (0..2)
        .map(|_| {
            p.layout();
            let top = p.origin(table);
            let cell = p.origin(c);
            (seen(&p, a), seen(&p, c), (cell.0 - top.0, cell.1 - top.1))
        })
        .collect();
    assert_eq!(got, vec![(true, true, (0.0, 30.0)); 2]);
}

/// A table in a shadow root holds a `contents` slot with a fallback cell F, and cell X is
/// assigned to the slot. Fixup moves X into an anonymous row, so the slot has nothing
/// assigned and F shows after that fixup read the table's children. In each of two
/// layouts: the table's height, and whether X and F are in the flat tree.
#[test]
fn contents_slot_in_a_table_with_a_fallback_cell_as_on_main() {
    // Main's value; the right one comes with BX-4 (`#11-anonymous-table-fixup-source-preservation`).
    let mut p = Page::new();
    let host = p.add(p.body, Display::Block);
    let root = p.dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let table = p.add(root, Display::Table);
    let slot = p.slot(table, "");
    let f = p.add(slot, Display::TableCell);
    let after = p.add(root, Display::Block);
    let x = p.add(host, Display::TableCell);
    let got: Vec<(f32, bool, bool)> = (0..2)
        .map(|_| {
            p.layout();
            let height = p.origin(after).1 - p.origin(table).1;
            (height, seen(&p, x), seen(&p, f))
        })
        .collect();
    assert_eq!(got, vec![(30.0, true, true), (60.0, true, true)]);
}
