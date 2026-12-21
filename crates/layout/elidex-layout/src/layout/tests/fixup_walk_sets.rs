//! The fixup walk runs table fixup on the same parents as the fixup calls inside layout
//! (`docs/plans/2026-12-render-constructs-bx2-box-relation.md` §4.2; cells F1 to F4 of
//! §8). The `trace` of `elidex-layout-table` (feature `fixtures`, on only in test builds)
//! records each run of fixup and whether it ran inside layout, after the walk
//! (`LayoutAfterWalk`). The runs that did not are the walk's, so both sets come from one
//! record and the walk carries nothing for the test.

use super::fixup_walk::{el, styled};
use super::table_fixup::Page;
use super::*;
use elidex_ecs::AnonymousTableMarker;
use elidex_layout_block::MAX_LAYOUT_DEPTH;
use elidex_layout_table::trace;
use elidex_plugin::{Float, Position};
use std::collections::BTreeSet;

/// Run `layout`, assert that the walk and the calls inside layout ran fixup on the same
/// parents, and return them.
#[track_caller]
fn walk_equals_calls(layout: impl FnOnce()) -> BTreeSet<Entity> {
    trace::start();
    layout();
    let calls = trace::finish();
    let parents = |in_layout: bool| -> BTreeSet<Entity> {
        calls
            .iter()
            .filter(|call| call.in_layout == in_layout)
            .map(|call| call.parent)
            .collect()
    };
    let (walk, inside) = (parents(false), parents(true));
    let only = |a: &BTreeSet<Entity>, b: &BTreeSet<Entity>| -> Vec<Entity> {
        a.difference(b).copied().collect()
    };
    assert_eq!(
        only(&walk, &inside),
        Vec::new(),
        "parents only the walk visits"
    );
    assert_eq!(
        only(&inside, &walk),
        Vec::new(),
        "parents only layout visits"
    );
    walk
}

/// The parents of one screen layout of the page.
#[track_caller]
fn screen(p: &mut Page) -> BTreeSet<Entity> {
    walk_equals_calls(|| p.layout())
}

/// Whether the parent of `node` is an anonymous table wrapper.
fn wrapped(dom: &EcsDom, node: Entity) -> bool {
    dom.get_parent(node)
        .is_some_and(|parent| dom.world().get::<&AnonymousTableMarker>(parent).is_ok())
}

/// Make `node` replaced, as a stand-in for a form control: elidex-layout has no
/// `elidex-form`. Layout tells a replaced element by `is_replaced` (elidex-layout-block
/// helpers), which answers the same for `ImageData` as for `FormControlState`; layout
/// dispatch, the walk and `collect_positioned_descendants` all ask it, and
/// `dispatch_inner` picks flex, grid and table by `display` before any of them asks.
fn replaced(p: &mut Page, node: Entity) {
    let image = elidex_ecs::ImageData {
        width: 1,
        height: 1,
        pixels: vec![0; 4].into(),
    };
    p.dom.world_mut().insert_one(node, image).unwrap();
}

fn positioned(display: Display, position: Position) -> ComputedStyle {
    ComputedStyle {
        position,
        ..styled(display)
    }
}

/// Run `test` on a thread whose stack holds layout's recursion to `MAX_LAYOUT_DEPTH`.
fn on_deep_stack(test: impl FnOnce() + Send + 'static) {
    let thread = std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(test)
        .unwrap();
    if let Err(panic) = thread.join() {
        std::panic::resume_unwind(panic);
    }
}

// F1.

/// The relative block collects the fixed box through the inline
/// (`collect_positioned_descendants` passes boxes that do not own positioned descendants)
/// and lays it out with its viewport. The test states only that the walk and layout agree.
#[test]
fn fixed_box_in_a_transformed_static_inline_in_a_relative_block() {
    let mut p = Page::new();
    let body = p.body;
    let relative = el(&mut p, body, positioned(Display::Block, Position::Relative));
    let inline = el(
        &mut p,
        relative,
        ComputedStyle {
            has_transform: true,
            ..styled(Display::Inline)
        },
    );
    let fixed = el(&mut p, inline, positioned(Display::Block, Position::Fixed));
    let cell = p.add(fixed, Display::TableCell);
    let visited = screen(&mut p);
    assert_eq!(wrapped(&p.dom, cell), visited.contains(&fixed));
}

/// A replaced inline stops the collection of positioned descendants (§4.2).
#[test]
fn inline_control_that_holds_an_absolutely_positioned_box() {
    let mut p = Page::new();
    let body = p.body;
    let relative = el(&mut p, body, positioned(Display::Block, Position::Relative));
    let control = p.add(relative, Display::InlineBlock);
    replaced(&mut p, control);
    let absolute = el(
        &mut p,
        control,
        positioned(Display::Block, Position::Absolute),
    );
    let cell = p.add(absolute, Display::TableCell);
    let visited = screen(&mut p);
    assert!(!visited.contains(&absolute));
    assert!(!wrapped(&p.dom, cell));
}

