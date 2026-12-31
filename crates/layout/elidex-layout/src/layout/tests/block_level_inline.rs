//! The inline size and the inline margins of a block-level box in normal flow (CSS 2 §10.3.3,
//! §10.4), one case for each formatter that lays such a box out.

use super::*;
use elidex_layout_block::{FragmentainerContext, FragmentationType, PercentageBasis};
use elidex_plugin::{
    AlignItems, BoxSizing, CaptionSide, ColumnSpan, Direction, EdgeSizes, FlexDirection, FlexWrap,
    Float, GridTrackList, JustifyContent, JustifySelf, Rect, TrackSize, WritingMode,
};
use Dimension::{Auto, Length, Percentage};

const CONTAINER: f32 = 1200.;

const FORMATTERS: [&str; 5] = ["block", "flex", "grid", "table", "multicol"];
/// The formatters whose `auto` size fills the containing block; that of a table is the size of
/// its content (CSS Tables 3 §3.9.1).
const FILLING: [&str; 4] = ["block", "flex", "grid", "multicol"];

fn columns(width: f32) -> GridTrackList {
    GridTrackList::Explicit(TrackSection::from_tracks(vec![TrackSize::Length(width)]))
}

fn displayed(display: Display) -> ComputedStyle {
    ComputedStyle {
        display,
        ..Default::default()
    }
}

fn block() -> ComputedStyle {
    displayed(Display::Block)
}

fn sized(width: f64, height: f64) -> ComputedStyle {
    ComputedStyle {
        width: Length(width),
        height: Length(height),
        ..block()
    }
}

fn rtl() -> ComputedStyle {
    ComputedStyle {
        direction: Direction::Rtl,
        ..block()
    }
}

/// A vertical containing block, 1200px along its inline axis.
fn vertical_parent() -> ComputedStyle {
    ComputedStyle {
        writing_mode: WritingMode::VerticalLr,
        height: Length(1200.),
        ..block()
    }
}

/// The style that sends a block-level box to `formatter`.
fn container_style(formatter: &str) -> ComputedStyle {
    let mut style = block();
    match formatter {
        "block" => {}
        "flex" => style.display = Display::Flex,
        "grid" => {
            style.display = Display::Grid;
            style.grid_template_columns = columns(10.);
        }
        "table" => style.display = Display::Table,
        "multicol" => style.column_count = Some(2),
        _ => unreachable!("{formatter}"),
    }
    style
}

fn child(dom: &mut EcsDom, parent: Entity, tag: &str, style: ComputedStyle) -> Entity {
    let entity = dom.create_element_ownerless_fixture(tag, Attributes::default());
    assert!(dom.append_child(parent, entity));
    dom.world_mut().insert_one(entity, style).unwrap();
    entity
}

/// Put `content` in `container`, in a table inside a row and a cell of the same writing mode.
fn fill(dom: &mut EcsDom, container: Entity, formatter: &str, content: ComputedStyle) {
    let mut parent = container;
    if formatter == "table" {
        for display in [Display::TableRow, Display::TableCell] {
            let part = ComputedStyle {
                writing_mode: content.writing_mode,
                ..displayed(display)
            };
            parent = child(dom, parent, "div", part);
        }
    }
    child(dom, parent, "div", content);
}

/// A document whose body is 1200px wide.
fn page() -> (EcsDom, Entity) {
    let (mut dom, _, _, body) = build_styled_dom();
    dom.world_mut().insert_one(body, block()).unwrap();
    (dom, body)
}

fn run(dom: &mut EcsDom) {
    layout_tree(dom, Size::new(CONTAINER, 900.), &FontDatabase::new());
}

/// Lay out a box of `formatter` with a 10 x 10 block in it, in a block with the style `parent`.
fn laid_out(
    formatter: &str,
    parent: &ComputedStyle,
    edit: &dyn Fn(&mut ComputedStyle),
) -> LayoutBox {
    laid_out_with(formatter, parent, edit, Some(sized(10., 10.)))
}

/// The same with `content` in the box.
fn laid_out_with(
    formatter: &str,
    parent: &ComputedStyle,
    edit: &dyn Fn(&mut ComputedStyle),
    content: Option<ComputedStyle>,
) -> LayoutBox {
    let (mut dom, body) = page();
    let parent = child(&mut dom, body, "div", parent.clone());
    let mut style = container_style(formatter);
    edit(&mut style);
    let container = child(&mut dom, parent, "div", style);
    if let Some(content) = content {
        fill(&mut dom, container, formatter, content);
    }
    run(&mut dom);
    get_layout(&dom, container)
}

