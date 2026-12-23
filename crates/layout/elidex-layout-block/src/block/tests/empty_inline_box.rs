//! The line box of an inline box with no content (CSS 2 §9.4.2): it exists where a margin,
//! border or padding of the box is not zero.

use super::*;
use elidex_ecs::{InlineFlow, PseudoElementMarker, TextContent};
use elidex_plugin::{LineHeight, TextAlign, WhiteSpace, WritingMode};

const LINE: f32 = 20.0;

type Edit = fn(&mut ComputedStyle);

fn px(value: f64) -> Dimension {
    Dimension::Length(value)
}

fn fonts() -> FontDatabase {
    FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )))
}

fn add(dom: &mut EcsDom, parent: Entity, display: Display, edit: Edit) -> Entity {
    let entity = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(parent, entity));
    let mut style = ComputedStyle { display, ..base() };
    edit(&mut style);
    dom.world_mut().insert_one(entity, style).unwrap();
    entity
}

fn span(dom: &mut EcsDom, parent: Entity, edit: Edit) -> Entity {
    add(dom, parent, Display::Inline, edit)
}

fn text(dom: &mut EcsDom, parent: Entity, content: &str) -> Entity {
    let node = dom.create_text_ownerless_fixture(content);
    assert!(dom.append_child(parent, node));
    node
}

fn base() -> ComputedStyle {
    ComputedStyle {
        font_family: vec!["Elidex Test Digits".into()],
        line_height: LineHeight::Px(LINE),
        ..block_style()
    }
}

fn paragraph() -> (EcsDom, Entity) {
    make_dom_with_block_div(base())
}

fn height(dom: &mut EcsDom, owner: Entity) -> f32 {
    let layout = layout_block(dom, owner, 200.0, Point::ZERO, &fonts());
    layout.content.size.height
}

/// The height of a block that holds one inline box with this style and text.
fn height_of(edit: Edit, content: Option<&str>) -> f32 {
    let (mut dom, owner) = paragraph();
    let inline = span(&mut dom, owner, edit);
    if let Some(content) = content {
        text(&mut dom, inline, content);
    }
    height(&mut dom, owner)
}

const NO_EDGE: Edit = |_| {};
const PADDED: Edit = |style| style.padding.left = px(1.0);

/// Mistake this catches: looking at the inline sides only.
#[test]
fn one_edge_on_any_side_makes_a_line() {
    let edges: [(&str, Edit); 13] = [
        ("padding-top", |s| s.padding.top = px(1.0)),
        ("padding-right", |s| s.padding.right = px(1.0)),
        ("padding-bottom", |s| s.padding.bottom = px(1.0)),
        ("padding-left", |s| s.padding.left = px(1.0)),
        ("border-top", |s| s.border_top.width = 1.0),
        ("border-right", |s| s.border_right.width = 1.0),
        ("border-bottom", |s| s.border_bottom.width = 1.0),
        ("border-left", |s| s.border_left.width = 1.0),
        ("margin-top", |s| s.margin_top = px(1.0)),
        ("margin-right", |s| s.margin_right = px(1.0)),
        ("margin-bottom", |s| s.margin_bottom = px(1.0)),
        ("margin-left", |s| s.margin_left = px(1.0)),
        ("negative margin", |s| s.margin_left = px(-1.0)),
    ];
    for (name, edit) in edges {
        assert_eq!(height_of(edit, None), LINE, "{name}");
    }
}

#[test]
fn no_edge_makes_no_line() {
    let auto: Edit = |s| s.margin_left = Dimension::Auto;
    for edit in [NO_EDGE, auto] {
        assert_eq!(height_of(edit, None), 0.0);
        assert_eq!(height_of(edit, Some(" ")), 0.0);
    }
}

/// Mistake this catches: counting a percentage without the size it refers to.
#[test]
fn percentages_count_by_the_reference_of_this_layout() {
    let edges: [Edit; 3] = [
        |s| s.padding.top = Dimension::Percentage(10.0),
        |s| s.margin_left = Dimension::Percentage(10.0),
        |s| s.margin_right = Dimension::Percentage(-10.0),
    ];
    let fonts = fonts();
    for edit in edges {
        let (mut dom, owner) = paragraph();
        span(&mut dom, owner, edit);
        // The same tree each time: nothing of the previous layout may count.
        for (width, expected) in [(0.0, 0.0), (200.0, LINE), (0.0, 0.0)] {
            let layout = layout_block(&mut dom, owner, width, Point::ZERO, &fonts);
            assert_eq!(layout.content.size.height, expected, "width {width}");
        }
        let input = crate::LayoutInput {
            basis: crate::PercentageBasis::new(None, None, WritingMode::HorizontalTb),
            ..base_input(&fonts)
        };
        let layout =
            layout_block_inner(&mut dom, owner, &input, crate::layout_block_only).layout_box;
        assert_eq!(layout.content.size.width, 400.0);
        assert_eq!(layout.content.size.height, 0.0, "indefinite");
    }
}

