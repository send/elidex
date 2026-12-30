//! The split of a child list into runs and boxes, a case for each kind of child.

use super::*;
use crate::block::{FlowPiece, FlowPieces, InlineRun};

fn child(dom: &mut EcsDom, display: Display, position: Position, float: Float) -> Entity {
    let child = dom.create_element_ownerless_fixture("i", Attributes::default());
    let style = ComputedStyle {
        display,
        position,
        float,
        ..Default::default()
    };
    dom.world_mut().insert_one(child, style).unwrap();
    child
}

/// The run that begins at `first_index`.
fn run(first_index: usize, members: &[Entity]) -> FlowPiece<'_> {
    FlowPiece::Run(InlineRun {
        first_index,
        members,
    })
}

#[test]
fn children_are_split_into_runs_and_boxes() {
    use Position::{Absolute, Fixed, Relative, Static, Sticky};
    let dom = &mut EcsDom::new();
    let hidden = child(dom, Display::None, Static, Float::None);
    let text = dom.create_text_ownerless_fixture("a");
    let absolute = child(dom, Display::Block, Absolute, Float::None);
    let fixed = child(dom, Display::Block, Fixed, Float::None);
    let relative = child(dom, Display::Inline, Relative, Float::None);
    let comment = dom.create_comment_ownerless_fixture("c");
    let block = child(dom, Display::Block, Static, Float::None);
    let sticky = child(dom, Display::Block, Sticky, Float::None);
    let space = dom.create_text_ownerless_fixture(" ");
    let float = child(dom, Display::Block, Static, Float::Left);
    let atomic = child(dom, Display::InlineBlock, Static, Float::None);
    let relative_float = child(dom, Display::Block, Relative, Float::Right);
    let last = child(dom, Display::Inline, Static, Float::None);
    let children = [
        hidden,
        text,
        absolute,
        hidden,
        fixed,
        relative,
        comment,
        block,
        sticky,
        space,
        float,
        atomic,
        relative_float,
        hidden,
        last,
        hidden,
    ];
    let first = [text, relative, comment];
    let (second, third, fourth) = ([space], [atomic], [last]);
    let want = [
        FlowPiece::OutOfFlow(absolute),
        FlowPiece::OutOfFlow(fixed),
        run(1, &first),
        FlowPiece::InFlow(7, block),
        FlowPiece::InFlow(8, sticky),
        run(9, &second),
        FlowPiece::Float(10, float),
        run(11, &third),
        FlowPiece::Float(12, relative_float),
        run(14, &fourth),
    ];
    // From the start, and from places where layout goes on after a break.
    for (start, skipped) in [(0, 0), (1, 0), (7, 3), (9, 5), (14, 9), (15, 10), (16, 10)] {
        let mut pieces = FlowPieces::from(start);
        for want in &want[skipped..] {
            assert_eq!(pieces.next(dom, &children).as_ref(), Some(want), "{start}");
        }
        assert_eq!(pieces.next(dom, &children), None, "{start}");
        assert_eq!(pieces.next(dom, &children), None, "{start}");
    }
}
