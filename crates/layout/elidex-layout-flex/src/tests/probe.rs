//! Which items a flex container asks at their final positions.
use super::*;
use elidex_layout_block::{LayoutOutcome, Probe};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    Measure,
    Place,
    Source,
}

#[derive(Debug)]
struct Call {
    item: Entity,
    probe: Probe,
    purpose: Purpose,
    height: Option<f32>,
    text: bool,
}

thread_local! {
    static CALLS: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn record(item: &FlexItem, input: &LayoutInput<'_>, purpose: Purpose) {
    CALLS.with_borrow_mut(|calls| {
        calls.push(Call {
            item: item.entity,
            probe: input.probe,
            purpose,
            height: input.assigned.content.height,
            text: item.text.is_some(),
        });
    });
}

struct NoBaseline;

fn dispatch() -> FormattingDispatch {
    FormattingDispatch::new(
        |dom, entity, input| {
            let mut out = layout_block_only(dom, entity, input);
            // Model a centered line whose baseline moves with the final cross size.
            out.layout_box.first_baseline = (!dom.world().satisfies::<&NoBaseline>(entity))
                .then_some(out.layout_box.content.size.height * 0.5);
            out
        },
        elidex_layout_block::intrinsic::compute_block_intrinsic,
    )
}

fn run(dom: &mut EcsDom, c: Entity, input: &LayoutInput<'_>) -> (LayoutOutcome, Vec<Call>) {
    CALLS.with_borrow_mut(Vec::clear);
    let result = layout_flex(dom, c, input, dispatch());
    let calls = CALLS.take();
    assert!(calls.iter().all(|call| {
        call.probe
            == if call.purpose == Purpose::Measure {
                input.probe.start()
            } else {
                input.probe
            }
    }));
    (result, calls)
}

fn fixed(height: f32) -> ComputedStyle {
    ComputedStyle {
        min_width: Dimension::Length(0.),
        flex_basis: FlexBasis::Length(50.),
        ..flex_item(50., height)
    }
}

const PROBES: [Probe; 2] = [Probe::Layout, Probe::ForMeasure];

#[test]
fn stop_with_the_first_answer_on_the_first_line() {
    let fonts = FontDatabase::new();
    for probe in PROBES {
        for count in 0..=3 {
            let container = ComputedStyle {
                flex_wrap: FlexWrap::Wrap,
                ..flex_container()
            };
            let mut collapsed = fixed(20.);
            collapsed.visibility = Visibility::Collapse;
            let (mut dom, c, children) = make_flex_dom(
                container,
                &[fixed(20.), fixed(20.), fixed(20.), fixed(20.), collapsed],
            );
            for &item in &children[..count] {
                dom.world_mut().insert_one(item, NoBaseline);
            }
            let mut input = flex_input(150., None, Point::ZERO, &fonts, 0);
            input.probe = probe;
            let (out, calls) = run(&mut dom, c, &input);
            assert_eq!(
                calls.iter().map(|call| call.item).collect::<Vec<_>>(),
                children[..(count + 1).min(3)]
            );
            assert!(calls.iter().all(|call| call.purpose == Purpose::Source));
            assert_eq!(
                out.layout_box.first_baseline,
                Some(if count == 3 { 20. } else { 10. })
            );
            input.probe = Probe::No;
            let (placed, calls) = run(&mut dom, c, &input);
            assert_eq!(placed.layout_box, out.layout_box);
            assert_eq!(
                calls.iter().map(|call| call.item).collect::<Vec<_>>(),
                children
            );
            assert!(calls.iter().all(|call| call.purpose == Purpose::Place));
        }
    }
}

#[test]
fn shared_baseline_needs_only_the_measuring_call() {
    let fonts = FontDatabase::new();
    let aligned = ComputedStyle {
        align_self: elidex_plugin::AlignSelf::Baseline,
        ..fixed(20.)
    };
    let (mut dom, c, children) = make_flex_dom(flex_container(), &[fixed(20.), aligned]);
    for probe in PROBES {
        let mut input = flex_input(150., None, Point::ZERO, &fonts, 0);
        input.probe = probe;
        let (_, calls) = run(&mut dom, c, &input);
        assert_eq!(calls.len(), 1);
        assert_eq!(
            (calls[0].item, calls[0].purpose),
            (children[1], Purpose::Measure)
        );
    }
}

#[test]
fn source_uses_final_stretch_even_when_the_measured_size_happens_to_match() {
    let fonts = FontDatabase::new();
    for height in [20., 100.] {
        let auto = ComputedStyle {
            height: Dimension::Auto,
            ..fixed(20.)
        };
        let (mut dom, c, children) = make_flex_dom(flex_container(), &[auto, fixed(height)]);
        let child = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.world_mut().insert_one(child, fixed(20.));
        dom.append_child(children[0], child);
        let mut input = flex_input(150., None, Point::ZERO, &fonts, 0);
        input.probe = Probe::Layout;
        let (out, calls) = run(&mut dom, c, &input);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].height, Some(height));
        assert_eq!(out.layout_box.first_baseline, Some(height * 0.5));
    }
}

#[test]
fn anonymous_text_is_counted_even_though_it_bypasses_dispatch() {
    let fonts = FontDatabase::new();
    for first in [false, true] {
        let (mut dom, c, children) = make_flex_dom(flex_container(), &[fixed(20.)]);
        let text = dom.create_text_ownerless_fixture("word");
        if first {
            dom.insert_before(c, text, children[0]);
        } else {
            dom.append_child(c, text);
        }
        let mut input = flex_input(200., None, Point::ZERO, &fonts, 0);
        for probe in PROBES {
            input.probe = probe;
            let (_, calls) = run(&mut dom, c, &input);
            assert!(calls.iter().all(|call| call.purpose == Purpose::Source));
            assert_eq!(
                calls.iter().filter(|call| call.text).count(),
                usize::from(first)
            );
        }
        input.probe = Probe::No;
        let (_, calls) = run(&mut dom, c, &input);
        assert_eq!(calls.iter().filter(|call| call.text).count(), 1);
    }
}

