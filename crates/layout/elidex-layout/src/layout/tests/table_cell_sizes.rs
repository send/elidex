//! What a cell, a column and a column group give the columns of an `auto` table (CSS Tables 3
//! §3.8.2, §3.8.3).

use super::column_flex_cross::Page;
use super::table_measure::{
    cell, check_columns, near, table, Block, Cell, Col, Group, Pair, Part, Row, NO_SPACING, TWO,
};
use super::*;
use std::fmt::Write as _;

/// Auto columns with other maxima.
const UNEQUAL: Part<'_> = Row(&[cell(10), cell(30)]);

const fn styled(width: u16, css: &'static str) -> Cell {
    (Block(width, 10), 1, 1, css)
}

/// The outer min-content width of a cell is "max(min-width, min-content width)".
#[test]
fn a_cell_is_never_less_than_its_content() {
    let widths = [styled(100, "width:0px"), styled(200, "width:100px")];
    let limited = [styled(40, "max-width:20px"), cell(40)];
    let constrained = [styled(40, "width:100px;max-width:20px"), cell(40)];
    let floored = [styled(10, "min-width:60px"), cell(40)];
    check_columns(&[
        ("width:300px", &[Row(&widths)], &[100., 200.]),
        ("width:300px", &[Row(&limited)], &[150., 150.]),
        ("width:60px", &[Row(&limited)], &[40., 40.]),
        ("width:300px", &[Row(&constrained)], &[100., 200.]),
        ("width:100px", &[Row(&floored)], &[60., 40.]),
    ]);
}

/// The outer max-content width in a column that is not constrained has "min(max-width,
/// max-content width)"; that in a constrained one does not have the max-content width.
#[test]
fn the_maximum_of_a_cell() {
    let fitted = "display:inline-table";
    let pair = |css| -> Cell { (Pair(40), 1, 1, css) };
    let limited = [pair("max-width:50px"), cell(40)];
    let below = [pair("max-width:20px"), cell(40)];
    let wide = [pair("width:60px"), cell(40)];
    check_columns(&[
        (fitted, &[Row(&limited)], &[50., 40.]),
        (fitted, &[Row(&below)], &[40., 40.]),
        (fitted, &[Row(&wide)], &[60., 40.]),
        (fitted, &[Col("width:10px", 1), Row(&limited)], &[40., 40.]),
    ]);
}

/// The lengths of a cell are those of its content box, whatever `box-sizing` is.
#[test]
fn the_width_of_a_cell_with_padding() {
    let fitted = "display:inline-table";
    let border = styled(40, "width:100px;padding:0 10px;box-sizing:border-box");
    let content = styled(40, "width:100px;padding:0 10px");
    check_columns(&[
        (fitted, &[Row(&[border, cell(40)])], &[100., 40.]),
        (fitted, &[Row(&[content, cell(40)])], &[120., 40.]),
        ("width:100px", &[Row(&[border, cell(40)])], &[60., 40.]),
        ("width:120px", &[Row(&[border, cell(40)])], &[80., 40.]),
    ]);
}

/// The width of an orthogonal cell is its block size, and its content is under it too.
#[test]
fn the_width_of_an_orthogonal_cell() {
    let wide = styled(40, "writing-mode:vertical-rl;width:100px");
    let limited = styled(40, "writing-mode:vertical-rl;max-width:20px");
    check_columns(&[
        ("width:300px", &[Row(&[wide, cell(40)])], &[100., 200.]),
        ("width:120px", &[Row(&[wide, cell(40)])], &[80., 40.]),
        ("width:60px", &[Row(&[limited, cell(40)])], &[40., 40.]),
    ]);
}

