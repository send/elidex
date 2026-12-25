//! CSS Align 3 §§4.1, 5.1.3–4. Both coordinates are in source order.
use super::{build, get_layout, layout_tree, FontDatabase, VIEWPORT};

fn positions(source: &str, horizontal: bool) -> [f32; 2] {
    let (mut page, shown) = build(source);
    layout_tree(&mut page.dom, VIEWPORT, &FontDatabase::new());
    [shown[1], shown[2]].map(|node| {
        let p = get_layout(&page.dom, node).border_box().origin;
        if horizontal {
            p.x
        } else {
            p.y
        }
    })
}

#[test]
fn flex_main_positions() {
    let low = [0., 50.];
    let high = [200., 250.];
    let reverse_low = [50., 0.];
    let reverse_high = [250., 200.];
    for (direction, rtl, expected) in [
        ("row", false, [low, high, low, high, low, high]),
        (
            "row-reverse",
            false,
            [
                reverse_low,
                reverse_high,
                reverse_high,
                reverse_low,
                reverse_low,
                reverse_high,
            ],
        ),
        (
            "row",
            true,
            [
                reverse_high,
                reverse_low,
                reverse_high,
                reverse_low,
                reverse_low,
                reverse_high,
            ],
        ),
        ("column", false, [low, high, low, high, low, low]),
        (
            "column-reverse",
            false,
            [
                reverse_low,
                reverse_high,
                reverse_high,
                reverse_low,
                reverse_low,
                reverse_low,
            ],
        ),
    ] {
        let bidi = if rtl { "rtl" } else { "ltr" };
        for (keyword, want) in ["start", "end", "flow-start", "flow-end", "left", "right"]
            .into_iter()
            .zip(expected)
        {
            let source=format!("display:flex;width:300px;height:300px;direction:{bidi};flex-direction:{direction};justify-content:{keyword}{{width:50px;height:50px}}{{width:50px;height:50px}}");
            assert_eq!(
                positions(&source, direction.starts_with("row")),
                want,
                "{source}"
            );
        }
    }
}

#[test]
fn flex_lines_and_baseline_fallback() {
    for (keyword, normal, reverse) in [
        ("start", [0., 50.], [50., 0.]),
        ("end", [200., 250.], [250., 200.]),
        ("flow-start", [0., 50.], [250., 200.]),
        ("flow-end", [200., 250.], [50., 0.]),
        ("first baseline", [0., 50.], [50., 0.]),
        ("last baseline", [200., 250.], [250., 200.]),
    ] {
        for (wrap, want) in [("wrap", normal), ("wrap-reverse", reverse)] {
            let source=format!("display:flex;width:100px;height:300px;flex-wrap:{wrap};align-content:{keyword}{{width:100px;height:50px}}{{width:100px;height:50px}}");
            assert_eq!(positions(&source, false), want, "{source}");
        }
    }
}

#[test]
fn grid_rows_and_columns() {
    for (keyword, ltr, rtl) in [
        ("start", [0., 20.], [280., 230.]),
        ("flow-start", [0., 20.], [280., 230.]),
        ("end", [230., 250.], [50., 0.]),
        ("flow-end", [230., 250.], [50., 0.]),
        ("left", [0., 20.], [50., 0.]),
        ("right", [230., 250.], [280., 230.]),
    ] {
        for (direction, want) in [("ltr", ltr), ("rtl", rtl)] {
            let source=format!("G;direction:{direction};grid-template-columns:20px 50px;justify-content:{keyword}{{height:10px}}{{height:10px}}");
            assert_eq!(positions(&source, true), want, "{source}");
        }
        if !matches!(keyword, "left" | "right") {
            let source = format!(
                "G;height:300px;grid-template-rows:20px 50px;align-content:{keyword}{{}}{{}}"
            );
            assert_eq!(positions(&source, false), ltr, "{source}");
        }
    }
}

#[test]
fn safe_overflow_uses_flow_start() {
    for (keyword, want) in [
        ("safe end", [-10., -60.]),
        ("unsafe end", [-10., -60.]),
        ("safe start", [-10., -60.]),
        ("unsafe start", [50., 0.]),
    ] {
        let source = format!("display:flex;width:40px;flex-direction:row-reverse;justify-content:{keyword}{{width:50px;flex-shrink:0}}{{width:50px;flex-shrink:0}}");
        assert_eq!(positions(&source, true), want, "{source}");
    }
    for keyword in ["safe end", "first baseline", "last baseline"] {
        let source = format!("display:flex;width:100px;height:40px;flex-wrap:wrap-reverse;align-content:{keyword}{{width:100px;height:50px}}{{width:100px;height:50px}}");
        assert_eq!(positions(&source, false), [-10., -60.], "{source}");
    }
}

#[test]
fn vertical_columns_follow_physical_left_and_right() {
    for (mode, direction, left, right) in [
        ("vertical-lr", "column", [0., 50.], [200., 250.]),
        ("vertical-lr", "column-reverse", [50., 0.], [250., 200.]),
        ("vertical-rl", "column", [50., 0.], [250., 200.]),
        ("vertical-rl", "column-reverse", [0., 50.], [200., 250.]),
    ] {
        for (keyword, want) in [("left", left), ("right", right)] {
            let source = format!("display:flex;width:300px;height:300px;writing-mode:{mode};flex-direction:{direction};justify-content:{keyword}{{width:50px;height:50px}}{{width:50px;height:50px}}");
            assert_eq!(positions(&source, true), want, "{source}");
        }
    }
}

#[test]
fn overflowing_grid_tracks() {
    for (keyword, forward, backward) in [
        ("center", [-30., 20.], [20., -30.]),
        ("end", [-60., -10.], [50., 0.]),
        ("safe center", [0., 50.], [-10., -60.]),
        ("safe end", [0., 50.], [-10., -60.]),
    ] {
        for (dir, columns) in [("ltr", forward), ("rtl", backward)] {
            let grid = format!("display:grid;width:40px;height:40px;direction:{dir}");
            let source =
                format!("{grid};grid-template-columns:50px 50px;justify-content:{keyword}{{}}{{}}");
            assert_eq!(positions(&source, true), columns, "{source}");
            let source =
                format!("{grid};grid-template-rows:50px 50px;align-content:{keyword}{{}}{{}}");
            assert_eq!(positions(&source, false), forward, "{source}");
        }
    }
}
