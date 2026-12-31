//! The baseline that layout records for each run of text on a line.

use super::content_area::{element, fonts, layout, near, page, style};
use super::*;
use elidex_ecs::{InlineFlow, InlineFlowLine, InlineFlowRun};

/// The ascent of the first available font of [`style`] at this size.
fn ascent(size: f32) -> f32 {
    let params = TextMeasureParams {
        families: &["serif", "Kana"],
        font_size: size,
        weight: 400,
        style: elidex_text::FontStyle::Normal,
        letter_spacing: 0.,
        word_spacing: 0.,
    };
    measure_text(&fonts(), &params, "").unwrap().ascent
}

fn sized(font_size: f32) -> ComputedStyle {
    ComputedStyle {
        font_size,
        ..style()
    }
}

/// The text and the baseline of each run on a line.
fn runs(line: &InlineFlowLine) -> Vec<(&str, f32)> {
    let run = |run| match run {
        &InlineFlowRun::Text {
            ref text, baseline, ..
        } => (text.as_str(), baseline),
        InlineFlowRun::AtomicBox { .. } => panic!("only text"),
    };
    line.runs.iter().map(run).collect()
}

/// The first word of an item is measured before the line is packed if no line can start there,
/// else when it is packed; a later line measures again. All give the same baseline.
#[test]
fn every_run_of_one_font_is_at_its_ascent() {
    let (mut dom, p) = page(style());
    let first = element(&mut dom, p, style(), "AB AB");
    // Without a space between them; the kana is not in the first font.
    element(&mut dom, p, style(), "B\u{6f22} AB");
    element(&mut dom, p, style(), " AB");
    layout(&mut dom, p, 16.);
    let flow = dom.world().get::<&InlineFlow>(first).unwrap();
    let lines = &flow.fragments[0].lines;
    assert!(lines.len() > 2);
    let all: Vec<_> = lines.iter().flat_map(runs).collect();
    assert!(all.len() > lines.len(), "{all:?}");
    for (text, baseline) in all {
        assert!(!text.is_empty());
        near(baseline, ascent(10.));
    }
}

#[test]
fn runs_of_two_sizes_on_a_line_are_each_at_their_own_ascent() {
    let (mut dom, p) = page(sized(20.));
    let first = element(&mut dom, p, sized(20.), "A");
    element(&mut dom, p, sized(40.), "B");
    element(&mut dom, p, sized(20.), "A");
    layout(&mut dom, p, 400.);
    let flow = dom.world().get::<&InlineFlow>(first).unwrap();
    let [line] = flow.fragments[0].lines.as_slice() else {
        panic!("one line");
    };
    let (small, large) = (ascent(20.), ascent(40.));
    assert!(small < large);
    assert_eq!(runs(line), [("A", small), ("B", large), ("A", small)]);
}

#[test]
fn runs_of_a_vertical_line_are_at_the_middle_of_the_line() {
    for writing_mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        let sized = |font_size| ComputedStyle {
            writing_mode,
            ..sized(font_size)
        };
        let (mut dom, p) = page(sized(20.));
        let first = element(&mut dom, p, sized(20.), "A");
        element(&mut dom, p, sized(40.), "B");
        layout(&mut dom, p, 400.);
        let flow = dom.world().get::<&InlineFlow>(first).unwrap();
        let line = &flow.fragments[0].lines[0];
        near(line.block_size, 40.);
        let middle = line.block_size / 2.;
        assert_eq!(runs(line), [("A", middle), ("B", middle)]);
    }
}
