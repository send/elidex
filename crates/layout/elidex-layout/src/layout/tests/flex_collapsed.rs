//! Collapsed flex items (CSS Flexbox 1 §4.4, §9.4 step 4): a second layout round without them,
//! in which each line is at least as large as the line that the collapsed item was in.

use super::column_flex_cross::Page;
use super::*;
use std::fmt::Write as _;

/// `(container, items, content height of the container, [x, y, width, height] of each item)`.
/// An item is measured by its border box, from the content box of the container. A collapsed
/// item stands at the main-start edge of its line.
type Case<'a> = (&'a str, &'a [&'a str], f32, &'a [[f32; 4]]);

fn rect(page: &Page, node: Entity, container: Entity) -> [f32; 4] {
    let rect = get_layout(&page.dom, node).border_box();
    let origin = get_layout(&page.dom, container).content.origin;
    [
        rect.origin.x - origin.x,
        rect.origin.y - origin.y,
        rect.size.width,
        rect.size.height,
    ]
}

/// `item>child>child` is an item with two children.
fn flex(page: &mut Page, parent: Entity, css: &str, items: &[&str]) -> (Entity, Vec<Entity>) {
    let container = page.add(parent, &format!("display:flex;{css}"));
    let items = items
        .iter()
        .map(|css| {
            let mut parts = css.split('>');
            let item = page.add(container, parts.next().unwrap());
            for child in parts {
                page.add(item, child);
            }
            item
        })
        .collect();
    (container, items)
}