/// §3.8.2: the percentage contribution is "min(percentage width, percentage max-width)", and "a
/// percentage min-width is ignored".
#[test]
fn a_percentage_width_with_a_percentage_maximum() {
    const HALF: &str = "width:80%;max-width:50%";
    let none = [styled(10, "width:80%;max-width:0%"), cell(30)];
    let floor = [styled(10, "min-width:50%"), cell(30)];
    check_columns(&[
        (
            "width:300px",
            &[Row(&[styled(40, HALF), cell(40)])],
            &[150., 150.],
        ),
        ("width:300px", &[Col(HALF, 1), TWO], &[150., 150.]),
        ("width:300px", &[Group(HALF, 1, &[""]), TWO], &[150., 150.]),
        ("width:300px", &[Row(&none)], &[75., 225.]),
        ("width:300px", &[Row(&floor)], &[75., 225.]),
        (
            "width:300px",
            &[Col("min-width:50%", 1), UNEQUAL],
            &[75., 225.],
        ),
        // A maximum that is a length does not count in the percentage.
        (
            "width:300px",
            &[Col("width:50%;max-width:10px", 1), TWO],
            &[150., 150.],
        ),
        // The fixed layout reads the width only.
        (
            "table-layout:fixed;width:300px",
            &[Col(HALF, 1), TWO],
            &[240., 60.],
        ),
    ]);
}

/// §3.8.2: the outer min-content width of a column or column group is "max(min-width, width)".
#[test]
fn the_minimum_and_maximum_width_of_a_column() {
    check_columns(&[
        (
            "width:120px",
            &[Col("min-width:100px", 1), TWO],
            &[100., 40.],
        ),
        (
            "width:300px",
            &[Col("width:50px;min-width:100px", 1), TWO],
            &[100., 200.],
        ),
        (
            "width:300px",
            &[Col("width:100px;max-width:50px", 1), TWO],
            &[100., 200.],
        ),
        (
            "width:120px",
            &[Group("min-width:100px", 1, &[""]), TWO],
            &[100., 40.],
        ),
    ]);
}

#[test]
fn a_column_group_without_columns_gives_its_width_to_the_columns_it_spans() {
    let three = Row(&[cell(40), cell(40), cell(40)]);
    check_columns(&[
        (
            "width:300px",
            &[Group("width:150px", 1, &[]), UNEQUAL],
            &[150., 150.],
        ),
        (
            "display:inline-table",
            &[Group("width:70px", 2, &[]), three],
            &[70., 70., 40.],
        ),
        (
            "width:400px",
            &[Group("width:25%", 1, &[]), TWO],
            &[100., 300.],
        ),
        (
            "table-layout:fixed;width:300px",
            &[Group("width:100px", 1, &[]), TWO],
            &[100., 200.],
        ),
    ]);
}

/// §3.8.3: the largest of the outer widths and of the percentages of the column and its group,
/// "constrained" if either is.
#[test]
fn a_column_and_its_group_both_count() {
    let group = |css, column: &'static [&'static str]| Group(css, 1, column);
    let cases = [
        (group("width:150px", &["width:10px"]), [150., 150.]),
        (group("width:10px", &["width:150px"]), [150., 150.]),
        (group("width:50%", &["width:10%"]), [150., 150.]),
        (group("width:10%", &["width:50%"]), [150., 150.]),
        // The length is the minimum of the percentage column.
        (group("width:150px", &["width:10%"]), [150., 150.]),
        (group("width:10%", &["width:150px"]), [150., 150.]),
        // Constrained by the group, with the minimum of the column.
        (group("width:0px", &["min-width:100px"]), [100., 200.]),
    ];
    for (group, want) in cases {
        check_columns(&[("width:300px", &[group, UNEQUAL], &want)]);
    }
    // The fixed layout reads the width of the group where the column has none.
    let fixed = "table-layout:fixed;width:300px";
    check_columns(&[
        (
            fixed,
            &[group("width:150px", &["width:10px"]), TWO],
            &[10., 290.],
        ),
        (fixed, &[group("width:100px", &[""]), TWO], &[100., 200.]),
    ]);
}

