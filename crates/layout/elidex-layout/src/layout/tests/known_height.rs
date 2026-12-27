//! Boxes whose height is known and not definite: percentages of their children do not resolve
//! against it, but the content is laid out in it.
//!
//! A page is `css{child}{child}`, with [`SHORT`] for what pages share. An element that starts
//! with `*` is shown, `T` is a block with one line of text, 20px high, and an element that
//! starts with `SPAN2;` has `rowspan="2"`. One that starts with `IMAGE;` is an image, 60px by 40px.

use super::column_flex_cross::{Page, VIEWPORT};
use super::*;
use std::fmt::Write as _;

const SHORT: [(&str, &str); 17] = [
    // An item whose height, 300px, comes from the flexing of a column with a minimum height.
    (
        "GROWN;",
        "display:flex;flex-direction:column;min-height:300px{flex:1 0 auto;width:100px;",
    ),
    ("COLUMN;", "display:flex;flex-direction:column;"),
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
    let (is_image, css) = css
        .strip_prefix("IMAGE;")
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
    if is_image {
        let image = elidex_ecs::ImageData {
            width: 60,
            height: 40,
            pixels: vec![0; 9600].into(),
        };
        page.dom.world_mut().insert_one(node, image).unwrap();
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

/// CSS Flexbox 1 §9.8: the height of a column's item is definite if the height of the column is
/// (item 1) or if the item's flex basis is (item 2). If not, a percentage of it is `auto`.
#[test]
fn percentage_in_a_content_sized_column_item() {
    check_boxes(&[
        (
            "the height of the content",
            "COLUMN;width:100px{{*height:50%{T}}}",
            &[[0., 100., 20.]],
        ),
        (
            "a column with a height",
            "COLUMN;width:100px;height:100px{{*height:50%{T}}}",
            &[[0., 100., 10.]],
        ),
        (
            "a flex basis",
            "COLUMN;width:100px{flex:0 0 60px{*height:50%{T}}}",
            &[[0., 100., 30.]],
        ),
        (
            "a flex basis that shrinks to the content",
            "COLUMN;width:100px{*flex-basis:40px{*height:50%{T}}}",
            &[[0., 100., 20.], [0., 100., 10.]],
        ),
        (
            "a stated height",
            "COLUMN;width:100px{height:40px{*height:25%{T}}}",
            &[[0., 100., 10.]],
        ),
        (
            "a vertical item, whose height is its inline size",
            "COLUMN;width:100px{writing-mode:vertical-rl;min-height:20px;max-height:20px\
             {*height:50%;width:20px}}",
            &[[0., 20., 10.]],
        ),
        (
            "an item stretched in a row",
            "display:flex;width:100px{width:100px{*height:50%{T}}}",
            &[[0., 100., 10.]],
        ),
    ]);
}

/// CSS Grid 2 §12.1 step 1: while the columns are measured, an item has the height of its rows if
/// each has a definite maximum. The chips of the vertical item stand in lines of that height, and
/// the column is as wide as the lines.
#[test]
fn columns_of_a_grid_with_fixed_rows() {
    // The height around the grid, its rows, the rows of the item, and the item.
    let cases = [
        ("RAISED;", "20px", "auto", [0., 100., 20.]),
        ("RAISED;", "minmax(10px,20px)", "auto", [0., 100., 20.]),
        (
            "RAISED;",
            "20px 20px;row-gap:10px",
            "span 2",
            [0., 60., 50.],
        ),
        ("RAISED;", "20px;height:300px", "auto", [0., 100., 20.]),
        ("RAISED;", "10%;height:200px", "auto", [0., 100., 20.]),
        // Nothing gives this grid a height.
        ("", "20px", "auto", [0., 100., 20.]),
        // A row without a maximum.
        ("RAISED;", "auto", "auto", [0., 20., 100.]),
    ];
    let pages = cases.map(|(around, rows, span, _)| {
        format!(
            "{around}{{display:grid;grid-template-columns:auto 10px;justify-content:start;\
             align-content:start;grid-template-rows:{rows}\
             {{*writing-mode:vertical-rl;grid-row:{span}FIVECHIPS}}{{}}}}"
        )
    });
    let checks: Vec<_> = pages
        .iter()
        .zip(&cases)
        .map(|(page, case)| (case.1, page.as_str(), std::slice::from_ref(&case.3)))
        .collect();
    check_boxes(&checks);
}

/// CSS Sizing 4 §4.3. Until aspect-ratio is supported, the content
/// determines the height up to the maximum (#11-aspect-ratio-automatic-minimum).
#[test]
fn an_overflowing_block_keeps_its_maximum_height() {
    check_boxes(&[(
        "automatic minimum with a preferred ratio",
        "*width:100px;aspect-ratio:1;max-height:120px{*height:150px}",
        &[[0., 100., 120.], [0., 100., 150.]],
    )]);
}

/// The automatic minimum of the first item, 80px, keeps its `1fr` row from 50px (CSS Grid 2 §6.6).
/// An explicit zero lets the two flexible rows share the height equally.
#[test]
fn flexible_rows_of_a_grid_in_a_column_with_a_maximum() {
    let [unstated, zero] = ["", "min-height:0"].map(|item| {
        format!(
            "COLUMN;width:100px{{display:grid;grid-template-rows:1fr 1fr;min-height:0;\
             max-height:100px{{*{item}{{height:80px}}}}{{*}}}}"
        )
    });
    let rows: &[_] = &[[0., 100., 80.], [80., 100., 20.]];
    check_boxes(&[
        ("no stated minimum", unstated.as_str(), rows),
        (
            "a minimum of zero",
            zero.as_str(),
            &[[0., 100., 50.], [50., 100., 50.]],
        ),
    ]);
}

/// A maximum makes the height of a column no definite one (CSS Flexbox 1 §9.8 item 1), so the
/// scroll container is as high as its content. An automatic minimum keeps the item as high as that
/// (§4.5). With a minimum of zero it shrinks, and the box overflows it.
#[test]
fn percentage_below_a_maximum_of_the_column() {
    const BOX: &str = "{*height:100%;overflow:auto{height:500px}}}";
    let [automatic, zero, unstated] = ["min-height:auto", "min-height:0", ""]
        .map(|item| format!("*COLUMN;width:100px;max-height:300px{{*{item}{BOX}"));
    let shrunk: &[[f32; 3]] = &[[0., 100., 300.], [0., 100., 300.], [0., 100., 500.]];
    check_boxes(&[
        (
            "an automatic minimum",
            automatic.as_str(),
            &[[0., 100., 300.], [0., 100., 500.], [0., 100., 500.]],
        ),
        ("a minimum of zero", zero.as_str(), shrunk),
        (
            "no stated minimum",
            unstated.as_str(),
            &[[0., 100., 300.], [0., 100., 500.], [0., 100., 500.]],
        ),
    ]);
}

/// The item is a container itself: its height is no reference for its own items either.
#[test]
fn percentage_in_a_nested_column() {
    check_boxes(&[
        (
            "the height of the content",
            "COLUMN;width:100px{COLUMN;{{*height:50%{T}}}}",
            &[[0., 100., 20.]],
        ),
        (
            "an outer column with a height",
            "COLUMN;width:100px;height:100px{COLUMN;{{*height:50%{T}}}}",
            &[[0., 100., 10.]],
        ),
    ]);
}

/// CSS Gaps 1 §2.3: a cyclic percentage is zero in a flex container.
#[test]
fn cyclic_row_gap_is_zero() {
    check_boxes(&[
        (
            "a grown item of a column without a height",
            "GROWN;COLUMN;row-gap:10%{*T}{*T}",
            &[[0., 100., 20.], [20., 100., 20.]],
        ),
        (
            "a grown item of a column with a height",
            "COLUMN;height:300px{flex:1 0 auto;width:100px;COLUMN;row-gap:10%{*T}{*T}}",
            &[[0., 100., 20.], [50., 100., 20.]],
        ),
    ]);
}

/// CSS 2 §10.5: the percentage of an absolutely positioned box is that of the padding box, whose
/// height is always known.
#[test]
fn percentage_of_a_positioned_box_in_a_column_item() {
    check_boxes(&[(
        "the height of the content",
        "COLUMN;width:100px{position:relative{T}\
         {*position:absolute;top:0;width:10px;height:50%}}",
        &[[0., 10., 10.]],
    )]);
}

/// An `auto` height gives an image its natural size.
#[test]
fn percentage_height_of_an_image_in_a_column_item() {
    let natural: &[_] = &[[0., 60., 40.]];
    check_boxes(&[
        (
            "in a block",
            "COLUMN;width:100px{{*IMAGE;height:50%}}",
            natural,
        ),
        (
            "in a row",
            "COLUMN;width:100px{display:flex{*IMAGE;flex:none;height:50%}}",
            natural,
        ),
        (
            "stretched in a row, whose line is 80px high",
            "COLUMN;width:100px{display:flex{*IMAGE;flex:none;width:60px}{width:10px;height:80px}}",
            &[[0., 60., 80.]],
        ),
        (
            "in a column with a height",
            "COLUMN;width:100px;height:100px{{*IMAGE;height:50%}}",
            &[[0., 30., 20.]],
        ),
    ]);
}

/// The columns of a grid are measured in a height that a parent set, and not in the height of
/// the content.
#[test]
fn columns_of_a_grid_in_a_block() {
    const GRID: &str = "{*display:grid;grid-template-columns:auto;justify-content:start\
                        {*writing-mode:vertical-rlFIVECHIPS}}";
    let [grown, centred] = ["GROWN;", "CENTRE{width:100px"].map(|block| format!("{block}{GRID}"));
    check_boxes(&[
        (
            "a grown item of a column",
            grown.as_str(),
            &[[0., 100., 100.], [0., 20., 100.]],
        ),
        (
            "an item of a centre row",
            centred.as_str(),
            &[[0., 100., 100.], [0., 100., 100.]],
        ),
    ]);
}

#[test]
fn a_column_item_can_shrink_below_its_stated_height() {
    check_boxes(&[
        (
            "grid",
            "COLUMN;height:30px;width:100px{*display:grid;height:100px;grid-template-rows:20px{20}}",
            &[[0., 100., 30.]],
        ),
        (
            "table",
            "COLUMN;height:30px;width:100px{*TABLE;height:100px{TR;{TD;height:20px}}}",
            &[[0., 100., 30.]],
        ),
        (
            "image with a stated width",
            "COLUMN;height:30px;width:100px{*IMAGE;width:30px;height:100px}",
            &[[0., 30., 30.]],
        ),
        (
            "image without a stated width",
            "COLUMN;height:30px;width:100px{*IMAGE;height:100px}",
            &[[0., 100., 40.]],
        ),
    ]);
}