/// All the differences are shown in one run.
#[track_caller]
fn check(cases: &[Case<'_>]) {
    let mut differences = String::new();
    for &(css, items, height, want) in cases {
        let mut page = Page::new();
        let body = page.body;
        let (container, nodes) = flex(&mut page, body, css, items);
        page.layout();
        let got_height = get_layout(&page.dom, container).content.size.height;
        let got: Vec<_> = nodes
            .iter()
            .map(|&node| rect(&page, node, container))
            .collect();
        let same = got.len() == want.len()
            && std::iter::once((&got_height, &height))
                .chain(got.iter().flatten().zip(want.iter().flatten()))
                .all(|(a, b)| (a - b).abs() < 0.05);
        if !same {
            write!(
                differences,
                "\n  {css} | {items:?}: got {got_height} {got:?}, want {height} {want:?}"
            )
            .unwrap();
        }
    }
    assert!(
        differences.is_empty(),
        "height, [x, y, width, height]:{differences}"
    );
}

const ITEM: &str = "width:100px;height:20px";
const COLLAPSED: &str = "width:100px;height:30px;visibility:collapse";

#[test]
fn the_other_items_get_the_free_space() {
    let collapsed = "width:100px;height:10px;visibility:collapse";
    check(&[
        (
            "width:300px",
            &["flex:1;height:20px", collapsed],
            20.,
            &[[0., 0., 300., 20.], [0., 0., 0., 10.]],
        ),
        (
            "width:300px",
            &[collapsed, "flex:1;height:20px", "flex:2;height:20px"],
            20.,
            &[
                [0., 0., 0., 10.],
                [0., 0., 100., 20.],
                [100., 0., 200., 20.],
            ],
        ),
        // Nothing has to shrink.
        (
            "width:150px",
            &[ITEM, collapsed],
            20.,
            &[[0., 0., 100., 20.], [0., 0., 0., 10.]],
        ),
    ]);
}

/// §9.7 step 4: flex factors with a sum below 1 take that part of the free space, here of the
/// space that the collapsed item left.
#[test]
fn a_factor_below_one_takes_its_part_of_the_space_that_was_left() {
    let collapsed = "width:100px;height:10px;visibility:collapse";
    check(&[(
        "width:300px",
        &["flex:0.5;height:20px", collapsed],
        20.,
        &[[0., 0., 150., 20.], [0., 0., 0., 10.]],
    )]);
}

/// The other item is 50 wide in the first round, which breaks its children into two lines.
#[test]
fn a_line_keeps_the_size_of_the_first_round() {
    let mut page = Page::new();
    let body = page.body;
    let (container, items) = flex(
        &mut page,
        body,
        "width:100px;flex-wrap:nowrap",
        &["width:50px;height:1px;visibility:collapse"],
    );
    let (inner, children) = flex(
        &mut page,
        container,
        "flex-wrap:wrap;flex:1 1 0px;min-width:0",
        &["width:50px;height:20px", "width:50px;height:20px"],
    );
    page.layout();
    let got = [items[0], inner, children[0], children[1]].map(|node| rect(&page, node, container));
    assert_eq!(get_layout(&page.dom, container).content.size.height, 40.);
    assert_eq!(
        got,
        [
            [0., 0., 0., 1.],
            [0., 0., 100., 40.],
            [0., 0., 50., 20.],
            [50., 0., 50., 20.]
        ]
    );
}

#[test]
fn the_others_are_aligned_in_the_line_of_a_taller_collapsed_item() {
    let tall = "width:50px;height:60px;visibility:collapse";
    for (align, y) in [("flex-start", 0.), ("center", 20.), ("flex-end", 40.)] {
        check(&[(
            &format!("align-items:{align}"),
            &[ITEM, tall],
            60.,
            &[[0., y, 100., 20.], [0., 0., 0., 60.]],
        )]);
    }
    check(&[
        (
            "align-items:stretch",
            &["width:100px", tall],
            60.,
            &[[0., 0., 100., 60.], [0., 0., 0., 60.]],
        ),
        // The limits of the container also hold for the line.
        (
            "max-height:50px;align-items:center",
            &[ITEM, tall],
            50.,
            &[[0., 15., 100., 20.], [0., -5., 0., 60.]],
        ),
        (
            "min-height:100px;align-items:center",
            &[ITEM, tall],
            100.,
            &[[0., 40., 100., 20.], [0., 20., 0., 60.]],
        ),
    ]);
}

/// First round: lines of 20 and 20 more each. Second round: 40 and 20, and 30 more each.
#[test]
fn the_size_of_the_first_round_is_that_of_the_stretched_line() {
    check(&[(
        "flex-wrap:wrap;width:200px;height:120px",
        &[
            ITEM,
            "width:200px;height:20px;visibility:collapse",
            "width:200px;height:20px",
        ],
        120.,
        &[[0., 0., 100., 20.], [0., 0., 0., 20.], [0., 70., 200., 20.]],
    )]);
}

#[test]
fn lines_are_broken_again() {
    let tall = "width:100px;height:40px";
    check(&[
        // The third item moves up to the first line, which stays 30 high.
        (
            "flex-wrap:wrap;width:200px",
            &[ITEM, COLLAPSED, ITEM, tall],
            70.,
            &[
                [0., 0., 100., 20.],
                [0., 0., 0., 30.],
                [100., 0., 100., 20.],
                [0., 30., 100., 40.],
            ],
        ),
        (
            "flex-wrap:wrap-reverse;width:200px;align-items:center",
            &[ITEM, COLLAPSED, ITEM, tall],
            70.,
            &[
                [0., 45., 100., 20.],
                [0., 40., 0., 30.],
                [100., 45., 100., 20.],
                [0., 0., 100., 40.],
            ],
        ),
        // Two items and one gap are 210 wide.
        (
            "flex-wrap:wrap;width:210px;row-gap:5px;column-gap:10px",
            &[ITEM, COLLAPSED, COLLAPSED, ITEM, ITEM],
            55.,
            &[
                [0., 0., 100., 20.],
                [0., 0., 0., 30.],
                [0., 0., 0., 30.],
                [110., 0., 100., 20.],
                [0., 35., 100., 20.],
            ],
        ),
        // Margins and padding of a collapsed item break no line either.
        (
            "flex-wrap:wrap;width:200px",
            &[
                ITEM,
                "width:100px;height:30px;margin:0 20px;padding:0 5px;visibility:collapse",
                ITEM,
            ],
            30.,
            &[
                [0., 0., 100., 20.],
                [0., 0., 10., 30.],
                [100., 0., 100., 20.],
            ],
        ),
    ]);
}

/// A line that is too long takes no more items, also none of size 0.
#[test]
fn a_line_can_have_only_collapsed_items() {
    let long = "flex:none;width:150px;height:20px";
    check(&[
        (
            "flex-wrap:wrap;width:100px",
            &[long, COLLAPSED],
            50.,
            &[[0., 0., 150., 20.], [0., 20., 0., 30.]],
        ),
        (
            "flex-wrap:wrap;width:100px;row-gap:10px",
            &[COLLAPSED, long],
            60.,
            &[[0., 0., 0., 30.], [0., 40., 150., 20.]],
        ),
    ]);
}

/// Items of size 0 go "onto the end of the previous line even if the last non-zero item
/// exactly 'filled up' the line" (§9.3 step 5).
#[test]
fn a_collapsed_item_stays_on_a_line_that_is_exactly_full() {
    check(&[(
        "flex-wrap:wrap;width:200px",
        &[ITEM, ITEM, COLLAPSED],
        30.,
        &[
            [0., 0., 100., 20.],
            [100., 0., 100., 20.],
            [0., 0., 0., 30.],
        ],
    )]);
}

#[test]
fn all_the_items_can_be_collapsed() {
    let small = "width:100px;height:20px;visibility:collapse";
    let row = [[0., 0., 0., 20.], [0., 0., 0., 30.]];
    check(&[
        ("width:300px", &[small, COLLAPSED], 30., &row),
        ("width:100px;flex-wrap:wrap", &[small, COLLAPSED], 30., &row),
        (
            "flex-direction:column;row-gap:10px",
            &[small, COLLAPSED],
            0.,
            &[[0., 0., 100., 0.], [0., 0., 100., 0.]],
        ),
    ]);
}

#[test]
fn a_collapsed_item_takes_no_part_in_the_main_axis() {
    let item = "width:50px;height:20px";
    let collapsed = |css: &str| format!("width:50px;height:20px;visibility:collapse;{css}");
    let gone = [0., 0., 0., 20.];
    for (container, css, box_, third) in [
        ("justify-content:space-between", "", gone, 250.),
        ("justify-content:flex-start", "margin-left:auto", gone, 50.),
        ("justify-content:flex-start", "margin:0 20px", gone, 50.),
        (
            "justify-content:flex-start",
            "padding:0 20px",
            [0., 0., 40., 20.],
            50.,
        ),
        ("column-gap:10px", "", gone, 60.),
    ] {
        check(&[(
            &format!("width:300px;{container}"),
            &[item, &collapsed(css), item],
            20.,
            &[[0., 0., 50., 20.], box_, [third, 0., 50., 20.]],
        )]);
    }
    check(&[
        (
            "width:300px;justify-content:center",
            &[&collapsed(""), item],
            20.,
            &[gone, [125., 0., 50., 20.]],
        ),
        (
            "width:300px",
            &[
                item,
                &collapsed(""),
                "width:50px;height:20px;margin-left:auto",
            ],
            20.,
            &[[0., 0., 50., 20.], gone, [250., 0., 50., 20.]],
        ),
        // The main-start edge is on the right.
        (
            "width:300px;flex-direction:row-reverse",
            &[item, &collapsed("")],
            20.,
            &[[250., 0., 50., 20.], [300., 0., 0., 20.]],
        ),
    ]);
}

/// Items with a baseline at 30 of 40 and at 15 of 20.
#[test]
fn the_baseline_of_a_collapsed_item_is_not_used() {
    let own = "display:flex;align-items:baseline;width:10px";
    // The child is an item, too: with the inherited value it has no part in the baseline.
    let child = "visibility:visible;width:10px;height:30px;margin-bottom:10px";
    let large = format!("{own};visibility:collapse>{child}");
    let small = format!("{own}>width:10px;height:15px;margin-bottom:5px");
    for (align, y) in [("baseline", 0.), ("center", 10.)] {
        let css = format!("align-items:{align}");
        check(&[(
            &css,
            &[&large, &small],
            40.,
            &[[0., 0., 0., 40.], [0., y, 10., 20.]],
        )]);
        let mut page = Page::new();
        let body = page.body;
        let (container, _) = flex(&mut page, body, &css, &[&large, &small]);
        page.layout();
        let got = get_layout(&page.dom, container).first_baseline;
        assert_eq!(got, Some(y + 15.), "{css}");
    }
}

#[test]
fn the_baseline_of_collapsed_text_is_not_used() {
    let fonts = "font-family:Arial,Helvetica,Liberation Sans,DejaVu Sans,Noto Sans";
    for (align, y) in [("baseline", 0.), ("center", 10.)] {
        let mut page = Page::new();
        let body = page.body;
        let (row, items) = flex(
            &mut page,
            body,
            &format!("align-items:{align};{fonts}"),
            &[
                "font-size:40px;line-height:40px;visibility:collapse",
                "font-size:20px;line-height:20px",
            ],
        );
        for &item in &items {
            let text = page.dom.create_text_ownerless_fixture("text");
            assert!(page.dom.append_child(item, text));
        }
        page.layout();
        let [_, got_y, _, height] = rect(&page, items[1], row);
        let own = get_layout(&page.dom, items[1]).first_baseline.unwrap();
        let row = get_layout(&page.dom, row);
        assert_eq!([row.content.size.height, got_y, height], [40., y, 20.]);
        assert_eq!(row.first_baseline, Some(y + own), "{align}");
    }
}

#[test]
fn a_column_has_the_height_of_the_others() {
    let item = "height:50px";
    let collapsed = "height:30px;margin:10px 0;padding:5px 0;visibility:collapse";
    let wide = |y, height| [0., y, 100., height];
    check(&[
        (
            "flex-direction:column;width:100px",
            &[item, collapsed],
            50.,
            &[wide(0., 50.), wide(0., 10.)],
        ),
        (
            "flex-direction:column;width:100px;row-gap:10px",
            &[item, collapsed, "height:20px"],
            80.,
            &[wide(0., 50.), wide(0., 10.), wide(60., 20.)],
        ),
        (
            "flex-direction:column;width:100px",
            &[
                "flex:1>height:50px",
                "flex:1;visibility:collapse>height:80px",
            ],
            50.,
            &[wide(0., 50.), wide(0., 0.)],
        ),
        (
            "flex-direction:column;width:100px;height:300px",
            &["flex:1", collapsed],
            300.,
            &[wide(0., 300.), wide(0., 10.)],
        ),
        // The main-start edge is at the bottom.
        (
            "flex-direction:column-reverse;width:100px",
            &[item, "height:30px;visibility:collapse"],
            50.,
            &[wide(0., 50.), wide(50., 0.)],
        ),
        (
            "flex-direction:column-reverse;width:100px;height:300px",
            &["height:30px;visibility:collapse", item],
            300.,
            &[wide(300., 0.), wide(250., 50.)],
        ),
        // The first line stays 80 wide.
        (
            "flex-flow:column wrap;width:300px;height:100px;align-content:flex-start",
            &[
                "width:40px;height:60px",
                "width:80px;height:30px;visibility:collapse",
                "width:40px;height:60px",
            ],
            100.,
            &[[0., 0., 40., 60.], [0., 0., 80., 0.], [80., 0., 40., 60.]],
        ),
    ]);
}

#[test]
fn lines_follow_the_order_property() {
    check(&[
        (
            "width:300px",
            &[
                "order:2;width:50px;height:20px",
                "order:1;width:60px;height:20px;visibility:collapse",
                "order:0;width:70px;height:20px",
            ],
            20.,
            &[[70., 0., 50., 20.], [0., 0., 0., 20.], [0., 0., 70., 20.]],
        ),
        (
            "width:200px;flex-wrap:wrap",
            &[
                "order:3;width:100px;height:20px",
                "order:2;width:100px;height:30px;visibility:collapse",
                "order:1;width:100px;height:20px",
            ],
            30.,
            &[
                [100., 0., 100., 20.],
                [0., 0., 0., 30.],
                [0., 0., 100., 20.],
            ],
        ),
    ]);
}

#[test]
fn a_container_with_a_collapsed_item_in_other_containers() {
    for (outer, inner) in [
        ("display:block", ""),
        ("display:block", "display:inline-flex;width:300px"),
        ("display:grid", ""),
        ("display:flex", "flex:1"),
        ("display:flex;flex-direction:column", ""),
        // The outer container has a second round of its own.
        ("display:flex", "flex:1;visibility:visible"),
    ] {
        let mut page = Page::new();
        let body = page.body;
        let outer_node = page.add(body, &format!("width:300px;{outer}"));
        if inner.contains("visibility") {
            page.add(outer_node, COLLAPSED);
        }
        let items = [
            "flex:1;height:20px",
            "width:100px;height:60px;visibility:collapse",
        ];
        let (container, items) = flex(&mut page, outer_node, inner, &items);
        page.layout();
        assert_eq!(
            [container, items[0], items[1]].map(|node| rect(&page, node, outer_node)),
            [[0., 0., 300., 60.], [0., 0., 300., 20.], [0., 0., 0., 60.]],
            "{outer} | {inner}"
        );
    }
}

/// `(line, item)` of the break token that starts each fragment, with 100px of room.
fn breaks(css: &str, items: &[&str]) -> Vec<Option<(usize, usize)>> {
    use elidex_layout_block::{BreakTokenData, FragmentainerContext, FragmentationType};
    let mut page = Page::new();
    let body = page.body;
    let (container, _) = flex(&mut page, body, css, items);
    page.resolve_styles();
    let fonts = FontDatabase::new();
    let containing = CssSize {
        width: 100.,
        height: None,
    };
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::horizontal(containing),
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing,
        offset: Point::ZERO,
        font_db: &fonts,
        depth: 0,
        float_ctx: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        probe: elidex_layout_block::Probe::No,
    };
    let room = FragmentainerContext {
        available_block_size: 100.,
        fragmentation_type: FragmentationType::Page,
    };
    layout_fragmented_with_tokens(&mut page.dom, container, &input, room)
        .1
        .iter()
        .map(|token| match token.as_ref()?.mode_data {
            Some(BreakTokenData::Flex {
                line_index,
                item_index,
                ..
            }) => Some((line_index, item_index)),
            _ => None,
        })
        .collect()
}

