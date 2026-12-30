//! After the fixup walk, table layout and the measure only read the rows and cells, except
//! for a table that the walk left out and what is below it (CSS Tables 3 §2.2.1).

use super::table_fixup::Page;
use super::*;
use crate::intrinsic::TRACK_MEASURES;
use elidex_ecs::AnonymousTableMarker;
use elidex_layout_table::trace::{self, FixupCall};
use elidex_plugin::{Position, VerticalAlign};

/// Whether the parent of `node` is an anonymous table wrapper.
fn wrapped(dom: &EcsDom, node: Entity) -> bool {
    dom.get_parent(node)
        .is_some_and(|parent| dom.world().get::<&AnonymousTableMarker>(parent).is_ok())
}

/// The border box of `node` as `[x, y, width, height]`.
fn rect(p: &Page, node: Entity) -> [f32; 4] {
    let r = get_layout(&p.dom, node).border_box();
    [r.origin.x, r.origin.y, r.size.width, r.size.height]
}

fn parent(p: &Page, node: Entity) -> Entity {
    p.dom.get_parent(node).unwrap()
}

fn top_aligned(p: &mut Page, node: Entity) {
    p.dom
        .world()
        .get::<&mut ComputedStyle>(node)
        .unwrap()
        .vertical_align = VerticalAlign::Top;
}

/// ```text
/// table
///   row group: D, row [E, "x"], row [H, table N [I, J]]
///   A, contents [B]
/// ```
/// `A` to `J` are cells of 40px by 30px.
struct Loose {
    table: Entity,
    group: Entity,
    nested: Entity,
    text: Entity,
    /// `A`, `B`, `D`, `E`, `H`, `I`, `J`.
    cells: [Entity; 7],
}

/// The page with its table in an inline-block, which asks the table for its content sizes.
#[allow(clippy::many_single_char_names)] // The names of the drawing above.
fn loose() -> (Page, Loose) {
    let mut p = Page::new();
    let holder = p.add(p.body, Display::InlineBlock);
    let table = p.add(holder, Display::Table);
    let group = p.add(table, Display::TableRowGroup);
    let d = p.add(group, Display::TableCell);
    let second = p.add(group, Display::TableRow);
    let e = p.add(second, Display::TableCell);
    let text = p.text(second, "x");
    let third = p.add(group, Display::TableRow);
    let h = p.add(third, Display::TableCell);
    let nested = p.add(third, Display::Table);
    let i = p.add(nested, Display::TableCell);
    let j = p.add(nested, Display::TableCell);
    let a = p.add(table, Display::TableCell);
    let contents = p.add(table, Display::Contents);
    let b = p.add(contents, Display::TableCell);
    // Their row is aligned by the baseline of the other cell alone, which moves nothing.
    top_aligned(&mut p, e);
    top_aligned(&mut p, h);
    let loose = Loose {
        table,
        group,
        nested,
        text,
        cells: [a, b, d, e, h, i, j],
    };
    (p, loose)
}

/// The tables, row groups and rows of the flat tree below `node`, `node` included.
fn table_parts(p: &Page, node: Entity) -> Vec<Entity> {
    let parts = [Display::Table, Display::TableRowGroup, Display::TableRow];
    p.flat(node)
        .into_iter()
        .filter(|&part| {
            p.dom
                .world()
                .get::<&ComputedStyle>(part)
                .is_ok_and(|style| parts.contains(&style.display))
        })
        .collect()
}

/// The fixup calls and reads of one layout.
fn traced(p: &mut Page) -> Vec<FixupCall> {
    trace::start();
    p.layout();
    trace::finish()
}

#[test]
fn layout_and_the_measure_only_read_the_loose_cells_that_the_walk_wrapped() {
    let (mut p, loose) = loose();
    for _ in 0..2 {
        TRACK_MEASURES.set((Some(loose.table), 0));
        let calls = traced(&mut p);
        assert!(TRACK_MEASURES.replace((None, 0)).1 > 0, "not measured");
        let parts = table_parts(&p, loose.table);
        // Two tables, one row group, four rows of the outer table, one of the nested.
        assert_eq!(parts.len(), 8);
        for part in parts {
            let inside = |read_only| {
                calls
                    .iter()
                    .filter(|c| c.parent == part && c.in_layout && c.read_only == read_only)
                    .count()
            };
            assert_eq!(inside(false), 0, "fixup inside layout on {part:?}");
            assert!(inside(true) > 0, "{part:?} is not read");
        }
    }
}

