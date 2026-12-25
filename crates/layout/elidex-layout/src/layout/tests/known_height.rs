//! Boxes whose height is known and not definite: percentages of their children do not resolve
//! against it, but the content is laid out in it.
//!
//! A page is `css{child}{child}`, with [`SHORT`] for what pages share. An element that starts
//! with `*` is shown, `T` is a block with one line of text, 20px high, and an element that
//! starts with `SPAN2;` has `rowspan="2"`.

use super::column_flex_cross::{Page, VIEWPORT};
use super::*;
use std::fmt::Write as _;

const SHORT: [(&str, &str); 16] = [
    // An item whose height, 300px, comes from the flexing of a column with a minimum height.
    (
        "GROWN;",
        "display:flex;flex-direction:column;min-height:300px{flex:1 0 auto;width:100px;",
    ),
    // A box whose own minimum raises its height to 300px.
    ("RAISED;", "position:absolute;width:100px;min-height:300px;"),
    // Items of a centre row have the height of their content.
    ("CENTRE", "display:flex;align-items:center"),
    ("START;", "display:flex;align-items:flex-start;"),
    ("GRID;", "display:grid;grid-template-rows:"),
    ("COLUMNS", "column-count:2;column-gap:0;column-fill:auto"),
    // 200px of content.
    (
        "BLOCKS",
        "{*20}{*20}{*20}{*20}{*20}{*20}{*20}{*20}{*20}{*20}",
    ),
    ("TENCHIPS", "FIVECHIPSFIVECHIPS"),
    ("FIVECHIPS", "{CHIP}{CHIP}{CHIP}{CHIP}{CHIP}"),
    // A table with a stated height.
    ("STATED;", "TABLE;width:100px;height:300px;"),
    ("TABLE;", "display:table;"),
    ("TBODY;", "display:table-row-group;"),
    ("TR;", "display:table-row;"),
    ("TD;", "display:table-cell;"),
    ("CAPTION", "display:table-caption;height:40px"),
    // A block with one line of text, 40px high.
    ("T2", "line-height:40px{T}"),
];

const CHIP: &str = "display:inline-block;width:20px;height:20px";

/// Adds the element that `source` starts with, and returns what follows it.
fn add<'a>(page: &mut Page, parent: Entity, source: &'a str, shown: &mut Vec<Entity>) -> &'a str {
    let end = source.find(['{', '}']).unwrap_or(source.len());
    let (css, mut rest) = source.split_at(end);
    let (is_shown, css) = css
        .strip_prefix('*')
        .map_or((false, css), |css| (true, css));
    let (spans, css) = css
        .strip_prefix("SPAN2;")
        .map_or((false, css), |css| (true, css));
    let node = match css {
        "T" => {
            let node = page.add(parent, "");
            let text = page.dom.create_text_ownerless_fixture("1");
            assert!(page.dom.append_child(node, text));
            node
        }
        "20" => page.add(parent, "height:20px"),
        "CHIP" => page.add(parent, CHIP),
        _ => page.add(parent, css),
    };
    if spans {
        page.dom.set_attribute(node, "rowspan", "2");
    }
    if is_shown {
        shown.push(node);
    }
    while let Some(child) = rest.strip_prefix('{') {
        rest = add(page, node, child, shown)
            .strip_prefix('}')
            .expect("a child ends with }");
    }
    rest
}

/// The border boxes of the shown elements in page coordinates, in document order.
pub(super) fn boxes(source: &str) -> Vec<elidex_plugin::Rect> {
    let mut source = SHORT
        .iter()
        .fold(source.to_string(), |page, (short, long)| {
            page.replace(short, long)
        });
    // The column of a grown item is not closed in the table.
    let open = source.matches('{').count() - source.matches('}').count();
    source.push_str(&"}".repeat(open));

    let mut page = Page::new();
    let around = page.add(
        page.body,
        "font-family:'Elidex Test Digits';font-size:16px;line-height:20px",
    );
    let mut shown = Vec::new();
    let rest = add(&mut page, around, &source, &mut shown);
    assert!(rest.is_empty(), "after the page: {rest}");
    page.resolve_styles();
    let fonts = FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )));
    layout_tree(&mut page.dom, VIEWPORT, &fonts);
    shown
        .iter()
        .map(|&node| get_layout(&page.dom, node).border_box())
        .collect()
}

