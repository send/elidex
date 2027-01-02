//! The first baseline of a flex container (CSS Flexbox 1 §8.5), from items whose answers are given.

use super::*;
use elidex_plugin::{AlignSelf, Overflow, WritingMode};

/// The first baseline that an item answers, from the top of its content box.
struct Answer(f32);

fn layout_with_answer(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
) -> elidex_layout_block::LayoutOutcome {
    let mut outcome = layout_block_only(dom, entity, input);
    outcome.layout_box.first_baseline = dom.world().get::<&Answer>(entity).ok().map(|a| a.0);
    outcome
}

/// An item 100px wide.
fn item(height: f32, answer: Option<f32>) -> (ComputedStyle, Option<f32>) {
    (flex_item(100., height), answer)
}

fn aligned(
    height: f32,
    answer: Option<f32>,
    writing_mode: WritingMode,
) -> (ComputedStyle, Option<f32>) {
    let style = ComputedStyle {
        align_self: AlignSelf::Baseline,
        writing_mode,
        ..flex_item(100., height)
    };
    (style, answer)
}

/// The baseline of a container `width` wide, the same in a probe and in the layout after it.
fn baseline_of(
    width: f32,
    container: ComputedStyle,
    items: &[(ComputedStyle, Option<f32>)],
) -> Option<f32> {
    let styles: Vec<_> = items.iter().map(|(style, _)| style.clone()).collect();
    let (mut dom, c, entities) = make_flex_dom(container, &styles);
    for (&entity, (_, answer)) in entities.iter().zip(items) {
        if let Some(answer) = *answer {
            dom.world_mut().insert_one(entity, Answer(answer));
        }
    }
    let fonts = FontDatabase::new();
    let dispatch = FormattingDispatch::new(
        layout_with_answer,
        elidex_layout_block::intrinsic::compute_block_intrinsic,
    );
    let [probe, placed] = [
        elidex_layout_block::Probe::Layout,
        elidex_layout_block::Probe::No,
    ]
    .map(|mark| {
        let input = LayoutInput {
            probe: mark,
            ..flex_input(width, None, Point::new(3., 7.), &fonts, 0)
        };
        layout_flex(&mut dom, c, &input, dispatch)
            .layout_box
            .first_baseline
    });
    assert_eq!(probe, placed);
    placed
}

fn row() -> ComputedStyle {
    ComputedStyle {
        align_items: AlignItems::FlexStart,
        ..flex_container()
    }
}

fn wrapping(flex_wrap: FlexWrap) -> ComputedStyle {
    ComputedStyle { flex_wrap, ..row() }
}

const TB: WritingMode = WritingMode::HorizontalTb;

/// §8.5, main-axis step 1: an item of the first line that is aligned by its baseline.
#[test]
fn a_row_with_an_aligned_item() {
    let small = aligned(20., Some(5.), TB);
    let large = item(40., Some(30.));
    let first = [small.clone(), large.clone()];
    let later = [large.clone(), small.clone()];
    assert_eq!(baseline_of(400., row(), &first), Some(5.));
    assert_eq!(baseline_of(400., row(), &later), Some(5.));
    let wrap = || wrapping(FlexWrap::Wrap);
    assert_eq!(baseline_of(100., wrap(), &later), Some(30.), "second line");
    let mut auto_margin = small;
    auto_margin.0.margin_top = Dimension::Auto;
    let items = [auto_margin, large];
    assert_eq!(baseline_of(400., row(), &items), Some(25.), "auto margin");
}

/// Main-axis steps 3 to 5.
#[test]
fn a_row_without_an_aligned_item() {
    let (small, none) = (item(20., Some(5.)), item(10., None));
    let of = |items: &[_]| baseline_of(400., row(), items);
    assert_eq!(of(&[none.clone(), small]), Some(5.));
    assert_eq!(of(&[none, item(40., None)]), Some(10.), "synthesized");
    assert_eq!(of(&[]), None);
}

/// Cross-axis steps 1 and 2: the first item alone.
#[test]
fn a_column() {
    let (small, none) = (item(20., Some(5.)), item(10., None));
    let of = |flex_direction, items: &[_]| {
        let column = ComputedStyle {
            flex_direction,
            ..row()
        };
        baseline_of(400., column, items)
    };
    let column = FlexDirection::Column;
    assert_eq!(of(column, &[small.clone(), none.clone()]), Some(5.));
    assert_eq!(of(column, &[none.clone(), small.clone()]), Some(10.));
    assert_eq!(of(column, &[]), None);
    let aligned = [none, aligned(20., Some(5.), TB)];
    assert_eq!(of(column, &aligned), Some(10.));
    let reversed = [small, item(40., Some(30.))];
    assert_eq!(of(FlexDirection::ColumnReverse, &reversed), Some(45.));
}

/// The group of the direction of the container, or the first one.
#[test]
fn a_row_with_two_groups() {
    let rl = aligned(40., Some(30.), WritingMode::VerticalRl);
    let lr = aligned(20., Some(5.), WritingMode::VerticalLr);
    let tb = aligned(20., Some(5.), TB);
    assert_eq!(baseline_of(400., row(), &[rl.clone(), tb]), Some(5.));
    assert_eq!(
        baseline_of(400., row(), &[rl.clone(), lr.clone()]),
        Some(30.)
    );
    assert_eq!(
        baseline_of(400., row(), &[lr.clone(), rl.clone()]),
        Some(5.)
    );
    let mut full = item(10., None);
    full.0.width = Dimension::Length(200.);
    let wrap = wrapping(FlexWrap::Wrap);
    assert_eq!(baseline_of(200., wrap, &[full, rl, lr]), Some(10.));
}