#[test]
fn an_edge_counts_at_each_level_of_nesting() {
    for (outer, inner, expected) in [
        (PADDED, NO_EDGE, LINE),
        (NO_EDGE, PADDED, LINE),
        (PADDED, PADDED, LINE),
        (NO_EDGE, NO_EDGE, 0.0),
    ] {
        let (mut dom, owner) = paragraph();
        let outer = span(&mut dom, owner, outer);
        span(&mut dom, outer, inner);
        assert_eq!(height(&mut dom, owner), expected);
    }
}

#[test]
fn white_space_in_the_inline_box() {
    let pre: Edit = |s| s.white_space = WhiteSpace::Pre;
    let padded_pre: Edit = |s| {
        s.white_space = WhiteSpace::Pre;
        s.padding.left = px(1.0);
    };
    assert_eq!(height_of(PADDED, Some(" ")), LINE);
    assert_eq!(height_of(padded_pre, Some(" ")), LINE);
    assert_eq!(height_of(pre, Some(" ")), LINE);
    assert_eq!(height_of(pre, None), 0.0);
}

#[test]
fn vertical_line_is_as_wide_as_one_with_text() {
    let extent = |edit: Edit, content: Option<&str>, inline_size: Dimension| {
        let (mut dom, owner) = make_dom_with_block_div(ComputedStyle {
            writing_mode: WritingMode::VerticalRl,
            height: inline_size,
            ..base()
        });
        let inline = span(&mut dom, owner, edit);
        dom.world_mut()
            .get::<&mut ComputedStyle>(inline)
            .unwrap()
            .writing_mode = WritingMode::VerticalRl;
        if let Some(content) = content {
            text(&mut dom, inline, content);
        }
        let layout = layout_block(&mut dom, owner, 200.0, Point::ZERO, &fonts());
        layout.content.size.width
    };
    // The width of a block that has no line, and of one that has text.
    let empty = extent(NO_EDGE, None, px(100.0));
    let with_text = extent(NO_EDGE, Some("1"), px(100.0));
    assert!(with_text > empty);
    assert_eq!(extent(PADDED, None, px(100.0)), with_text);
    assert_eq!(
        extent(|s| s.padding.top = px(1.0), None, px(100.0)),
        with_text
    );
    // The reference is the height here.
    let percentage: Edit = |s| s.padding.left = Dimension::Percentage(10.0);
    assert_eq!(extent(percentage, None, px(100.0)), with_text);
    assert_eq!(extent(percentage, None, Dimension::Auto), empty);
}

#[test]
fn line_between_two_blocks() {
    for (edit, line) in [(PADDED, LINE), (NO_EDGE, 0.0)] {
        let (mut dom, owner) = paragraph();
        make_block_child(&mut dom, owner, 10.0);
        span(&mut dom, owner, edit);
        let second = make_block_child(&mut dom, owner, 10.0);
        assert_eq!(height(&mut dom, owner), 20.0 + line);
        let second = dom.world().get::<&LayoutBox>(second).unwrap();
        assert_eq!(second.content.origin.y, 10.0 + line);
    }
}

#[test]
fn text_on_the_same_line_keeps_its_line() {
    let (mut dom, owner) = paragraph();
    span(&mut dom, owner, PADDED);
    // Wider than the block: the empty box in front of it gives no place to break.
    text(&mut dom, owner, "11111111111111111111111111111111");
    span(&mut dom, owner, PADDED);
    let layout = layout_block(&mut dom, owner, 1.0, Point::ZERO, &fonts());
    assert_eq!(layout.content.size.height, LINE);
}

