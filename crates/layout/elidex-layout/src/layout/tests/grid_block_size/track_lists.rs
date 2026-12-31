//! Which tracks a grid has, and what a subgrid gives to them.

use super::check;

#[test]
fn an_auto_fit_list_and_fixed_lists() {
    check(
        "
        = auto-fit
        G;grid-template-columns:repeat(auto-fit,minmax(100px,1fr)){10}
        0 0 300 10 | 0 0 300 10
        = auto-fit, an empty track between two items: #11-grid-collapsed-track-drops-both-gutters
        G;grid-template-columns:repeat(auto-fit,50px);column-gap:10px{grid-column:1{~height:10px}}{grid-column:3{~height:10px}}
        0 0 300 10 | 0 0 50 10 | 50 0 50 10
        = E1
        G;height:300px;grid-template-rows:auto 1fr auto{20}{100}{30}
        0 0 300 300 | 0 0 300 20 | 0 20 300 250 | 0 270 300 30
        = E2
        G;grid-template-rows:20px 30px{10}{10}
        0 0 300 50 | 0 0 300 20 | 0 20 300 30
        = E3
        G;{20}{50}
        0 0 300 70 | 0 0 300 20 | 0 20 300 50
        = two auto rows higher than the grid
        G;height:100px{80}{80}
        0 0 300 100 | 0 0 300 80 | 0 80 300 80
        ",
    );
}

/// CSS Grid 2 §9: neither a stated size nor a limit counts on a subgridded axis. In a document
/// these pages have an `auto` track (#11-css-property-handler-dual-implementation).
/// With padding, §12.8 gives the first column 10 + (300 - 10 - 50) / 2 = 130.
#[test]
fn subgrids() {
    check(
        "
        = padding
        G;grid-template-rows:auto auto{SUBROWS;padding:5px 0{~height:20px}}
        0 0 300 30 | 0 0 300 30
        = padding, the second row first in the document
        G;grid-template-rows:auto auto{SUBROWS;grid-row:2;padding:5px 0{~height:20px}}{grid-row:1{~height:10px}}
        0 0 300 40 | 0 10 300 30 | 0 0 300 10
        = padding on the columns
        G;grid-template-columns:auto auto{display:grid;grid-template-columns:subgrid;width:80px;padding:0 5px{~height:10px}}{width:50px;height:10px}
        0 0 300 10 | 0 0 130 10 | 130 0 50 10
        = min-height
        G;{SUBROWS;min-height:100px{~height:20px}}
        0 0 300 20 | 0 0 300 20
        = height
        G;{SUBROWS;height:50px{~height:20px}}
        0 0 300 20 | 0 0 300 20
        = height, on the columns of a vertical subgrid
        G;{display:grid;grid-template-columns:subgrid;writing-mode:vertical-rl;height:50px{~width:10px;height:20px}}
        0 0 300 20 | 0 0 300 20
        = width, on the rows of a vertical subgrid
        G;grid-template-columns:auto auto{SUBROWS;writing-mode:vertical-rl;width:80px{~width:20px;height:10px}}{width:50px;height:10px}
        0 0 300 10 | 0 0 135 10 | 135 0 50 10
        = no parent grid
        G;grid-template-rows:subgrid;min-height:100px{20}
        0 0 300 100 | 0 0 300 100
        ",
    );
}

#[test]
fn implicit_sizes_repeat_in_source_order() {
    for (flow, axis, horizontal) in [("column", "columns", true), ("row", "rows", false)] {
        for (pattern, offsets) in [
            ("10px 20px", [0., 10., 30., 40., 60.]),
            ("minmax(100px, auto)", [0., 100., 200., 300., 400.]),
            ("minmax(30px, auto) 15px", [0., 30., 45., 75., 90.]),
        ] {
            let source = format!(
                "G;justify-content:start;grid-auto-flow:{flow};grid-auto-{axis}:{pattern}{}",
                "{width:5px;height:5px}".repeat(5)
            );
            let (mut page, shown) = super::build(&source);
            super::layout_tree(&mut page.dom, super::VIEWPORT, &super::FontDatabase::new());
            assert_eq!(shown.len(), 6);
            for (&item, want) in shown[1..].iter().zip(offsets) {
                let point = super::get_layout(&page.dom, item).border_box().origin;
                assert_eq!(if horizontal { point.x } else { point.y }, want, "{source}");
            }
        }
    }
}

