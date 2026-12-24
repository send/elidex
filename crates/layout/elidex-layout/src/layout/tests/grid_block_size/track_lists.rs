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
        0 0 300 10 | 0 0 170 10 | 170 0 50 10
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
            let sizes = match (rows, implicit) {
                (true, true) => style.grid_auto_rows.clone(),
                (false, true) => style.grid_auto_columns.clone(),
                (true, false) => style.grid_template_rows.expand(200., 0.),
                (false, false) => style.grid_template_columns.expand(300., 0.),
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