/// §9.4 step 4: the items that are not collapsed give the baseline.
#[test]
fn collapsed_items() {
    let mut collapsed = item(40., Some(30.));
    collapsed.0.visibility = Visibility::Collapse;
    let mut long = item(20., Some(5.));
    long.0.width = Dimension::Length(150.);
    long.0.flex_shrink = 0.;
    // The item is too long for the line of the strut, which is 40px high.
    let wrap = wrapping(FlexWrap::Wrap);
    let items = [collapsed.clone(), long];
    assert_eq!(baseline_of(100., wrap, &items), Some(45.));
    assert_eq!(baseline_of(400., row(), &[collapsed]), None);
}

/// The first line and the first item are those of the flex order, wherever they are placed.
#[test]
fn reversed_orders() {
    let (small, large) = (item(20., Some(5.)), item(40., Some(30.)));
    let mut last = large.clone();
    last.0.order = 1;
    assert_eq!(baseline_of(400., row(), &[last, small.clone()]), Some(5.));
    let reverse = ComputedStyle {
        flex_direction: FlexDirection::RowReverse,
        ..row()
    };
    assert_eq!(
        baseline_of(400., reverse, &[small.clone(), large.clone()]),
        Some(5.)
    );
    let wrap = || wrapping(FlexWrap::WrapReverse);
    for first in [small, aligned(20., Some(5.), TB)] {
        assert_eq!(
            baseline_of(100., wrap(), &[first, large.clone()]),
            Some(45.)
        );
    }
    let synthesized = [item(20., None), large];
    assert_eq!(baseline_of(100., wrap(), &synthesized), Some(60.));
}

/// The baselines of a container in a vertical writing mode are vertical.
#[test]
fn a_container_in_a_vertical_writing_mode() {
    for writing_mode in [WritingMode::VerticalRl, WritingMode::SidewaysLr] {
        for flex_direction in [FlexDirection::Row, FlexDirection::Column] {
            let container = ComputedStyle {
                writing_mode,
                flex_direction,
                width: Dimension::Length(400.),
                ..row()
            };
            let items = [aligned(20., Some(5.), TB), item(40., Some(30.))];
            assert_eq!(baseline_of(400., container, &items), None);
        }
    }
}

/// §8.5, main-axis step 2: without an item aligned by its first baseline, those aligned by their
/// last one come before every other item. They stand at the bottom of the line.
#[test]
fn items_aligned_by_their_last_baseline() {
    let last = |height, answer| {
        let (mut style, answer) = item(height, answer);
        style.align_self = AlignSelf::LastBaseline;
        (style, answer)
    };
    let of = |items: &[_]| baseline_of(400., row(), items);
    let (tall, before) = (item(40., None), item(10., Some(5.)));
    assert_eq!(
        of(&[before.clone(), tall.clone(), last(20., None)]),
        Some(40.)
    );
    let answers = [
        before.clone(),
        tall.clone(),
        last(20., None),
        last(20., Some(5.)),
    ];
    assert_eq!(of(&answers), Some(25.));
    let with_first = [last(40., Some(30.)), aligned(20., Some(5.), TB)];
    assert_eq!(of(&with_first), Some(5.), "step 1");
    let mut auto_margin = last(20., None);
    auto_margin.0.margin_top = Dimension::Auto;
    assert_eq!(of(&[before, tall, auto_margin]), Some(5.), "auto margin");
    let column = ComputedStyle {
        flex_direction: FlexDirection::Column,
        ..row()
    };
    let items = [item(10., None), last(20., Some(5.))];
    assert_eq!(baseline_of(400., column, &items), Some(10.), "column");
}

/// CSS Align 3 §9.1, the last paragraph: the baseline of a scroll container is not outside its
/// border edges, wherever it comes from.
#[test]
fn a_scroll_container() {
    const TWO: Dimension = Dimension::Length(2.);
    let of = |overflow, align_items, flex_direction, item| {
        let container = ComputedStyle {
            height: Dimension::Length(10.),
            padding: EdgeSizes {
                top: TWO,
                right: TWO,
                bottom: TWO,
                left: TWO,
            },
            overflow_x: overflow,
            overflow_y: overflow,
            align_items,
            flex_direction,
            ..flex_container()
        };
        baseline_of(400., container, &[item])
    };
    let (row, column) = (FlexDirection::Row, FlexDirection::Column);
    let start = AlignItems::FlexStart;
    for overflow in [Overflow::Hidden, Overflow::Auto, Overflow::Scroll] {
        for direction in [row, column] {
            let mut high = item(40., None);
            high.0.flex_shrink = 0.;
            assert_eq!(
                of(overflow, start, direction, high),
                Some(12.),
                "synthesized"
            );
        }
        assert_eq!(of(overflow, start, row, item(40., Some(30.))), Some(12.));
        let shared = aligned(40., Some(30.), TB);
        assert_eq!(of(overflow, start, row, shared), Some(12.), "shared");
        assert_eq!(of(overflow, start, row, item(40., Some(5.))), Some(5.));
        let above = item(40., Some(5.));
        assert_eq!(of(overflow, AlignItems::FlexEnd, row, above), Some(-2.));
    }
    for overflow in [Overflow::Visible, Overflow::Clip] {
        assert_eq!(of(overflow, start, row, item(40., Some(30.))), Some(30.));
        assert_eq!(of(overflow, start, row, item(40., None)), Some(40.));
    }
}
