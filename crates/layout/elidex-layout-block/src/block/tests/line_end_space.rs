//! Collapsible white space that is an item of its own at the end of a line (CSS Text 3 §4.1.2):
//! it is removed there, so it needs no room and never goes to a line of its own.

use super::*;
use elidex_ecs::InlineFlow;
use elidex_plugin::{LineHeight, Position, TextAlign, WhiteSpace};
use elidex_text::{measure_text, FontStyle, TextMeasureParams};

const LINE: f32 = 20.0;
const FAMILY: &str = "Elidex Test Digits";
/// Wider than each block it is in.
const LONG: &str = "11111111";

fn fonts() -> FontDatabase {
    FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )))
}

fn width(content: &str) -> f32 {
    let params = TextMeasureParams {
        families: &[FAMILY],
        font_size: ComputedStyle::default().font_size,
        weight: 400,
        style: FontStyle::Normal,
        letter_spacing: 0.0,
        word_spacing: 0.0,
    };
    measure_text(&fonts(), &params, content).unwrap().width
}

fn style(display: Display, white_space: WhiteSpace) -> ComputedStyle {
    ComputedStyle {
        display,
        white_space,
        font_family: vec![FAMILY.into()],
        line_height: LineHeight::Px(LINE),
        ..Default::default()
    }
}

fn paragraph(text_align: TextAlign) -> (EcsDom, Entity) {
    make_dom_with_block_div(ComputedStyle {
        text_align,
        ..style(Display::Block, WhiteSpace::Normal)
    })
}

fn text(dom: &mut EcsDom, parent: Entity, content: &str) -> Entity {
    let node = dom.create_text_ownerless_fixture(content);
    assert!(dom.append_child(parent, node));
    node
}

fn child(dom: &mut EcsDom, parent: Entity, style: ComputedStyle) -> Entity {
    let entity = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(parent, entity));
    dom.world_mut().insert_one(entity, style).unwrap();
    entity
}

/// An inline box with this text.
fn inline(dom: &mut EcsDom, parent: Entity, white_space: WhiteSpace, content: &str) -> Entity {
    let entity = child(dom, parent, style(Display::Inline, white_space));
    text(dom, entity, content);
    entity
}

/// An empty inline box, which makes a line by its padding.
fn padded(dom: &mut EcsDom, parent: Entity) {
    let mut style = style(Display::Inline, WhiteSpace::Normal);
    style.padding.left = Dimension::Length(1.0);
    child(dom, parent, style);
}

fn height(dom: &mut EcsDom, owner: Entity, width: f32) -> f32 {
    let layout = layout_block(dom, owner, width, Point::ZERO, &fonts());
    layout.content.size.height
}

/// The text and inline start of each run, by line, and the justification of each line.
type Lines = Vec<(Vec<(String, f32)>, f32)>;

fn lines(dom: &EcsDom, first: Entity) -> Lines {
    let flow = dom.world().get::<&InlineFlow>(first).unwrap();
    flow.fragments[0]
        .lines
        .iter()
        .map(|line| {
            let runs = line.runs.iter();
            let runs = runs.map(|run| (run.text().unwrap_or_default().into(), run.inline_start()));
            (runs.collect(), line.justify_word_spacing)
        })
        .collect()
}

#[test]
fn space_after_text_that_overflows_makes_no_line() {
    for white_space in [WhiteSpace::Normal, WhiteSpace::NoWrap, WhiteSpace::PreLine] {
        let (mut dom, owner) = paragraph(TextAlign::Left);
        text(&mut dom, owner, LONG);
        inline(&mut dom, owner, white_space, " ");
        assert_eq!(height(&mut dom, owner, 1.0), LINE);
        padded(&mut dom, owner);
        assert_eq!(height(&mut dom, owner, 1.0), LINE, "{white_space:?}");
    }
}

