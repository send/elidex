//! The automatic minimum size of flex items (CSS Flexbox 1 §4.5) where the main axis is the
//! inline axis of the item: its min-content size, or its preferred or maximum size if that is
//! smaller. The block axis of a column is in `column_flex_main`.

use super::column_flex_cross::Page;
use super::*;
use std::fmt::Write as _;

/// `(container, items, main size of the content box of each item)`. `item>child>child` is an
/// item with two children. The items have `min-width: auto; min-height: auto` unless they
/// say something else.
type Case<'a> = (&'a str, &'a [&'a str], &'a [f32]);

/// The first item of a container that is 30px long: the next item shrinks to its minimum.
const FULL: &str = "flex:none;width:30px;height:30px";
const IB80: &str = "display:inline-block;width:80px;height:20px";

fn add_item(page: &mut Page, container: Entity, css: &str) -> Entity {
    let mut parts = css.split('>');
    let own = parts.next().unwrap_or_default();
    let item = page.add(container, own);
    for child in parts {
        page.add(item, child);
    }
    item
}

/// Lay out one flex container in the body per case and compare the widths, or the heights,
/// of the items. All the differences are shown in one run.
#[track_caller]
fn check(horizontal: bool, cases: &[Case<'_>]) {
    let mut differences = String::new();
    for &(css, items, want) in cases {
        let mut page = Page::new();
        let container = page.add(page.body, &format!("display:flex;{css}"));
        let nodes: Vec<_> = items
            .iter()
            .map(|css| add_item(&mut page, container, css))
            .collect();
        page.layout();
        let got: Vec<_> = nodes
            .iter()
            .map(|&node| {
                let size = get_layout(&page.dom, node).content.size;
                if horizontal {
                    size.width
                } else {
                    size.height
                }
            })
            .collect();
        let same = got.len() == want.len() && got.iter().zip(want).all(|(a, b)| approx_eq(*a, *b));
        if !same {
            write!(
                differences,
                "\n  {css} | {items:?}: got {got:?}, want {want:?}"
            )
            .unwrap();
        }
    }
    assert!(differences.is_empty(), "main sizes:{differences}");
}

#[test]
fn an_item_does_not_shrink_below_its_min_content_width() {
    const TWO: &str = ">display:inline-block;width:40px;height:20px\
                       >display:inline-block;width:40px;height:20px";
    check(
        true,
        &[
            ("width:50px", &[&format!(">{IB80}")], &[80.]),
            ("width:50px", &[">width:80px;height:20px"], &[80.]),
            // The line can break between the two boxes.
            ("width:30px", &[TWO], &[40.]),
            ("width:60px", &[TWO], &[60.]),
            // The minimum also holds without shrinking: the base size is 0.
            ("width:50px", &[&format!("flex:1>{IB80}")], &[80.]),
        ],
    );
}

#[test]
fn the_longest_word_is_the_minimum_of_text() {
    const FONTS: &str = "font-family:Arial,Helvetica,Liberation Sans,DejaVu Sans,Noto Sans";
    let mut page = Page::new();
    let float = page.add(page.body, &format!("float:left;{FONTS}"));
    let container = page.add(page.body, "display:flex;clear:both;width:10px");
    let item = add_item(&mut page, container, FONTS);
    for (parent, content) in [(float, "elephant"), (item, "an elephant in it")] {
        let text = page.dom.create_text_ownerless_fixture(content);
        assert!(page.dom.append_child(parent, text));
    }
    page.layout();
    let [word, item] = [float, item].map(|node| get_layout(&page.dom, node).content.size.width);
    assert!(word > 20., "{word}");
    assert!(approx_eq(item, word), "{item}, not {word}");
}

#[test]
fn the_preferred_and_the_maximum_width_cap_the_minimum() {
    check(
        true,
        &[
            (
                "width:30px",
                &["width:100px>width:40px;height:20px"],
                &[40.],
            ),
            (
                "width:30px",
                &["width:100px>width:120px;height:20px"],
                &[100.],
            ),
            (
                "width:30px",
                &["max-width:60px>width:80px;height:20px"],
                &[60.],
            ),
            (
                "width:30px",
                &["min-width:0;width:100px>width:40px;height:20px"],
                &[30.],
            ),
            ("width:80px", &["width:100px;height:20px"], &[80.]),
            // Percentages of 30: 60, 60, 15 and 15.
            ("width:30px", &["width:200%>width:80px;height:20px"], &[60.]),
            ("width:30px", &["width:200%>width:40px;height:20px"], &[40.]),
            ("width:30px", &["width:50%>width:80px;height:20px"], &[15.]),
            (
                "width:30px",
                &["max-width:50%>width:80px;height:20px"],
                &[15.],
            ),
        ],
    );
}

/// The content boxes; the edges are 20px in all.
#[test]
fn the_minimum_is_a_content_box_size() {
    check(
        true,
        &[
            (
                "width:30px",
                &["padding:0 10px>width:40px;height:20px"],
                &[40.],
            ),
            (
                "width:30px",
                &["padding:0 10px;width:100px>width:40px;height:20px"],
                &[40.],
            ),
            (
                "width:30px",
                &["box-sizing:border-box;padding:0 10px>width:40px;height:20px"],
                &[40.],
            ),
            (
                "width:30px",
                &["box-sizing:border-box;padding:0 10px;width:100px>width:40px;height:20px"],
                &[40.],
            ),
            // The preferred and the maximum content width are 50 - 20.
            (
                "width:30px",
                &["box-sizing:border-box;padding:0 10px;width:50px>width:40px;height:20px"],
                &[30.],
            ),
            (
                "width:30px",
                &["box-sizing:border-box;padding:0 10px;max-width:50px>width:40px;height:20px"],
                &[30.],
            ),
            // No content: the item shrinks to 80 - 20.
            (
                "width:80px",
                &["box-sizing:border-box;padding-left:20px;width:100px;height:20px"],
                &[60.],
            ),
        ],
    );
}

#[test]
fn a_main_axis_scroll_container_has_no_automatic_minimum() {
    for (overflow, row, column) in [
        ("visible", 40., 40.),
        ("clip", 40., 40.),
        ("clip scroll", 40., 0.),
        ("scroll clip", 0., 40.),
        ("hidden clip", 0., 40.),
        ("clip hidden", 40., 0.),
        ("hidden", 0., 0.),
        ("scroll", 0., 0.),
        ("auto", 0., 0.),
    ] {
        let item = format!("overflow:{overflow};width:100px>width:40px;height:20px");
        check(true, &[("width:30px", &[FULL, &item], &[30., row])]);
        let item = format!("overflow:{overflow};height:100px>width:20px;height:40px");
        check(
            false,
            &[(
                "flex-direction:column;height:30px",
                &[FULL, &item],
                &[30., column],
            )],
        );
    }
}

#[test]
fn a_nested_container_has_the_minimum_of_its_content() {
    check(
        true,
        &[
            (
                "width:30px",
                &["display:flex>width:80px;height:20px"],
                &[80.],
            ),
            (
                "width:30px",
                &["display:flex;width:100px>width:80px;height:20px"],
                &[80.],
            ),
            // One item in each line.
            (
                "width:30px",
                &["display:flex;flex-wrap:wrap>width:40px;height:20px>width:40px;height:20px"],
                &[40.],
            ),
            (
                "width:30px",
                &["display:grid>width:80px;height:20px"],
                &[80.],
            ),
            (
                "width:30px",
                &["display:table>width:80px;height:20px"],
                &[80.],
            ),
        ],
    );
}

/// The natural size is 60 x 30. A stated height gives the width through the ratio, as content
/// size and as transferred size.
#[test]
fn an_image_has_its_natural_or_transferred_width() {
    let mut differences = String::new();
    for (css, want) in [
        ("", 60.),
        ("width:100px", 60.),
        ("width:40px", 40.),
        ("height:15px", 30.),
        ("width:100px;height:15px", 30.),
        // 15 of the height of the container.
        ("width:100px;height:50%", 30.),
        ("height:60px", 120.),
        ("width:100px;height:60px", 100.),
        ("max-height:15px", 30.),
    ] {
        let mut page = Page::new();
        let container = page.add(
            page.body,
            "display:flex;width:30px;height:30px;align-items:flex-start",
        );
        let item = add_item(&mut page, container, css);
        let image = elidex_ecs::ImageData {
            width: 60,
            height: 30,
            pixels: vec![0; 7200].into(),
        };
        page.dom.set_image_fixture(item, Some(image));
        page.layout();
        let got = get_layout(&page.dom, item).content.size.width;
        if !approx_eq(got, want) {
            write!(differences, "\n{css}: {got}, not {want}").unwrap();
        }
    }
    assert!(differences.is_empty(), "{differences}");
}

/// Both items would shrink to 50. The first stops at 80, and the second takes the rest
/// (§9.7).
#[test]
fn the_other_items_shrink_more_when_one_stops_at_its_minimum() {
    check(
        true,
        &[
            (
                "width:100px",
                &[
                    "width:100px>width:80px;height:20px",
                    "width:100px>width:10px;height:20px",
                ],
                &[80., 20.],
            ),
            (
                "width:100px",
                &[
                    "flex-basis:100px>width:80px;height:20px",
                    "flex-basis:100px>width:10px;height:20px",
                ],
                &[80., 20.],
            ),
        ],
    );
}

#[test]
fn a_vertical_inline_axis_has_the_same_rule() {
    const BOX: &str = ">display:inline-block;width:20px;height:40px";
    let boxes = BOX.repeat(3);
    check(
        false,
        &[
            (
                "flex-direction:column;width:120px;height:30px",
                &[FULL, &format!("writing-mode:vertical-lr{boxes}")],
                &[30., 40.],
            ),
            (
                "flex-direction:column;width:120px;height:30px",
                &[
                    FULL,
                    &format!("writing-mode:vertical-lr;height:100px{boxes}"),
                ],
                &[30., 40.],
            ),
            (
                "flex-direction:column;width:120px;height:30px",
                &[
                    FULL,
                    &format!("writing-mode:vertical-lr;max-height:35px{boxes}"),
                ],
                &[30., 35.],
            ),
            // A row whose main axis is vertical.
            (
                "writing-mode:vertical-rl;width:200px;height:50px",
                &[">display:inline-block;width:20px;height:80px"],
                &[80.],
            ),
        ],
    );
}

/// CSS Flexbox 1 §4.5: a vertical item's content width excludes its
/// preferred width. The border box includes its padding exactly once.
#[test]
fn a_vertical_item_in_a_row_has_the_width_of_a_layout() {
    let row = "width:30px;height:200px";
    let item = "writing-mode:vertical-lr;width:100px";
    let child = "display:inline-block;width:20px;height:40px";
    check(
        true,
        &[
            (
                row,
                &[FULL, &format!("writing-mode:vertical-lr>{child}")],
                &[30., 20.],
            ),
            (row, &[FULL, &format!("{item}>{child}")], &[30., 20.]),
            (row, &[&format!("{item}>{child}")], &[30.]),
            (
                row,
                &[
                    FULL,
                    &format!("{item};box-sizing:border-box;padding:0 5px>{child}"),
                ],
                &[30., 20.],
            ),
        ],
    );
}

/// CSS Flexbox 1 §4.5. Only an explicit zero opts out of the content minimum here.
#[test]
fn the_initial_minimum_is_automatic() {
    check(
        true,
        &[
            (
                "width:50px",
                &[&format!("min-width:initial>{IB80}")],
                &[80.],
            ),
            ("width:50px", &[&format!("min-width:0>{IB80}")], &[50.]),
            (
                "width:30px",
                &["min-width:initial;width:100px>width:40px;height:20px"],
                &[40.],
            ),
            (
                "width:30px",
                &["min-width:0;width:100px>width:40px;height:20px"],
                &[30.],
            ),
        ],
    );
}