/// CSS Tables 3 §3.9.3.2, fixed mode: with a width on every column, what is left over goes to
/// the columns with a length in proportion to it, or else to those with a percentage.
#[test]
fn space_left_over_in_a_fixed_table_with_a_width_on_every_column() {
    const FIXED: &str = "table-layout:fixed;width:300px";
    let (short, long) = (Col("width:50px", 1), Col("width:100px", 1));
    let cells = [styled(40, "width:50px"), styled(40, "width:100px")];
    let spanning = [
        (Block(40, 10), 2, 1, "width:100px"),
        styled(40, "width:100px"),
    ];
    let three = Row(&[cell(40), cell(40), cell(40)]);
    check_columns(&[
        (FIXED, &[Group("width:100px", 2, &[]), TWO], &[150., 150.]),
        (FIXED, &[short, long, TWO], &[100., 200.]),
        (FIXED, &[Row(&cells)], &[100., 200.]),
        // Each column of the spanning cell has a length of 50px.
        (FIXED, &[Row(&spanning), three], &[75., 75., 150.]),
        // The percentage column keeps its 150px.
        (
            FIXED,
            &[Col("width:60px", 1), Col("width:50%", 1), TWO],
            &[150., 150.],
        ),
        (
            FIXED,
            &[Col("width:20%", 1), Col("width:30%", 1), TWO],
            &[120., 180.],
        ),
        // Nothing is left over.
        (FIXED, &[long, Col("width:200px", 1), TWO], &[100., 200.]),
        (FIXED, &[Col("width:200px", 2), TWO], &[200., 200.]),
    ]);
}

/// A spanning cell over empty columns gives each of them an equal part of its width.
#[test]
fn a_spanning_cell_over_empty_columns() {
    let spanning = [(Block(0, 0), 2, 1, "width:200px")];
    check_columns(&[(
        "display:inline-table",
        &[Row(&spanning), Row(&[cell(0), cell(0)])],
        &[100., 100.],
    )]);
}

/// The sizes of a cell can be finite and their sum with its padding not.
#[test]
fn the_columns_are_finite_when_the_sum_of_a_width_and_padding_is_not() {
    let mut page = Page::new();
    let css = format!("display:table;{NO_SPACING};width:2e38px");
    let table = page.add(page.body, &css);
    let row = page.add(table, "display:table-row");
    let first = "display:table-cell;padding:0 0 0 1e38px;width:3e38px;box-sizing:content-box";
    let cells = [first, "display:table-cell;padding:0"].map(|css| page.add(row, css));
    page.layout();
    for cell in cells {
        let border = get_layout(&page.dom, cell).border_box();
        let (x, width) = (border.origin.x, border.size.width);
        assert!(x.is_finite() && width.is_finite(), "x {x}, width {width}");
    }
}

/// The measure, the columns and the box of a cell count the same borders, so that each cell
/// holds its content and the table is as wide as its measure.
#[test]
fn cells_with_collapsed_borders_hold_their_content() {
    let mut wrong = String::new();
    for [table_css, first, second] in [
        ["border:1px solid", "border:1px solid", "border:1px solid"],
        ["", "border:1px solid", "border:1px solid"],
        [
            "",
            "border:solid;border-width:1px 10px 1px 2px",
            "border:solid;border-width:1px 6px 1px 1px",
        ],
        [
            "",
            "border:solid;border-width:1px 1px 1px 6px",
            "border:solid;border-width:1px 2px 1px 10px",
        ],
    ] {
        let mut page = Page::new();
        let holder = page.add(page.body, "display:inline-block");
        let css = format!("border-collapse:collapse;{table_css}");
        let cells = [(40, first), (100, second)];
        let row = cells.map(|(width, css)| styled(width, css));
        let (table, rows) = table(&mut page, holder, &css, &[Row(&row)]);
        page.layout();
        let mut sum = 0.;
        for (&node, (need, css)) in rows[0].iter().zip(cells) {
            let boxed = get_layout(&page.dom, node);
            sum += boxed.border_box().size.width;
            if boxed.content.size.width < f32::from(need) - 0.01 {
                let got = boxed.content.size.width;
                write!(wrong, "\n  {css}: {need} in {got}").unwrap();
            }
        }
        let table = get_layout(&page.dom, table);
        let measured = get_layout(&page.dom, holder).content.size.width;
        let laid_out = table.border_box().size.width;
        if !near(measured, laid_out) || !near(sum, table.content.size.width) {
            write!(
                wrong,
                "\n  {first}: measured {measured}, table {laid_out}, cells {sum}"
            )
            .unwrap();
        }
    }
    assert!(wrong.is_empty(), "cells:{wrong}");
}