#[test]
fn fixup_runs_inside_layout_for_a_table_with_a_slot_among_its_parts() {
    let mut p = Page::new();
    let table = p.add(p.body, Display::Table);
    p.slot(table, "");
    p.add(table, Display::TableCell);
    let calls = traced(&mut p);
    let inside = |c: &&FixupCall| c.parent == table && c.in_layout;
    assert!(calls.iter().filter(inside).count() > 0);
    assert!(calls.iter().filter(inside).all(|c| !c.read_only));
}

/// CSS Tables 3 §2.2.1. Step 2.1 puts `A` and `B` (a `contents` element has no box) in one
/// row, step 2.2 puts `D` in a row of the group, step 2.3 puts `"x"` and the table N in a
/// cell each, and step 3.1 has nothing left to do for `I` and `J`, which step 2.1 put in a
/// row of N. So the rows are [D], [E, "x"], [H, N] and [A, B], in this order, each 30px
/// high.
///
/// Both columns are 40px wide. In the second, `B` states 40px, so the column is constrained,
/// and a cell without a width, such as the one of N, adds only its minimum (§3.8.2), here 0.
/// N gets the 40px of its cell, which its two empty cells share.
#[test]
#[allow(clippy::many_single_char_names)] // The names of [`Loose`].
fn loose_table_parts_give_the_boxes_of_the_fixup_algorithm() {
    let (mut p, loose) = loose();
    for layout in 0..2 {
        p.layout();
        let [a, b, d, e, h, i, j] = loose.cells;
        assert_eq!(parent(&p, a), parent(&p, b), "{layout}");
        assert!([a, b, d, i, j].iter().all(|&cell| wrapped(&p.dom, cell)));
        let text_cell = parent(&p, loose.text);
        let nested_cell = parent(&p, loose.nested);
        assert!(wrapped(&p.dom, loose.text) && wrapped(&p.dom, loose.nested));
        for wrapper in [text_cell, nested_cell] {
            let display = p
                .dom
                .world()
                .get::<&ComputedStyle>(wrapper)
                .unwrap()
                .display;
            assert_eq!(display, Display::TableCell);
        }
        let rows = [d, e, h, a].map(|cell| parent(&p, cell));
        let order: Vec<Entity> = p
            .flat(loose.table)
            .into_iter()
            .filter(|node| rows.contains(node))
            .collect();
        assert_eq!(order, rows, "{layout}");

        let boxes = [
            (loose.table, [0.0, 0.0, 80.0, 120.0]),
            (loose.group, [0.0, 0.0, 80.0, 90.0]),
            (rows[0], [0.0, 0.0, 80.0, 30.0]),
            (d, [0.0, 0.0, 40.0, 30.0]),
            (rows[1], [0.0, 30.0, 80.0, 30.0]),
            (e, [0.0, 30.0, 40.0, 30.0]),
            (text_cell, [40.0, 30.0, 40.0, 30.0]),
            (rows[2], [0.0, 60.0, 80.0, 30.0]),
            (h, [0.0, 60.0, 40.0, 30.0]),
            (nested_cell, [40.0, 60.0, 40.0, 30.0]),
            (loose.nested, [40.0, 60.0, 40.0, 30.0]),
            (parent(&p, i), [40.0, 60.0, 40.0, 30.0]),
            (i, [40.0, 60.0, 20.0, 30.0]),
            (j, [60.0, 60.0, 20.0, 30.0]),
            (rows[3], [0.0, 90.0, 80.0, 30.0]),
            (a, [0.0, 90.0, 40.0, 30.0]),
            (b, [40.0, 90.0, 40.0, 30.0]),
        ];
        for (index, (node, expected)) in boxes.into_iter().enumerate() {
            assert_eq!(rect(&p, node), expected, "box {index}, layout {layout}");
        }
    }
}

#[test]
fn table_below_a_left_out_table_keeps_its_wrapped_cells() {
    let mut p = Page::new();
    let outer = p.add(p.body, Display::Table);
    let row = p.add(outer, Display::TableRow);
    p.slot(row, "");
    let cell = p.add(row, Display::TableCell);
    let inner = p.add(cell, Display::Table);
    let cells = [(); 2].map(|()| p.add(inner, Display::TableCell));
    for layout in 0..2 {
        let trace = traced(&mut p);
        // The first layout moves the slot into a cell, so the next walk visits the tables.
        let fixed = |c: &FixupCall| c.parent == inner && c.in_layout && !c.read_only;
        assert_eq!(trace.iter().any(fixed), layout == 0);
        assert!(cells.iter().all(|&cell| wrapped(&p.dom, cell)));
        p.assert_one_row(&cells);
    }
}