#[test]
fn trailing_space_before_an_empty_box_still_hangs() {
    let start = |padded: bool| {
        let (mut dom, owner) = make_dom_with_block_div(ComputedStyle {
            text_align: TextAlign::Right,
            ..base()
        });
        let node = text(&mut dom, owner, "1 ");
        if padded {
            span(&mut dom, owner, PADDED);
        }
        height(&mut dom, owner);
        let flow = dom.world().get::<&InlineFlow>(node).unwrap();
        flow.fragments[0].lines[0].runs[0].inline_start()
    };
    assert_eq!(start(true), start(false));
}

#[test]
fn line_after_a_forced_break() {
    for (edit, expected) in [(PADDED, 2.0 * LINE), (NO_EDGE, LINE)] {
        let (mut dom, owner) = make_dom_with_block_div(ComputedStyle {
            white_space: WhiteSpace::Pre,
            ..base()
        });
        text(&mut dom, owner, "1\n");
        span(&mut dom, owner, edit);
        assert_eq!(height(&mut dom, owner), expected);
    }
}

/// CSS 2 §10.8.1: the strut of the block container and the inline box's own line height.
#[test]
fn line_is_as_high_as_the_largest_line_height_around() {
    let large: Edit = |s| {
        s.padding.left = px(1.0);
        s.line_height = LineHeight::Px(30.0);
    };
    let small: Edit = |s| {
        s.padding.left = px(1.0);
        s.line_height = LineHeight::Px(10.0);
    };
    assert_eq!(height_of(large, None), 30.0);
    assert_eq!(height_of(small, None), LINE);
    let (mut dom, owner) = paragraph();
    let outer = span(&mut dom, owner, |s| s.line_height = LineHeight::Px(30.0));
    span(&mut dom, outer, small);
    assert_eq!(height(&mut dom, owner), 30.0);
}

#[test]
fn line_count_and_baseline_are_those_of_a_line_of_text() {
    let line = |edit: Edit, content: &str| {
        let (mut dom, owner) = paragraph();
        let inline = span(&mut dom, owner, edit);
        text(&mut dom, inline, content);
        let fonts = fonts();
        let env = crate::LayoutEnv::from_input(&base_input(&fonts), crate::layout_block_only);
        let children = dom.composed_children(owner);
        let result = crate::inline::layout_inline_context(
            &mut dom,
            &children,
            200.0,
            owner,
            Point::ZERO,
            &env,
        );
        (result.line_count, result.height, result.first_baseline)
    };
    let expected = line(NO_EDGE, "1");
    assert_eq!((expected.0, expected.1), (1, LINE));
    assert!(expected.2.is_some());
    assert_eq!(line(PADDED, ""), expected);
    assert_eq!(line(NO_EDGE, ""), (0, 0.0, None));
}

#[test]
fn content_sizes_do_not_change() {
    let sizes = |edit: Edit| {
        let (mut dom, owner) = paragraph();
        text(&mut dom, owner, "1 11 ");
        span(&mut dom, owner, edit);
        text(&mut dom, owner, "111");
        let fonts = fonts();
        let env = crate::LayoutEnv::from_input(&base_input(&fonts), crate::layout_block_only);
        let sizes =
            crate::intrinsic::compute_intrinsic_sizes(&mut dom, owner, &env, |_, _, _, _| {
                crate::IntrinsicSizes::default()
            });
        (sizes.min_content, sizes.max_content)
    };
    let expected = sizes(NO_EDGE);
    assert!(expected.0 > 0.0);
    assert_eq!(sizes(PADDED), expected);
}

#[test]
fn no_usable_font_makes_no_line_as_for_text() {
    let fonts = FontDatabase::from_fixtures(&[], "");
    for (edit, content) in [(NO_EDGE, "1"), (PADDED, "")] {
        let (mut dom, owner) = paragraph();
        let inline = span(&mut dom, owner, edit);
        text(&mut dom, inline, content);
        let layout = layout_block(&mut dom, owner, 200.0, Point::ZERO, &fonts);
        assert_eq!(layout.content.size.height, 0.0);
    }
}

/// The box of the empty element itself is slot `#11-line-box-decorated-inline-content`.
#[test]
fn the_empty_element_gets_no_layout_box_yet() {
    for content in ["", "1"] {
        let (mut dom, owner) = paragraph();
        text(&mut dom, owner, content);
        let empty = span(&mut dom, owner, PADDED);
        text(&mut dom, owner, content);
        assert_eq!(height(&mut dom, owner), LINE);
        assert!(dom.world().get::<&LayoutBox>(empty).is_err());
    }
}