/// Blocks nested to past `MAX_LAYOUT_DEPTH`; the block at layout depth `d` is dispatched at
/// `d`. Near the limit each holds an orphan cell and a table whose direct cell holds a table
/// with a direct cell. At the limit `dispatch_inner` still wraps the block's children;
/// `layout_table` returns before its fixup.
#[test]
fn nested_tables_below_at_and_above_the_depth_limit() {
    on_deep_stack(|| {
        let limit = usize::try_from(MAX_LAYOUT_DEPTH).unwrap();
        let mut p = Page::new();
        let mut parent = p.body;
        let mut near = Vec::new();
        for depth in 1..=limit + 2 {
            let block = p.add(parent, Display::Block);
            if depth + 5 >= limit {
                let orphan = p.add(block, Display::TableCell);
                let outer = p.add(block, Display::Table);
                let cell = p.add(outer, Display::TableCell);
                let inner = p.add(cell, Display::Table);
                p.add(inner, Display::TableCell);
                near.push((depth, orphan, cell));
            }
            parent = block;
        }
        screen(&mut p);
        for (depth, orphan, cell) in near {
            assert_eq!(wrapped(&p.dom, orphan), depth <= limit, "orphan at {depth}");
            assert_eq!(
                wrapped(&p.dom, cell),
                depth + 1 < limit,
                "table at {}",
                depth + 1
            );
        }
    });
}

/// A cell past `MAX_TABLE_COLS` (1000) in its row, and a row past the occupancy budget
/// (`MAX_OCCUPANCY_CELLS / MAX_TABLE_COLS`, 4000 rows, which binds before `MAX_TABLE_ROWS`)
/// are not in the grid, so nothing below them is reached. The last ones inside are.
#[test]
fn a_row_and_a_cell_past_the_table_limits() {
    let mut p = Page::new();
    let body = p.body;
    let probe = |p: &mut Page, cell: Entity| {
        let block = p.add(cell, Display::Block);
        p.add(block, Display::TableCell)
    };
    let wide = p.add(body, Display::Table);
    let row = p.add(wide, Display::TableRow);
    let cells: Vec<Entity> = (0..1001).map(|_| p.add(row, Display::TableCell)).collect();
    let column_probes = [probe(&mut p, cells[999]), probe(&mut p, cells[1000])];
    let tall = p.add(body, Display::Table);
    let cells: Vec<Entity> = (0..4001)
        .map(|_| {
            let row = p.add(tall, Display::TableRow);
            p.add(row, Display::TableCell)
        })
        .collect();
    let row_probes = [probe(&mut p, cells[3999]), probe(&mut p, cells[4000])];
    screen(&mut p);
    for [inside, past] in [column_probes, row_probes] {
        assert!(wrapped(&p.dom, inside));
        assert!(!wrapped(&p.dom, past));
    }
}

// F2.

/// Layout does not reach a block inside an inline element, so its cell is not wrapped; in
/// an inline-block the block is reached and its cell is wrapped. A cell directly in an
/// inline-block is not wrapped: the display filter of `dispatch_inner` leaves out
/// inline-blocks.
#[test]
fn cell_in_a_block_in_an_inline_and_in_an_inline_block() {
    let mut p = Page::new();
    let body = p.body;
    let cell_in = |p: &mut Page, display: Display, through_block: bool| {
        let line = p.add(body, Display::Block);
        let holder = p.add(line, display);
        let parent = if through_block {
            p.add(holder, Display::Block)
        } else {
            holder
        };
        p.add(parent, Display::TableCell)
    };
    let in_inline = cell_in(&mut p, Display::Inline, true);
    let in_inline_block = cell_in(&mut p, Display::InlineBlock, true);
    let direct = cell_in(&mut p, Display::InlineBlock, false);
    screen(&mut p);
    assert!(!wrapped(&p.dom, in_inline));
    assert!(wrapped(&p.dom, in_inline_block));
    assert!(!wrapped(&p.dom, direct));
}

// F3.

/// A `block` control wraps its direct children and lays out nothing below them; as `flex`
/// it is a container, the walk goes on, and the wrapper made while it was `block` stays.
#[test]
fn control_that_becomes_flex() {
    let mut p = Page::new();
    let body = p.body;
    let button = p.add(body, Display::Block);
    replaced(&mut p, button);
    let outer = p.add(button, Display::TableCell);
    let block = p.add(outer, Display::Block);
    let inner = p.add(block, Display::TableCell);
    screen(&mut p);
    assert!(wrapped(&p.dom, outer));
    assert!(!wrapped(&p.dom, inner));
    let row = p.dom.get_parent(outer).unwrap();
    let table = p.dom.get_parent(row);
    p.dom
        .world_mut()
        .insert_one(button, styled(Display::Flex))
        .unwrap();
    screen(&mut p);
    assert_eq!(p.dom.get_parent(row), table);
    assert!(wrapped(&p.dom, outer));
    assert!(wrapped(&p.dom, inner));
}

