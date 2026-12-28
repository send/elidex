//! Table fixup runs before layout measures anything (CSS Tables 3 §2.2.1: fixup is part
//! of box generation, and sizes are measured on boxes). So the first layout of a page
//! gives what every later layout of the unchanged page gives.

use super::table_fixup::Page;
use super::*;
use elidex_plugin::{Float, Position};

/// A child of `parent` with this style.
pub(super) fn el(p: &mut Page, parent: Entity, style: ComputedStyle) -> Entity {
    let node = p.add(parent, style.display);
    p.dom.world_mut().insert_one(node, style).unwrap();
    node
}

pub(super) fn styled(display: Display) -> ComputedStyle {
    ComputedStyle {
        display,
        ..Default::default()
    }
}

/// An auto-width box with this `display` that holds one `width`-wide block. (An
/// inline-block would not do: its intrinsic contribution is a separate defect,
/// `#11-inline-atomic-intrinsic-contribution`.)
fn cell(p: &mut Page, parent: Entity, display: Display, width: f32) -> Entity {
    let cell = el(p, parent, styled(display));
    el(
        p,
        cell,
        ComputedStyle {
            width: Dimension::Length(f64::from(width)),
            height: Dimension::Length(10.0),
            ..styled(Display::Block)
        },
    );
    cell
}

/// Two cells, 30px and 70px wide, as direct children of `parent`.
fn two_cells(p: &mut Page, parent: Entity) -> [Entity; 2] {
    [
        cell(p, parent, Display::TableCell, 30.0),
        cell(p, parent, Display::TableCell, 70.0),
    ]
}

/// The border-box widths of `nodes` in two layouts of the unchanged page.
fn widths_twice(p: &mut Page, nodes: &[Entity]) -> [Vec<f32>; 2] {
    [(); 2].map(|()| {
        p.layout();
        nodes
            .iter()
            .map(|&node| get_layout(&p.dom, node).border_box().size.width)
            .collect()
    })
}

#[test]
fn inline_table_of_two_direct_cells_is_as_wide_as_both_in_its_first_layout() {
    let mut p = Page::new();
    let body = p.body;
    let table = el(&mut p, body, styled(Display::InlineTable));
    two_cells(&mut p, table);
    let [first, second] = widths_twice(&mut p, &[table]);
    assert_eq!([first[0], second[0]], [100.0, 100.0]);
}

#[test]
fn non_row_in_a_row_group_is_measured_in_its_row() {
    let mut p = Page::new();
    let body = p.body;
    let table = el(&mut p, body, styled(Display::InlineTable));
    let group = el(&mut p, table, styled(Display::TableRowGroup));
    two_cells(&mut p, group);
    let [first, second] = widths_twice(&mut p, &[table]);
    assert_eq!([first[0], second[0]], [100.0, 100.0]);
}

/// Two adjacent non-cells in a row share one anonymous cell, so the table is as wide as
/// the cell and the wider block of the two, not as all three.
#[test]
fn non_cells_in_a_row_are_measured_in_one_cell() {
    let mut p = Page::new();
    let body = p.body;
    let table = el(&mut p, body, styled(Display::InlineTable));
    let row = el(&mut p, table, styled(Display::TableRow));
    cell(&mut p, row, Display::TableCell, 30.0);
    cell(&mut p, row, Display::Block, 30.0);
    cell(&mut p, row, Display::Block, 70.0);
    let [first, second] = widths_twice(&mut p, &[table]);
    assert_eq!([first[0], second[0]], [100.0, 100.0]);
}

/// Orphan cells in `container` (a child of the body with this style), measured by the
/// container's sizing. With `item`, the cells are in a block that is the container's one
/// child.
fn orphan_cells_in(container: ComputedStyle, item: bool) -> [Vec<f32>; 2] {
    let mut p = Page::new();
    let body = p.body;
    let outer = el(&mut p, body, container);
    let parent = if item {
        el(&mut p, outer, styled(Display::Block))
    } else {
        outer
    };
    let [a, b] = two_cells(&mut p, parent);
    widths_twice(&mut p, &[outer, parent, a, b])
}

// A float and an absolutely positioned box are 70px wide where the anonymous table they
// hold is 100px: their shrink-to-fit measure, `max_content_width`, reads no table
// structure (`#11-intrinsic-contribution-producer`, row 9 of its plan).

#[test]
fn orphan_cells_in_a_float_are_measured_after_fixup() {
    // Cannot be red before the walk: `max_content_width` gives the same width whether the
    // cells are wrapped or not, and the float wraps them before laying them out.
    let [first, second] = orphan_cells_in(
        ComputedStyle {
            float: Float::Left,
            ..styled(Display::Block)
        },
        false,
    );
    assert_eq!(first, second);
}

#[test]
fn orphan_cells_in_an_absolutely_positioned_box_are_measured_after_fixup() {
    // Cannot be red before the walk: `max_content_width` gives the same width whether the
    // cells are wrapped or not, and the box wraps them before laying them out.
    let [first, second] = orphan_cells_in(
        ComputedStyle {
            position: Position::Absolute,
            ..styled(Display::Block)
        },
        false,
    );
    assert_eq!(first, second);
}

// The containers below are inline-level, so their one item is measured for the
// container's shrink-to-fit width. (In a block-level flex or grid container the item is
// stretched to the container, and its measure does not show in any width.)

#[test]
fn orphan_cells_in_a_flex_item_are_measured_after_fixup() {
    let [first, second] = orphan_cells_in(styled(Display::InlineFlex), true);
    assert_eq!(first, second);
    assert_eq!(first[..2], [100.0, 100.0]);
}