/// Compares what `measure` finds on each page; one failure lists all the pages that differ.
#[track_caller]
pub(super) fn check<const N: usize>(
    cases: &[(&str, &str, &[[f32; N]])],
    measure: impl Fn(&[elidex_plugin::Rect]) -> Vec<[f32; N]>,
) {
    let mut differences = String::new();
    for &(name, source, want) in cases {
        let got = measure(&boxes(source));
        let same = got.len() == want.len()
            && got
                .iter()
                .flatten()
                .zip(want.iter().flatten())
                .all(|(a, b)| (a - b).abs() < 0.05);
        if !same {
            write!(
                differences,
                "\n{name}: {source}\n  got {got:?}, want {want:?}"
            )
            .unwrap();
        }
    }
    assert!(differences.is_empty(), "{differences}");
}

/// `[y, width, height]` of each shown box.
#[track_caller]
fn check_boxes(cases: &[(&str, &str, &[[f32; 3]])]) {
    check(cases, |boxes| {
        boxes
            .iter()
            .map(|rect| [rect.origin.y, rect.size.width, rect.size.height])
            .collect()
    });
}

/// `[y, width, height]` of each pile: boxes of one width that follow each other in one column.
#[track_caller]
fn check_piles(cases: &[(&str, &str, &[[f32; 3]])]) {
    check(cases, |boxes| {
        boxes
            .chunk_by(|a, b| a.origin.x == b.origin.x && a.size.width == b.size.width)
            .map(|pile| {
                let height = pile.iter().map(|rect| rect.size.height).sum();
                [pile[0].origin.y, pile[0].size.width, height]
            })
            .collect()
    });
}

#[test]
fn content_in_the_height_of_a_grown_item() {
    check_boxes(&[
        (
            "a fixed row in the centre",
            "GROWN;GRID;20px;align-content:center{*T}",
            &[[140., 100., 20.]],
        ),
        (
            "a flexible row between two fixed ones",
            "GROWN;GRID;20px 1fr 20px{*}{*}{*}",
            &[[0., 100., 20.], [20., 100., 260.], [280., 100., 20.]],
        ),
        (
            "a percentage row",
            "GROWN;GRID;50% 20px{*T}{*T}",
            &[[0., 100., 150.], [150., 100., 20.]],
        ),
        (
            "a percentage gap",
            "GROWN;GRID;20px 20px;row-gap:10%{*T}{*T}",
            &[[0., 100., 20.], [50., 100., 20.]],
        ),
        (
            "a vertical item in a flex container of the height of its content",
            "display:flex;flex-direction:column{START;{*flex:none;min-width:0;\
             writing-mode:vertical-rlFIVECHIPS}{width:10px;height:100px}}",
            &[[0., 20., 100.]],
        ),
        (
            "a vertical item in a grid that is not stretched",
            "GROWN;START;{*min-width:0;display:grid;grid-template-columns:auto;\
             justify-content:start{*writing-mode:vertical-rlFIVECHIPS}}",
            &[[0., 100., 100.], [0., 20., 100.]],
        ),
        (
            "a vertical spanner",
            "GROWN;COLUMNS{*column-span:all;writing-mode:vertical-rl}",
            &[[0., 0., 300.]],
        ),
        (
            "a vertical inline-block",
            "GROWN;{*display:inline-block;writing-mode:vertical-rlTENCHIPS}",
            &[[0., 20., 200.]],
        ),
    ]);
    check_piles(&[(
        "columns filled one after the other",
        "GROWN;COLUMNSBLOCKS",
        &[[0., 50., 200.]],
    )]);
}

/// The height of the content was found without a height, so it is no space for the content.
#[test]
fn content_in_the_height_of_the_content() {
    let vertical_and_text: &[_] = &[[0., 40., 100.], [100., 100., 20.]];
    check_boxes(&[
        (
            "a repeated row and an implicit one",
            "CENTRE{width:100px;GRID;repeat(auto-fill,20px);grid-auto-rows:50px{*}{*}}",
            &[[0., 100., 20.], [20., 100., 50.]],
        ),
        (
            "a vertical inline-block above a text, a row item",
            "CENTRE{width:100px{*display:inline-block;writing-mode:vertical-rlTENCHIPS}{*T}}",
            vertical_and_text,
        ),
        (
            "the same, a positioned box with a minimum below that height",
            "position:absolute;width:100px;min-height:50px\
             {*display:inline-block;writing-mode:vertical-rlTENCHIPS}{*T}",
            vertical_and_text,
        ),
    ]);
}

