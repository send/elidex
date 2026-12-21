//! Table fixup runs before layout measures anything (CSS Tables 3 §2.2.1: fixup is part
//! of box generation, and sizes are measured on boxes). So the first layout of a page
//! gives what every later layout of the unchanged page gives.

use super::table_fixup::Page;
use super::*;
use elidex_plugin::{Float, Position};

/// A child of `parent` with this style.
fn el(p: &mut Page, parent: Entity, style: ComputedStyle) -> Entity {
    let node = p.add(parent, style.display);
    p.dom.world_mut().insert_one(node, style).unwrap();
    node
}

fn styled(display: Display) -> ComputedStyle {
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
            width: Dimension::Length(width),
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

#[test]
fn non_cell_in_a_row_is_measured_in_its_cell() {
    let mut p = Page::new();
    let body = p.body;
    let table = el(&mut p, body, styled(Display::InlineTable));
    let row = el(&mut p, table, styled(Display::TableRow));
    cell(&mut p, row, Display::TableCell, 30.0);
    cell(&mut p, row, Display::Block, 70.0);
    let [first, second] = widths_twice(&mut p, &[table]);
    assert_eq!([first[0], second[0]], [100.0, 100.0]);
}

/// Orphan cells in `container` (a child of the body with this style), measured by the
/// container's sizing.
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

// The widths of the containers below are wrong for another reason: `max_content_width` does
// not read table structure (`#11-inline-atomic-intrinsic-contribution`).

#[test]
fn orphan_cells_in_a_float_are_measured_after_fixup() {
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
    let [first, second] = orphan_cells_in(
        ComputedStyle {
            position: Position::Absolute,
            ..styled(Display::Block)
        },
        false,
    );
    assert_eq!(first, second);
}

#[test]
fn orphan_cells_in_a_flex_item_are_measured_after_fixup() {
    let [first, second] = orphan_cells_in(styled(Display::Flex), true);
    assert_eq!(first, second);
}

#[test]
fn orphan_cells_in_a_grid_item_are_measured_after_fixup() {
    let [first, second] = orphan_cells_in(styled(Display::Grid), true);
    assert_eq!(first, second);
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