#[test]
fn fit_content_caps_reach_both_track_axes() {
    use elidex_plugin::{ComputedStyle, Dimension, TrackSize};
    for (input, limit) in [
        ("50px", Dimension::Length(50.)),
        ("25%", Dimension::Percentage(25.)),
    ] {
        let track = format!("fit-content({input})");
        for (css, rows, implicit) in [
            (format!("grid-template-rows:{track}"), true, false),
            (format!("grid-template-columns:{track}"), false, false),
            (format!("grid:auto-flow {track} / 1fr"), true, true),
            (format!("grid:1fr / auto-flow {track}"), false, true),
        ] {
            let (page, shown) = super::build(&format!("G;height:200px;{css}{{}}"));
            let style = page.dom.world().get::<&ComputedStyle>(shown[0]).unwrap();
            // The list is explicit: no size is read.
            let space = elidex_plugin::TrackRepeat::Once;
            let sizes = match (rows, implicit) {
                (true, true) => style.grid_auto_rows.clone(),
                (false, true) => style.grid_auto_columns.clone(),
                (true, false) => style.grid_template_rows.expand(space, 0.),
                (false, false) => style.grid_template_columns.expand(space, 0.),
            };
            assert_eq!(sizes, vec![TrackSize::FitContent(limit.clone())], "{css}");
        }
    }
}

#[test]
fn a_percentage_cap_needs_a_definite_axis() {
    // CSS Grid 2 §7.2.1: the intrinsic width includes the entire 70px
    // max-content contribution plus the empty second column.
    let page="~position:relative;width:300px{display:inline-grid;grid-template-columns:fit-content(50%) 20px{{~text:AAA AAA}}}";
    let actual = super::boxes(page);
    assert_eq!(actual.split_whitespace().nth(2), Some("90"), "{actual}");
    let rows = super::boxes("G;grid-template-rows:fit-content(50%) 20px{70}{}");
    assert_eq!(rows.split_whitespace().nth(3), Some("90"), "{rows}");
}

#[test]
fn named_grid_lines_place_items_through_the_cascade() {
    for (css, placement, x, width) in [
        (
            "grid-template-columns:[a] 100px [b] 1fr [c]",
            "a / b",
            0,
            100,
        ),
        ("grid:auto / [a] 100px [b] 1fr [c]", "b / c", 100, 200),
        (
            "grid-template:auto / [a] 100px [b] 1fr [c]",
            "a / b",
            0,
            100,
        ),
        (
            "grid-template-columns:repeat(2, [a] 100px [b])",
            "a 2 / b 2",
            100,
            100,
        ),
        (
            "grid-template-columns:repeat(2, [a] 100px [b])",
            "1 / span a",
            0,
            100,
        ),
        (
            "grid-template-columns:[a] repeat(auto-fill,100px) [b]",
            "a / b",
            0,
            300,
        ),
        (
            "grid-template-columns:[a] repeat(auto-fill,[x] 100px [y]) [b]",
            "x 2 / y 2",
            100,
            100,
        ),
        (
            "grid-template-columns:repeat(auto-fit,[x] 100px [y])",
            "x / y",
            0,
            100,
        ),
        (
            "grid-template-columns:[a] 100px [b] 1fr [c];grid-template-areas:'one two'",
            "b / two-end",
            100,
            200,
        ),
        ("grid-template-columns:100px 1fr", "2 / 3", 100, 200),
    ] {
        let page = format!("G;{css}{{grid-column:{placement};height:10px}}");
        assert_eq!(
            super::boxes(&page),
            format!("0 0 300 10 | {x} 0 {width} 10"),
            "{page}"
        );
    }
}