#[test]
fn rows_in_a_set_height() {
    check_boxes(&[
        (
            "a fixed row in the centre",
            "RAISED;GRID;20px;align-content:center{*T}",
            &[[140., 100., 20.]],
        ),
        (
            "a flexible row between two fixed ones",
            "RAISED;GRID;20px 1fr 20px{*}{*}{*}",
            &[[0., 100., 20.], [20., 100., 260.], [280., 100., 20.]],
        ),
        (
            "flexible rows in a height cut by the maximum: the first is not below its item",
            "position:absolute;width:100px;max-height:100px;GRID;1fr 1fr\
             {*height:80px}{*height:10px}",
            &[[0., 100., 80.], [80., 100., 10.]],
        ),
    ]);
}

#[test]
fn row_percentages_in_a_set_height() {
    check_boxes(&[
        (
            "a percentage row",
            "RAISED;GRID;50% 20px{*T}{*T}",
            &[[0., 100., 150.], [150., 100., 20.]],
        ),
        (
            "a percentage gap",
            "RAISED;GRID;20px 20px;row-gap:10%{*T}{*T}",
            &[[0., 100., 20.], [50., 100., 20.]],
        ),
    ]);
}

/// The grid is 40px high with the percentage row as `auto`, and the row is 25% of that.
#[test]
fn row_percentages_in_a_content_height() {
    let quarter: &[_] = &[[0., 100., 10.], [10., 100., 20.]];
    check_boxes(&[
        (
            "a row item",
            "CENTRE{width:100px;GRID;25% 20px{*T}{*T}}",
            quarter,
        ),
        (
            "a positioned box",
            "position:absolute;width:100px;GRID;25% 20px{*T}{*T}",
            quarter,
        ),
    ]);
}

#[test]
fn space_of_a_vertical_box_in_a_set_height() {
    check_boxes(&[
        (
            "a flex item with content that is as high as the container is wide",
            "RAISED;START;{*flex:none;min-width:0;writing-mode:vertical-rlFIVECHIPS}",
            &[[0., 20., 100.]],
        ),
        (
            "a flex item with higher content",
            "RAISED;START;{*flex:0 0 20px;min-width:0;writing-mode:vertical-rlTENCHIPS}",
            &[[0., 20., 200.]],
        ),
        (
            "an inline-block",
            "RAISED;{*display:inline-block;writing-mode:vertical-rlTENCHIPS}",
            &[[0., 20., 200.]],
        ),
        (
            "an inline-block above a text",
            "RAISED;{*display:inline-block;writing-mode:vertical-rlTENCHIPS}{*T}",
            &[[0., 20., 200.], [200., 100., 20.]],
        ),
        (
            "a spanner",
            "RAISED;COLUMNS{*column-span:all;writing-mode:vertical-rl}",
            &[[0., 0., 300.]],
        ),
    ]);
}

/// The block axis of a vertical box is its width.
#[test]
fn space_of_a_horizontal_box_in_a_set_width() {
    check_boxes(&[(
        "an inline-block",
        "position:absolute;height:100px;min-width:300px;writing-mode:vertical-rl\
         {*display:inline-block;writing-mode:horizontal-tbTENCHIPS}",
        &[[0., 200., 20.]],
    )]);
}

#[test]
fn columns_fill_a_set_height() {
    check_piles(&[
        (
            "without a spanner",
            "RAISED;COLUMNSBLOCKS",
            &[[0., 50., 200.]],
        ),
        (
            "with a spanner, before which the columns are balanced",
            "RAISED;COLUMNSBLOCKS{*column-span:all;height:20px}BLOCKS",
            &[
                [0., 50., 100.],
                [0., 50., 100.],
                [100., 100., 20.],
                [120., 50., 180.],
                [120., 50., 20.],
            ],
        ),
    ]);
}
