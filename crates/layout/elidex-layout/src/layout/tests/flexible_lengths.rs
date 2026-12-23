//! Resolving flexible lengths (CSS Flexbox 1 §9.7) through `layout_tree`. Every case runs as a
//! row 600px wide and as a column 600px high; `width` stands for the main size in the cases.
//! Margins and paddings are the same on all sides. An empty item has an automatic minimum of 0.
//! `item>child` is an item with one child.

use super::column_flex_cross::Page;
use super::column_flex_main::{check as check_auto_height, y_and_height};
use super::*;
use std::fmt::Write as _;

/// `(container declarations, items, [main position, main size] of each border box)`.
type Case<'a> = (&'a str, &'a [&'a str], &'a [[f32; 2]]);

#[track_caller]
fn check(cases: &[Case<'_>]) {
    let mut differences = String::new();
    for horizontal in [true, false] {
        for &(container_css, items, want) in cases {
            let axis = |css: &str| {
                if horizontal {
                    css.to_owned()
                } else {
                    css.replace("width", "height")
                }
            };
            let mut page = Page::new();
            let direction = if horizontal {
                "flex-direction:row;width:600px"
            } else {
                "flex-direction:column;width:100px;height:600px"
            };
            let css = format!("display:flex;{direction};{container_css}");
            let container = page.add(page.body, &css);
            let nodes: Vec<_> = items
                .iter()
                .map(|css| {
                    let (own, child) = css.split_once('>').unwrap_or((css, ""));
                    let item = page.add(container, &axis(own));
                    if !child.is_empty() {
                        page.add(item, &axis(child));
                    }
                    item
                })
                .collect();
            page.layout();
            let origin = get_layout(&page.dom, container).content.origin;
            let got: Vec<_> = nodes
                .iter()
                .map(|&node| {
                    let rect = get_layout(&page.dom, node).border_box();
                    if horizontal {
                        [rect.origin.x - origin.x, rect.size.width]
                    } else {
                        [rect.origin.y - origin.y, rect.size.height]
                    }
                })
                .collect();
            let same = got.len() == want.len()
                && got
                    .iter()
                    .flatten()
                    .zip(want.iter().flatten())
                    .all(|(a, b)| (a - b).abs() < 0.05);
            if !same {
                let name = if horizontal { "row" } else { "column" };
                write!(
                    differences,
                    "\n  {name} {container_css} | {items:?}: got {got:?}, want {want:?}"
                )
                .unwrap();
            }
        }
    }
    assert!(differences.is_empty(), "[position, size]:{differences}");
}

#[test]
fn flexing_starts_at_the_flex_base_size() {
    check(&[
        // Hypothetical 400 + 300: shrink. 900 - 600 is taken in the ratio 600 : 300.
        (
            "",
            &["flex:0 1 600px;max-width:400px", "flex:0 1 300px"],
            &[[0., 400.], [400., 200.]],
        ),
        // The base size of 100 is below the minimum of 350 and the line grows: the item is not
        // frozen in step 3. 200 each gives 300, a min violation; the other gets 600 - 350.
        (
            "",
            &["flex:1 1 100px;min-width:350px", "flex:1 1 100px"],
            &[[0., 350.], [350., 250.]],
        ),
        // The base size of 500 is above the maximum of 200 and the line shrinks: not frozen
        // in step 3. 200 less each gives 300, a max violation; the other gets 600 - 200.
        (
            "",
            &["flex:0 1 500px;max-width:200px", "flex:0 1 500px"],
            &[[0., 200.], [200., 400.]],
        ),
    ]);
}

#[test]
fn inflexible_items_are_frozen_first() {
    check(&[
        // Step 3, growing with the base size above the hypothetical size: 100. The initial
        // free space is 600 - 100 - 100 = 400, and the factor of 0.5 takes half of it.
        (
            "",
            &["flex:1 1 400px;max-width:100px", "flex:0.5 1 100px"],
            &[[0., 100.], [100., 300.]],
        ),
        // Step 3, shrinking with the base size below the hypothetical size: 300. The initial
        // free space is 600 - 300 - 500 = -200, and the factor of 0.5 takes half of it.
        (
            "",
            &["flex:0 1 100px;min-width:300px", "flex:0 0.5 500px"],
            &[[0., 300.], [300., 400.]],
        ),
        (
            "",
            &["flex:0 0 auto;width:100px", "flex:1 1 0px"],
            &[[0., 100.], [100., 500.]],
        ),
        (
            "",
            &["flex:0 0 auto;width:200px", "flex:0 0 auto;width:500px"],
            &[[0., 200.], [200., 500.]],
        ),
        (
            "",
            &[
                "flex:0 0 auto;width:100px;min-width:200px",
                "flex:0 0 auto;width:300px;max-width:250px",
            ],
            &[[0., 200.], [200., 250.]],
        ),
    ]);
}

#[test]
fn factors_with_a_sum_below_one_leave_free_space() {
    check(&[
        // Half of 400 is distributed.
        (
            "",
            &["flex:0.25 1 100px", "flex:0.25 1 100px"],
            &[[0., 200.], [200., 200.]],
        ),
        // Half of -200 is distributed.
        (
            "",
            &["flex:0 0.25 400px", "flex:0 0.25 400px"],
            &[[0., 350.], [350., 350.]],
        ),
        // 0.8 of 600 is 240 each; the first is frozen at 50. Then 0.4 of the initial 600 is
        // 240, which is less than the remaining 550.
        (
            "",
            &["flex:0.4 1 0px;max-width:50px", "flex:0.4 1 0px"],
            &[[0., 50.], [50., 240.]],
        ),
    ]);
}

#[test]
fn the_sign_of_the_total_violation_selects_the_frozen_items() {
    check(&[
        // 200 each: +100 and -100. The total is zero: all are frozen.
        (
            "",
            &[
                "flex:1 1 0px;min-width:300px",
                "flex:1 1 0px;max-width:100px",
                "flex:1 1 0px",
            ],
            &[[0., 300.], [300., 100.], [400., 200.]],
        ),
        // 200 each: +100 and -20. The total is positive: the first is frozen at 300. Then
        // 150 each, within the maximum of 180.
        (
            "",
            &[
                "flex:1 1 0px;min-width:300px",
                "flex:1 1 0px;max-width:180px",
                "flex:1 1 0px",
            ],
            &[[0., 300.], [300., 150.], [450., 150.]],
        ),
        // 200 each: +50 and -100. The total is negative: the second is frozen at 100. Then
        // 250 each, which is the minimum of the first.
        (
            "",
            &[
                "flex:1 1 0px;min-width:250px",
                "flex:1 1 0px;max-width:100px",
                "flex:1 1 0px",
            ],
            &[[0., 250.], [250., 100.], [350., 250.]],
        ),
    ]);
}

#[test]
fn a_target_below_zero_is_a_min_violation() {
    // -600 in the ratio 10000 : 1000 gives -445.45 and 945.45. The floor at zero makes the
    // total positive: only the first is frozen, and the second gets 500 - 1000 = -500.
    check(&[(
        "width:500px;height:500px",
        &["flex:0 100 100px", "flex:0 1 1000px"],
        &[[0., 0.], [0., 500.]],
    )]);
}

#[test]
fn gaps_margins_and_paddings_take_free_space() {
    // Two gaps of 20 and the edges (30, 30, 0) leave 500: 166.67 each, +133.33 and -66.67,
    // so the third is frozen at 300. The others get (600 - 40 - 60 - 300) / 2 = 100.
    check(&[(
        "gap:20px",
        &[
            "flex:1 1 0px;max-width:100px;margin:10px;padding:5px",
            "flex:1 1 0px;padding:15px",
            "flex:1 1 0px;min-width:300px",
        ],
        &[[10., 110.], [150., 130.], [300., 300.]],
    )]);
}

#[test]
fn a_share_of_zero_free_space_leaves_the_flex_base_size() {
    let items: &[&str] = &["flex:0 1 600px;max-width:400px", "flex:0 1 200px"];
    check(&[
        // Shrink. -200 gives 450 and 150; the first is frozen at 400. Then nothing remains
        // and the second has its flex base size, not the 150 of the round before.
        ("", items, &[[0., 400.], [400., 200.]]),
        // -201 gives 449.25 and 149.75; then -1 remains.
        (
            "width:599px;height:599px",
            items,
            &[[0., 400.], [400., 199.]],
        ),
        // The hypothetical sizes leave space: grow. The factors are zero, so both are frozen.
        (
            "width:601px;height:601px",
            items,
            &[[0., 400.], [400., 200.]],
        ),
    ]);
}

/// §9.2 step 3: under `border-box` the inner flex base size is negative where the padding is
/// larger than the specified size. The comments give outer sizes.
#[test]
fn a_border_box_base_size_is_not_floored_at_zero() {
    check(&[
        // The base sizes are 0 and 0: 150 each.
        (
            "width:300px;height:300px",
            &[
                "flex:1 1 0px;box-sizing:border-box;padding:20px;min-width:0",
                "flex:1 1 0px;min-width:40px",
            ],
            &[[0., 150.], [150., 150.]],
        ),
        // Two cards with different paddings are equal.
        (
            "width:300px;height:300px",
            &[
                "flex:1;box-sizing:border-box;padding:10px>width:20px",
                "flex:1;box-sizing:border-box;padding:40px>width:20px",
            ],
            &[[0., 150.], [150., 150.]],
        ),
        // `flex-basis:auto`: 20 and 100, and 90 more for each.
        (
            "width:300px;height:300px",
            &[
                "flex:1 1 auto;width:20px;box-sizing:border-box;padding:30px",
                "flex:1 1 auto;width:100px",
            ],
            &[[0., 110.], [110., 190.]],
        ),
        // 33.33 each is below the padding of the first: frozen at 40. Then 30 each.
        (
            "width:100px;height:100px",
            &[
                "flex:1;box-sizing:border-box;padding:20px",
                "flex:1",
                "flex:1",
            ],
            &[[0., 40.], [40., 30.], [70., 30.]],
        ),
    ]);
}

/// The hypothetical size is floored at zero, so step 3 freezes such an item in a line that
/// shrinks, and its negative base size is not in the scaled flex shrink factors.
#[test]
fn an_item_with_a_negative_base_size_does_not_shrink() {
    check(&[
        (
            "width:300px;height:300px",
            &[
                "flex:1 1 0px;box-sizing:border-box;padding:20px;min-width:0",
                "flex:0 1 400px",
            ],
            &[[0., 40.], [40., 260.]],
        ),
        (
            "width:300px;height:300px",
            &[
                "flex:0 1 auto;width:20px;box-sizing:border-box;padding:30px",
                "flex:0 1 100px",
                "flex:0 1 300px",
            ],
            &[[0., 60.], [60., 60.], [120., 180.]],
        ),
        // A factor of zero in a line that grows.
        (
            "width:300px;height:300px",
            &["flex:0 0 0px;box-sizing:border-box;padding:20px", "flex:1"],
            &[[0., 40.], [40., 260.]],
        ),
    ]);
}

#[test]
fn an_auto_height_with_a_negative_base_size() {
    check_auto_height(&[
        // The desired flex fractions are 50 + 20 and 30; with 70 both are 70 high.
        (
            "",
            &[
                "flex:1 1 0px;box-sizing:border-box;padding:10px>height:50px",
                "flex:1 1 0px>height:30px",
            ],
            140.,
            &[[0., 70.], [70., 70.]],
        ),
        // The first has a content box of zero. The fraction is zero, not the negative one of
        // the second.
        (
            "",
            &[
                "flex:0 1 auto;height:20px;box-sizing:border-box;padding:30px",
                "flex:0 1 200px>height:80px",
            ],
            260.,
            &[[0., 60.], [60., 200.]],
        ),
        // The contribution is capped by the base size, but not below zero.
        (
            "",
            &["flex:0 1 0px;box-sizing:border-box;padding:10px;min-height:0>height:50px"],
            20.,
            &[[0., 20.]],
        ),
        (
            "",
            &["flex:1 0 0px;box-sizing:border-box;padding:10px;min-height:0>height:50px"],
            70.,
            &[[0., 70.]],
        ),
    ]);
}

/// Near 1e20 a step of `f64` is 16384, so 300 less such a base size loses the 300.
#[test]
fn a_huge_base_size_keeps_the_size_of_the_container() {
    let huge = "flex-basis:1e20px;min-width:0;max-width:400px";
    check(&[
        ("width:300px;height:300px", &[huge], &[[0., 300.]]),
        (
            "width:300px;height:300px",
            &[huge, huge],
            &[[0., 150.], [150., 150.]],
        ),
        // From the preferred size, and in a column from the content.
        (
            "width:300px;height:300px",
            &["width:1e20px;min-width:0;max-width:400px"],
            &[[0., 300.]],
        ),
        (
            "width:300px;height:300px",
            &["min-width:0;max-width:400px>width:1e20px"],
            &[[0., 300.]],
        ),
    ]);
}

/// The base size of the first item is its contribution, so the flex fraction (§9.9.1.1) is zero
/// and the second item keeps its base size.
#[test]
fn a_huge_item_does_not_flex_the_others_in_an_auto_height() {
    for huge in [
        "flex:1 1 auto;height:1e20px",
        "flex:1 1 auto;height:1e20px>height:1e20px",
        "flex:1 1 auto>height:1e20px",
    ] {
        let mut page = Page::new();
        let container = page.column(page.body, "");
        let (own, child) = huge.split_once('>').unwrap_or((huge, ""));
        let first = page.add(container, own);
        page.add(first, child);
        let second = page.add(container, "flex:1 1 auto");
        page.add(second, "height:50px");
        page.layout();
        let height = y_and_height(&page, second, container)[1];
        assert!((height - 50.).abs() < 0.05, "{huge}: {height}");
    }
}

/// CSS Values 4 §10.12: the value of a `calc()` is clamped to the range of the property, so a
/// negative one is a basis of 0 before `box-sizing` applies.
#[test]
fn a_negative_calc_is_a_basis_of_zero() {
    for sizes in [
        "flex:1 1 0px",
        "flex:1 1 calc(10px - 30px)",
        "flex:1 1 calc(10% - 100px)",
        "flex:1 1 auto;width:0px",
        "flex:1 1 auto;width:calc(10px - 30px)",
        "flex:1 1 auto;width:calc(10% - 100px)",
    ] {
        let content_box = format!("{sizes};padding:20px");
        let border_box = format!("{sizes};padding:20px;box-sizing:border-box");
        check(&[
            // The outer base sizes are 40 and 100, and 80 more for each.
            (
                "width:300px;height:300px",
                &[&content_box, "flex:1 1 100px"],
                &[[0., 120.], [120., 180.]],
            ),
            // 0 and 100, and 100 more for each.
            (
                "width:300px;height:300px",
                &[&border_box, "flex:1 1 100px"],
                &[[0., 100.], [100., 200.]],
            ),
        ]);
    }
}