/// A preserved space is content of a line, as before.
#[test]
fn preserved_space_after_text_that_overflows_keeps_its_line() {
    for white_space in [WhiteSpace::Pre, WhiteSpace::PreWrap] {
        let (mut dom, owner) = paragraph(TextAlign::Left);
        text(&mut dom, owner, LONG);
        inline(&mut dom, owner, white_space, " ");
        assert_eq!(height(&mut dom, owner, 1.0), 2.0 * LINE);
        padded(&mut dom, owner);
        assert_eq!(height(&mut dom, owner, 1.0), 2.0 * LINE, "{white_space:?}");
    }
}

/// The break is after the space, so the next line starts with the text.
#[test]
fn text_after_the_space_starts_the_next_line() {
    for with_box in [true, false] {
        let (mut dom, owner) = paragraph(TextAlign::Left);
        let first = text(&mut dom, owner, LONG);
        inline(&mut dom, owner, WhiteSpace::Normal, " ");
        if with_box {
            padded(&mut dom, owner);
        }
        text(&mut dom, owner, "222");
        assert_eq!(height(&mut dom, owner, width("1 222")), 2.0 * LINE);
        let lines = lines(&dom, first);
        let last = lines.last().unwrap();
        assert_eq!(last.0, [("222".to_string(), 0.0)], "with box: {with_box}");
    }
}

#[test]
fn atomic_box_after_the_space_goes_to_the_next_line() {
    let (mut dom, owner) = paragraph(TextAlign::Left);
    text(&mut dom, owner, LONG);
    inline(&mut dom, owner, WhiteSpace::Normal, " ");
    let atomic = ComputedStyle {
        width: Dimension::Length(10.0),
        height: Dimension::Length(10.0),
        ..style(Display::InlineBlock, WhiteSpace::Normal)
    };
    let atomic = child(&mut dom, owner, atomic);
    assert_eq!(height(&mut dom, owner, 1.0), LINE + 10.0);
    let atomic = dom.world().get::<&LayoutBox>(atomic).unwrap();
    assert_eq!(atomic.content.origin, Point::new(0.0, LINE));
}

/// The preserved space before the collapsible one hangs with it: the line holds "1 1" and has
/// half a space of free room.
fn line_with_two_spaces_at_its_end(text_align: TextAlign) -> Lines {
    let (mut dom, owner) = paragraph(text_align);
    let first = inline(&mut dom, owner, WhiteSpace::PreWrap, "1 1 ");
    inline(&mut dom, owner, WhiteSpace::Normal, " ");
    text(&mut dom, owner, "222");
    let available = width("1 1") + width(" ") / 2.0;
    assert_eq!(height(&mut dom, owner, available), 2.0 * LINE);
    lines(&dom, first)
}

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 0.01,
        "{actual} is not {expected}"
    );
}

/// Mistake this catches: counting only the last space as hanging.
#[test]
fn spaces_at_the_end_do_not_count_in_end_alignment() {
    let lines = line_with_two_spaces_at_its_end(TextAlign::Right);
    assert_close(lines[0].0[0].1, width(" ") / 2.0);
}

/// Mistake this catches: giving the hanging space of the first run a part of the free room.
#[test]
fn spaces_at_the_end_get_no_justification() {
    let lines = line_with_two_spaces_at_its_end(TextAlign::Justify);
    assert_close(lines[0].1, width(" ") / 2.0);
}

/// Mistake this catches: going back from the space at the end past a positioned inline box,
/// whose text is not in the runs of the paragraph.
#[test]
fn a_space_before_a_positioned_box_is_justified() {
    let (mut dom, owner) = paragraph(TextAlign::Justify);
    let first = text(&mut dom, owner, "1 ");
    let positioned = ComputedStyle {
        position: Position::Relative,
        ..style(Display::Inline, WhiteSpace::Normal)
    };
    let positioned = child(&mut dom, owner, positioned);
    let inner = text(&mut dom, positioned, "2");
    text(&mut dom, owner, " 33333333");
    let free = width(" ") / 2.0;
    assert_eq!(height(&mut dom, owner, width("1 2") + free), 2.0 * LINE);
    assert_close(lines(&dom, first)[0].1, free);
    assert_close(lines(&dom, inner)[0].0[0].1, width("1 ") + free);
}