/// Break tokens count lines and items without the collapsed ones on every page.
#[test]
fn pages_go_on_at_the_next_item_that_is_not_collapsed() {
    let item = "width:100px;height:60px";
    let collapsed = "width:100px;height:60px;visibility:collapse";
    let gone = "display:none";
    for (css, second, third) in [
        ("width:100px;flex-wrap:wrap", (1, 0), (2, 0)),
        ("width:100px;flex-direction:column", (0, 1), (0, 2)),
    ] {
        let got = breaks(css, &[item, collapsed, item, collapsed, item]);
        assert_eq!(got, breaks(css, &[item, gone, item, gone, item]), "{css}");
        assert_eq!(got, [None, Some(second), Some(third)], "{css}");
    }

    let mut page = Page::new();
    let body = page.body;
    flex(
        &mut page,
        body,
        "width:100px;flex-wrap:wrap",
        &[item, collapsed, item],
    );
    page.resolve_styles();
    let pages = elidex_style::page::fixture(400.0, 200.0, 50.0, "");
    assert_eq!(
        layout_paged(&mut page.dom, &pages, &FontDatabase::new()).len(),
        2
    );
}

/// How often the item `tracked` is laid out.
fn layouts(items: &[&str], tracked: usize) -> usize {
    let mut page = Page::new();
    let body = page.body;
    let (_, nodes) = flex(&mut page, body, "width:300px", items);
    TRACK_CHILD.set(Some(nodes[tracked]));
    TRACK_TOTAL.set(0);
    page.layout();
    TRACK_CHILD.set(None);
    TRACK_TOTAL.get()
}

