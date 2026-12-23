//! The used cross size of a row with an `auto` height (CSS Flexbox 1 §9.4 step 2, §9.6
//! step 3): the lines and the gaps between them, limited by the container's own minimum and
//! maximum. A limit that applies is the height for a second pass (CSS 2 §10.7), so lines
//! stretch into a minimum height. Alignment uses that size.

use super::column_flex_cross::Page;
use super::column_flex_main::{check as check_containers, y_and_height, Case};
use super::*;

#[track_caller]
fn check(cases: &[Case<'_>]) {
    let rows: Vec<_> = cases
        .iter()
        .map(|case| format!("flex-direction:row;{}", case.0))
        .collect();
    let cases: Vec<Case<'_>> = rows
        .iter()
        .zip(cases)
        .map(|(css, case)| (css.as_str(), case.1, case.2, case.3))
        .collect();
    check_containers(&cases);
}

const A: &str = "width:100px;height:60px";
const B: &str = "width:100px;height:40px";
/// Has the height of its line if it is stretched.
const AUTO: &str = "width:100px";

#[test]
fn a_single_line_is_limited_by_the_minimum_height() {
    check(&[
        // (300 - 60) / 2 and (300 - 40) / 2.
        (
            "min-height:300px;align-items:center",
            &[A, B],
            300.,
            &[[120., 60.], [130., 40.]],
        ),
        (
            "min-height:300px;align-items:flex-end",
            &[A, B],
            300.,
            &[[240., 60.], [260., 40.]],
        ),
        (
            "min-height:300px;align-items:flex-start",
            &[A, B],
            300.,
            &[[0., 60.], [0., 40.]],
        ),
        // The baseline of an empty item is its bottom edge: 60 and 40.
        (
            "min-height:300px;align-items:baseline",
            &[A, B],
            300.,
            &[[0., 60.], [20., 40.]],
        ),
        (
            "min-height:300px",
            &[A, AUTO, "width:100px;max-height:100px"],
            300.,
            &[[0., 60.], [0., 300.], [0., 100.]],
        ),
        (
            "min-height:300px",
            &["width:100px;height:60px;margin:auto 0"],
            300.,
            &[[120., 60.]],
        ),
        (
            "min-height:100vh;align-items:center",
            &[A, B],
            768.,
            &[[354., 60.], [364., 40.]],
        ),
        // The content is larger than the minimum.
        (
            "min-height:20px;align-items:center",
            &[A, B],
            60.,
            &[[0., 60.], [10., 40.]],
        ),
        (
            "min-height:300px;max-height:100px;align-items:center",
            &[A],
            300.,
            &[[120., 60.]],
        ),
        // A percentage of an indefinite height is no limit.
        (
            "min-height:50%;align-items:center",
            &[A, B],
            60.,
            &[[0., 60.], [10., 40.]],
        ),
        ("min-height:300px", &[], 300., &[]),
        ("align-items:center", &[A, B], 60., &[[0., 60.], [10., 40.]]),
    ]);
}

#[test]
fn a_single_line_is_limited_by_the_maximum_height() {
    check(&[
        // Items larger than the line overflow it on both sides or on one.
        (
            "max-height:50px;align-items:center",
            &[A, B],
            50.,
            &[[-5., 60.], [5., 40.]],
        ),
        (
            "max-height:50px;align-items:flex-end",
            &[A, B],
            50.,
            &[[-10., 60.], [10., 40.]],
        ),
        (
            "max-height:50px",
            &["width:100px>height:80px", B],
            50.,
            &[[0., 50.], [0., 40.]],
        ),
    ]);
}

#[test]
fn limits_of_a_row_follow_box_sizing() {
    let edges = "padding:20px 0;border:5px solid;align-items:center;min-height:300px";
    check(&[
        (edges, &[A], 300., &[[120., 60.]]),
        // 300 - 40 - 10.
        (
            &format!("{edges};box-sizing:border-box"),
            &[A],
            250.,
            &[[95., 60.]],
        ),
    ]);
}

/// Lines of 60 and 50: 190 are free in 300.
#[test]
fn several_lines_are_distributed_in_the_limited_height() {
    let items: &[&str] = &[A, B, "width:100px;height:50px"];
    for (align, first, second) in [
        ("flex-start", 0., 60.),
        ("center", 95., 155.),
        ("flex-end", 190., 250.),
        ("space-between", 0., 250.),
        ("space-around", 47.5, 202.5),
        ("space-evenly", 190. / 3., 60. + 380. / 3.),
        // Lines of 155 and 145.
        ("stretch", 0., 155.),
    ] {
        let css = format!(
            "flex-wrap:wrap;width:200px;align-items:flex-start;min-height:300px;align-content:{align}"
        );
        check(&[(
            &css,
            items,
            300.,
            &[[first, 60.], [first, 40.], [second, 50.]],
        )]);
    }
    let wrap = "flex-wrap:wrap;width:200px;align-items:flex-start;align-content:flex-start";
    check(&[
        (
            &format!("{wrap};max-height:100px"),
            items,
            100.,
            &[[0., 60.], [0., 40.], [60., 50.]],
        ),
        (
            &format!("{wrap};row-gap:10px"),
            items,
            120.,
            &[[0., 60.], [0., 40.], [70., 50.]],
        ),
        // An auto height has no free space, also with a gap.
        (
            &format!("{wrap};row-gap:10px;align-content:center"),
            items,
            120.,
            &[[0., 60.], [0., 40.], [70., 50.]],
        ),
        (
            &format!("{wrap};row-gap:10px;align-content:flex-end"),
            items,
            120.,
            &[[0., 60.], [0., 40.], [70., 50.]],
        ),
        // 300 - 120 = 180 free.
        (
            &format!("{wrap};row-gap:10px;min-height:300px;align-content:center"),
            items,
            300.,
            &[[90., 60.], [90., 40.], [160., 50.]],
        ),
        // The limit does not shrink the lines, and stretched items keep the size of their line.
        (
            "flex-wrap:wrap;width:200px;max-height:80px",
            &[A, AUTO, "width:100px;height:50px", AUTO],
            80.,
            &[[0., 60.], [0., 60.], [60., 50.], [60., 50.]],
        ),
        // Lines of 60 and 50 and 190 more, for stretched items as well.
        (
            "flex-wrap:wrap;width:200px;min-height:300px",
            &[A, AUTO, "width:100px;height:50px", AUTO],
            300.,
            &[[0., 60.], [0., 155.], [155., 50.], [155., 145.]],
        ),
        // One line of a multi-line container takes the free space by `align-content`.
        (
            "flex-wrap:wrap;min-height:300px;align-items:flex-start;align-content:center",
            &[A],
            300.,
            &[[120., 60.]],
        ),
        (
            "flex-wrap:wrap;min-height:300px;align-items:center",
            &[A],
            300.,
            &[[120., 60.]],
        ),
    ]);
}

/// Lines of 60 and 50 in 80: -30 are free (§8.4). `center` overflows on both sides and `flex-end`
/// at the start; the other values fall back to the start (CSS Box Alignment 3 §4.3 for
/// `space-evenly`).
#[test]
fn lines_larger_than_the_container_overflow_it() {
    let items: &[&str] = &[A, B, "width:100px;height:50px"];
    for limit in ["height", "max-height"] {
        for (align, first) in [
            ("flex-start", 0.),
            ("center", -15.),
            ("flex-end", -30.),
            ("safe center", 0.),
            ("space-between", 0.),
            ("space-around", 0.),
            ("space-evenly", 0.),
            ("stretch", 0.),
        ] {
            let css = format!(
                "flex-wrap:wrap;width:200px;align-items:flex-start;{limit}:80px;align-content:{align}"
            );
            let want = [[first, 60.], [first, 40.], [first + 60., 50.]];
            check(&[(&css, items, 80., &want)]);
        }
        // The first line is at the bottom: 80 + 15 - 60.
        let css = format!("flex-wrap:wrap-reverse;width:200px;{limit}:80px;align-content:center");
        let want = [[35., 60.], [35., 60.], [-15., 50.]];
        check(&[(&css, &[A, A, "width:100px;height:50px"], 80., &want)]);
    }
}

/// Items of 60 and 40 in 80: -20 are free (§8.2). The same rules on the main axis.
#[test]
fn items_larger_than_the_container_overflow_it() {
    let items: &[&str] = &["height:60px;flex:none", "height:40px;flex:none"];
    for (justify, first) in [
        ("flex-start", 0.),
        ("center", -10.),
        ("flex-end", -20.),
        ("safe center", 0.),
        ("space-between", 0.),
        ("space-around", 0.),
        ("space-evenly", 0.),
    ] {
        let css = format!("height:80px;justify-content:{justify}");
        let want = [[first, 60.], [first + 60., 40.]];
        check_containers(&[(&css, items, 80., &want)]);
    }
    let reversed = "flex-direction:column-reverse;height:80px;justify-content";
    check_containers(&[
        // The first item is at the bottom: 80 + 10 - 60.
        (
            &format!("{reversed}:center"),
            items,
            80.,
            &[[30., 60.], [-10., 40.]],
        ),
        (
            &format!("{reversed}:space-between"),
            items,
            80.,
            &[[20., 60.], [-20., 40.]],
        ),
        // Auto margins take no negative space (§8.1), and the items overflow at the end.
        (
            "height:80px;justify-content:center",
            &[
                "height:60px;flex:none;margin:auto 0",
                "height:40px;flex:none",
            ],
            80.,
            &[[0., 60.], [60., 40.]],
        ),
    ]);
}

/// The first line is at the bottom.
#[test]
fn reversed_lines_start_at_the_end_of_the_used_height() {
    let items: &[&str] = &[A, A, "width:100px;height:50px"];
    let wrap = "flex-wrap:wrap-reverse;width:200px;align-content:flex-start";
    check(&[
        (wrap, items, 110., &[[50., 60.], [50., 60.], [0., 50.]]),
        (
            &format!("{wrap};row-gap:10px"),
            items,
            120.,
            &[[60., 60.], [60., 60.], [0., 50.]],
        ),
        (
            &format!("{wrap};min-height:300px"),
            items,
            300.,
            &[[240., 60.], [240., 60.], [190., 50.]],
        ),
        (
            &format!("{wrap};max-height:100px"),
            items,
            100.,
            &[[40., 60.], [40., 60.], [-10., 50.]],
        ),
    ]);
}

/// The lines of a row in a vertical writing mode are next to each other: 20 and 30 wide with a
/// gap of 10, so an auto width is 60 and has no free space. The width of the container's own
/// box is still that of the page (`#11-vertical-flex-auto-block-size`), so only the items are
/// tested.
#[test]
fn an_auto_width_has_the_gaps_between_vertical_lines() {
    for (css, want) in [
        ("flex-wrap:wrap;align-content:flex-start", [0., 30.]),
        ("flex-wrap:wrap;align-content:center", [0., 30.]),
        ("flex-wrap:wrap;align-content:flex-end", [0., 30.]),
        // The first line is on the right.
        ("flex-wrap:wrap-reverse;align-content:flex-start", [40., 0.]),
        ("flex-wrap:wrap-reverse;align-content:center", [40., 0.]),
    ] {
        let mut page = Page::new();
        let row = page.column(
            page.body,
            &format!("writing-mode:vertical-lr;flex-direction:row;height:100px;row-gap:10px;{css}"),
        );
        let items =
            ["width:20px;height:60px", "width:30px;height:60px"].map(|size| page.add(row, size));
        page.layout();
        let left = get_layout(&page.dom, row).content.origin.x;
        let got = items.map(|item| get_layout(&page.dom, item).content.origin.x - left);
        assert_eq!(got, want, "{css}");
    }
}

/// The limited height is no reference for the percentages of the items, but a stretched item
/// has a definite height for its children (§9.8 item 4).
#[test]
fn percentages_in_a_row_with_a_minimum_height() {
    let mut page = Page::new();
    let row = page.column(page.body, "flex-direction:row;min-height:300px");
    let half = page.add(row, "width:100px;height:50%");
    let stretched = page.add(row, AUTO);
    let child = page.add(stretched, "height:50%");
    page.layout();
    let got = [half, stretched, child].map(|node| get_layout(&page.dom, node).content.size.height);
    assert_eq!(got, [0., 300., 150.]);
}

/// Every container is a row with an item in its middle.
#[test]
fn a_limited_row_in_other_containers() {
    for (outer, inner, want) in [
        // The stretched inner row has the height of the outer line.
        ("display:flex;min-height:300px", "", [0., 300., 120.]),
        // The outer line is 60 high without the limit of the inner row, 200 with it.
        ("display:flex", "min-height:200px", [0., 200., 70.]),
        (
            "display:flex;min-height:300px;align-items:center",
            "min-height:200px",
            [50., 200., 120.],
        ),
        ("display:block", "min-height:200px", [0., 200., 70.]),
        (
            "display:block",
            "display:inline-flex;min-height:200px",
            [0., 200., 70.],
        ),
        ("display:grid", "min-height:200px", [0., 200., 70.]),
        (
            "display:block;position:relative",
            "position:absolute;top:0;min-height:200px",
            [0., 200., 70.],
        ),
        (
            "display:block",
            "float:left;min-height:200px",
            [0., 200., 70.],
        ),
    ] {
        let mut page = Page::new();
        let outer_node = page.add(page.body, outer);
        let row = page.add(
            outer_node,
            &format!("display:flex;align-items:center;{inner}"),
        );
        let item = page.add(row, A);
        page.layout();
        let [y, height] = y_and_height(&page, row, outer_node);
        let item_y = y_and_height(&page, item, outer_node)[0];
        assert_eq!([y, height, item_y], want, "{outer} | {inner}");
    }
}

/// Pages with a content area of 100px: the lines are 60 high, so each has its own page.
#[test]
fn the_lines_of_a_limited_row_go_on_to_the_next_page() {
    let mut page = Page::new();
    let row = page.column(
        page.body,
        "flex-flow:row wrap;width:100px;align-content:flex-start;min-height:80px",
    );
    page.add(row, A);
    page.add(row, A);
    page.resolve_styles();
    let pages = elidex_style::page::fixture(400.0, 200.0, 50.0, "");
    assert_eq!(
        layout_paged(&mut page.dom, &pages, &FontDatabase::new()).len(),
        2
    );
}