thread_local! {
    // Control for inputs without a baseline-aligned item. Keep the same probe
    // and fragmentainer but ask every item for its layout at its final place.
    pub(crate) static PLACE_ALL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[test]
fn full_placement_and_skipping_return_the_same_fragment_and_scroll_frame() {
    use elidex_layout_block::{FragmentainerContext, FragmentationType};
    use elidex_plugin::{Overflow, Position};
    let fonts = FontDatabase::new();
    for kind in [FragmentationType::Column, FragmentationType::Page] {
        let frag = FragmentainerContext {
            available_block_size: 25.,
            fragmentation_type: kind,
        };
        for probe in PROBES {
            let abs = ComputedStyle {
                position: Position::Absolute,
                ..fixed(10.)
            };
            let container = ComputedStyle {
                flex_wrap: FlexWrap::Wrap,
                ..flex_container()
            };
            let (mut dom, c, _) =
                make_flex_dom(container, &[fixed(20.), fixed(20.), fixed(20.), abs]);
            let mut input = flex_input(100., None, Point::new(5., 9.), &fonts, 0);
            input.probe = probe;
            input.fragmentainer = Some(&frag);
            let out = compare(&mut dom, c, &input);
            assert!(out.break_token.is_some());
            assert_eq!(out.static_positions.len(), 1);
            input.break_token = out.break_token.as_ref();
            assert!(compare(&mut dom, c, &input).break_token.is_none());
        }
    }
    for height in [10., 50.] {
        let container = ComputedStyle {
            height: Dimension::Length(25.),
            overflow_y: Overflow::Auto,
            ..flex_container()
        };
        let (mut dom, c, children) = make_flex_dom(container.clone(), &[fixed(10.), fixed(height)]);
        let mut input = flex_input(100., None, Point::ZERO, &fonts, 0);
        input.probe = Probe::Layout;
        input.scroll_limits.measuring = true;
        let out = compare(&mut dom, c, &input);
        assert!(!out.overflows && out.extent.is_none());
        let frame = out.layout_box.padding_box();
        input.probe = Probe::No;
        input.scroll_limits.measuring = false;
        input.scroll_limits = input.scroll_limits.for_scrollport(&container, frame, false);
        let (placed, _) = run(&mut dom, c, &input);
        assert_eq!(placed.layout_box.padding_box(), frame);
        assert_eq!(
            get_lb(&dom, children[1]).border_box().bottom() > frame.bottom(),
            height > 25.
        );
    }
}

fn compare(dom: &mut EcsDom, c: Entity, input: &LayoutInput<'_>) -> LayoutOutcome {
    PLACE_ALL.set(true);
    let (full, all) = run(dom, c, input);
    PLACE_ALL.set(false);
    let (out, asked) = run(dom, c, input);
    assert!(all.len() > asked.len());
    assert_eq!(full.layout_box, out.layout_box);
    assert_eq!(full.natural_block_size, out.natural_block_size);
    assert_eq!(full.static_positions, out.static_positions);
    assert_eq!(full.propagated_break_before, out.propagated_break_before);
    assert_eq!(full.propagated_break_after, out.propagated_break_after);
    assert_eq!((full.overflows, full.extent), (out.overflows, out.extent));
    let token = |out: &LayoutOutcome| {
        out.break_token.as_ref().map(|t| {
            let Some(BreakTokenData::Flex {
                line_index,
                item_index,
                child_break_token: None,
            }) = &t.mode_data
            else {
                panic!("expected a flex break")
            };
            (t.entity, t.consumed_block_size, *line_index, *item_index)
        })
    };
    assert_eq!(token(&full), token(&out));
    out
}

#[test]
fn skipped_descendants_are_neither_published_nor_moved_by_a_probe() {
    let fonts = FontDatabase::new();
    let (mut dom, c, children) = make_flex_dom(flex_container(), &[fixed(20.), fixed(20.)]);
    let second = children[1];
    let leaf = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut().insert_one(leaf, fixed(10.));
    dom.append_child(second, leaf);
    let placed = flex_input(150., None, Point::new(10., 10.), &fonts, 0);
    let probe = LayoutInput {
        probe: Probe::Layout,
        offset: Point::new(55., 29.),
        ..placed
    };
    dom.screen_layout_pass(|dom| {
        run(dom, c, &placed);
    });
    dom.screen_layout_pass(|dom| {
        run(dom, c, &probe);
    });
    for node in [children[0], second, leaf] {
        assert!(dom.output::<LayoutBox>(node).is_none());
    }
    dom.screen_layout_pass(|dom| {
        run(dom, c, &probe);
        run(dom, c, &placed);
        let before = [second, leaf].map(|node| get_lb(dom, node));
        run(dom, c, &probe);
        elidex_layout_block::block::shift_descendants(
            dom,
            &children,
            elidex_plugin::Vector::new(0., 5.),
            true,
        );
        assert_eq!([second, leaf].map(|node| get_lb(dom, node)), before);
        // The container and the first source were probed again.
        run(dom, c, &placed);
        assert_eq!([second, leaf].map(|node| get_lb(dom, node)), before);
    });
    for node in [second, leaf] {
        assert!(dom.output::<LayoutBox>(node).is_some());
    }
}