/// Collect every formatter that differs, so that one failure does not hide the others.
#[track_caller]
fn compare(formatters: &[&str], expected: [f32; 2], what: &str, actual: impl Fn(&str) -> [f32; 2]) {
    let wrong: Vec<String> = formatters
        .iter()
        .filter_map(|formatter| {
            let actual = actual(formatter);
            let same = actual
                .iter()
                .zip(expected)
                .all(|(actual, expected)| (actual - expected).abs() < 0.05);
            (!same).then(|| format!("{formatter}: {what} is {actual:?}, not {expected:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// The x and the width of the border box, in a 1200px block.
#[track_caller]
fn check(formatters: &[&str], expected: [f32; 2], edit: impl Fn(&mut ComputedStyle)) {
    compare(formatters, expected, "[x, width]", |formatter| {
        let border = laid_out(formatter, &block(), &edit).border_box();
        [border.origin.x, border.size.width]
    });
}

/// The left and the right margin, in a 1200px block with the style `parent`.
#[track_caller]
fn check_margins(
    formatters: &[&str],
    parent: &ComputedStyle,
    expected: [f32; 2],
    edit: impl Fn(&mut ComputedStyle),
) {
    compare(formatters, expected, "[left, right]", |formatter| {
        let margin = laid_out(formatter, parent, &edit).margin;
        [margin.left, margin.right]
    });
}

/// The y and the height of the border box of a `vertical-lr` box.
#[track_caller]
fn check_vertical(
    formatters: &[&str],
    parent: &ComputedStyle,
    expected: [f32; 2],
    edit: impl Fn(&mut ComputedStyle),
) {
    compare(formatters, expected, "[y, height]", |formatter| {
        let border = laid_out(formatter, parent, &|style| {
            style.writing_mode = WritingMode::VerticalLr;
            edit(style);
        })
        .border_box();
        [border.origin.y, border.size.height]
    });
}

fn centred(style: &mut ComputedStyle) {
    style.margin_left = Auto;
    style.margin_right = Auto;
}

fn centred_vertically(style: &mut ComputedStyle) {
    style.margin_top = Auto;
    style.margin_bottom = Auto;
}

/// CSS 2 §10.4 step 2 applies §10.3.3 again with `max-width` as the computed `width`, so both
/// `auto` margins get half of the free space.
#[test]
fn auto_width_under_max_width_is_centred() {
    check(&FILLING, [200., 800.], |s| {
        centred(s);
        s.max_width = Length(800.);
    });
}

/// The same limit on a stated `width`, which a table takes as well.
#[test]
fn stated_width_over_max_width_is_centred() {
    check(&FORMATTERS, [200., 800.], |s| {
        centred(s);
        s.width = Length(1000.);
        s.max_width = Length(800.);
    });
}

/// CSS 2 §10.3.3, no limit in play.
#[test]
fn stated_width_is_centred() {
    check(&FORMATTERS, [200., 800.], |s| {
        centred(s);
        s.width = Length(800.);
    });
}

/// CSS 2 §10.4 step 3; for a table the used min-width of CSS Tables 3 §3.9.1.
#[test]
fn min_width_wins_over_a_smaller_width() {
    check(&FORMATTERS, [0., 300.], |s| {
        s.width = Length(100.);
        s.min_width = Length(300.);
    });
}

/// Step 3 comes after step 2, so the minimum also wins over the maximum.
#[test]
fn min_width_wins_over_max_width() {
    check(&FORMATTERS, [450., 300.], |s| {
        centred(s);
        s.width = Length(100.);
        s.min_width = Length(300.);
        s.max_width = Length(100.);
    });
}

/// The margin that gives way is on the end side of the containing block, whatever the
/// direction of the box itself (CSS 2 §10.3.3).
#[test]
fn the_direction_of_the_containing_block_decides() {
    compare(&FORMATTERS, [400., 800.], "[x, width]", |formatter| {
        let border = laid_out(formatter, &rtl(), &|s| s.width = Length(800.)).border_box();
        [border.origin.x, border.size.width]
    });
    check(&FORMATTERS, [0., 800.], |s| {
        s.direction = Direction::Rtl;
        s.width = Length(800.);
    });
}

/// The x of the border boxes of `html`, the last body and the block in it, on screen and on a
/// page with the same width.
#[track_caller]
fn check_root(html: &ComputedStyle, bodies: &[ComputedStyle], expected: [f32; 3]) {
    for paged in [false, true] {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let html = child(&mut dom, document, "html", html.clone());
        let mut last = html;
        for style in bodies {
            last = child(&mut dom, html, "body", style.clone());
        }
        let inner = child(&mut dom, last, "div", sized(300., 10.));
        let start = if paged {
            let pages = super::fragmentation::make_page_ctx(CONTAINER + 100., 1000.);
            assert_eq!(
                layout_paged(&mut dom, &pages, &FontDatabase::new()).len(),
                1
            );
            50.
        } else {
            run(&mut dom);
            0.
        };
        let actual = [html, last, inner]
            .map(|entity| get_layout(&dom, entity).border_box().origin.x - start);
        assert_eq!(actual, expected, "paged: {paged}");
    }
}

/// CSS Writing Modes 4 §§8, 8.1: the direction of the first body that is displayed is that of
/// the initial containing block and the used one of `html`.
#[test]
fn the_principal_direction_places_the_root_and_the_body() {
    let body = ComputedStyle {
        width: Length(800.),
        ..rtl()
    };
    check_root(&block(), std::slice::from_ref(&body), [0., 400., 900.]);
    let html = ComputedStyle {
        width: Length(800.),
        ..block()
    };
    check_root(&html, &[rtl()], [400., 400., 900.]);
    check_root(
        &block(),
        &[displayed(Display::None), body],
        [0., 400., 900.],
    );
}

/// CSS 2 §10.3.3 with no room: the `auto` margin is treated as zero, and then the margin on the
/// end side of the containing block gives way, here the stated 50px.
#[test]
fn one_auto_margin_is_zero_when_the_box_is_too_wide() {
    check(&FORMATTERS, [0., 1300.], |s| {
        s.width = Length(1300.);
        s.margin_left = Auto;
        s.margin_right = Length(50.);
    });
}

/// The four ways to state the margins of a box 100px wider than its containing block.
#[test]
fn a_box_that_is_too_wide_sticks_out_at_the_end_side() {
    for (left, right, ltr, reversed) in [
        (Auto, Auto, [0., -100.], [-100., 0.]),
        (Auto, Length(50.), [0., -100.], [-150., 50.]),
        (Length(50.), Auto, [50., -150.], [-100., 0.]),
        (Length(10.), Length(10.), [10., -110.], [-110., 10.]),
    ] {
        for (parent, expected) in [(block(), ltr), (rtl(), reversed)] {
            check_margins(&FORMATTERS, &parent, expected, |s| {
                s.width = Length(1300.);
                s.margin_left = left.clone();
                s.margin_right = right.clone();
            });
        }
    }
}

#[test]
fn one_auto_margin_takes_all_the_free_space() {
    check_margins(&FORMATTERS, &block(), [350., 50.], |s| {
        s.width = Length(1000.);
        s.max_width = Length(800.);
        s.margin_left = Auto;
        s.margin_right = Length(50.);
    });
    check_margins(&FILLING, &block(), [350., 50.], |s| {
        s.max_width = Length(800.);
        s.margin_left = Auto;
        s.margin_right = Length(50.);
    });
}

/// CSS 2 §10.4 step 3 applies §10.3.3 again, now with no room.
#[test]
fn a_minimum_wider_than_the_containing_block_leaves_no_auto_margin() {
    let limited = |s: &mut ComputedStyle| {
        centred(s);
        s.min_width = Length(1300.);
    };
    check(&FILLING, [0., 1300.], limited);
    check_margins(&FILLING, &block(), [0., -100.], limited);
    check_margins(&FORMATTERS, &block(), [0., -100.], |s| {
        limited(s);
        s.width = Length(100.);
    });
}

/// CSS 2 §10.3.4: the size is that of an inline replaced box, the margins are solved as those
/// of any block-level box.
#[test]
fn a_block_image_is_centred() {
    for (natural, width, max_width) in [
        (800, Auto, Auto),
        (60, Length(800.), Auto),
        (1000, Auto, Length(800.)),
    ] {
        let (mut dom, body) = page();
        let mut style = ComputedStyle {
            width,
            max_width,
            ..block()
        };
        centred(&mut style);
        let image = child(&mut dom, body, "img", style);
        dom.set_image_fixture(
            image,
            Some(elidex_ecs::ImageData {
                width: natural,
                height: 1,
                pixels: vec![0; natural as usize * 4].into(),
            }),
        );
        run(&mut dom);
        let border = get_layout(&dom, image).border_box();
        assert_eq!(
            (border.origin.x, border.size.width),
            (200., 800.),
            "natural width {natural}"
        );
    }
}

/// CSS Writing Modes 4 §7.1: §10.3 applies to the vertical axis.
#[test]
fn the_rule_follows_a_vertical_inline_axis() {
    let limited = |s: &mut ComputedStyle| {
        centred_vertically(s);
        s.max_height = Length(800.);
    };
    check_vertical(&FILLING, &vertical_parent(), [200., 800.], limited);
    check_vertical(&FORMATTERS, &vertical_parent(), [200., 800.], |s| {
        limited(s);
        s.height = Length(1000.);
    });
    check_vertical(&FILLING, &vertical_parent(), [0., 1200.], |_| {});
}

/// The cells of a vertical table are inside it, where its margins put it.
#[test]
fn the_cells_of_a_vertical_table_move_with_it() {
    let (mut dom, body) = page();
    let parent = child(&mut dom, body, "div", vertical_parent());
    let vertical = |display| ComputedStyle {
        writing_mode: WritingMode::VerticalLr,
        ..displayed(display)
    };
    let mut style = ComputedStyle {
        height: Length(800.),
        margin_left: Length(30.),
        ..vertical(Display::Table)
    };
    centred_vertically(&mut style);
    let table = child(&mut dom, parent, "div", style);
    let row = child(&mut dom, table, "div", vertical(Display::TableRow));
    let cell = child(&mut dom, row, "div", vertical(Display::TableCell));
    child(&mut dom, cell, "div", sized(10., 10.));
    run(&mut dom);
    for entity in [table, row, cell] {
        let origin = get_layout(&dom, entity).border_box().origin;
        assert_eq!(origin, Point::new(30., 200.));
    }
}

/// CSS Writing Modes 4 §7.3, CSS 2 §10.6.3: on the block axis of the containing block `auto`
/// margins are 0.
#[test]
fn auto_margins_on_the_block_axis_of_the_containing_block_are_zero() {
    let parent = ComputedStyle {
        height: Length(900.),
        ..block()
    };
    check_vertical(&FORMATTERS, &parent, [0., 300.], |s| {
        centred_vertically(s);
        s.height = Length(300.);
    });
}

/// `auto` margins of a float and of an inline-level box are 0 (CSS 2 §10.3.5, §10.3.9).
#[test]
fn boxes_out_of_block_flow_do_not_take_the_free_space() {
    let limited = |s: &mut ComputedStyle| {
        centred(s);
        s.max_width = Length(800.);
    };
    check_margins(&FORMATTERS, &block(), [0., 0.], |s| {
        limited(s);
        s.float = Float::Left;
    });
    for display in [Display::InlineBlock, Display::InlineFlex] {
        check_margins(&["block"], &block(), [0., 0.], |s| {
            limited(s);
            s.display = display;
        });
    }
}

/// An absolutely positioned box has an equation of its own (CSS 2 §10.3.7), and what is in it
/// moves with it.
#[test]
fn an_absolutely_positioned_box_keeps_the_margins_of_its_own_equation() {
    for formatter in FORMATTERS {
        let (mut dom, body) = page();
        let parent = child(
            &mut dom,
            body,
            "div",
            ComputedStyle {
                position: Position::Relative,
                height: Length(100.),
                ..block()
            },
        );
        let mut style = ComputedStyle {
            position: Position::Absolute,
            left: Length(0.),
            right: Length(100.),
            width: Length(800.),
            ..container_style(formatter)
        };
        centred(&mut style);
        let container = child(&mut dom, parent, "div", style);
        fill(&mut dom, container, formatter, sized(10., 10.));
        run(&mut dom);
        let lb = get_layout(&dom, container);
        assert_eq!(
            (lb.content.origin.x, lb.margin.left, lb.margin.right),
            (150., 150., 150.),
            "{formatter}"
        );
        let mut inner = container;
        while let Some(next) = dom.get_first_child(inner) {
            inner = next;
            let x = get_layout(&dom, inner).content.origin.x;
            assert_eq!(x, 150., "{formatter}");
        }
    }
}

/// The box and what is in it stay where the equations of CSS 2 §10.3.7 and §10.6.4 put them, in
/// every writing mode: with stated margins, and with `auto` ones between two insets.
#[test]
fn an_absolutely_positioned_box_and_its_content_agree_in_every_writing_mode() {
    for mode in [
        WritingMode::HorizontalTb,
        WritingMode::VerticalLr,
        WritingMode::VerticalRl,
    ] {
        for (auto, margin, origin) in [
            (false, [40., 0., 0., 30.], Point::new(57., 48.)),
            (true, [98.5, 146.5, 98.5, 146.5], Point::new(153.5, 101.5)),
        ] {
            let (mut dom, body) = page();
            let parent = ComputedStyle {
                position: Position::Relative,
                writing_mode: mode,
                ..sized(1200., 500.)
            };
            let parent = child(&mut dom, body, "div", parent);
            let mut style = ComputedStyle {
                position: Position::Absolute,
                writing_mode: mode,
                ..sized(800., 200.)
            };
            style.padding.left = Length(7.);
            style.padding.top = Length(3.);
            if auto {
                centred(&mut style);
                centred_vertically(&mut style);
                (style.left, style.right) = (Length(0.), Length(100.));
                (style.top, style.bottom) = (Length(0.), Length(100.));
            } else {
                (style.left, style.top) = (Length(20.), Length(5.));
                (style.margin_left, style.margin_top) = (Length(30.), Length(40.));
            }
            let positioned = child(&mut dom, parent, "div", style);
            let inner = child(&mut dom, positioned, "div", sized(10., 10.));
            run(&mut dom);
            let lb = get_layout(&dom, positioned);
            assert_eq!(
                (lb.content, lb.margin),
                (
                    Rect::new(origin.x, origin.y, 800., 200.),
                    EdgeSizes::new(margin[0], margin[1], margin[2], margin[3])
                ),
                "{mode:?}, auto: {auto}"
            );
            // In vertical-rl the first child should start at the right edge
            // (`#11-vertical-rl-reversed-block-progression`).
            assert_eq!(
                get_layout(&dom, inner).content.origin,
                origin,
                "{mode:?}, auto: {auto}"
            );
        }
    }
}

/// A fixed box with `auto` insets in it takes its static position from the final place.
#[test]
fn a_fixed_box_in_an_absolutely_positioned_box_has_its_final_static_position() {
    let (mut dom, body) = page();
    let positioned = child(
        &mut dom,
        body,
        "div",
        ComputedStyle {
            position: Position::Absolute,
            left: Length(20.),
            top: Length(5.),
            margin_left: Length(30.),
            margin_top: Length(40.),
            ..sized(800., 200.)
        },
    );
    child(&mut dom, positioned, "div", sized(10., 10.));
    let fixed = child(
        &mut dom,
        positioned,
        "div",
        ComputedStyle {
            position: Position::Fixed,
            ..sized(10., 10.)
        },
    );
    run(&mut dom);
    assert_eq!(get_layout(&dom, fixed).content.origin, Point::new(50., 55.));
}

/// The parent assigns the margins of a flex item and of a grid item. Grid uses one row
/// measurement, one preliminary layout for the margins and one final layout.
#[test]
fn items_keep_the_margins_their_container_assigns() {
    for (container, layouts) in [("flex", 3), ("grid", 3)] {
        for display in [Display::Block, Display::Flex] {
            let (mut dom, body) = page();
            let mut style = container_style(container);
            style.grid_template_columns = columns(CONTAINER);
            let container_entity = child(&mut dom, body, "div", style);
            let mut style = ComputedStyle {
                max_width: Length(400.),
                ..displayed(display)
            };
            centred(&mut style);
            let item = child(&mut dom, container_entity, "div", style);
            child(&mut dom, item, "div", sized(600., 10.));
            TRACK_CHILD.set(Some(item));
            TRACK_TOTAL.set(0);
            run(&mut dom);
            TRACK_CHILD.set(None);
            let lb = get_layout(&dom, item);
            assert_eq!(
                (
                    lb.content.origin.x,
                    lb.content.size.width,
                    lb.margin.left,
                    lb.margin.right,
                    TRACK_TOTAL.get()
                ),
                (400., 400., 400., 400., layouts),
                "{display:?} in {container}"
            );
        }
    }
}

/// The sizes of two items with the base sizes 600 and 300 in a 600px container, where the first
/// is limited to 400: 600 to share, and the first is frozen at its limit (CSS Flexbox 1 §9.7).
const SHRUNK: [f32; 2] = [400., 200.];

#[track_caller]
fn check_shrunk(sizes: [f32; 2], what: &str) {
    let same = sizes.iter().zip(SHRUNK).all(|(a, b)| (a - b).abs() < 0.05);
    assert!(same, "{what}: {sizes:?}, not {SHRUNK:?}");
}

/// CSS Flexbox 1 §9.2 step 3: the flex base size does not have the limits of the item in it. If
/// it had, the bases would be 400 and 300, and the items would shrink by shares of 4 : 3.
#[test]
fn the_flex_base_size_ignores_the_limits_of_the_item() {
    for formatter in FILLING {
        let (mut dom, body) = page();
        let flex = child(
            &mut dom,
            body,
            "div",
            ComputedStyle {
                width: Length(600.),
                ..displayed(Display::Flex)
            },
        );
        let mut style = container_style(formatter);
        style.grid_template_columns = columns(600.);
        style.max_width = Length(400.);
        let first = child(&mut dom, flex, "div", style);
        child(&mut dom, first, "div", sized(600., 10.));
        let second = child(&mut dom, flex, "div", sized(300., 10.));
        run(&mut dom);
        let widths = [first, second].map(|item| get_layout(&dom, item).content.size.width);
        check_shrunk(widths, formatter);
    }
}

/// The same on the block axis of the items: the base heights are 600 and 300.
#[test]
fn the_flex_base_size_of_a_column_ignores_the_limits_of_the_item() {
    let (mut dom, body) = page();
    let flex = child(
        &mut dom,
        body,
        "div",
        ComputedStyle {
            height: Length(600.),
            flex_direction: elidex_plugin::FlexDirection::Column,
            ..displayed(Display::Flex)
        },
    );
    let first = child(
        &mut dom,
        flex,
        "div",
        ComputedStyle {
            max_height: Length(400.),
            ..block()
        },
    );
    child(&mut dom, first, "div", sized(10., 600.));
    let second = child(&mut dom, flex, "div", sized(10., 300.));
    run(&mut dom);
    let heights = [first, second].map(|item| get_layout(&dom, item).content.size.height);
    check_shrunk(heights, "column");
}

/// The `auto` height of a column is worked out from base sizes without the minimum of the item
/// (CSS Flexbox 1 §9.9.1.1): the bases are 100 and 100 and the first contribution is 300, so the
/// flex fraction is 200 and the column 300 + 300. With 300 as the first base it would be 400.
/// Each item grows to 300 (§9.7).
#[test]
fn an_auto_column_grows_by_the_base_size_without_the_minimum() {
    let (mut dom, body) = page();
    let column = ComputedStyle {
        flex_direction: elidex_plugin::FlexDirection::Column,
        ..displayed(Display::Flex)
    };
    let column = child(&mut dom, body, "div", column);
    let items = [Length(300.), Auto].map(|min_height| {
        let style = ComputedStyle {
            flex_grow: 1.,
            min_height,
            ..block()
        };
        let item = child(&mut dom, column, "div", style);
        child(&mut dom, item, "div", sized(10., 100.));
        item
    });
    run(&mut dom);
    let heights = [column, items[0], items[1]].map(|b| get_layout(&dom, b).content.size.height);
    let same = heights
        .iter()
        .zip([600., 300., 300.])
        .all(|(a, b)| (a - b).abs() < 0.05);
    assert!(same, "{heights:?}");
}

#[test]
fn percentages_and_box_sizing_are_in_the_equation() {
    let percentages = |s: &mut ComputedStyle| {
        s.margin_left = Percentage(10.);
        s.margin_right = Percentage(10.);
        s.padding.left = Percentage(5.);
        s.padding.right = Percentage(5.);
        s.max_width = Length(600.);
    };
    check(&FILLING, [120., 720.], percentages);
    check_margins(&FILLING, &block(), [120., 360.], percentages);
    check_margins(&FORMATTERS, &block(), [120., 360.], |s| {
        percentages(s);
        s.width = Length(1000.);
    });
    let border_box = |s: &mut ComputedStyle| {
        centred(s);
        s.box_sizing = BoxSizing::BorderBox;
        s.padding.left = Length(20.);
        s.padding.right = Length(20.);
        s.max_width = Length(800.);
    };
    check(&FILLING, [200., 800.], border_box);
    check(&FORMATTERS, [200., 800.], |s| {
        border_box(s);
        s.width = Length(1000.);
    });
}

#[test]
fn a_spanner_is_centred_in_its_container() {
    let (mut dom, body) = page();
    let container = child(&mut dom, body, "div", container_style("multicol"));
    let mut style = ComputedStyle {
        column_span: ColumnSpan::All,
        max_width: Length(800.),
        ..block()
    };
    centred(&mut style);
    let spanner = child(&mut dom, container, "div", style);
    child(&mut dom, spanner, "div", sized(10., 10.));
    run(&mut dom);
    let border = get_layout(&dom, spanner).border_box();
    assert_eq!((border.origin.x, border.size.width), (200., 800.));
}

/// CSS 2 §17.4: the containing block of a caption is the wrapper box of the table, as wide as
/// the border box of the grid. Here that is 900px, padding included, and it starts at 50px.
#[test]
fn a_caption_is_centred_in_the_wrapper_of_its_table() {
    for vertical in [false, true] {
        for side in [CaptionSide::Top, CaptionSide::Bottom] {
            let mode = if vertical {
                WritingMode::VerticalLr
            } else {
                WritingMode::HorizontalTb
            };
            let styled = |display| ComputedStyle {
                writing_mode: mode,
                ..displayed(display)
            };
            let mut table = styled(Display::Table);
            let mut caption = ComputedStyle {
                caption_side: side,
                ..styled(Display::TableCaption)
            };
            if vertical {
                table.height = Length(800.);
                table.margin_top = Length(50.);
                table.padding.top = Length(100.);
                caption.max_height = Length(600.);
                centred_vertically(&mut caption);
            } else {
                table.width = Length(800.);
                table.margin_left = Length(50.);
                table.padding.left = Length(100.);
                caption.max_width = Length(600.);
                centred(&mut caption);
            }
            let (mut dom, body) = page();
            let parent = if vertical { vertical_parent() } else { block() };
            let parent = child(&mut dom, body, "div", parent);
            let table = child(&mut dom, parent, "div", table);
            fill(&mut dom, table, "table", sized(10., 10.));
            let caption = child(&mut dom, table, "div", caption);
            child(&mut dom, caption, "div", sized(10., 10.));
            run(&mut dom);
            let [table, caption] =
                [table, caption].map(|entity| get_layout(&dom, entity).border_box());
            let actual = if vertical {
                [table.origin.y, caption.origin.y, caption.size.height]
            } else {
                [table.origin.x, caption.origin.x, caption.size.width]
            };
            assert_eq!(actual, [50., 200., 600.], "vertical: {vertical}, {side:?}");
        }
    }
}

/// The rule holds in every fragment of a box. A multi-column container does not break here.
#[test]
fn a_box_broken_over_two_pages_is_centred_on_both() {
    for formatter in ["block", "flex", "grid", "table"] {
        let mut dom = EcsDom::new();
        let mut style = ComputedStyle {
            max_width: Length(800.),
            flex_wrap: FlexWrap::Wrap,
            ..container_style(formatter)
        };
        if formatter == "table" {
            style.width = Length(1000.);
        }
        centred(&mut style);
        let container = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.world_mut().insert_one(container, style).unwrap();
        for _ in 0..2 {
            fill(&mut dom, container, formatter, sized(500., 80.));
        }
        let fonts = FontDatabase::new();
        let env = elidex_layout_block::LayoutEnv {
            font_db: &fonts,
            dispatch: DISPATCH,
            depth: 0,
            viewport: None,
            scroll_limits: elidex_layout_block::ScrollLimits::default(),
            layout_generation: 0,
            probe: elidex_layout_block::Probe::No,
            no_probe: elidex_layout_block::NoProbe::Off,
            in_cell_question: false,
            measures_cell: false,
        };
        let basis = PercentageBasis::horizontal(CssSize::width_only(CONTAINER));
        let input = LayoutInput {
            depth: 0,
            probe: elidex_layout_block::Probe::No,
            ..LayoutInput::probe(&env, basis, CONTAINER)
        };
        let page = FragmentainerContext {
            available_block_size: 100.,
            fragmentation_type: FragmentationType::Page,
        };
        let boxes: Vec<_> = layout_fragmented(&mut dom, container, &input, page)
            .iter()
            .map(|fragment| {
                let border = fragment.layout_box.border_box();
                (border.origin.x, border.size.width)
            })
            .collect();
        assert_eq!(boxes, [(200., 800.); 2], "{formatter}");
    }
}

/// A 300 x 600 flex container that does not stretch its items.
fn flex_start(writing_mode: WritingMode, flex_direction: FlexDirection) -> ComputedStyle {
    ComputedStyle {
        display: Display::Flex,
        align_items: AlignItems::FlexStart,
        writing_mode,
        flex_direction,
        ..sized(300., 600.)
    }
}

/// A block 10px wide and 50px high.
fn high(writing_mode: WritingMode) -> ComputedStyle {
    ComputedStyle {
        writing_mode,
        ..sized(10., 50.)
    }
}

/// The y and the height of an item 80px wide in a vertical column, which has the writing mode of
/// the column. A grid has one column of 50px.
#[track_caller]
fn check_column_items(formatters: &[&str], filled: bool, min_height: &Dimension, expected: f32) {
    for mode in [WritingMode::VerticalLr, WritingMode::VerticalRl] {
        let column = flex_start(mode, FlexDirection::Column);
        let what = format!("{mode:?} [y, height]");
        compare(formatters, [0., expected], &what, |formatter| {
            let edit = |s: &mut ComputedStyle| {
                s.writing_mode = mode;
                s.width = Length(80.);
                s.min_height = min_height.clone();
                s.grid_template_columns = columns(50.);
            };
            let content = filled.then(|| high(mode));
            let border = laid_out_with(formatter, &column, &edit, content).border_box();
            [border.origin.y, border.size.height]
        });
    }
}

/// CSS Flexbox 1 §9.4 step 7: an `auto` cross size is `fit-content`, along a vertical inline axis
/// as well. The content is 0 high, in the grid 50, so the minimum of 100 applies. On main the
/// flex container is right, and the block and the grid fill the 600px.
#[test]
fn an_empty_item_of_a_vertical_column_has_its_minimum_height() {
    check_column_items(&["block", "flex", "grid"], false, &Length(100.), 100.);
}

/// The same with content 50px high. On main the table is as high as it is wide, 80px.
#[test]
fn an_item_of_a_vertical_column_has_its_minimum_height() {
    let formatters = ["block", "flex", "grid", "table"];
    check_column_items(&formatters, true, &Length(100.), 100.);
}

/// Without a minimum the item is as high as its content, 50px.
#[test]
fn an_item_of_a_vertical_column_is_as_high_as_its_content() {
    check_column_items(&["block", "flex", "grid", "table"], true, &Auto, 50.);
}

/// CSS Flexbox 1 §9.4 step 7: the inline axis of a vertical item is the cross axis of a
/// horizontal row. On main the block fills the 600px.
#[test]
fn a_vertical_item_of_a_horizontal_row_is_as_high_as_its_content() {
    let row = flex_start(WritingMode::HorizontalTb, FlexDirection::Row);
    let formatters = ["block", "flex", "grid", "table"];
    compare(&formatters, [0., 50.], "[y, height]", |formatter| {
        let edit = |s: &mut ComputedStyle| {
            s.writing_mode = WritingMode::VerticalLr;
            s.grid_template_columns = columns(50.);
        };
        let content = Some(high(WritingMode::VerticalLr));
        let border = laid_out_with(formatter, &row, &edit, content).border_box();
        [border.origin.y, border.size.height]
    });
}

/// The same with the axes exchanged. On main the items fill the 300px.
#[test]
fn a_horizontal_item_of_a_vertical_row_is_as_wide_as_its_content() {
    let row = flex_start(WritingMode::VerticalLr, FlexDirection::Row);
    let formatters = ["block", "flex", "grid", "table"];
    compare(&formatters, [0., 50.], "[x, width]", |formatter| {
        let edit = |s: &mut ComputedStyle| s.grid_template_columns = columns(50.);
        let border = laid_out_with(formatter, &row, &edit, Some(sized(50., 10.))).border_box();
        [border.origin.x, border.size.width]
    });
}

/// CSS Grid 2 §12.5: an `auto` column takes the size of the content of its item, here a flex
/// container 50px high. The second column starts where the first one ends.
#[test]
fn a_flex_container_gives_a_vertical_grid_the_size_of_its_content() {
    for justify_self in [JustifySelf::Start, JustifySelf::Auto] {
        let (mut dom, body) = page();
        let grid = ComputedStyle {
            writing_mode: WritingMode::VerticalLr,
            height: Length(600.),
            justify_content: JustifyContent::FlexStart,
            grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Auto,
                TrackSize::Auto,
            ])),
            ..displayed(Display::Grid)
        };
        let grid = child(&mut dom, body, "div", grid);
        let item = ComputedStyle {
            writing_mode: WritingMode::VerticalLr,
            justify_self,
            ..displayed(Display::Flex)
        };
        let item = child(&mut dom, grid, "div", item);
        child(&mut dom, item, "div", high(WritingMode::VerticalLr));
        let next = child(&mut dom, grid, "div", high(WritingMode::VerticalLr));
        run(&mut dom);
        let [item, next] = [item, next].map(|entity| get_layout(&dom, entity).border_box());
        assert_eq!(
            [item.origin.y, item.size.height, next.origin.y],
            [0., 50., 50.],
            "{justify_self:?}"
        );
    }
}

/// CSS 2 §10.3.5 along a vertical inline axis: the float is as high as its content.
#[test]
fn a_float_flex_container_in_a_vertical_block_is_as_high_as_its_content() {
    let edit = |s: &mut ComputedStyle| {
        s.writing_mode = WritingMode::VerticalLr;
        s.float = Float::Left;
    };
    let parent = ComputedStyle {
        height: Length(600.),
        ..vertical_parent()
    };
    let content = Some(high(WritingMode::VerticalLr));
    let border = laid_out_with("flex", &parent, &edit, content).border_box();
    assert_eq!([border.origin.y, border.size.height], [0., 50.]);
}

/// A float and an absolutely positioned box shrink to their content, 10px wide (CSS 2 §10.3.5,
/// §10.3.7).
#[test]
fn horizontal_boxes_out_of_flow_are_as_wide_as_their_content() {
    check(&["flex", "grid"], [0., 10.], |s| s.float = Float::Left);
    check(&["flex", "grid"], [0., 10.], |s| {
        s.position = Position::Absolute;
        s.left = Length(0.);
    });
}

/// CSS Grid 2 §6.2: a grid item fills its 400px column, or fits its content, 10px wide, where it
/// is not stretched.
#[test]
fn a_horizontal_grid_item_fills_its_area_or_fits_its_content() {
    let grid = ComputedStyle {
        grid_template_columns: columns(400.),
        ..displayed(Display::Grid)
    };
    for (justify_self, width) in [(JustifySelf::Auto, 400.), (JustifySelf::Start, 10.)] {
        let what = format!("{justify_self:?} [x, width]");
        compare(&["flex", "grid"], [0., width], &what, |formatter| {
            let edit = |s: &mut ComputedStyle| s.justify_self = justify_self;
            let border = laid_out(formatter, &grid, &edit).border_box();
            [border.origin.x, border.size.width]
        });
    }
}
