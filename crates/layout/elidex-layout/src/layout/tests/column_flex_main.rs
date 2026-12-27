//! The used main size of a flex container whose main axis is vertical and whose height is
//! `auto` (CSS Flexbox 1 §9.2 step 3): the size of its content, limited by its own minimum
//! and maximum. Flexing (§9.7) and main-axis alignment (§9.5) use that size.

use super::column_flex_cross::{Page, VIEWPORT};
use super::*;
use std::fmt::Write as _;

/// `(container, items, content height of the container, [y, height] of each item)`.
/// An item is measured by its border box, from the content box of the container.
pub(super) type Case<'a> = (&'a str, &'a [&'a str], f32, &'a [[f32; 2]]);

pub(super) fn y_and_height(page: &Page, node: Entity, container: Entity) -> [f32; 2] {
    let rect = get_layout(&page.dom, node).border_box();
    let top = get_layout(&page.dom, container).content.origin.y;
    [rect.origin.y - top, rect.size.height]
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

/// Lay out one column container in the body per case. `item>child` is an item with one child.
/// All the differences are shown in one run.
#[track_caller]
pub(super) fn check(cases: &[Case<'_>]) {
    let mut differences = String::new();
    for &(css, items, height, want) in cases {
        let mut page = Page::new();
        let container = page.column(page.body, css);
        let nodes: Vec<_> = items
            .iter()
            .map(|css| {
                let (own, child) = css.split_once('>').unwrap_or((css, ""));
                let item = page.add(container, own);
                if !child.is_empty() {
                    page.add(item, child);
                }
                item
            })
            .collect();
        page.layout();
        let got_height = get_layout(&page.dom, container).content.size.height;
        let got: Vec<_> = nodes
            .iter()
            .map(|&node| y_and_height(&page, node, container))
            .collect();
        let same = close(got_height, height)
            && got.len() == want.len()
            && got
                .iter()
                .flatten()
                .zip(want.iter().flatten())
                .all(|(a, b)| close(*a, *b));
        if !same {
            write!(
                differences,
                "\n  {css} | {items:?}: got {got_height} {got:?}, want {height} {want:?}"
            )
            .unwrap();
        }
    }
    assert!(differences.is_empty(), "height, [y, height]:{differences}");
}

#[test]
fn an_auto_height_is_the_max_content_size() {
    check(&[
        // The contribution is the content size, not the flex base size of 0 (§9.9.3).
        ("", &["flex:1>height:50px"], 50., &[[0., 50.]]),
        ("", &["flex:1;overflow:auto>height:50px"], 50., &[[0., 50.]]),
        (
            "",
            &["flex:1 1 0px;min-height:0>height:50px"],
            50.,
            &[[0., 50.]],
        ),
        // The automatic minimum (§4.5) can raise even an inflexible base size.
        ("", &["flex:0 0 50px>height:80px"], 80., &[[0., 80.]]),
        (
            "",
            &["flex:0 0 50px;min-height:0>height:80px"],
            50.,
            &[[0., 50.]],
        ),
        ("", &["flex:0 1 200px>height:80px"], 80., &[[0., 80.]]),
        ("", &["flex:1 1 50px>height:80px"], 80., &[[0., 80.]]),
        ("", &["flex:1 1 200px>height:80px"], 80., &[[0., 80.]]),
        ("", &["flex:1 0 200px>height:80px"], 200., &[[0., 200.]]),
        // The larger of the content and the preferred size.
        ("", &["flex:1;height:50px"], 50., &[[0., 50.]]),
        ("", &["flex:1;height:50px>height:80px"], 80., &[[0., 80.]]),
        ("", &["height:50px>height:80px"], 50., &[[0., 50.]]),
        // The item's own limits.
        (
            "",
            &["flex:1;max-height:30px>height:50px"],
            30.,
            &[[0., 30.]],
        ),
        (
            "",
            &["flex:1;min-height:70px>height:50px"],
            70.,
            &[[0., 70.]],
        ),
        (
            "",
            &["height:20px", "flex:1>height:50px", "height:30px"],
            100.,
            &[[0., 20.], [20., 50.], [70., 30.]],
        ),
        (
            "",
            &["flex:1>height:50px", "flex:1>height:50px"],
            100.,
            &[[0., 50.], [50., 50.]],
        ),
        // §9.9.1.1: the desired flex fractions are 50 / 1 and 30 / 3; with the larger, 50,
        // the items are 1 * 50 and 3 * 50.
        (
            "",
            &["flex:1>height:50px", "flex:3>height:30px"],
            200.,
            &[[0., 50.], [50., 150.]],
        ),
        // The fractions are 0 and (80 - 200) / 200; with 0 both have their base sizes.
        (
            "",
            &["height:40px", "flex:1 1 200px>height:80px"],
            240.,
            &[[0., 40.], [40., 200.]],
        ),
        // Outer size: margins 10, padding 20, content 50.
        (
            "",
            &["flex:1;padding:10px 0;margin:5px 0>height:50px"],
            80.,
            &[[5., 70.]],
        ),
        // A percentage of an indefinite height is no limit.
        ("min-height:50%", &["flex:1>height:50px"], 50., &[[0., 50.]]),
    ]);
}

/// §9.9.1.1, "Implications": 100 * 0.5 / 0.5 is the fraction, and half of it is added.
#[test]
fn a_grow_factor_below_one_gives_a_part_of_the_content() {
    for (minimum, want) in [("min-height:0", 150.), ("", 200.)] {
        let mut page = Page::new();
        let container = page.column(page.body, "");
        let item = page.add(container, &format!("flex:0.5 1 100px;{minimum}"));
        page.add(item, "height:200px");
        page.layout();
        assert_eq!(get_layout(&page.dom, container).content.size.height, want);
    }
}

#[test]
fn growing_items_fill_the_minimum_height() {
    check(&[
        (
            "min-height:300px",
            &["flex:1>height:50px"],
            300.,
            &[[0., 300.]],
        ),
        // 300 - 60 - 40.
        (
            "min-height:300px",
            &["height:60px", "flex:1>height:50px", "height:40px"],
            300.,
            &[[0., 60.], [60., 200.], [260., 40.]],
        ),
        (
            "min-height:100vh",
            &["height:60px", "flex:1>height:50px", "height:40px"],
            768.,
            &[[0., 60.], [60., 668.], [728., 40.]],
        ),
        (
            "min-height:300px",
            &["flex:1>height:50px", "flex:1>height:50px"],
            300.,
            &[[0., 150.], [150., 150.]],
        ),
        // 400 - 100 = 300 free, in the ratio 1:2.
        (
            "min-height:400px",
            &["flex-grow:1;height:50px", "flex-grow:2;height:50px"],
            400.,
            &[[0., 150.], [150., 250.]],
        ),
        ("min-height:300px", &["height:50px"], 300., &[[0., 50.]]),
        // The content is larger than the minimum.
        (
            "min-height:20px",
            &["flex:1>height:50px"],
            50.,
            &[[0., 50.]],
        ),
        // The minimum wins over the maximum.
        (
            "min-height:300px;max-height:100px",
            &["flex:1>height:50px"],
            300.,
            &[[0., 300.]],
        ),
        ("min-height:300px", &[], 300., &[]),
    ]);
}

#[test]
fn items_shrink_into_the_maximum_height() {
    let shrinks = "min-height:0>height:100px";
    check(&[
        // 200 into 150: 25 off each.
        (
            "max-height:150px",
            &[shrinks, shrinks],
            150.,
            &[[0., 75.], [75., 75.]],
        ),
        // The first stops at its automatic minimum, so the second loses all of the 50.
        (
            "max-height:150px",
            &["min-height:auto>height:100px", shrinks],
            150.,
            &[[0., 100.], [100., 50.]],
        ),
        (
            "max-height:150px",
            &["flex-shrink:0;height:100px", "flex-shrink:0;height:100px"],
            150.,
            &[[0., 100.], [100., 100.]],
        ),
        (
            "max-height:150px",
            &["flex:1>height:50px"],
            50.,
            &[[0., 50.]],
        ),
    ]);
}

/// Two items of 60 and 40. An auto height has no free space; `min-height: 300px` has 200.
#[test]
fn justify_content_uses_the_used_main_size() {
    let items: &[&str] = &["height:60px", "height:40px"];
    let mut rows = Vec::new();
    for (justify, first, second) in [
        ("normal", 0., 60.),
        ("flex-start", 0., 60.),
        ("center", 100., 160.),
        ("flex-end", 200., 260.),
        ("space-between", 0., 260.),
        // 100 for each item, half of it on each side.
        ("space-around", 50., 210.),
        // Three spaces of 200 / 3.
        ("space-evenly", 200. / 3., 60. + 400. / 3.),
    ] {
        let auto = format!("justify-content:{justify}");
        rows.push((
            format!("{auto};min-height:300px"),
            300.,
            [[first, 60.], [second, 40.]],
        ));
        rows.push((auto, 100., [[0., 60.], [60., 40.]]));
    }
    let cases: Vec<Case<'_>> = rows
        .iter()
        .map(|(css, height, want)| (css.as_str(), items, *height, want.as_slice()))
        .collect();
    check(&cases);
}

#[test]
fn auto_margins_share_the_free_space_of_the_used_main_size() {
    check(&[
        ("", &["height:60px;margin-top:auto"], 60., &[[0., 60.]]),
        ("", &["height:60px;margin:auto 0"], 60., &[[0., 60.]]),
        (
            "min-height:300px",
            &["height:60px;margin:auto 0"],
            300.,
            &[[120., 60.]],
        ),
        // The last item is at the bottom.
        (
            "min-height:300px",
            &["height:60px", "height:40px;margin-top:auto"],
            300.,
            &[[0., 60.], [260., 40.]],
        ),
    ]);
}

#[test]
fn a_reversed_column_starts_at_the_end_of_the_used_main_size() {
    let items: &[&str] = &["height:60px", "height:40px"];
    check(&[
        (
            "flex-direction:column-reverse",
            items,
            100.,
            &[[40., 60.], [0., 40.]],
        ),
        (
            "flex-direction:column-reverse;min-height:300px",
            items,
            300.,
            &[[240., 60.], [200., 40.]],
        ),
        (
            "flex-direction:column-reverse;min-height:300px;justify-content:center",
            items,
            300.,
            &[[140., 60.], [100., 40.]],
        ),
        (
            "flex-direction:column-reverse;row-gap:10px",
            &["height:20px", "height:20px", "height:20px"],
            80.,
            &[[60., 20.], [30., 20.], [0., 20.]],
        ),
    ]);
}

#[test]
fn gaps_are_part_of_the_content() {
    let grows: &[&str] = &["height:20px", "flex:1>height:20px", "height:20px"];
    check(&[
        (
            "row-gap:10px",
            grows,
            80.,
            &[[0., 20.], [30., 20.], [60., 20.]],
        ),
        // 300 - 20 - 20 - 2 * 10.
        (
            "row-gap:10px;min-height:300px",
            grows,
            300.,
            &[[0., 20.], [30., 240.], [280., 20.]],
        ),
    ]);
}

/// The main size is known before the items are collected into lines (§9.2 step 3, §9.3
/// step 1), so a line ends at the maximum height.
#[test]
fn lines_end_at_the_maximum_height_only() {
    let forty: &[&str] = &["height:40px", "height:40px", "height:40px"];
    let grows: &[&str] = &[
        "height:40px;flex-grow:1",
        "height:40px;flex-grow:1",
        "height:40px;flex-grow:1",
    ];
    check(&[
        (
            "flex-wrap:wrap",
            grows,
            120.,
            &[[0., 40.], [40., 40.], [80., 40.]],
        ),
        (
            "flex-wrap:wrap;max-height:200px",
            grows,
            120.,
            &[[0., 40.], [40., 40.], [80., 40.]],
        ),
        // 120 does not fit into 100: two items and one item.
        (
            "flex-wrap:wrap;max-height:100px",
            forty,
            100.,
            &[[0., 40.], [40., 40.], [0., 40.]],
        ),
        (
            "flex-wrap:wrap;max-height:100px",
            grows,
            100.,
            &[[0., 50.], [50., 50.], [0., 100.]],
        ),
        // 40 + 20 + 40 fits exactly.
        (
            "flex-wrap:wrap;max-height:100px;row-gap:20px",
            forty,
            100.,
            &[[0., 40.], [60., 40.], [0., 40.]],
        ),
        // The contributions are 50 each (§9.9.3), so the container is 100 high, but the
        // hypothetical sizes are 100: one item in each line.
        (
            "flex-wrap:wrap",
            &["height:50px;flex:0 1 100px", "height:50px;flex:0 1 100px"],
            100.,
            &[[0., 100.], [0., 100.]],
        ),
        (
            "flex-wrap:wrap-reverse",
            &["height:50px;flex:0 1 100px", "height:50px;flex:0 1 100px"],
            100.,
            &[[0., 100.], [0., 100.]],
        ),
        // 300 - 120 = 180 free, 60 each.
        (
            "flex-wrap:wrap;min-height:300px",
            grows,
            300.,
            &[[0., 100.], [100., 100.], [200., 100.]],
        ),
    ]);
}

#[test]
fn limits_follow_box_sizing() {
    let edges = "padding:20px 0;border:5px solid";
    check(&[
        (
            &format!("{edges};min-height:300px"),
            &["flex:1>height:50px"],
            300.,
            &[[0., 300.]],
        ),
        // 300 - 40 - 10.
        (
            &format!("{edges};box-sizing:border-box;min-height:300px"),
            &["flex:1>height:50px"],
            250.,
            &[[0., 250.]],
        ),
        (
            &format!("{edges};box-sizing:border-box;max-height:150px"),
            &["min-height:0>height:200px"],
            100.,
            &[[0., 100.]],
        ),
        (edges, &["flex:1>height:50px"], 50., &[[0., 50.]]),
    ]);
}

/// The main axis of a row is vertical in a vertical writing mode.
#[test]
fn a_row_in_a_vertical_writing_mode_has_the_same_rule() {
    for mode in ["vertical-lr", "vertical-rl"] {
        let row = format!("writing-mode:{mode};flex-direction:row");
        let item = "flex-grow:1;width:20px;height:50px";
        check(&[
            (&row, &[item, item], 100., &[[0., 50.], [50., 50.]]),
            (
                &format!("{row};min-height:300px"),
                &[item, item],
                300.,
                &[[0., 150.], [150., 150.]],
            ),
            (
                &format!("{row};justify-content:center"),
                &["width:20px;height:50px"],
                50.,
                &[[0., 50.]],
            ),
            (
                &format!("{row};justify-content:center;min-height:300px"),
                &["width:20px;height:50px"],
                300.,
                &[[125., 50.]],
            ),
        ]);
    }
}

/// An auto height has no space for a collapsed item (§4.4), which stands at the main-start edge.
#[test]
fn an_auto_height_leaves_out_a_collapsed_item() {
    let collapsed = "height:30px;visibility:collapse";
    check(&[
        ("", &["height:50px", collapsed], 50., &[[0., 50.], [0., 0.]]),
        (
            "",
            &[collapsed, "flex:1>height:50px"],
            50.,
            &[[0., 0.], [0., 50.]],
        ),
        (
            "min-height:300px;justify-content:center",
            &["height:50px", collapsed],
            300.,
            &[[125., 50.], [0., 0.]],
        ),
    ]);
}

/// §9.8 items 1 and 2: the used main size of an auto height is not definite, but an item
/// with a definite flex basis has a definite size.
#[test]
fn an_auto_main_size_is_no_reference_for_percentages() {
    check(&[(
        "min-height:300px",
        &["height:50%>height:50px"],
        300.,
        &[[0., 50.]],
    )]);
    for (css, want) in [("", [0., 0.]), ("min-height:300px", [300., 150.])] {
        let mut page = Page::new();
        let container = page.column(page.body, css);
        let item = page.add(container, "flex:1");
        let child = page.add(item, "height:50%");
        page.layout();
        let got = [item, child].map(|node| get_layout(&page.dom, node).content.size.height);
        assert_eq!(got, want, "{css}");
    }
}

/// `outer > inner (a column, flex:1) > leaf (flex:1) > 50px`: heights of the first three.
#[test]
fn a_nested_column_uses_the_size_its_parent_gives() {
    for (outer, inner, want) in [
        ("", "flex:1", [50., 50., 50.]),
        ("min-height:300px", "flex:1", [300., 300., 300.]),
        ("height:300px", "flex:1", [300., 300., 300.]),
        ("", "min-height:200px", [200., 200., 200.]),
        ("max-height:30px", "flex:1;min-height:0", [30., 30., 50.]),
        // A row gives a stretched column its line, and lets the others have their content.
        ("flex-direction:row;height:200px", "", [200., 200., 200.]),
        ("flex-direction:row", "", [50., 50., 50.]),
        (
            "flex-direction:row;height:200px;align-items:flex-start",
            "",
            [200., 50., 50.],
        ),
    ] {
        let mut page = Page::new();
        let outer_node = page.column(page.body, outer);
        let inner_node = page.column(outer_node, inner);
        let leaf = page.add(inner_node, "flex:1");
        page.add(leaf, "height:50px");
        page.layout();
        let got = [outer_node, inner_node, leaf]
            .map(|node| get_layout(&page.dom, node).content.size.height);
        assert_eq!(got, want, "{outer} | {inner}");
    }
}

/// These containers are measured before they are laid out.
#[test]
fn a_measured_column_has_the_height_of_its_content() {
    for css in [
        "display:inline-flex",
        "float:left",
        "position:absolute",
        "display:inline-flex;min-height:300px",
        "position:absolute;min-height:300px",
    ] {
        let want = if css.contains("300") { 300. } else { 50. };
        let mut page = Page::new();
        let container = page.column(page.body, css);
        let item = page.add(container, "flex:1");
        page.add(item, "width:40px;height:50px");
        page.layout();
        let got = [container, item].map(|node| get_layout(&page.dom, node).content.size.height);
        assert_eq!(got, [want, want], "{css}");
    }
}

#[test]
fn the_next_block_follows_the_column() {
    let mut page = Page::new();
    let container = page.column(page.body, "");
    let item = page.add(container, "flex:1");
    page.add(item, "height:50px");
    let next = page.add(page.body, "height:10px");
    page.layout();
    assert_eq!(get_layout(&page.dom, next).content.origin.y, 50.);
    assert!(get_layout(&page.dom, page.body).content.size.height <= VIEWPORT.height);
}

/// Each item is 60 high, so two of them fit into 130.
#[test]
fn growing_items_break_at_their_content_size() {
    let mut page = Page::new();
    let columns = page.add(
        page.body,
        "column-count:2;column-gap:0;height:130px;column-fill:auto",
    );
    let container = page.column(columns, "");
    let items = [(); 3].map(|()| page.add(container, "flex-grow:1;height:60px"));
    page.layout();
    for item in items {
        assert_eq!(get_layout(&page.dom, item).content.size.height, 60.);
    }
}

/// `height: 100%` of an auto height is auto (CSS 2 §10.5), so the column has the height of
/// its content: 60 + 50. Where every ancestor has a height, the item gets 300 - 60.
#[test]
fn a_percentage_height_needs_a_definite_parent() {
    for (outer, want) in [("", [110., 50.]), ("height:300px", [300., 240.])] {
        let mut page = Page::new();
        let outer_node = page.add(page.body, outer);
        let container = page.column(outer_node, "height:100%");
        page.add(container, "height:60px");
        let item = page.add(container, "flex:1");
        page.add(item, "height:50px");
        page.layout();
        let got = [container, item].map(|node| get_layout(&page.dom, node).content.size.height);
        assert_eq!(got, want, "{outer}");
    }
}

/// Pages with a content area of 100px. The items stay 40 high, so two of them fit on the
/// first page.
#[test]
fn growing_items_go_on_to_the_next_page() {
    let mut page = Page::new();
    let container = page.column(page.body, "");
    let items = [(); 3].map(|()| page.add(container, "flex-grow:1;height:40px"));
    page.resolve_styles();
    let pages = elidex_style::page::fixture(400.0, 200.0, 50.0, "");
    assert_eq!(
        layout_paged(&mut page.dom, &pages, &FontDatabase::new()).len(),
        2
    );
    for item in items {
        assert_eq!(get_layout(&page.dom, item).content.size.height, 40.);
    }
}

/// The main axis of a column is horizontal in a vertical writing mode: 300 - 60.
#[test]
fn a_column_in_a_vertical_writing_mode_fills_its_width() {
    let mut page = Page::new();
    let container = page.column(page.body, "writing-mode:vertical-lr;width:300px");
    let fixed = page.add(container, "width:60px;height:20px");
    let grows = page.add(container, "flex:1;height:20px");
    page.layout();
    let got = [fixed, grows].map(|node| get_layout(&page.dom, node).content.size.width);
    assert_eq!(got, [60., 240.]);
}

/// Sizes with a fraction are rounded when they are added up. The container is the sum of the
/// items, so they are in one line all the same.
#[test]
fn rounding_does_not_end_a_line() {
    for height in ["10.1", "33.3", "0.7", "1234.56"] {
        for count in [3, 7, 40] {
            let mut page = Page::new();
            let container = page.column(page.body, "flex-wrap:wrap;row-gap:0.1px");
            let items: Vec<_> = (0..count)
                .map(|_| page.add(container, &format!("width:10px;height:{height}px")))
                .collect();
            page.layout();
            for item in items {
                let x = get_layout(&page.dom, item).content.origin.x;
                assert_eq!(x, 0., "{count} items of {height}");
            }
        }
    }
}

/// The content size of an item is not its stated height (§9.9.3).
#[test]
fn the_content_of_a_nested_container_counts_under_a_stated_height() {
    check(&[
        // The larger of 100 and 10, capped by the base size of 100.
        (
            "",
            &["display:flex;flex-direction:column;height:10px;flex:0 1 100px>height:100px;flex:none"],
            100.,
            &[[0., 100.]],
        ),
        (
            "",
            &["display:flex;height:10px;flex:0 1 100px>height:100px"],
            100.,
            &[[0., 100.]],
        ),
        (
            "",
            &["display:flex;flex-direction:column;height:50px;flex:1>height:80px;flex:none"],
            80.,
            &[[0., 80.]],
        ),
        (
            "",
            &["display:flex;flex-direction:column;height:50px;flex:1>height:20px"],
            50.,
            &[[0., 50.]],
        ),
        (
            "",
            &["display:grid;height:50px;flex:1>height:20px"],
            50.,
            &[[0., 50.]],
        ),
    ]);
}

/// The flex fraction is 100, and 100 * 1e37 is not a finite `f32`.
#[test]
fn a_huge_factor_gives_a_finite_size() {
    let mut page = Page::new();
    let container = page.column(page.body, "");
    let items = [
        "flex-basis:0px;height:100px;flex-grow:1",
        "flex-basis:0px;height:0;flex-grow:1e37",
    ]
    .map(|css| page.add(container, css));
    page.layout();
    for node in [container, items[0], items[1]] {
        let height = get_layout(&page.dom, node).content.size.height;
        assert!(height.is_finite(), "{height}");
    }
}

/// The automatic minimum (§4.5) is the height of the content at the width of the item, where
/// the three inline-blocks are in one line of 20, limited by a stated and a maximum height.
/// The other item takes the whole container, so each item shrinks to its minimum.
#[test]
fn the_automatic_minimum_is_measured_at_the_width_of_the_item() {
    let mut differences = String::new();
    for (css, want) in [
        ("", 20.),
        ("flex:1", 20.),
        ("flex-basis:100px", 20.),
        // The content below and above the stated height.
        ("height:50px", 20.),
        ("height:15px", 15.),
        ("max-height:12px", 12.),
        // A percentage height does not count as content: 60 here.
        ("height:200%", 20.),
        ("height:50%", 15.),
        ("height:200%;max-height:12px", 12.),
        // Border boxes: padding 10 and the content.
        ("padding:5px 0", 30.),
        ("box-sizing:border-box;padding:5px 0", 30.),
        ("box-sizing:border-box;padding:5px 0;height:50px", 30.),
        ("box-sizing:border-box;padding:5px 0;height:25px", 25.),
        ("box-sizing:border-box;padding:5px 0;max-height:22px", 22.),
        ("overflow:auto", 0.),
        ("overflow:hidden;height:50px", 0.),
        // A nested container has its content as well.
        ("display:flex;height:50px", 20.),
        ("display:flex;height:15px", 15.),
    ] {
        let mut page = Page::new();
        let container = page.column(page.body, "width:120px;height:30px");
        page.add(container, "flex:none;height:30px");
        let item = page.add(container, &format!("min-height:auto;{css}"));
        for _ in 0..3 {
            page.add(item, "display:inline-block;width:40px;height:20px");
        }
        page.layout();
        let got = get_layout(&page.dom, item).border_box().size.height;
        if !close(got, want) {
            write!(differences, "\n{css}: {got}, not {want}").unwrap();
        }
    }
    assert!(differences.is_empty(), "{differences}");
}

/// The size from the ratio is the content size of an image: 30 * 40 / 60.
#[test]
fn the_automatic_minimum_of_an_image_follows_its_ratio() {
    for (css, want) in [("width:30px", 20.), ("width:30px;max-height:12px", 12.)] {
        let mut page = Page::new();
        let container = page.column(page.body, "height:30px");
        page.add(container, "flex:none;height:30px");
        let item = page.add(container, &format!("min-height:auto;{css}"));
        let image = elidex_ecs::ImageData {
            width: 60,
            height: 40,
            pixels: vec![0; 9600].into(),
        };
        page.dom.world_mut().insert_one(item, image).unwrap();
        page.layout();
        let got = get_layout(&page.dom, item).content.size.height;
        assert_eq!(got, want, "{css}");
    }
}

/// The cell around the flex container reports the height of the container, not of what is in
/// it. An anonymous cell has `vertical-align: baseline`, and nothing else in its row has one.
#[test]
fn a_flex_container_in_a_table_keeps_its_height() {
    let mut page = Page::new();
    let table = page.add(page.body, "display:table");
    let flex = page.add(table, "display:flex;height:100px;vertical-align:middle");
    page.add(flex, "width:10px;height:20px");
    page.layout();
    let height = |page: &Page, node| get_layout(&page.dom, node).content.size.height;
    assert_eq!([table, flex].map(|node| height(&page, node)), [100., 100.]);

    let cell = page.add(table, "display:table-cell;vertical-align:top;height:200px");
    page.layout();
    let got = [table, flex, cell].map(|node| height(&page, node));
    assert_eq!(got, [200., 100., 200.]);
    assert_eq!(y_and_height(&page, flex, table), [0., 100.]);

    // A cell of its own: half of the 200 - 100.
    let mut page = Page::new();
    let table = page.add(page.body, "display:table");
    let middle = page.add(table, "display:table-cell;vertical-align:middle");
    let flex = page.add(middle, "display:flex;height:100px");
    page.add(flex, "width:10px;height:20px");
    page.add(table, "display:table-cell;height:200px");
    page.layout();
    assert_eq!(y_and_height(&page, flex, table), [50., 100.]);
}
