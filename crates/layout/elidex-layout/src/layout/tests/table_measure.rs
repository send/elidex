//! The content sizes of a table (CSS Tables 3 §3.8.3 and §3.9.1), and the column widths that
//! table layout then gives inside a box of that size.

use super::column_flex_cross::Page;
use super::*;
use std::fmt::Write as _;

/// The content of a cell.
#[derive(Clone, Copy)]
pub(super) enum Content {
    /// One block of this width and height.
    Block(u16, u16),
    /// Two inline-blocks of this width: min-content one of them, max-content both.
    Pair(u16),
}
pub(super) use Content::{Block, Pair};

/// A cell of [`Part::Row`]: its content, `colspan`, `rowspan` and own declarations.
pub(super) type Cell = (Content, u16, u16, &'static str);

pub(super) const fn cell(width: u16) -> Cell {
    (Block(width, 10), 1, 1, "")
}

#[derive(Clone, Copy)]
pub(super) enum Part<'a> {
    /// A column with these declarations and this `span`.
    Col(&'a str, u16),
    /// A column group with these declarations, this `span` and columns with these.
    Group(&'a str, u16, &'a [&'a str]),
    /// A caption with a block of this width and height.
    Caption(u16, u16),
    Row(&'a [Cell]),
}
pub(super) use Part::{Caption, Col, Group, Row};

/// A table with the declarations `css` inside `holder`. Returns the table and the cells of
/// each row.
pub(super) fn table(
    page: &mut Page,
    holder: Entity,
    css: &str,
    parts: &[Part<'_>],
) -> (Entity, Vec<Vec<Entity>>) {
    let table = page.add(holder, &format!("display:table;{css}"));
    let mut rows = Vec::new();
    for part in parts {
        match *part {
            Col(css, span) => {
                let col = page.add(table, &format!("display:table-column;{css}"));
                let _ = page.dom.set_attribute(col, "span", span.to_string());
            }
            Group(css, span, columns) => {
                let group = page.add(table, &format!("display:table-column-group;{css}"));
                let _ = page.dom.set_attribute(group, "span", span.to_string());
                for css in columns {
                    page.add(group, &format!("display:table-column;{css}"));
                }
            }
            Caption(width, height) => {
                let caption = page.add(table, "display:table-caption");
                page.add(caption, &format!("width:{width}px;height:{height}px"));
            }
            Row(cells) => {
                let row = page.add(table, "display:table-row");
                rows.push(cells.iter().map(|cell| add_cell(page, row, cell)).collect());
            }
        }
    }
    (table, rows)
}

fn add_cell(page: &mut Page, row: Entity, &(content, colspan, rowspan, css): &Cell) -> Entity {
    let cell = page.add(row, &format!("display:table-cell;padding:0;{css}"));
    for (name, span) in [("colspan", colspan), ("rowspan", rowspan)] {
        let _ = page.dom.set_attribute(cell, name, span.to_string());
    }
    match content {
        Block(width, height) => {
            page.add(cell, &format!("width:{width}px;height:{height}px"));
        }
        Pair(width) => {
            let half = format!("display:inline-block;width:{width}px;height:10px");
            page.add(cell, &half);
            page.add(cell, &half);
        }
    }
    cell
}

pub(super) fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

/// Boxes that take their size from the measure of the table in them.
#[derive(Clone, Copy, Debug)]
enum User {
    InlineBlock,
    /// A grid with one `max-content` column; the table is the item. The measure of the grid
    /// asks the table for its contribution.
    Grid,
    /// The automatic minimum size of an item in a row container of 10px.
    FlexItem,
    /// The table itself, as an `inline-table`.
    InlineTable,
}

const USERS: [User; 4] = [
    User::InlineBlock,
    User::Grid,
    User::FlexItem,
    User::InlineTable,
];

/// The border-box inline size that `user` gets from its measure of the table, the inline size
/// of the table's content box, and the border-box inline sizes of its cells.
fn fitted(user: User, vertical: bool, css: &str, parts: &[Part<'_>]) -> (f32, f32, Vec<Vec<f32>>) {
    let (flow, axis) = if vertical {
        ("writing-mode:vertical-rl;", "height")
    } else {
        ("", "width")
    };
    let mut page = Page::new();
    let wide = page.add(page.body, &format!("{flow}width:1000px;height:1000px"));
    let mut css = css.to_owned();
    let holder = match user {
        User::InlineBlock => page.add(wide, "display:inline-block"),
        User::Grid => page.add(
            wide,
            "display:inline-grid;grid-template-columns:max-content",
        ),
        User::FlexItem => {
            let row = page.add(wide, &format!("display:flex;{axis}:10px"));
            page.add(row, "")
        }
        User::InlineTable => {
            css += ";display:inline-table";
            wide
        }
    };
    let (table, rows) = table(&mut page, holder, &css, parts);
    page.layout();
    let inline = |size: Size| if vertical { size.height } else { size.width };
    let measured = match user {
        User::InlineBlock | User::Grid | User::FlexItem => holder,
        User::InlineTable => table,
    };
    let border = |node: Entity| inline(get_layout(&page.dom, node).border_box().size);
    (
        border(measured),
        inline(get_layout(&page.dom, table).content.size),
        rows.iter()
            .map(|row| row.iter().map(|&cell| border(cell)).collect())
            .collect(),
    )
}

/// The table measures `want` in each of [`USERS`]. After layout every cell is at least as wide
/// as its content, and the cells of the first row with the `spacing` around them are the
/// content box of the table.
#[track_caller]
pub(super) fn measures(css: &str, spacing: f32, parts: &[Part<'_>], want: f32) {
    measures_in(false, css, spacing, parts, want);
}

#[track_caller]
fn measures_in(vertical: bool, css: &str, spacing: f32, parts: &[Part<'_>], want: f32) {
    let mut wrong = String::new();
    let contents = parts.iter().filter_map(|part| match part {
        Row(cells) => Some(*cells),
        _ => None,
    });
    let contents: Vec<&[Cell]> = contents.collect();
    for user in USERS {
        let (measured, content, rows) = fitted(user, vertical, css, parts);
        if !near(measured, want) {
            write!(wrong, "\n  {user:?}: measured {measured}, want {want}").unwrap();
        }
        for (cells, widths) in contents.iter().zip(&rows) {
            for (&(need, ..), &width) in cells.iter().zip(widths) {
                let need = match need {
                    Block(_, height) if vertical => height,
                    Block(width, _) | Pair(width) => width,
                };
                if width < f32::from(need) - 0.05 {
                    write!(wrong, "\n  {user:?}: cell of {need} is {width}").unwrap();
                }
            }
        }
        if let Some(first) = rows.first() {
            let sum = first.iter().map(|width| width + spacing).sum::<f32>() + spacing;
            if !near(sum, content) {
                write!(wrong, "\n  {user:?}: {first:?} sum {sum}, table {content}").unwrap();
            }
        }
    }
    assert!(wrong.is_empty(), "{css}:{wrong}");
}

pub(super) const NO_SPACING: &str = "border-spacing:0";
pub(super) const TWO: Part<'_> = Row(&[cell(40), cell(40)]);
const THREE: Part<'_> = Row(&[cell(40), cell(40), cell(40)]);

#[test]
fn spacing_is_on_both_sides_of_every_column() {
    measures("border-spacing:2px", 2., &[TWO], 86.);
}

#[test]
fn a_rowspan_takes_its_column_in_the_next_row() {
    let rows = [
        Row(&[(Block(40, 10), 1, 2, ""), cell(10)]),
        Row(&[cell(40)]),
    ];
    measures(NO_SPACING, 0., &rows, 80.);
}

#[test]
fn a_column_width_counts() {
    let col = Col("width:100px", 1);
    measures(NO_SPACING, 0., &[col, Row(&[cell(40)])], 100.);
    measures(NO_SPACING, 0., &[col, TWO], 140.);
}

#[test]
fn a_column_width_counts_with_span_and_from_the_group() {
    measures(NO_SPACING, 0., &[Col("width:60px", 2), THREE], 160.);
    let group = Group("width:70px", 1, &["", ""]);
    measures(NO_SPACING, 0., &[group, THREE], 180.);
}

#[test]
fn a_caption_counts() {
    let parts = [Caption(100, 10), Row(&[cell(40)])];
    measures(NO_SPACING, 0., &parts, 100.);
}

/// The caption is as wide as the border box of the grid (CSS 2 §17.4), so its minimum includes
/// the table's own padding and border.
#[test]
fn a_caption_spans_the_padding_and_border_of_the_table() {
    let css = "border-spacing:0;padding:0 5px;border:3px solid";
    let row = Row(&[cell(40)]);
    measures(css, 0., &[Caption(100, 10), row], 100.);
    measures(css, 0., &[Caption(30, 10), row], 56.);
}

#[test]
fn collapsed_borders_have_no_spacing() {
    let css = "border-collapse:collapse;border-spacing:2px";
    measures(css, 0., &[TWO], 80.);
}

#[test]
fn a_table_without_columns_has_no_spacing() {
    let css = "border-spacing:2px";
    for user in [User::InlineBlock, User::Grid, User::InlineTable] {
        assert_eq!(fitted(user, false, css, &[]).0, 0., "{user:?}");
    }
    measures(css, 0., &[Caption(100, 10)], 100.);
}

#[test]
fn a_vertical_table_is_measured_on_its_inline_axis() {
    const SQUARE: Cell = (Block(40, 40), 1, 1, "");
    let row = Row(&[SQUARE, SQUARE]);
    measures_in(true, "border-spacing:2px", 2., &[row], 86.);
    measures_in(true, NO_SPACING, 0., &[Caption(10, 100), row], 100.);
}

/// The spacing between the two columns is not taken off the cell that spans them
/// (`auto_column_widths`), so it counts once more than CSS Tables 3 §3.8.3 has it.
#[test]
fn a_colspan_with_spacing() {
    let rows = [
        Row(&[(Block(100, 10), 2, 1, "")]),
        Row(&[cell(10), cell(10)]),
    ];
    measures("border-spacing:2px", 2., &rows, 106.);
}

/// In the measure a percentage column width is cyclic and counts as none.
#[test]
fn a_percentage_column_width_does_not_count_in_the_measure() {
    measures(NO_SPACING, 0., &[Col("width:50%", 1), TWO], 80.);
}

/// Control: a float takes its `auto` width from `max_content_width`, a walk of its own that
/// does not ask for the content sizes (`#11-intrinsic-contribution-producer`).
#[test]
fn a_float_does_not_read_the_measure() {
    let mut page = Page::new();
    let float = page.add(page.body, "float:left");
    table(&mut page, float, "border-spacing:2px", &[TWO]);
    page.layout();
    assert_eq!(get_layout(&page.dom, float).content.size.width, 40.);
}

/// The widths of the cells of the last row in a table with the declarations `css`.
fn columns(css: &str, parts: &[Part<'_>]) -> Vec<f32> {
    let mut page = Page::new();
    let body = page.body;
    let (_, rows) = table(&mut page, body, &format!("{NO_SPACING};{css}"), parts);
    page.layout();
    let width = |&cell: &Entity| get_layout(&page.dom, cell).border_box().size.width;
    rows.last().unwrap().iter().map(width).collect()
}

/// Each case is the declarations and parts of a table and the widths of its last row's cells.
#[track_caller]
pub(super) fn check_columns(cases: &[(&str, &[Part<'_>], &[f32])]) {
    let mut wrong = String::new();
    for (index, &(css, parts, want)) in cases.iter().enumerate() {
        let got = columns(css, parts);
        if got.len() != want.len() || !got.iter().zip(want).all(|(&a, &b)| near(a, b)) {
            write!(wrong, "\n  {index} ({css}): got {got:?}, want {want:?}").unwrap();
        }
    }
    assert!(wrong.is_empty(), "column widths:{wrong}");
}

/// The second column has a min-content of 40px and a max-content of 80px.
pub(super) const ROOM: Part<'_> = Row(&[cell(40), (Pair(40), 1, 1, "")]);

/// CSS Tables 3 §3.9.3.2: non-constrained columns come first.
#[test]
fn space_left_over_goes_to_the_columns_without_a_width() {
    let col = Col("width:100px", 1);
    check_columns(&[
        ("width:300px", &[col, TWO], &[100., 200.]),
        ("width:400px", &[col, THREE], &[100., 150., 150.]),
    ]);
}

/// CSS Tables 3 §3.9.3.2: constrained columns grow when there are no others.
#[test]
fn space_left_over_goes_to_every_column_when_all_have_a_width() {
    let (a, b) = (Col("width:100px", 1), Col("width:50px", 1));
    check_columns(&[
        ("width:300px", &[Col("width:100px", 2), TWO], &[150., 150.]),
        ("width:300px", &[a, b, TWO], &[200., 100.]),
    ]);
}

#[test]
fn a_table_of_the_sum_of_the_maxima_gives_each_column_its_own() {
    let col = Col("width:100px", 1);
    check_columns(&[
        ("width:140px", &[col, TWO], &[100., 40.]),
        ("width:180px", &[col, ROOM], &[100., 80.]),
    ]);
}

/// Below the sum of the maxima a column gives up only what it has above its minimum, and below
/// the sum of the minima the columns overflow the table.
#[test]
fn too_little_space_leaves_a_column_with_a_width_as_it_is() {
    let col = Col("width:100px", 1);
    check_columns(&[
        ("width:160px", &[col, ROOM], &[100., 60.]),
        ("width:120px", &[col, TWO], &[100., 40.]),
    ]);
}

/// A percentage column width resolves in layout, and is then a column with a width.
#[test]
fn a_percentage_column_width_in_layout() {
    check_columns(&[
        ("width:400px", &[Col("width:25%", 1), TWO], &[100., 300.]),
        ("width:400px", &[Col("width:25%", 2), TWO], &[200., 200.]),
    ]);
}

#[test]
fn fixed_layout_with_a_width_reads_no_content() {
    let fixed = "table-layout:fixed;width:300px";
    check_columns(&[
        (fixed, &[TWO], &[150., 150.]),
        (fixed, &[Col("width:100px", 1), TWO], &[100., 200.]),
        (fixed, &[Col("width:100px", 2), TWO], &[150., 150.]),
    ]);
}

/// A spanning cell is shared in proportion to the columns as they stand when it comes, and
/// what is left over in proportion to the maxima (CSS Tables 3 §3.9.3.2 rule 1).
#[test]
fn colspan_distribution_in_layout() {
    let span = Row(&[(Block(100, 10), 2, 1, "")]);
    let narrow = Row(&[cell(10), cell(30)]);
    check_columns(&[
        ("width:300px", &[span, narrow], &[150., 150.]),
        ("width:300px", &[narrow, span, narrow], &[75., 225.]),
        ("width:60px", &[narrow, span, narrow], &[25., 75.]),
    ]);
}

#[test]
fn a_colspan_over_a_column_with_a_width() {
    let col = Col("width:100px", 1);
    let span = Row(&[(Block(200, 10), 2, 1, "")]);
    check_columns(&[
        ("width:300px", &[col, span, TWO], &[100., 200.]),
        ("width:300px", &[col, TWO, span, TWO], &[100., 200.]),
    ]);
}

/// How often a cell of a table in an inline-block is laid out.
fn layouts_of_a_cell(css: &'static str) -> usize {
    let mut page = Page::new();
    let holder = page.add(page.body, "display:inline-block");
    let cells = [(Block(40, 10), 1, 1, css), cell(40)];
    let parts = [Col("width:100px", 1), Caption(30, 10), Row(&cells)];
    let (_, rows) = table(&mut page, holder, NO_SPACING, &parts);
    TRACK_CHILD.set(Some(rows[0][0]));
    TRACK_TOTAL.set(0);
    page.layout();
    TRACK_CHILD.set(None);
    TRACK_TOTAL.get()
}

/// Table layout lays a cell out for its height and at its place. An orthogonal cell is laid out
/// once more each time its size is asked: by the box around the table and by the table.
#[test]
fn number_of_layouts_of_a_cell() {
    let orthogonal = layouts_of_a_cell("writing-mode:vertical-rl");
    assert_eq!([layouts_of_a_cell(""), orthogonal], [2, 4]);
}
