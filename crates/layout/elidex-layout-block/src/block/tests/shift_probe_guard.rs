//! Z-1b-0.5 (P1 completion): the `is_probe` guard on the canonical subtree shifter
//! must leave a persisted `InlineFlow` (render-consumed, *visible* — this is the
//! R3d/R4 half) untouched during a throwaway probe, while still moving it on a
//! definitive shift. Self-contained: an `InlineFlow` is inserted directly (no IFC
//! fixture needed — `InlineFlow`/`InlineFlowLine`/`InlineFlowRun` are public, and
//! the arm's writing-mode projection defaults to horizontal when the run-start has
//! no styled parent).

use elidex_ecs::{EcsDom, InlineFlow, InlineFlowLine, InlineFlowRun, Placement};
use elidex_plugin::{LayoutBox, Vector};

use crate::block::children::shift_descendants;

/// Build a single-line, single-text-run `InlineFlow` at the given absolute coords.
fn flow_at(block_start: f32, inline_start: f32, text_entity: elidex_ecs::Entity) -> InlineFlow {
    InlineFlow::single(
        0,
        vec![InlineFlowLine {
            inline_end: 0.,
            inline_origin: 0.,
            boxes: elidex_ecs::InlineBoxStarts::new(),
            block_start,
            block_size: 16.0,
            runs: vec![InlineFlowRun::Text {
                entity: text_entity,
                text: "x".to_string(),
                inline_start,
                baseline: 0.0,
            }],
            justify_word_spacing: 0.0,
        }],
    )
}

fn flow_coords(dom: &EcsDom, run_start: elidex_ecs::Entity) -> (f32, f32) {
    let flow = dom.world().get::<&InlineFlow>(run_start).unwrap();
    let line = &flow.fragments[0].lines[0];
    let inline_start = match &line.runs[0] {
        InlineFlowRun::Text { inline_start, .. }
        | InlineFlowRun::AtomicBox { inline_start, .. } => *inline_start,
    };
    (line.block_start, inline_start)
}

#[test]
fn probe_shift_does_not_move_persisted_inline_flow() {
    let mut dom = EcsDom::new();
    let run_start = dom.world_mut().spawn(());
    dom.put_output(
        run_start,
        flow_at(100.0, 200.0, run_start),
        Placement::Definitive,
    );

    // Probe: the persisted (definitive) InlineFlow must NOT move — the probe does
    // not rebuild it, so shifting it would corrupt the render-consumed coords.
    shift_descendants(&mut dom, &[run_start], Vector::new(40.0, 70.0), true);
    let (block_start, inline_start) = flow_coords(&dom, run_start);
    assert!(
        (block_start - 100.0).abs() < 0.01 && (inline_start - 200.0).abs() < 0.01,
        "a probe leaves the persisted InlineFlow coords put (block={block_start}, inline={inline_start})"
    );
}

#[test]
fn definitive_shift_does_move_persisted_inline_flow() {
    let mut dom = EcsDom::new();
    let run_start = dom.world_mut().spawn(());
    dom.put_output(
        run_start,
        flow_at(100.0, 200.0, run_start),
        Placement::Definitive,
    );

    // Definitive (not a probe): the InlineFlow shifts with the subtree. Horizontal
    // default (no styled parent): block_start += delta.y, inline_start += delta.x.
    shift_descendants(&mut dom, &[run_start], Vector::new(40.0, 70.0), false);
    let (block_start, inline_start) = flow_coords(&dom, run_start);
    assert!(
        (block_start - 170.0).abs() < 0.01 && (inline_start - 240.0).abs() < 0.01,
        "a definitive shift moves the InlineFlow by the delta (block={block_start}, inline={inline_start})"
    );
}

/// A probe moves the box that a probe wrote, not one that is placed.
#[test]
fn probe_shift_moves_only_what_a_probe_wrote() {
    for (written, moved_by) in [(Placement::Probe, 70.0), (Placement::Definitive, 0.0)] {
        let mut dom = EcsDom::new();
        let node = dom.world_mut().spawn(());
        dom.put_output(node, LayoutBox::default(), written);
        shift_descendants(&mut dom, &[node], Vector::new(40.0, 70.0), true);
        let y = dom.output::<LayoutBox>(node).unwrap().content.origin.y;
        assert!((y - moved_by).abs() < 0.01, "{written:?}: {y}");
    }
}

#[test]
fn box_parent_projects_a_shift_on_the_container_axes() {
    use elidex_ecs::Attributes;
    use elidex_plugin::{ComputedStyle, Display, WritingMode};
    for vertical in [false, true] {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
        let wrapper = dom.create_element_ownerless_fixture("span", Attributes::default());
        let text = dom.create_text_ownerless_fixture("x");
        assert!(dom.append_child(parent, wrapper));
        assert!(dom.append_child(wrapper, text));
        for (node, display, is_vertical) in [
            (parent, Display::Block, vertical),
            (wrapper, Display::Contents, !vertical),
        ] {
            let style = ComputedStyle {
                display,
                writing_mode: if is_vertical {
                    WritingMode::VerticalRl
                } else {
                    WritingMode::HorizontalTb
                },
                ..Default::default()
            };
            dom.world_mut().insert_one(node, style).unwrap();
        }
        dom.put_output(text, flow_at(100., 200., text), Placement::Definitive);
        shift_descendants(&mut dom, &[text], Vector::new(40., 70.), false);
        let (block, inline) = flow_coords(&dom, text);
        let (b, i) = if vertical { (140., 270.) } else { (170., 240.) };
        assert!(
            (block - b).abs() < 0.01 && (inline - i).abs() < 0.01,
            "{block}/{inline}"
        );
    }
}