/// The space in the positioned box hangs, and so does the preserved one before it.
#[test]
fn a_positioned_box_with_only_a_space_hangs_at_the_end() {
    let (mut dom, owner) = paragraph(TextAlign::Justify);
    let first = inline(&mut dom, owner, WhiteSpace::PreWrap, "1 1 ");
    let positioned = ComputedStyle {
        position: Position::Relative,
        ..style(Display::Inline, WhiteSpace::Normal)
    };
    let positioned = child(&mut dom, owner, positioned);
    text(&mut dom, positioned, " ");
    text(&mut dom, owner, "33333333");
    let free = width(" ") / 2.0;
    assert_eq!(height(&mut dom, owner, width("1 1") + free), 2.0 * LINE);
    assert_close(lines(&dom, first)[0].1, free);
}

/// The text of each line.
fn texts(dom: &EcsDom, first: Entity) -> Vec<String> {
    let lines = lines(dom, first);
    let text = |(runs, _): &(Vec<(String, f32)>, f32)| runs.iter().map(|run| &*run.0).collect();
    lines.iter().map(text).collect()
}

/// U+3000 hangs at the end of a line (CSS Text 3 §4.1.2 step 4), so it needs no room there.
#[test]
fn an_ideographic_space_at_the_end_needs_no_room() {
    let half = width("1") / 2.0;
    let (mut dom, owner) = paragraph(TextAlign::Left);
    let first = text(&mut dom, owner, "1 22\u{3000}333");
    height(&mut dom, owner, width("1 22") + half);
    assert_eq!(texts(&dom, first), ["1 22\u{3000}", "333"]);

    let (mut dom, owner) = paragraph(TextAlign::Left);
    let first = text(&mut dom, owner, "22");
    inline(&mut dom, owner, WhiteSpace::Normal, "\u{3000}");
    text(&mut dom, owner, "333");
    height(&mut dom, owner, width("22") + half);
    assert_eq!(texts(&dom, first), ["22\u{3000}", "333"], "in its own box");
}

#[test]
fn an_ideographic_space_at_the_end_does_not_count_in_end_alignment() {
    let half = width("1") / 2.0;
    let (mut dom, owner) = paragraph(TextAlign::Right);
    let first = text(&mut dom, owner, "22\u{3000}333");
    height(&mut dom, owner, width("22") + half);
    assert_close(lines(&dom, first)[0].0[0].1, half);
}

/// The space of `pre` does not hang (CSS Text 3 §4.1.2 names the other values only), so the
/// text it follows needs room for both.
#[test]
fn the_space_of_pre_at_the_end_needs_room() {
    let half = width("1") / 2.0;
    let (mut dom, owner) = paragraph(TextAlign::Left);
    let first = text(&mut dom, owner, "日本");
    inline(&mut dom, owner, WhiteSpace::Pre, "字 ");
    height(&mut dom, owner, width("日本字") + half);
    assert_eq!(texts(&dom, first), ["日本", "字 "]);
}

/// No line can start at the text of `pre`, so what is before goes to the next line with it.
#[test]
fn the_space_of_pre_needs_room_where_the_text_joins_what_is_before() {
    let half = width("1") / 2.0;
    let (mut dom, owner) = make_dom_with_block_div(style(Display::Block, WhiteSpace::NoWrap));
    let first = inline(&mut dom, owner, WhiteSpace::Normal, "1 日");
    inline(&mut dom, owner, WhiteSpace::Pre, "字 ");
    height(&mut dom, owner, width("1 日字") + half);
    assert_eq!(texts(&dom, first), ["1 ", "日字 "]);
}