fn generated(dom: &mut EcsDom, parent: Entity, edit: Edit, content: &str) -> Entity {
    let pseudo = span(dom, parent, edit);
    dom.world_mut()
        .insert(pseudo, (PseudoElementMarker, TextContent(content.into())))
        .unwrap();
    pseudo
}

#[test]
fn generated_box_with_and_without_text() {
    for (edit, content, expected) in [
        (PADDED, "", LINE),
        (PADDED, " ", LINE),
        (PADDED, "1", LINE),
        (NO_EDGE, "", 0.0),
        (NO_EDGE, " ", 0.0),
        (NO_EDGE, "1", LINE),
    ] {
        let (mut dom, owner) = paragraph();
        generated(&mut dom, owner, edit, content);
        assert_eq!(height(&mut dom, owner), expected, "{content:?}");
    }
}

/// The space in the box is on a line of its own after a forced break. After a preserved line
/// break it does not collapse with anything (CSS Text 3 §4.1.1), and still makes no line.
#[test]
fn box_with_a_space_after_a_forced_break() {
    for preserved in [true, false] {
        for is_generated in [true, false] {
            for (edit, expected) in [(PADDED, 2.0 * LINE), (NO_EDGE, LINE)] {
                let (mut dom, owner) = paragraph();
                if preserved {
                    let pre = span(&mut dom, owner, |s| s.white_space = WhiteSpace::Pre);
                    text(&mut dom, pre, "1\n");
                } else {
                    text(&mut dom, owner, "1");
                    let br = dom.create_element_ownerless_fixture("br", Attributes::default());
                    assert!(dom.append_child(owner, br));
                    let style = ComputedStyle {
                        display: Display::Inline,
                        ..base()
                    };
                    dom.world_mut().insert_one(br, style).unwrap();
                }
                if is_generated {
                    generated(&mut dom, owner, edit, " ");
                } else {
                    let inline = span(&mut dom, owner, edit);
                    text(&mut dom, inline, " ");
                }
                assert_eq!(
                    height(&mut dom, owner),
                    expected,
                    "preserved {preserved}, generated {is_generated}"
                );
            }
        }
    }
}

/// The space hangs at the end of the line that overflows, and the box around it is there too.
#[test]
fn box_with_a_space_after_text_that_overflows_makes_no_second_line() {
    for is_generated in [true, false] {
        let (mut dom, owner) = paragraph();
        text(&mut dom, owner, "11111111");
        if is_generated {
            generated(&mut dom, owner, PADDED, " ");
        } else {
            let inline = span(&mut dom, owner, PADDED);
            text(&mut dom, inline, " ");
        }
        let layout = layout_block(&mut dom, owner, 1.0, Point::ZERO, &fonts());
        assert_eq!(layout.content.size.height, LINE, "generated {is_generated}");
    }
}

#[test]
fn edges_of_a_contents_element_do_not_count() {
    let (mut dom, owner) = paragraph();
    let outer = span(&mut dom, owner, NO_EDGE);
    add(&mut dom, outer, Display::Contents, |s| {
        s.margin_top = px(30.0);
        s.padding.left = px(1.0);
    });
    assert_eq!(height(&mut dom, owner), 0.0);
}

/// The height of a block that holds an inline box around a block-level box 10px high.
fn height_around_a_block(edit: Edit) -> f32 {
    let (mut dom, owner) = paragraph();
    let outer = span(&mut dom, owner, edit);
    let inner = add(&mut dom, outer, Display::Block, |s| {
        s.margin_top = px(30.0);
        s.padding.left = px(1.0);
        s.height = px(10.0);
    });
    let height = height(&mut dom, owner);
    assert!(dom.world().get::<&LayoutBox>(inner).is_err());
    height
}

/// What layout makes today. CSS 2 §9.2.1.1 breaks the inline box around the block, which is
/// then 10px high below a margin of 30px; the work on that changes this value.
#[test]
fn inline_box_without_an_edge_around_a_block_makes_nothing_yet() {
    assert_eq!(height_around_a_block(NO_EDGE), 0.0);
}

/// The part with the left edge is before the block (CSS 2 §9.2.1.1) and makes its line. The
/// block itself is missing; the work on that changes this value.
#[test]
fn inline_box_with_an_edge_around_a_block_makes_its_line_only_yet() {
    assert_eq!(height_around_a_block(PADDED), LINE);
}