#[test]
fn orphan_cells_in_a_grid_item_are_measured_after_fixup() {
    let [first, second] = orphan_cells_in(styled(Display::InlineGrid), true);
    assert_eq!(first, second);
    assert_eq!(first[..2], [100.0, 100.0]);
}

#[test]
fn absolutely_positioned_child_between_two_direct_cells() {
    let mut p = Page::new();
    let body = p.body;
    let table = el(&mut p, body, styled(Display::InlineTable));
    let a = cell(&mut p, table, Display::TableCell, 30.0);
    let abs = cell(&mut p, table, Display::Block, 5.0);
    let mut style = get_style_of(&p, abs);
    style.position = Position::Absolute;
    p.dom.world_mut().insert_one(abs, style).unwrap();
    let b = cell(&mut p, table, Display::TableCell, 70.0);
    let [first, second] = widths_twice(&mut p, &[table, a, b, abs]);
    assert_eq!(first, second);
}

fn get_style_of(p: &Page, node: Entity) -> ComputedStyle {
    (*p.dom.world().get::<&ComputedStyle>(node).unwrap()).clone()
}

/// F5 (`docs/plans/2026-12-render-constructs-bx2-box-relation.md` §8): fixup writes the tree
/// in the first layout, and a second layout of the unchanged page writes nothing — also
/// below a scroll container and below a box that is measured for shrink-to-fit.
#[test]
fn page_laid_out_twice_is_written_to_only_in_the_first_layout() {
    let mut p = Page::new();
    let body = p.body;
    let table = el(&mut p, body, styled(Display::InlineTable));
    two_cells(&mut p, table);
    let scroller = el(
        &mut p,
        body,
        ComputedStyle {
            overflow_x: elidex_plugin::Overflow::Scroll,
            overflow_y: elidex_plugin::Overflow::Scroll,
            height: Dimension::Length(50.0),
            ..styled(Display::Block)
        },
    );
    let group = el(&mut p, scroller, styled(Display::TableRowGroup));
    two_cells(&mut p, group);
    let probe = el(&mut p, body, styled(Display::InlineFlex));
    let item = el(&mut p, probe, styled(Display::Block));
    let row = el(&mut p, item, styled(Display::TableRow));
    cell(&mut p, row, Display::TableCell, 30.0);
    cell(&mut p, row, Display::Block, 70.0);
    let before = p.dom.inclusive_descendants_version(body);
    p.layout();
    let after_first = p.dom.inclusive_descendants_version(body);
    assert_ne!(
        after_first, before,
        "fixup writes the tree in the first layout"
    );
    let tree = p.flat(body);
    p.layout();
    assert_eq!(p.flat(body), tree);
    assert_eq!(p.dom.inclusive_descendants_version(body), after_first);
}

/// An absolutely positioned block holding an orphan cell, in a relatively positioned
/// `owner` (a row, or a row group whose row is `row`) beside a cell. `layout_table` lays
/// out the block after the rows are placed, with `owner` as its containing block; the
/// walk visits it there too, so the orphan cell is wrapped before layout. Widths of the
/// table, the block and the orphan cell in two layouts.
fn positioned_block_in_a_relative_part(group: bool) -> [Vec<f32>; 2] {
    let mut p = Page::new();
    let body = p.body;
    let table = el(&mut p, body, styled(Display::InlineTable));
    let relative = |display| ComputedStyle {
        position: Position::Relative,
        ..styled(display)
    };
    let row = if group {
        let owner = el(&mut p, table, relative(Display::TableRowGroup));
        el(&mut p, owner, styled(Display::TableRow))
    } else {
        el(&mut p, table, relative(Display::TableRow))
    };
    cell(&mut p, row, Display::TableCell, 30.0);
    let abs = el(
        &mut p,
        row,
        ComputedStyle {
            position: Position::Absolute,
            ..styled(Display::Block)
        },
    );
    let orphan = cell(&mut p, abs, Display::TableCell, 20.0);
    widths_twice(&mut p, &[table, abs, orphan])
}

#[test]
fn positioned_block_in_a_relative_row_is_measured_after_fixup() {
    let [first, second] = positioned_block_in_a_relative_part(false);
    assert_eq!(first, second);
}

#[test]
fn positioned_block_in_a_relative_row_group_is_measured_after_fixup() {
    let [first, second] = positioned_block_in_a_relative_part(true);
    assert_eq!(first, second);
}

#[test]
fn contents_position_does_not_hide_orphan_cells_from_the_walk() {
    use crate::layout::fixup_walk::{fixup_before_layout, Entry};
    for position in [Position::Static, Position::Absolute, Position::Fixed] {
        let mut p = Page::new();
        let body = p.body;
        let block = el(
            &mut p,
            body,
            ComputedStyle {
                position: Position::Relative,
                ..styled(Display::Block)
            },
        );
        let wrapper = el(
            &mut p,
            block,
            ComputedStyle {
                position,
                ..styled(Display::Contents)
            },
        );
        let boxes = [Position::Absolute, Position::Fixed].map(|position| {
            let inner = el(
                &mut p,
                wrapper,
                ComputedStyle {
                    position,
                    ..styled(Display::Block)
                },
            );
            (inner, cell(&mut p, inner, Display::TableCell, 30.))
        });
        let doc = p.dom.document_root().unwrap();
        fixup_before_layout(&mut p.dom, doc, Entry::Screen);
        for (inner, cell) in boxes {
            let row = p.dom.flat_tree_parent(cell).unwrap();
            assert_ne!(row, inner, "{position:?}");
            assert_eq!(get_style_of(&p, row).display, Display::TableRow);
        }
        p.layout();
        for (inner, cell) in boxes {
            for node in [inner, cell] {
                assert!((get_layout(&p.dom, node).border_box().size.width - 30.).abs() < 0.01);
            }
        }
    }
}