#[test]
fn loose_cell_added_between_two_layouts_is_in_the_next_rows() {
    let mut p = Page::new();
    let holder = p.add(p.body, Display::InlineBlock);
    let table = p.add(holder, Display::Table);
    let group = p.add(table, Display::TableRowGroup);
    let row = p.add(group, Display::TableRow);
    let x = p.add(row, Display::TableCell);
    p.layout();
    let y = p.add(group, Display::TableCell);
    p.layout();
    assert_eq!(rect(&p, x), [0.0, 0.0, 40.0, 30.0]);
    assert_eq!(rect(&p, y), [0.0, 30.0, 40.0, 30.0]);
    let z = p.add(table, Display::TableCell);
    p.layout();
    assert_eq!(rect(&p, y), [0.0, 30.0, 40.0, 30.0]);
    assert_eq!(rect(&p, z), [0.0, 60.0, 40.0, 30.0]);
    assert!(wrapped(&p.dom, y) && wrapped(&p.dom, z));
}

/// The mark ends with the layout, so a measure that is asked later has had no walk.
#[test]
fn measure_without_a_walk_wraps_loose_cells() {
    let mut p = Page::new();
    p.layout();
    let table = p.add(p.body, Display::Table);
    let cells = [(); 2].map(|()| p.add(table, Display::TableCell));
    let fonts = FontDatabase::new();
    let env = elidex_layout_block::LayoutEnv {
        font_db: &fonts,
        dispatch: crate::formatting::DISPATCH,
        depth: 0,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        layout_generation: 0,
        is_probe: false,
        no_probe: elidex_layout_block::NoProbe::Off,
        in_cell_question: false,
        max_only: false,
        measures_cell: false,
    };
    let flow = elidex_plugin::WritingModeContext::new(
        elidex_plugin::WritingMode::HorizontalTb,
        elidex_plugin::Direction::Ltr,
    );
    let indefinite = Size {
        width: None,
        height: None,
    };
    let sizes = elidex_layout_block::intrinsic::intrinsic_contribution(
        &mut p.dom, table, flow, indefinite, &env,
    );
    assert!(cells.iter().all(|&cell| wrapped(&p.dom, cell)));
    assert_eq!(sizes.max_content, 80.0);
}

#[test]
fn loose_cells_get_their_row_in_print() {
    let mut p = Page::new();
    let table = p.add(p.body, Display::Table);
    let cells = [(); 2].map(|()| p.add(table, Display::TableCell));
    let pages = elidex_style::page::fixture(816.0, 1056.0, 50.0, "");
    let _ = layout_paged(&mut p.dom, &pages, &FontDatabase::new());
    assert!(cells.iter().all(|&cell| wrapped(&p.dom, cell)));
    p.assert_one_row(&cells);
}

/// The margins leave no page area, so there is no walk and nothing is laid out.
#[test]
fn print_without_a_page_area_does_not_panic() {
    let mut p = Page::new();
    let table = p.add(p.body, Display::Table);
    let cell = p.add(table, Display::TableCell);
    let pages = elidex_style::page::fixture(100.0, 100.0, 50.0, "");
    let _ = layout_paged(&mut p.dom, &pages, &FontDatabase::new());
    assert!(!wrapped(&p.dom, cell));
}

/// An absolutely positioned table in `holder`, with a slot among its parts and two loose
/// cells.
fn positioned_slot_table(p: &mut Page, holder: Entity) -> [Entity; 2] {
    let table = p.add(holder, Display::Table);
    p.dom
        .world()
        .get::<&mut ComputedStyle>(table)
        .unwrap()
        .position = Position::Absolute;
    p.slot(table, "");
    [(); 2].map(|()| p.add(table, Display::TableCell))
}

#[test]
fn positioned_table_with_a_slot_wraps_its_loose_cells() {
    for place in ["block", "cell", "shadow tree"] {
        let mut p = Page::new();
        let holder = if place == "cell" {
            let table = p.add(p.body, Display::Table);
            let row = p.add(table, Display::TableRow);
            p.add(row, Display::TableCell)
        } else {
            let block = p.add(p.body, Display::Block);
            p.dom
                .world()
                .get::<&mut ComputedStyle>(block)
                .unwrap()
                .position = Position::Relative;
            if place == "shadow tree" {
                let open = elidex_ecs::ShadowRootMode::Open;
                p.dom.attach_shadow(block, open).unwrap()
            } else {
                block
            }
        };
        let cells = positioned_slot_table(&mut p, holder);
        for _ in 0..2 {
            p.layout();
            assert!(
                cells.iter().all(|&cell| wrapped(&p.dom, cell)),
                "in a {place}"
            );
            p.assert_one_row(&cells);
        }
    }
}
