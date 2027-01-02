//! The used widths of the columns of an `auto` table (CSS Tables 3 §3.9.3), from the cells'
//! content sizes, and what the cells' questions cost.

use super::column_flex_cross::{Page, VIEWPORT};
use super::fixup_walk_sets::on_deep_stack;
use super::table_measure::{
    cell, check_columns, near, table, Block, Cell, Col, Group, Pair, Part, Row, NO_SPACING, ROOM,
    TWO,
};
use super::*;
use crate::intrinsic::TRACK_MEASURES;
use elidex_layout_block::MAX_LAYOUT_DEPTH;
use std::fmt::Write as _;

const C100: Part<'_> = Col("width:100px", 1);
/// Auto columns with other maxima.
const UNEQUAL: Part<'_> = Row(&[cell(10), cell(30)]);
/// A cell over both columns, then a row with a cell in the first only.
const OVER_BOTH: [Part<'_>; 2] = [Row(&[(Block(100, 10), 2, 1, "")]), Row(&[cell(40)])];
const EMPTY_OVER_BOTH: [Part<'_>; 2] = [Row(&[(Block(0, 10), 2, 1, "")]), Row(&[cell(0)])];

#[test]
fn each_guess_and_the_mix_of_auto_columns() {
    check_columns(&[
        ("width:60px", &[ROOM], &[40., 40.]),
        ("width:80px", &[ROOM], &[40., 40.]),
        ("width:100px", &[ROOM], &[40., 60.]),
        ("width:120px", &[ROOM], &[40., 80.]),
    ]);
}

/// The first column is constrained and has 60 to 100, the second 50 to 100: up to 150 only
/// the first grows, then the second.
#[test]
fn a_constrained_column_gets_its_maximum_before_an_auto_column_grows() {
    let span = Row(&[(Pair(100), 2, 1, "")]);
    let row = Row(&[cell(10), cell(10)]);
    let parts = &[Col("width:60px", 1), span, row];
    check_columns(&[
        ("width:100px", parts, &[60., 50.]),
        ("width:130px", parts, &[80., 50.]),
        ("width:150px", parts, &[100., 50.]),
        ("width:175px", parts, &[100., 75.]),
        ("width:200px", parts, &[100., 100.]),
        ("width:300px", parts, &[100., 200.]),
    ]);
}

/// §3.9.3.2 rule 1: "in proportion to max-content width".
#[test]
fn space_left_over_goes_to_auto_columns_by_their_maxima() {
    check_columns(&[
        ("width:300px", &[UNEQUAL], &[75., 225.]),
        ("width:300px", &[Row(&[cell(0), cell(40)])], &[0., 300.]),
        (
            "width:300px",
            &[C100, Row(&[cell(40), cell(10), cell(30)])],
            &[100., 50., 150.],
        ),
    ]);
}

/// Rule 2: auto columns without content, "by equal amounts".
#[test]
fn space_left_over_goes_to_auto_columns_without_content_in_equal_parts() {
    let row = Row(&[cell(40), cell(0), cell(0)]);
    check_columns(&[("width:300px", &[C100, row], &[100., 100., 100.])]);
}

/// Rule 3: constrained columns, "in proportion to max-content width"; a percentage column
/// takes none (rule 4 has it after them).
#[test]
fn space_left_over_goes_to_constrained_columns_by_their_maxima() {
    let quarter = Col("width:25%", 1);
    check_columns(&[
        (
            "width:450px",
            &[C100, Col("width:50px", 1), TWO],
            &[300., 150.],
        ),
        ("width:400px", &[quarter, C100, TWO], &[100., 300.]),
    ]);
}

/// Rule 4: percentage columns, "in proportion to intrinsic percentage width".
#[test]
fn space_left_over_goes_to_percentage_columns_by_their_percentages() {
    let (a, b) = (Col("width:20%", 1), Col("width:10%", 1));
    let row = Row(&[cell(10), cell(10)]);
    check_columns(&[("width:300px", &[a, b, row], &[200., 100.])]);
}

/// Rule 5: constrained columns with a maximum of zero, "all columns that have originating
/// cells ... by equal amounts".
#[test]
fn space_left_over_goes_to_constrained_columns_without_content_in_equal_parts() {
    let zero = Col("width:0px", 2);
    let [span, first] = EMPTY_OVER_BOTH;
    check_columns(&[
        (
            "width:300px",
            &[zero, Row(&[cell(0), cell(0)])],
            &[150., 150.],
        ),
        ("width:300px", &[zero, span, first], &[300.]),
    ]);
}

/// Rules 1 and 2 name "columns that have originating cells"; rule 3 does not ask for them.
#[test]
fn a_column_without_a_cell_of_its_own() {
    let [span, first] = OVER_BOTH;
    let [empty_span, empty] = EMPTY_OVER_BOTH;
    check_columns(&[
        ("width:300px", &[span, first], &[250.]),
        ("width:300px", &[empty_span, empty], &[300.]),
        (
            "width:300px",
            &[Col("width:100px", 2), span, first],
            &[150.],
        ),
        ("width:300px", &[C100, span, first], &[250.]),
    ]);
}

/// §3.8.3: a cell of span 1 with a length as `width` makes its column constrained.
#[test]
fn a_cell_with_a_width_makes_its_column_constrained() {
    let wide: Cell = (Block(40, 10), 1, 1, "width:100px");
    let pair: Cell = (Pair(40), 1, 1, "");
    check_columns(&[
        ("width:300px", &[Row(&[wide, cell(40)])], &[100., 200.]),
        ("width:300px", &[Row(&[wide, wide])], &[150., 150.]),
        (
            "width:300px",
            &[C100, Row(&[cell(40), wide])],
            &[150., 150.],
        ),
        // The column of a spanning cell with a width is not.
        (
            "width:300px",
            &[Row(&[(Block(40, 10), 2, 1, "width:100px")]), UNEQUAL],
            &[150., 150.],
        ),
        // §3.8.2: in a constrained column the max-content of an auto cell is its min-content.
        (
            "width:300px",
            &[Col("width:10px", 1), Row(&[pair, cell(40)])],
            &[40., 260.],
        ),
    ]);
}

/// §3.8.2: the outer min-content width of a cell is "max(min-width, min-content width)", without
/// its `width`. The column has 40 to 100, and 120 is between the second guess (40 and 40) and
/// the third (100 and 40) of §3.9.3.
#[test]
fn a_cell_with_a_width_shrinks_to_its_content() {
    let wide: Cell = (Block(40, 10), 1, 1, "width:100px");
    check_columns(&[("width:120px", &[Row(&[wide, cell(40)])], &[80., 40.])]);
}

/// §3.8.3: the intrinsic percentage width of a column is "the largest of the percentage
/// contributions of each cell that spans the column whose colSpan is 1" and of its columns.
#[test]
fn a_cell_with_a_percentage_width() {
    let half = |width| -> Cell { (Block(width, 10), 1, 1, "width:50%") };
    let quarter: Cell = (Block(40, 10), 1, 1, "width:25%");
    let tenth = Col("width:10%", 1);
    let long: Cell = (Block(40, 10), 1, 1, "width:200px");
    let over_both: Cell = (Block(40, 10), 2, 1, "width:50%");
    check_columns(&[
        ("width:300px", &[Row(&[half(40), half(40)])], &[150., 150.]),
        ("width:300px", &[Row(&[half(10), half(30)])], &[150., 150.]),
        ("width:300px", &[Row(&[half(10), cell(30)])], &[150., 150.]),
        ("width:300px", &[Row(&[quarter, cell(40)])], &[75., 225.]),
        // The larger percentage, of two cells and of a column and a cell.
        (
            "width:300px",
            &[Row(&[quarter, cell(40)]), Row(&[half(40), cell(40)])],
            &[150., 150.],
        ),
        (
            "width:300px",
            &[Row(&[half(40), cell(40)]), Row(&[quarter, cell(40)])],
            &[150., 150.],
        ),
        (
            "width:300px",
            &[tenth, Row(&[quarter, cell(40)])],
            &[75., 225.],
        ),
        // The length of a column stays a minimum, that of a cell is none (§3.8.2).
        (
            "width:300px",
            &[C100, Row(&[quarter, cell(40)])],
            &[100., 200.],
        ),
        (
            "width:400px",
            &[Row(&[quarter, cell(40)]), Row(&[long, cell(40)])],
            &[100., 300.],
        ),
        // The percentage of a spanning cell is not read.
        (
            "width:300px",
            &[
                Row(&[over_both, cell(40)]),
                Row(&[cell(40), cell(40), cell(40)]),
            ],
            &[100., 100., 100.],
        ),
    ]);
}

/// §3.8.3: a percentage is at most "100% minus the sum of the intrinsic percentage width of all
/// prior columns".
#[test]
fn percentages_are_at_most_the_whole_table() {
    let part = |css| -> Cell { (Block(10, 10), 1, 1, css) };
    let sixty = part("width:60%");
    check_columns(&[
        ("width:300px", &[Row(&[sixty, sixty])], &[180., 120.]),
        (
            "width:300px",
            &[Col("width:60%", 2), Row(&[cell(10), cell(10)])],
            &[180., 120.],
        ),
        (
            "width:300px",
            &[Row(&[part("width:20%"), sixty, sixty])],
            &[60., 180., 60.],
        ),
    ]);
}

/// §3.9.3: a percentage is no minimum. It comes with the second guess, "min-content-percentage",
/// so a table that is wide enough for the minima does not overflow.
#[test]
fn a_percentage_gives_way_to_the_minimum_of_the_other_columns() {
    let part = |width, css| -> Cell { (Block(width, 10), 1, 1, css) };
    let half = |width| part(width, "width:50%");
    check_columns(&[
        // Between the first guess, 40 and 40, and the second, 300 and 40.
        (
            "width:300px",
            &[Row(&[part(40, "width:100%"), cell(40)])],
            &[260., 40.],
        ),
        // Between 10 and 200, and 150 and 200.
        ("width:300px", &[Row(&[half(10), cell(200)])], &[100., 200.]),
        // Between 10 and 150, and 180 and 150: 40% is left for the second.
        (
            "width:300px",
            &[Row(&[part(10, "width:60%"), part(150, "width:60%")])],
            &[150., 150.],
        ),
        // A fitted table is as wide as its first guess: percentages do not count in the measure.
        (
            "display:inline-table",
            &[Row(&[half(10), half(30)])],
            &[10., 30.],
        ),
    ]);
}

/// §3.9.3: the percentage column grows first, then the constrained one, then the auto one. They
/// have 10 to 50%, 60 to 100, and 50 to 100.
#[test]
fn the_four_guesses_in_their_order() {
    let parts = &[
        Col("width:50%", 1),
        Col("width:60px", 1),
        Row(&[cell(0), (Pair(100), 2, 1, "")]),
        Row(&[cell(10), cell(10), cell(10)]),
    ];
    check_columns(&[
        ("width:120px", parts, &[10., 60., 50.]),
        ("width:160px", parts, &[50., 60., 50.]),
        ("width:240px", parts, &[120., 70., 50.]),
        ("width:300px", parts, &[150., 100., 50.]),
        ("width:380px", parts, &[190., 100., 90.]),
        ("width:500px", parts, &[250., 100., 150.]),
    ]);
}

/// Pages with percentage columns, `table-layout: fixed` and `colspan`.
#[test]
fn percentages_fixed_layout_and_colspan() {
    let fixed = "table-layout:fixed;width:300px";
    let span: Cell = (Block(100, 10), 2, 1, "");
    let wide: Cell = (Block(40, 10), 1, 1, "width:100px");
    let half: Cell = (Block(40, 10), 1, 1, "width:50%");
    let quarter: Cell = (Block(40, 10), 1, 1, "width:25%");
    check_columns(&[
        ("width:400px", &[Col("width:50%", 1), TWO], &[200., 200.]),
        (
            "width:400px",
            &[Group("width:25%", 1, &[""]), TWO],
            &[100., 300.],
        ),
        ("width:400px", &[Col("width:75%", 1), TWO], &[300., 100.]),
        ("width:100px", &[Col("width:75%", 1), TWO], &[60., 40.]),
        (fixed, &[UNEQUAL], &[150., 150.]),
        (fixed, &[Row(&[wide, cell(40)])], &[100., 200.]),
        (fixed, &[Row(&[half, half])], &[150., 150.]),
        (fixed, &[Row(&[span]), UNEQUAL], &[150., 150.]),
        // Only the first row counts, and its percentages.
        (fixed, &[Row(&[quarter, cell(40)])], &[75., 225.]),
        (
            fixed,
            &[Row(&[quarter, cell(40)]), Row(&[half, cell(40)])],
            &[75., 225.],
        ),
        (fixed, &[UNEQUAL, Row(&[quarter, cell(40)])], &[150., 150.]),
        (
            "width:300px",
            &[Row(&[span, cell(40)])],
            &[188.889, 111.111],
        ),
    ]);
}

/// What a cell holds that takes more than one block to size.
#[derive(Clone, Copy, Debug)]
enum Shape {
    Floats,
    TwoColumns,
    OrthogonalInAtomic,
}

impl Shape {
    /// Add the content to `cell`; returns the width it needs.
    fn add(self, page: &mut Page, cell: Entity) -> f32 {
        match self {
            Self::Floats => {
                for _ in 0..2 {
                    page.add(cell, "float:left;width:50px;height:10px");
                }
                100.
            }
            Self::TwoColumns => {
                let columns = page.add(cell, "column-count:2;column-gap:10px");
                page.add(columns, "width:50px;height:10px");
                110.
            }
            Self::OrthogonalInAtomic => {
                let atomic = page.add(cell, "display:inline-block");
                let vertical = page.add(atomic, "writing-mode:vertical-rl");
                page.add(vertical, "width:60px;height:10px");
                60.
            }
        }
    }
}

/// The column of each [`Shape`] holds it, in a table as wide as its container and in a fitted
/// one.
#[test]
fn a_column_holds_what_its_cell_holds() {
    let mut wrong = String::new();
    for shape in [Shape::Floats, Shape::TwoColumns, Shape::OrthogonalInAtomic] {
        for (holder, width) in [("", "width:100%"), ("display:inline-block", "")] {
            let mut page = Page::new();
            let holder = page.add(page.body, holder);
            let table = page.add(holder, &format!("display:table;{NO_SPACING};{width}"));
            let row = page.add(table, "display:table-row");
            let cell = page.add(row, "display:table-cell;padding:0");
            let need = shape.add(&mut page, cell);
            let other = page.add(row, "display:table-cell;padding:0");
            page.add(other, "width:40px;height:10px");
            page.layout();
            let border = |node| get_layout(&page.dom, node).border_box().size.width;
            let (got, table) = (border(cell), border(table));
            let sum = got + border(other);
            if got < need - 0.05 || !near(sum, table) {
                write!(
                    wrong,
                    "\n  {shape:?} {width}: {got} of {need}, {sum} of {table}"
                )
                .unwrap();
            }
        }
    }
    assert!(wrong.is_empty(), "columns:{wrong}");
}

/// The inline axis of a vertical table: layout and the measure read one `border-spacing`.
#[test]
fn the_spacing_of_a_vertical_table_is_the_same_in_the_measure() {
    for spacing in ["2px 10px", "10px 2px"] {
        let mut page = Page::new();
        let line = page.add(
            page.body,
            "writing-mode:vertical-rl;display:flex;height:10px",
        );
        let item = page.add(line, "");
        let css = format!("border-spacing:{spacing}");
        let square: Cell = (Block(40, 40), 1, 1, "");
        let (table, rows) = table(&mut page, item, &css, &[Row(&[square, square])]);
        page.layout();
        let height = |node| get_layout(&page.dom, node).border_box().size.height;
        let first = get_layout(&page.dom, rows[0][0]).border_box().origin.y;
        let last = get_layout(&page.dom, rows[0][1]).border_box();
        let start = get_layout(&page.dom, table).border_box().origin.y;
        let used = last.origin.y + last.size.height - start + (first - start);
        assert!(
            near(used, height(table)),
            "{spacing}: {used} of {}",
            height(table)
        );
        assert!(near(height(item), height(table)), "{spacing}");
    }
}

/// Boxes nested around the box that is counted, once per level.
#[derive(Clone, Copy, Debug)]
enum Nest {
    Wide,
    Auto,
    /// The outermost table is in an inline-block.
    Fitted,
    /// Each table is in an inline-block.
    AllFitted,
    /// As `Wide`, and the box that is counted is orthogonal, in an inline-block in the
    /// innermost cell.
    Orthogonal,
    /// Each table is in a float in a block of a stated size, and each cell holds an orthogonal
    /// box with the next block.
    InDefiniteBlocks,
}

/// How often the counted box is laid out and asked for its content sizes.
fn cost(nest: Nest, levels: usize) -> [usize; 2] {
    let mut page = Page::new();
    let mut parent = page.body;
    for level in 0..levels {
        let fitted = matches!(nest, Nest::AllFitted) || matches!(nest, Nest::Fitted) && level == 0;
        if fitted {
            parent = page.add(parent, "display:inline-block");
        }
        if matches!(nest, Nest::InDefiniteBlocks) {
            let holder = page.add(parent, "display:inline-block");
            let block = page.add(holder, "width:100px;height:100px");
            parent = page.add(block, "float:left");
        }
        let width = match nest {
            Nest::Wide | Nest::Orthogonal => "width:100%",
            Nest::Auto | Nest::Fitted | Nest::AllFitted | Nest::InDefiniteBlocks => "",
        };
        let table = page.add(parent, &format!("display:table;{width}"));
        let row = page.add(table, "display:table-row");
        parent = page.add(row, "display:table-cell");
        if matches!(nest, Nest::InDefiniteBlocks) {
            let vertical = page.add(parent, "writing-mode:vertical-rl");
            parent = page.add(vertical, "writing-mode:horizontal-tb");
        }
    }
    if matches!(nest, Nest::Orthogonal) {
        let atomic = page.add(parent, "display:inline-block");
        parent = page.add(atomic, "writing-mode:vertical-rl");
    }
    page.add(parent, "width:40px;height:10px");
    TRACK_CHILD.set(Some(parent));
    TRACK_TOTAL.set(0);
    TRACK_MEASURES.set((Some(parent), 0));
    page.layout();
    TRACK_CHILD.set(None);
    [TRACK_TOTAL.get(), TRACK_MEASURES.replace((None, 0)).1]
}

/// Two layouts per level, and the questions of these: never more than when each layout of a
/// table laid its cells out four times, `[layouts, questions]` of which are `before`.
#[test]
fn cost_of_nested_tables() {
    let all = [
        (Nest::Wide, [[4, 0], [16, 0], [64, 0], [256, 0]]),
        (Nest::Auto, [[4, 0], [16, 0], [64, 0], [256, 0]]),
        (Nest::Fitted, [[4, 1], [16, 1], [64, 1], [256, 1]]),
        (Nest::AllFitted, [[4, 1], [16, 5], [64, 21], [256, 85]]),
        (Nest::Orthogonal, [[8, 4], [32, 16], [128, 64], [512, 256]]),
    ];
    for (nest, before) in all {
        for (levels, [layouts, questions]) in (1..).zip(before) {
            let now = cost(nest, levels);
            assert!(
                now[0] <= layouts && now[0] + now[1] <= layouts + questions,
                "{nest:?} {levels}: {now:?}, before {layouts} and {questions}"
            );
        }
    }
    assert_eq!(cost(Nest::Wide, 4), [16, 15]);
    assert_eq!(cost(Nest::Orthogonal, 4), [47, 31]);
}

/// The size of a block of a definite size does not need a probe of what it holds, so the
/// questions above it lay nothing out. The float in it asks for its own width, in each of the two
/// layouts of a cell, which lays out what is across the writing mode in the table. For `n` levels
/// that is `2 * 4^n - 2^n` layouts, less than twice the `4^n` without the question of the float.
#[test]
fn cost_of_tables_in_blocks_of_a_definite_size() {
    let now = [1, 2, 3, 4].map(|levels| cost(Nest::InDefiniteBlocks, levels));
    assert_eq!(now, [[6, 2], [28, 8], [120, 32], [496, 128]]);
}

/// A block of a definite size in `holder` with a table that has an orthogonal cell and a cell with
/// an orthogonal box. In `table`, the declarations of the boxes around the table come first, each
/// with a `>`. Returns the block, the table and a box in the orthogonal cell.
fn definite_block(page: &mut Page, holder: Entity, table: &str) -> [Entity; 3] {
    let block = page.add(holder, "width:200px;height:200px");
    let mut parent = block;
    let mut table = table;
    while let Some((around, rest)) = table.split_once('>') {
        parent = page.add(parent, around);
        table = rest;
    }
    let table = page.add(
        parent,
        &format!("display:table;border-spacing:3px;table-layout:auto;{table}"),
    );
    let row = page.add(table, "display:table-row");
    let cell = page.add(row, "display:table-cell;writing-mode:vertical-rl");
    let leaf = page.add(cell, "writing-mode:horizontal-tb;width:60px;height:10px");
    let cell = page.add(row, "display:table-cell");
    let vertical = page.add(cell, "writing-mode:vertical-rl");
    page.add(vertical, "width:30px;height:20px");
    let cell = page.add(row, "display:table-cell");
    page.add(cell, "width:20px;height:10px");
    [block, table, leaf]
}

/// The measure asks only the floats in a block of a definite size.
const FLOATS: [&str; 4] = [
    "float:left",
    "float:left;min-width:150px",
    "float:left;padding:5px",
    "float:left>display:inline-block>",
];

/// The mark that a block of a definite size sets on its content is for the measure only. In an
/// inline-block the measure goes through the block and sets it. As a child of the body the block
/// is in no box that is measured, so there it is never set. The questions of the table show it.
#[test]
fn a_table_in_a_definite_block_is_laid_out_as_without_the_mark() {
    for css in FLOATS.into_iter().chain(["", "width:100%"]) {
        let [marked, unmarked] = ["display:inline-block", ""].map(|holder| {
            let mut page = Page::new();
            let holder = page.add(page.body, holder);
            let [block, table, leaf] = definite_block(&mut page, holder, css);
            TRACK_CHILD.set(Some(leaf));
            TRACK_TOTAL.set(0);
            TRACK_MEASURES.set((Some(table), 0));
            page.layout();
            TRACK_CHILD.set(None);
            let questions = TRACK_MEASURES.replace((None, 0)).1;
            let start = get_layout(&page.dom, block).border_box().origin;
            let mut boxes = Vec::new();
            let mut nodes = vec![block];
            while let Some(node) = nodes.pop() {
                nodes.extend(page.dom.children(node));
                let rect = get_layout(&page.dom, node).border_box();
                let (x, y) = (rect.origin.x - start.x, rect.origin.y - start.y);
                boxes.push([x, y, rect.size.width, rect.size.height]);
            }
            (boxes, TRACK_TOTAL.get(), questions)
        });
        assert_eq!(marked.0, unmarked.0, "{css}: boxes");
        assert_eq!(marked.1, unmarked.1, "{css}: layouts");
        let more = marked.2 > unmarked.2;
        assert_eq!(more, css.starts_with("float"), "{css}: questions");
    }
}

/// A measure that sets the mark, between two layouts, changes nothing in the second.
#[test]
fn the_mark_of_a_measure_does_not_reach_layout() {
    let horizontal = elidex_plugin::WritingModeContext::new(
        elidex_plugin::WritingMode::HorizontalTb,
        elidex_plugin::Direction::Ltr,
    );
    for css in FLOATS {
        let [alone, measured] = [false, true].map(|measure| {
            let mut page = Page::new();
            let holder = page.add(page.body, "display:inline-block");
            let [_, table, leaf] = definite_block(&mut page, holder, css);
            page.resolve_styles();
            output(&mut page);
            if measure {
                let fonts = FontDatabase::new();
                let env = elidex_layout_block::LayoutEnv {
                    font_db: &fonts,
                    dispatch: crate::formatting::DISPATCH,
                    depth: 0,
                    scroll_limits: elidex_layout_block::ScrollLimits::default(),
                    viewport: Some(VIEWPORT),
                    layout_generation: 0,
                    probe: elidex_layout_block::Probe::No,
                    no_probe: elidex_layout_block::NoProbe::Off,
                    in_cell_question: false,
                    measures_cell: false,
                };
                let indefinite = Size {
                    width: None,
                    height: None,
                };
                TRACK_CHILD.set(Some(leaf));
                TRACK_TOTAL.set(0);
                TRACK_MEASURES.set((Some(table), 0));
                let dom = &mut page.dom;
                elidex_layout_block::intrinsic::intrinsic_contribution(
                    dom, holder, horizontal, indefinite, &env,
                );
                TRACK_CHILD.set(None);
                let questions = TRACK_MEASURES.replace((None, 0)).1;
                assert!(questions > 0, "{css}: the table is asked");
                assert_eq!(TRACK_TOTAL.get(), 0, "{css}: under the mark");
            }
            output(&mut page)
        });
        assert_eq!(alone, measured, "{css}");
    }
}

/// The boxes and column fragments that a layout leaves.
fn output(page: &mut Page) -> String {
    layout_tree(&mut page.dom, VIEWPORT, &FontDatabase::new());
    let world = page.dom.world();
    let mut query = world.query::<(
        Entity,
        Option<&LayoutBox>,
        Option<&elidex_plugin::MulticolInfo>,
        Option<&elidex_ecs::InlineFlow>,
    )>();
    let mut nodes: Vec<_> = query
        .iter()
        .map(|(node, boxed, columns, flow)| (node, format!("{boxed:?} {columns:?} {flow:?}")))
        .collect();
    nodes.sort_by_key(|(node, _)| *node);
    format!(
        "{nodes:#?} {:?} {:?}",
        page.dom.last_sweep(),
        page.dom.fragment_tree()
    )
}

/// The layout of an orthogonal box for a cell's question leaves nothing behind.
#[test]
fn a_probe_from_a_cell_leaves_nothing() {
    let mut page = Page::new();
    let holder = page.add(page.body, "display:inline-block");
    let table = page.add(holder, "display:table");
    let row = page.add(table, "display:table-row");
    let cell = page.add(row, "display:table-cell");
    let atomic = page.add(cell, "display:inline-block");
    let vertical = page.add(atomic, "writing-mode:vertical-rl;position:relative");
    let columns = page.add(vertical, "column-count:2;height:100px");
    for _ in 0..3 {
        page.add(columns, "width:30px;height:20px");
    }
    page.add(vertical, "position:absolute;top:3px;width:5px;height:5px");
    page.resolve_styles();
    let first = output(&mut page);
    for _ in 0..2 {
        assert_eq!(output(&mut page), first);
    }
}

/// Fixup inside layout, the measure's too, writes nothing (the assertion in `fixup`) where
/// the walk before layout stops at the depth limit: the measure reaches a box at the depth
/// where layout does. At each level near the limit there is a table whose cell has no row yet,
/// beside the boxes of `level`, each in the one before.
#[track_caller]
fn near_the_depth_limit(level: &'static [&'static str]) {
    on_deep_stack(move || {
        let limit = usize::try_from(MAX_LAYOUT_DEPTH).unwrap();
        let mut page = Page::new();
        let mut parent = page.body;
        for _ in 1..limit - 8 {
            parent = page.add(parent, "");
        }
        parent = page.add(parent, "display:inline-block");
        for _ in 0..10 {
            let table = page.add(parent, "display:table");
            let cell = page.add(table, "display:table-cell");
            page.add(cell, "width:20px;height:10px");
            for css in level {
                parent = page.add(parent, css);
            }
        }
        page.layout();
    });
}

#[test]
fn tables_in_blocks_near_the_depth_limit() {
    near_the_depth_limit(&[""]);
}

#[test]
fn tables_in_floats_near_the_depth_limit() {
    near_the_depth_limit(&["float:left"]);
}

#[test]
fn tables_in_atomics_near_the_depth_limit() {
    near_the_depth_limit(&["display:inline-block"]);
    near_the_depth_limit(&["", "display:inline-block"]);
}

#[test]
fn tables_in_columns_near_the_depth_limit() {
    near_the_depth_limit(&["column-count:2", "display:inline-block"]);
}

#[test]
fn tables_in_items_near_the_depth_limit() {
    near_the_depth_limit(&["display:flex"]);
    near_the_depth_limit(&["display:grid"]);
}

#[test]
fn tables_in_orthogonal_boxes_near_the_depth_limit() {
    near_the_depth_limit(&[
        "writing-mode:vertical-rl;width:30px",
        "writing-mode:horizontal-tb",
    ]);
}

/// The columns of a fitted table hold the text of their cells on one line, whatever the
/// rounding of the sums. (With padding, `(content + padding) - padding` can be less than the
/// content.)
#[test]
fn text_in_a_fitted_table_stays_on_one_line() {
    let fonts = FontDatabase::from_fixtures(
        &[include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../text/elidex-shaping/tests/fixtures/latin.ttf"
        ))],
        "Straße Å",
    );
    let mut wrong = String::new();
    for size in 0..40_u8 {
        let mut page = Page::new();
        let holder = page.add(page.body, "display:inline-block");
        let table = page.add(holder, "display:table;border-spacing:1.7px");
        let row = page.add(table, "display:table-row");
        let size = 11.0 + 0.37 * f32::from(size);
        let mut cells = Vec::new();
        for text in ["A A", "A A A A", "A A A A A A A"] {
            let font = format!("font-family:serif;font-size:{size}px;line-height:20px");
            let cell = page.add(row, &format!("display:table-cell;padding:0;{font}"));
            let text = page.dom.create_text_ownerless_fixture(text);
            assert!(page.dom.append_child(cell, text));
            cells.push(cell);
        }
        page.resolve_styles();
        layout_tree(&mut page.dom, VIEWPORT, &fonts);
        let height = get_layout(&page.dom, cells[0]).content.size.height;
        if !near(height, 20.) {
            write!(wrong, " {size}: {height}").unwrap();
        }
    }
    assert!(wrong.is_empty(), "rows of more than one line:{wrong}");
}