/// A `flex` control from the start: a direct cell computes to `block` (it is a flex item)
/// and gets no wrapper; a cell in a block child gets one.
#[test]
fn control_that_is_flex() {
    let mut p = Page::new();
    let body = p.body;
    let button = p.add(body, Display::Flex);
    replaced(&mut p, button);
    let item = p.add(button, Display::Block);
    let block = p.add(button, Display::Block);
    let cell = p.add(block, Display::TableCell);
    screen(&mut p);
    assert!(!wrapped(&p.dom, item));
    assert!(wrapped(&p.dom, cell));
}

// F2b.

/// An orphan cell in an absolutely positioned box is wrapped when a containing block lays
/// the box out: a static inline passes it to the document, and a relative block lays it
/// out. A relative inline owns no positioned descendants, so the document collects through
/// it; for that case the test states only that the walk and layout agree.
#[test]
fn absolutely_positioned_box_in_an_inline_and_in_a_block() {
    for (parent, reached) in [
        (positioned(Display::Inline, Position::Static), Some(true)),
        (positioned(Display::Inline, Position::Relative), None),
        (positioned(Display::Block, Position::Relative), Some(true)),
    ] {
        let mut p = Page::new();
        let body = p.body;
        let parent = el(&mut p, body, parent);
        let absolute = el(
            &mut p,
            parent,
            positioned(Display::Block, Position::Absolute),
        );
        let cell = p.add(absolute, Display::TableCell);
        let visited = screen(&mut p);
        let reached = reached.unwrap_or_else(|| visited.contains(&absolute));
        assert_eq!(visited.contains(&absolute), reached);
        assert_eq!(wrapped(&p.dom, cell), reached);
    }
}

// F2c.

/// A page with an `html` element: an orphan cell in an absolutely positioned and in a fixed
/// box whose ancestors are all static. The document lays both out, on screen and in print.
#[test]
fn positioned_boxes_with_static_ancestors_on_screen_and_in_print() {
    for print in [false, true] {
        let (mut dom, _root, _html, body) = build_styled_dom();
        let add = |dom: &mut EcsDom, parent: Entity, style: ComputedStyle| {
            let node = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(parent, node));
            dom.world_mut().insert_one(node, style).unwrap();
            node
        };
        let boxes = [Position::Absolute, Position::Fixed]
            .map(|position| add(&mut dom, body, positioned(Display::Block, position)));
        let cells = boxes.map(|node| add(&mut dom, node, styled(Display::TableCell)));
        let fonts = FontDatabase::new();
        let visited = walk_equals_calls(|| {
            if print {
                let pages = elidex_style::page::fixture(816.0, 1056.0, 50.0, "");
                layout_paged(&mut dom, &pages, &fonts);
            } else {
                layout_tree(&mut dom, Size::new(400.0, 400.0), &fonts);
            }
        });
        for (node, cell) in boxes.into_iter().zip(cells) {
            assert!(visited.contains(&node), "print: {print}");
            assert!(wrapped(&dom, cell), "print: {print}");
        }
    }
}

// F4.

/// An orphan row in a positioned box, a float, a grid item, a caption and a nested cell.
/// The first three wrap it; a caption and a cell do not (the display filter of
/// `dispatch_inner`).
#[test]
fn orphan_row_in_each_kind_of_container() {
    let mut p = Page::new();
    let body = p.body;
    let absolute = el(&mut p, body, positioned(Display::Block, Position::Absolute));
    let float = el(
        &mut p,
        body,
        ComputedStyle {
            float: Float::Left,
            ..styled(Display::Block)
        },
    );
    let grid = p.add(body, Display::Grid);
    let item = p.add(grid, Display::Block);
    let table = p.add(body, Display::Table);
    let caption = p.add(table, Display::TableCaption);
    let row = p.add(table, Display::TableRow);
    let cell = p.add(row, Display::TableCell);
    let orphan_row = |p: &mut Page, parent: Entity| {
        let row = p.add(parent, Display::TableRow);
        p.add(row, Display::TableCell);
        row
    };
    let wrapping = [absolute, float, item].map(|parent| orphan_row(&mut p, parent));
    let filtered = [caption, cell].map(|parent| orphan_row(&mut p, parent));
    let visited = screen(&mut p);
    for parent in [absolute, float, item] {
        assert!(visited.contains(&parent));
    }
    for row in wrapping {
        assert!(wrapped(&p.dom, row));
    }
    for row in filtered {
        assert!(!wrapped(&p.dom, row));
    }
}