#[test]
fn area_edges_and_adjacent_row_names() {
    check("
        = main
        G;grid-template-columns:[full-start] 20px [main-start] 1fr [main-end] 20px [full-end]{grid-column:main;height:10px}
        0 0 300 10 | 20 0 260 10
        = full
        G;grid-template-columns:[full-start] 20px [main-start] 1fr [main-end] 20px [full-end]{grid-column:full;height:10px}
        0 0 300 10 | 0 0 300 10
        = prefer area edge to bare column name
        G;grid-template-columns:[main] 50px [main-start] 100px [main-end]{grid-column-start:main;height:10px}
        0 0 300 10 | 50 0 100 10
        = prefer area edge to bare row name
        G;grid-template-rows:[main] 50px [main-start] 100px [main-end]{grid-row:main}
        0 0 300 150 | 0 50 300 100
        = adjacent names meet at the second row
        G;grid-template:[a] 'x' 20px [b] [c] 'y' 40px [d] / 300px{grid-row:a / b}{grid-row:c / d}
        0 0 300 60 | 0 0 300 20 | 0 20 300 40
        = known deviation #11-grid-missing-line-names uses auto for an absent line
        G;grid-template-columns:[a] 50px 100px{grid-column-start:a 5;height:10px}
        0 0 300 10 | 0 0 50 10
    ");
}

#[test]
fn grid_names_count_each_physical_line_once() {
    check("
        = repeated name on an integer repeat boundary
        G;grid-template-columns:repeat(3,[x] 100px [x]){grid-column-start:x 3;height:10px}
        0 0 300 10 | 200 0 100 10
        = repeated name on an automatic repeat boundary
        G;grid-template-columns:repeat(auto-fill,[x] 100px [x]){grid-column-start:x 3;height:10px}
        0 0 300 10 | 200 0 100 10
        = an area contributes an earlier line than an explicit name
        G;grid-template-columns:100px [x-start] 200px;grid-template-areas:'x y'{grid-column-start:x-start 2;height:10px}
        0 0 300 10 | 100 0 200 10
    ");
}

#[test]
fn auto_fill_with_percentage_calc() {
    check(
        "
        = two columns and a gap
        G;grid-template-columns:repeat(auto-fill,calc(50% - 10px));column-gap:20px{10}{10}
        0 0 300 10 | 0 0 140 10 | 160 0 140 10
        = fixed prefix
        G;grid-template-columns:calc(50% - 10px) repeat(auto-fill,100px){10}{10}
        0 0 300 10 | 0 0 140 10 | 140 0 100 10
    ",
    );
}

#[test]
fn calculated_tracks_use_their_axis() {
    check(
        "
        = fixed sidebar
        G;grid-template-columns:calc(100% - 100px) 100px{10}{10}
        0 0 300 10 | 0 0 200 10 | 200 0 100 10
        = minimum wins over the remaining space
        G;grid-template-columns:minmax(calc(10% + 5px),1fr) 280px{10}{10}
        0 0 300 10 | 0 0 35 10 | 35 0 280 10
        = auto height uses content, and the row is a part of it
        G;grid-template-rows:calc(50% + 5px){40}
        0 0 300 40 | 0 0 300 25
        = negative result clamps to zero
        G;grid-template-columns:calc(10% - 50px) 100px{10}{10}
        0 0 300 10 | 0 0 0 10 | 0 0 100 10
        = a cap on a two-word contribution
        G;grid-template-columns:fit-content(calc(20% - 10px)) 20px{{~text:AAA AAA}}
        0 0 300 40 | 0 0 50 40
        = implicit column and row
        G;height:100px;grid-auto-columns:calc(50% + 10px);grid-auto-rows:calc(50% - 10px){}
        0 0 300 100 | 0 0 160 40
    ",
    );
}

/// CSS Grid 2 §7.2.1: a percentage row is `auto` for the size of the grid, 40px here, and then
/// 25% of that. Its minimum is not `auto`, so the automatic minimum size of the item is 0 (§6.6):
/// an `auto` height is stretched to the row, and the content overflows it.
#[test]
fn a_percentage_row_can_be_smaller_than_its_content() {
    check(
        "
        = an item with an auto height
        G;grid-template-rows:25% 20px{{height:20px}}{20}
        0 0 300 40 | 0 0 300 10 | 0 0 300 20 | 0 10 300 20
        = an item with a stated height
        G;grid-template-rows:25% 20px{height:20px}{20}
        0 0 300 40 | 0 0 300 20 | 0 10 300 20
    ",
    );
}

#[test]
fn indefinite_minmax_row_handles_mixed_and_plain_percentages_alike() {
    let row = |min: &str| super::boxes(&format!("G;grid-template-rows:minmax({min},20px){{10}}"));
    assert_eq!(row("calc(10% + 5px)"), row("10%"));
    let cap = |max: &str| {
        super::boxes(&format!(
            "G;grid-template-rows:minmax(auto,{max}){{min-height:0;height:40px}}"
        ))
    };
    assert_eq!(cap("calc(50% - 5px)"), cap("50%"));
}