#[test]
fn only_a_collapsed_item_makes_a_second_round() {
    let auto = "flex:1>height:20px";
    let stated = "flex:1;height:20px>height:20px";
    let collapsed = "width:100px;visibility:collapse>height:30px";
    // Cross size and position.
    assert_eq!(layouts(&[auto, "width:100px>height:30px"], 0), 2);
    assert_eq!(layouts(&[stated, "width:100px>height:30px"], 0), 1);
    // The cross size once more, if it is not stated.
    assert_eq!(layouts(&[auto, collapsed], 0), 3);
    assert_eq!(layouts(&[stated, collapsed], 0), 1);
    assert_eq!(layouts(&[auto, collapsed], 1), 2);
}

/// The collapsed item has a width of 0, and a child with a stated width lies over the visible
/// item. Both are invisible and take no hit.
#[test]
fn a_collapsed_item_and_its_child_are_not_hit() {
    for (child, width) in [("height:60px", 0.), ("width:100px;height:60px", 100.)] {
        let mut page = Page::new();
        let body = page.body;
        let collapsed = format!("width:100px;height:60px;visibility:collapse>{child}");
        let (row, items) = flex(
            &mut page,
            body,
            "width:300px",
            &["width:50px;height:20px", &collapsed],
        );
        page.layout();
        let child = page.dom.composed_children(items[1])[0];
        assert_eq!(rect(&page, items[1], row), [0., 0., 0., 60.]);
        assert_eq!(rect(&page, child, row), [0., 0., width, 60.]);
        let hit =
            |x, y| crate::hit_test(&page.dom, Point::new(x, y)).map(|hit| hit.target.entity());
        assert_eq!(hit(0., 0.), Some(items[0]), "{width}");
        assert_eq!(hit(10., 10.), Some(items[0]), "{width}");
        assert_eq!(hit(60., 10.), Some(row), "{width}");
        assert_eq!(hit(10., 40.), Some(row), "{width}");
    }
}