/// An image of 150px by 10px with the declarations `css`.
fn image(page: &mut Page, parent: Entity, css: &str) -> Entity {
    let image = page.add(parent, css);
    let data = elidex_ecs::ImageData {
        width: 150,
        height: 10,
        pixels: vec![0; 6000].into(),
    };
    page.dom.set_image_fixture(image, Some(data));
    image
}

/// The widths of the first column and of an image in `around`, one box in the other, in its
/// cell. The second column holds 40px.
fn column_of_image(css: &str, col: &str, around: &[&str], image_css: &str) -> [f32; 2] {
    let mut page = Page::new();
    let table = page.add(page.body, &format!("display:table;{NO_SPACING};{css}"));
    page.add(table, &format!("display:table-column;{col}"));
    let row = page.add(table, "display:table-row");
    let cell = page.add(row, "display:table-cell;padding:0");
    let mut parent = cell;
    for css in around {
        parent = page.add(parent, css);
    }
    let image = image(&mut page, parent, image_css);
    let other = page.add(row, "display:table-cell;padding:0");
    page.add(other, "width:40px;height:10px");
    page.layout();
    [cell, image].map(|node| get_layout(&page.dom, node).border_box().size.width)
}

/// §3.8.3: "descendants of table cells whose width depends on percentages of their parent cell's
/// width are considered to have an auto width". The column has the minimum of its cell.
#[test]
fn an_image_with_a_percentage_width_in_a_cell() {
    let mut wrong = String::new();
    let mut check = |around: &[&str], image: &str, want: f32| {
        for width in ["width:100px", "width:300px"] {
            let [got, _] = column_of_image(width, "width:1px", around, image);
            if !near(got, want) {
                write!(wrong, "\n  {width} {around:?} {image}: {got}, want {want}").unwrap();
            }
        }
    };
    for image in [
        "width:100%",
        "display:inline;width:100%",
        "width:calc(100% - 5px)",
    ] {
        check(&[], image, 150.);
        check(&[""], image, 150.);
    }
    for around in [
        &["", ""][..],
        &["width:100%"],
        &["display:inline-block"],
        &["float:left"],
        &["display:flex"],
        &["display:flex", ""],
        &["display:grid"],
        &["column-count:1"],
        &["display:table", "display:table-caption"],
        &["display:table", "display:table-row", "display:table-cell"],
    ] {
        check(around, "width:100%", 150.);
    }
    // The percentage of a box with a length is not one of the cell.
    check(&["width:20px"], "width:100%", 20.);
    check(&["width:20px", "float:left"], "width:100%", 20.);
    // The sentence does not speak of the maximum width.
    check(&[], "width:100%;max-width:100%", 1.);
    assert!(wrong.is_empty(), "columns:{wrong}");
}

/// A percentage `max-width` leaves the minimum of the image at zero (CSS Sizing 3 §5.2.1).
#[test]
fn an_image_with_a_percentage_maximum_width_in_a_cell() {
    let [_, roomy] = column_of_image("width:300px", "", &[], "max-width:100%");
    let narrow = column_of_image("width:100px", "", &[], "max-width:100%");
    assert!(near(roomy, 150.), "{roomy}");
    assert!(near(narrow[0], 60.) && near(narrow[1], 60.), "{narrow:?}");
}

/// Outside a table such an image still has a minimum of zero (CSS Sizing 3 §5.2.1 rule 3).
#[test]
fn an_image_with_a_percentage_width_outside_a_table() {
    for around in [&[][..], &[""], &["display:flex"]] {
        let mut page = Page::new();
        let narrow = page.add(page.body, "width:10px");
        let holder = page.add(narrow, "display:inline-block");
        let mut parent = holder;
        for css in around {
            parent = page.add(parent, css);
        }
        image(&mut page, parent, "width:100%");
        page.layout();
        let width = get_layout(&page.dom, holder).content.size.width;
        assert!(near(width, 10.), "{around:?}: {width}");
    }
}
