//! The used width of a table that no parent sizes (CSS Tables 3 §3.9.1). GRIDMIN and GRIDMAX are
//! the sums of the columns' min-content and max-content widths "plus cell spacing or borders";
//! CAPMIN "is the largest of the table captions min-content contribution".

use super::column_flex_cross::{Page, VIEWPORT};
use super::table_measure::{
    cell, measures, near, table, Block, Caption, Cell, Col, Pair, Part, Row, NO_SPACING, TWO,
};
use super::*;
use crate::intrinsic::TRACK_MEASURES;
use std::fmt::Write as _;

/// GRIDMIN 200, GRIDMAX 400.
const PAIRS: Part<'_> = Row(&[(Pair(100), 1, 1, ""), (Pair(100), 1, 1, "")]);

/// A table without spacing in a block that is `room` wide: its content width, and the widths of
/// the cells of its last row.
fn laid_out(room: u16, css: &str, parts: &[Part<'_>]) -> (f32, Vec<f32>) {
    let mut page = Page::new();
    let holder = page.add(page.body, &format!("width:{room}px"));
    let css = format!("{NO_SPACING};{css}");
    let (table, rows) = table(&mut page, holder, &css, parts);
    page.layout();
    let width = |&cell: &Entity| get_layout(&page.dom, cell).border_box().size.width;
    let cells = rows.last().map(|row| row.iter().map(width).collect());
    let content = get_layout(&page.dom, table).content.size.width;
    (content, cells.unwrap_or_default())
}

/// Each case: the width of the containing block, the table, and the content width it gets.
#[track_caller]
fn check(cases: &[(u16, &str, &[Part<'_>], f32)]) {
    let mut wrong = String::new();
    for &(room, css, parts, want) in cases {
        let (got, cells) = laid_out(room, css, parts);
        if !near(got, want) {
            write!(wrong, "\n  {css:?} in {room}: got {got}, want {want}").unwrap();
        }
        let sum: f32 = cells.iter().sum();
        if !css.contains("spacing") && !cells.is_empty() && !near(sum, got) {
            write!(wrong, "\n  {css:?} in {room}: cells {cells:?} in {got}").unwrap();
        }
    }
    assert!(wrong.is_empty(), "table widths:{wrong}");
}

/// "If the table-root has 'width: auto', the used width is the greater of min(GRIDMAX, the
/// table's containing block width), the used min-width of the table."
#[test]
fn an_auto_table_is_as_wide_as_its_columns_ask() {
    check(&[
        (500, "", &[TWO], 80.),
        (500, "", &[PAIRS], 400.),
        (300, "", &[PAIRS], 300.),
        (150, "", &[PAIRS], 200.),
        // §3.8.2: the spacing counts "one plus the number of columns" times.
        (500, "border-spacing:10px", &[TWO], 110.),
        (500, "", &[Row(&[cell(100)])], 100.),
    ]);
}

/// "the used width is the greater of resolved-table-width, and the used min-width".
#[test]
fn a_table_with_a_width_is_not_narrower_than_its_columns() {
    check(&[
        (500, "width:20px", &[TWO], 80.),
        (500, "width:10%", &[TWO], 80.),
        (500, "width:300px", &[TWO], 300.),
        (
            500,
            "width:100px;box-sizing:border-box;padding:0 5px",
            &[TWO],
            90.,
        ),
        (
            500,
            "width:60px;box-sizing:border-box;padding:0 5px",
            &[TWO],
            80.,
        ),
    ]);
}

/// "The used min-width of a table is the greater of the resolved min-width, CAPMIN, and
/// GRIDMIN." A maximum limits the width before that.
#[test]
fn the_limits_of_a_table_and_its_minimum() {
    check(&[
        (500, "min-width:200px", &[TWO], 200.),
        (500, "width:100px;min-width:200px", &[TWO], 200.),
        (500, "max-width:300px", &[PAIRS], 300.),
        (500, "max-width:50px", &[TWO], 80.),
        (500, "width:300px;max-width:150px", &[TWO], 150.),
        (500, "width:300px;max-width:50px", &[TWO], 80.),
    ]);
}

#[test]
fn a_caption_widens_the_table() {
    let parts = [Caption(100, 10), Row(&[cell(40)])];
    check(&[
        (500, "", &parts, 100.),
        (60, "", &parts, 100.),
        (500, "width:50px", &parts, 100.),
        // The caption is as wide as the border box of the grid (CSS 2 §17.4).
        (500, "padding:0 5px", &parts, 90.),
    ]);
}

/// The caption asks its parent for 100. A tenth of that on each side is padding, for which the
/// parent has no room (CSS Sizing 3 §5.2.1), so the content is 80 and the caption 100 wide.
#[test]
fn percentage_padding_beside_a_caption() {
    let mut page = Page::new();
    let holder = page.add(page.body, "display:inline-block");
    let css = format!("{NO_SPACING};padding:0 10%");
    let (table, _) = table(&mut page, holder, &css, &[Caption(100, 10)]);
    page.layout();
    let caption = page.dom.get_first_child(table).unwrap();
    let widths =
        [holder, table, caption].map(|node| get_layout(&page.dom, node).border_box().size.width);
    assert_eq!(widths, [100.; 3]);
}

/// §3.9.1 does not name the margins. They are those of the wrapper box (CSS 2 §17.4), so what is
/// available is "the width of the containing block minus" margins, border and padding (§10.3.5).
#[test]
fn the_space_of_an_auto_table_is_without_its_margins_and_edges() {
    check(&[
        (450, "margin:0 50px", &[PAIRS], 350.),
        (450, "margin:0 50px;padding:0 10px", &[PAIRS], 330.),
    ]);
}

/// A table without a column has no GRIDMIN and no spacing (§3.8.2).
#[test]
fn a_table_without_cells() {
    check(&[
        (500, "", &[], 0.),
        (500, "border-spacing:10px", &[], 0.),
        (500, "", &[Caption(100, 10)], 100.),
        (500, "width:200px", &[], 200.),
    ]);
}

/// §3.8.3, fixed mode: only the cells of the first row are read, and are "zero unless they are
/// directly specified". §3.5.1: a table with `width: auto` is not in fixed mode.
#[test]
fn a_fixed_table_reads_the_widths_of_its_first_row() {
    const WIDE: Cell = (Block(40, 10), 1, 1, "width:100px");
    let rows = [Row(&[WIDE, cell(70)]), Row(&[cell(300), cell(300)])];
    let columns = [Col("width:60px", 1), Col("width:70px", 1), TWO];
    check(&[
        (500, "table-layout:fixed;width:50px", &rows, 100.),
        (500, "table-layout:fixed;width:250px", &rows, 250.),
        (500, "table-layout:fixed;width:50px", &columns, 130.),
        (500, "table-layout:fixed;width:20px", &[TWO], 20.),
        (500, "table-layout:fixed", &[TWO], 80.),
    ]);
}

/// The columns of a fixed table by the widths of the cells in its first row.
#[test]
fn the_first_row_of_a_fixed_table() {
    const fn stated(css: &'static str) -> Cell {
        (Block(0, 10), 1, 1, css)
    }
    let cases: [(u16, &[Cell], &[f32]); 7] = [
        // §3.9.3.1: percentages that do not fit beside the lengths fill what is left.
        (
            100,
            &[stated("width:80px"), stated("width:50%")],
            &[80., 20.],
        ),
        (
            100,
            &[stated("width:60%"), stated("width:180%")],
            &[25., 75.],
        ),
        (
            100,
            &[stated("width:80px"), stated("width:50%"), cell(0)],
            &[80., 20., 0.],
        ),
        // §3.8.2: a length has the padding around it, or in it, by `box-sizing`.
        (20, &[stated("width:80px;padding:0 10px")], &[100.]),
        (
            20,
            &[stated("width:80px;padding:0 10px;box-sizing:border-box")],
            &[80.],
        ),
        (
            15,
            &[stated("width:10px;padding:0 10px;box-sizing:border-box")],
            &[20.],
        ),
        // §3.9.3.1: "Cells ignore their border and padding size if their width is a percentage".
        (
            200,
            &[stated("width:50%;padding:0 10px"), cell(0)],
            &[100., 100.],
        ),
    ];
    for (width, row, want) in cases {
        let css = format!("table-layout:fixed;width:{width}px");
        let (table, columns) = laid_out(500, &css, &[Row(row)]);
        assert!(near(table, want.iter().sum()), "{table}, want {want:?}");
        let equal = columns
            .iter()
            .zip(want)
            .all(|(&got, &want)| near(got, want));
        assert!(equal, "{columns:?}, want {want:?}");
    }
}

/// §3.8.3: the first row is that "after reordering the header and footer". The header is the last
/// child of this table.
#[test]
fn the_first_row_of_a_fixed_table_is_that_of_its_header() {
    const LENGTH: Cell = (Block(0, 10), 1, 1, "width:80px");
    const HALF: Cell = (Block(0, 10), 1, 1, "width:50%");
    let mut page = Page::new();
    let body = page.body;
    let css = format!("{NO_SPACING};table-layout:fixed;width:100px");
    let parts = [Row(&[HALF, HALF]), Row(&[LENGTH, HALF])];
    let (table, rows) = table(&mut page, body, &css, &parts);
    let header = page.add(table, "display:table-header-group");
    let row = page.dom.get_parent(rows[1][0]).unwrap();
    assert!(page.dom.append_child(header, row));
    page.layout();
    for row in &rows {
        let width = |&cell: &Entity| get_layout(&page.dom, cell).border_box().size.width;
        let widths: Vec<f32> = row.iter().map(width).collect();
        assert!(near(widths[0], 80.) && near(widths[1], 20.), "{widths:?}");
    }
}

/// A percentage of a column is cyclic in GRIDMIN and GRIDMAX (CSS Sizing 3 §5.2.1), and then
/// one of the used width: the columns fill the table and do not leave it (§3.9.3).
#[test]
fn percentage_columns_share_the_used_width() {
    let half = Col("width:50%", 1);
    let cases: [(&[Part<'_>], [f32; 2]); 3] = [
        (&[half, TWO], [40., 40.]),
        (&[half, Row(&[cell(100), cell(40)])], [100., 40.]),
        // GRIDMAX 300. The first column gets its 150, the second the rest of its 100 to 200.
        (
            &[half, Row(&[cell(100), (Pair(100), 1, 1, "")])],
            [150., 150.],
        ),
    ];
    for (parts, want) in cases {
        let (width, cells) = laid_out(500, "", parts);
        assert!(near(width, want[0] + want[1]), "{width}, want {want:?}");
        assert!(
            near(cells[0], want[0]) && near(cells[1], want[1]),
            "{cells:?}"
        );
    }
}

/// CSS 2 §10.3.3: with two `auto` margins the box is centered, with one that one takes the rest;
/// over-constrained, the margin on the end side of the containing block gives way.
#[test]
fn the_margins_of_an_auto_table() {
    for (flow, css, want) in [
        ("", "", 0.),
        ("", "margin:0 auto", 210.),
        ("", "margin-left:auto", 420.),
        ("direction:rtl", "", 420.),
    ] {
        let mut page = Page::new();
        let holder = page.add(page.body, &format!("width:500px;{flow}"));
        let css = format!("{NO_SPACING};{css}");
        let (table, rows) = table(&mut page, holder, &css, &[Caption(10, 10), TWO]);
        page.layout();
        let start = get_layout(&page.dom, holder).content.origin.x;
        let boxed = get_layout(&page.dom, table);
        assert_eq!(boxed.content.origin.x - start, want, "{flow} {css}");
        assert_eq!(boxed.content.size.width, 80., "{flow} {css}");
        let row = page.dom.get_parent(rows[0][0]).unwrap();
        let caption = page.dom.get_first_child(table).unwrap();
        for part in [row, caption] {
            let part = get_layout(&page.dom, part).border_box();
            assert_eq!(part.origin.x - start, want, "{flow} {css}");
            assert_eq!(part.size.width, 80., "{flow} {css}");
        }
    }
}

/// The inline axis is the vertical one (CSS Writing Modes 4 §7.1). A cell is 40 high. The width
/// that decides about fixed mode, and that a fixed table reads of its cells, is the height.
#[test]
fn a_vertical_table() {
    const SQUARE: Cell = (Block(10, 40), 1, 1, "");
    const STATED: Cell = (
        Block(10, 40),
        1,
        1,
        "width:200px;height:60px;padding:5px 100px",
    );
    let row = Row(&[SQUARE, SQUARE]);
    let stated = Row(&[STATED, STATED]);
    for (css, parts, want) in [
        ("", &[row][..], 80.),
        ("height:20px", &[row], 80.),
        ("height:300px", &[row], 300.),
        ("", &[Caption(10, 100), row], 100.),
        ("", &[Caption(10, 100)], 100.),
        ("table-layout:fixed;width:100px", &[row], 80.),
        ("table-layout:fixed;height:20px", &[row], 20.),
        ("table-layout:fixed;height:20px", &[stated], 140.),
    ] {
        let mut page = Page::new();
        let holder = "writing-mode:vertical-lr;width:500px;height:500px";
        let holder = page.add(page.body, holder);
        let css = format!("{NO_SPACING};{css}");
        let (table, _) = table(&mut page, holder, &css, parts);
        page.layout();
        let height = get_layout(&page.dom, table).content.size.height;
        assert_eq!(height, want, "{css}");
    }
}

/// A percentage height without a height to resolve against behaves as `auto` (CSS Sizing 3 §3.2.1,
/// CSS 2 §10.5), so the table is in auto mode (CSS Tables 3 §3.5.1), as high as its cells of 40.
/// With a height of 300 around it, the table is in fixed mode and fills it.
#[test]
fn a_vertical_fixed_table_with_a_percentage_height() {
    const SQUARE: Cell = (Block(10, 40), 1, 1, "");
    for (height, want) in [("auto", 80.), ("300px", 300.)] {
        let mut page = Page::new();
        let holder = page.add(page.body, &format!("width:500px;height:{height}"));
        let css = format!("{NO_SPACING};writing-mode:vertical-lr;table-layout:fixed;height:100%");
        let (table, _) = table(&mut page, holder, &css, &[Row(&[SQUARE, SQUARE])]);
        page.layout();
        let got = get_layout(&page.dom, table).content.size.height;
        assert_eq!(got, want, "in a height of {height}");
    }
}

#[test]
fn a_table_in_a_cell_of_an_auto_table() {
    let mut page = Page::new();
    let body = page.body;
    let (outer, rows) = table(&mut page, body, NO_SPACING, &[Row(&[cell(10)])]);
    let (inner, _) = table(&mut page, rows[0][0], NO_SPACING, &[TWO]);
    page.layout();
    for table in [outer, inner] {
        assert_eq!(get_layout(&page.dom, table).content.size.width, 80.);
    }
}

/// A box that takes its width from the table asks for the width that the table then has.
#[test]
fn the_contribution_of_a_table_is_its_used_width() {
    measures("border-spacing:0;width:20px", 0., &[TWO], 80.);
    measures("border-spacing:0;max-width:50px", 0., &[TWO], 80.);
    measures("border-spacing:0;width:200px", 0., &[TWO], 200.);
    let fixed = "border-spacing:0;table-layout:fixed;width:20px";
    let columns = [Col("width:60px", 1), Col("width:70px", 1), TWO];
    measures(fixed, 0., &columns, 130.);
}

/// Text: one line in a wide block, and one word per line in a narrow one.
#[test]
fn a_table_with_text_is_as_wide_as_an_inline_block() {
    let fonts = FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )));
    let mut widths = Vec::new();
    for room in [500, 1] {
        let mut page = Page::new();
        let holder = page.add(page.body, &format!("width:{room}px"));
        let (table, rows) = table(&mut page, holder, NO_SPACING, &[Row(&[cell(0)])]);
        let inline = page.add(holder, "display:inline-block");
        for parent in [rows[0][0], inline] {
            let text = page.dom.create_text_ownerless_fixture("123 123");
            assert!(page.dom.append_child(parent, text));
        }
        page.resolve_styles();
        layout_tree(&mut page.dom, VIEWPORT, &fonts);
        let [table, inline] =
            [table, inline].map(|node| get_layout(&page.dom, node).content.size.width);
        assert!(near(table, inline), "in {room}: {table}, {inline}");
        widths.push(table);
    }
    assert!(0. < widths[1] && widths[1] < widths[0] / 2., "{widths:?}");
}

/// A percentage width of a fixed table: a parent that takes its width from the table asks as if
/// the width were `auto` (CSS Sizing 3 §5.2.1), so for the content. Layout honors the percentage,
/// so the table is in fixed mode there (CSS Tables 3 §3.5.1): its columns share the width without
/// their content.
#[test]
fn a_fixed_table_with_a_percentage_width() {
    const STATED: Cell = (Block(30, 10), 1, 1, "width:40px");
    let content: Part<'_> = Row(&[cell(30), cell(70)]);
    let stated: Part<'_> = Row(&[STATED, cell(70)]);
    let shrinks = [
        "display:inline-block",
        "display:inline-flex",
        "display:inline-grid",
        "display:inline-grid;grid-template-columns:max-content",
        "display:inline-grid;justify-items:start",
    ];
    let shrinks = shrinks.map(|css| (css.to_owned(), None, 100., [50., 50.], 110., [40., 70.]));
    let wide = ["block", "flex", "grid"].map(|display| {
        let css = format!("display:{display};width:300px");
        (css, Some(300.), 300., [150., 150.], 300., [40., 260.])
    });
    let narrow = ["block", "flex"].map(|display| {
        let css = format!("display:{display};width:90px");
        (css, Some(90.), 90., [45., 45.], 90., [40., 50.])
    });
    // CSS Grid 2 §§6.6, 12.5: the auto track needs 30 + 70 even inside 90.
    // Fixed layout then shares 100 equally or leaves 100 - 40 for the second cell.
    let grid = (
        "display:grid;width:90px".to_owned(),
        Some(90.),
        100.,
        [50., 50.],
        100.,
        [40., 60.],
    );
    let mut wrong = String::new();
    for (holder_css, parent, width, columns, stated_width, stated_columns) in
        shrinks.into_iter().chain(wide).chain(narrow).chain([grid])
    {
        for (row, width, columns) in [
            (content, width, columns),
            (stated, stated_width, stated_columns),
        ] {
            for percentage in ["100%", "calc(100% - 0px)"] {
                let mut page = Page::new();
                let around = page.add(page.body, "width:1000px");
                let holder = page.add(around, &holder_css);
                let css = format!("{NO_SPACING};table-layout:fixed;width:{percentage}");
                let (table, rows) = table(&mut page, holder, &css, &[row]);
                page.layout();
                let got = [holder, table, rows[0][0], rows[0][1]]
                    .map(|node| get_layout(&page.dom, node).border_box().size.width);
                let want = [parent.unwrap_or(width), width, columns[0], columns[1]];
                if !got.iter().zip(want).all(|(&got, want)| near(got, want)) {
                    write!(
                        wrong,
                        "\n  {holder_css}, {percentage}: {got:?}, want {want:?}"
                    )
                    .unwrap();
                }
            }
        }
    }
    assert!(wrong.is_empty(), "parent, table, columns:{wrong}");
}

/// The content width of each fragment of `table`, on pages 70 high that are as wide as `widths`
/// says, the last of them for all that follow.
fn fragments(page: &mut Page, table: Entity, widths: &[f32]) -> Vec<f32> {
    page.resolve_styles();
    let fonts = FontDatabase::new();
    let env = elidex_layout_block::LayoutEnv {
        font_db: &fonts,
        dispatch: crate::formatting::DISPATCH,
        depth: 0,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        layout_generation: 0,
        probe: elidex_layout_block::Probe::No,
        no_probe: elidex_layout_block::NoProbe::Off,
        in_cell_question: false,
        measures_cell: false,
    };
    let page_of_70 = elidex_layout_block::FragmentainerContext {
        available_block_size: 70.0,
        fragmentation_type: elidex_layout_block::FragmentationType::Page,
    };
    let chain = crate::layout::fragment_chain(|number, token| {
        let width = widths[number.min(widths.len()) - 1];
        let basis = elidex_layout_block::PercentageBasis::horizontal(CssSize::width_only(width));
        let input = elidex_layout_block::LayoutInput {
            probe: elidex_layout_block::Probe::No,
            fragmentainer: Some(&page_of_70),
            break_token: token,
            ..elidex_layout_block::LayoutInput::probe(&env, basis, width)
        };
        Some(dispatch_layout_child(&mut page.dom, table, &input))
    });
    let fragments = chain.0.iter();
    fragments
        .map(|one| one.layout_box.content.size.width)
        .collect()
}

/// Lays out a table with two captions and three rows on three pages. Returns how often the
/// content sizes of part `target` were asked, the captions before the cells, and the width of
/// each fragment.
fn fragmented(target: usize) -> (usize, Vec<f32>) {
    let mut page = Page::new();
    let body = page.body;
    let rows = [40, 40, 120].map(|width| [(Block(width, 60), 1, 1, "")]);
    let captions = [Caption(20, 10), Caption(30, 10)];
    let rows = [Row(&rows[0]), Row(&rows[1]), Row(&rows[2])];
    let parts = [captions.as_slice(), &rows].concat();
    let (table, cells) = table(&mut page, body, NO_SPACING, &parts);
    let first = page.dom.get_first_child(table).unwrap();
    let second = page.dom.get_next_sibling(first).unwrap();
    let target = [first, second, cells[0][0], cells[1][0], cells[2][0]][target];
    TRACK_MEASURES.set((Some(target), 0));
    let widths = fragments(&mut page, table, &[500.]);
    (TRACK_MEASURES.replace((None, 0)).1, widths)
}

/// Every fragment reads all rows, so on pages of one width it has the width of the whole table.
#[test]
fn the_fragments_of_a_table_on_pages_of_one_width_have_one_width() {
    assert_eq!(fragmented(0).1, [120.; 3]);
}

/// The header row, 120 by 10, belongs to both pages, with a row 60 high on each. Heights are not
/// compared: the second fragment lays out all rows (`#11-table-fragment-source-cursor`).
#[test]
fn a_repeated_header_counts_in_the_width_of_each_fragment() {
    let mut page = Page::new();
    let body = page.body;
    let row = [(Block(40, 60), 1, 1, "")];
    let parts = [Row(&[cell(120)]), Row(&row), Row(&row)];
    let (table, cells) = table(&mut page, body, NO_SPACING, &parts);
    let header = page.add(table, "display:table-header-group");
    let first = page.dom.get_parent(cells[0][0]).unwrap();
    assert!(page.dom.insert_before(table, header, first));
    assert!(page.dom.append_child(header, first));
    assert_eq!(fragments(&mut page, table, &[500.]), [120.; 2]);
}

/// Each fragment has the width that §3.9.1 gives it on its page: min(GRIDMAX 400, the page), at
/// least GRIDMIN 200.
#[test]
fn the_fragments_of_a_table_on_pages_of_different_widths() {
    let mut page = Page::new();
    let body = page.body;
    let row = [(Pair(200), 1, 1, "height:60px")];
    let parts = [Row(&row), Row(&row), Row(&row)];
    let (table, _) = table(&mut page, body, NO_SPACING, &parts);
    let widths = fragments(&mut page, table, &[300., 250., 150.]);
    assert_eq!(widths, [300., 250., 200.]);
}

/// Each of the three fragments asks a cell once, as before the used width read the cells, and a
/// caption at most once.
#[test]
fn a_fragment_measures_each_cell_and_caption_once() {
    let questions = [0, 1, 2, 3, 4].map(|target| fragmented(target).0);
    let (captions, cells) = questions.split_at(2);
    assert_eq!(cells, [3, 3, 3]);
    assert!(captions.iter().all(|&count| count <= 3), "{captions:?}");
}

/// The caption of the innermost of `depth` tables, each in the caption of the one around it: one
/// question from the layout of each table.
#[test]
fn tables_in_captions_measure_once_per_level() {
    let questions = [1, 2, 3, 4].map(|depth| {
        let mut page = Page::new();
        let mut parent = page.body;
        for _ in 0..depth {
            let (table, _) = table(&mut page, parent, NO_SPACING, &[Caption(20, 10), TWO]);
            parent = page.dom.get_first_child(table).unwrap();
        }
        TRACK_MEASURES.set((Some(parent), 0));
        page.layout();
        TRACK_MEASURES.replace((None, 0)).1
    });
    assert_eq!(questions, [1, 2, 3, 4]);
}
