//! CSS Text 3 §§5, 8.1. A fragment or an anonymous inline run can
//! continue a paragraph. Neither boundary is by itself a first line.
use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{ComputedStyle, TextIndent};

use super::{collect_inline_items, InlineItem};
use crate::block::{flow_child, FlowChild};

/// What precedes a formatted line in its block container.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IndentLine {
    #[default]
    First,
    AfterForcedBreak,
    Continuation,
}

/// CSS Text 3 §8.1. Resolve against the block container once, before
/// floats narrow individual lines. Keep negative displacements.
#[derive(Clone, Copy)]
pub(super) struct Indents {
    first: f32,
    forced: f32,
    continuation: f32,
}

impl Indents {
    pub(super) fn resolve(indent: &TextIndent, basis: f32) -> Self {
        let amount = indent.amount.used_value(Some(basis)).unwrap_or_default();
        let select = |kind: IndentLine| if kind.applies(indent) { amount } else { 0. };
        Self {
            first: select(IndentLine::First),
            forced: select(IndentLine::AfterForcedBreak),
            continuation: select(IndentLine::Continuation),
        }
    }

    pub(super) fn for_line(self, kind: IndentLine) -> f32 {
        match kind {
            IndentLine::First => self.first,
            IndentLine::AfterForcedBreak => self.forced,
            IndentLine::Continuation => self.continuation,
        }
    }
}

impl IndentLine {
    /// Shared by line placement (B) and intrinsic measurement (C).
    /// CSS Text 3 §8.1. Hanging reverses the selection including each-line.
    #[must_use]
    pub fn applies(self, indent: &TextIndent) -> bool {
        (self == Self::First || (indent.each_line && self == Self::AfterForcedBreak))
            != indent.hanging
    }

    /// A final br has no following piece to mark it mandatory.
    pub(super) fn after_text(text: &str) -> Self {
        if elidex_text::trim_mandatory_break(text).len() < text.len() {
            Self::AfterForcedBreak
        } else {
            Self::Continuation
        }
    }

    pub(super) fn after_item(self, item: &InlineItem) -> Self {
        match item {
            _ if !item.makes_line() => self,
            InlineItem::Text(run) => Self::after_text(&run.text),
            _ => Self::Continuation,
        }
    }

    /// Skip history reconstruction for the initial zero indentation.
    /// CSS Break 3 §5.1. LocalRun progress covers only the resumed run.
    /// Look back through earlier siblings to the last line or in-flow
    /// block, skipping floats and runs which made no box.
    pub(crate) fn before_run(
        dom: &EcsDom,
        parent: Entity,
        style: &ComputedStyle,
        preceding: &[Entity],
        reference: Option<f32>,
    ) -> Self {
        if style.text_indent.amount == elidex_plugin::Dimension::ZERO {
            return Self::First;
        }
        let mut run = Vec::new();
        for &child in preceding.iter().rev() {
            let kind = flow_child(crate::try_get_style(dom, child).as_ref());
            match kind {
                FlowChild::Hidden | FlowChild::OutOfFlow => {}
                FlowChild::Inline => run.push(child),
                FlowChild::InFlow | FlowChild::Float => {
                    if let Some(line) = prior_line(dom, parent, style, &mut run, reference) {
                        return line;
                    }
                    if kind == FlowChild::InFlow {
                        return Self::AfterForcedBreak;
                    }
                    run.clear();
                }
            }
        }
        prior_line(dom, parent, style, &mut run, reference).unwrap_or_default()
    }
}

fn prior_line(
    dom: &EcsDom,
    parent: Entity,
    style: &ComputedStyle,
    run: &mut [Entity],
    reference: Option<f32>,
) -> Option<IndentLine> {
    if run.is_empty() {
        return None;
    }
    run.reverse();
    let (items, ..) = collect_inline_items(dom, run, style, parent, reference, false);
    items
        .iter()
        .rev()
        .find(|item| item.makes_line())
        .map(|item| IndentLine::First.after_item(item))
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::Attributes;
    use elidex_plugin::{Dimension, Display, Float};

    #[test]
    fn indent_selection_inverts_each_line_for_hanging() {
        use IndentLine::{AfterForcedBreak, Continuation, First};
        for (each_line, hanging, expected) in [
            (false, false, [true, false, false]),
            (true, false, [true, true, false]),
            (false, true, [false, true, true]),
            (true, true, [false, false, true]),
        ] {
            let indent = TextIndent {
                amount: Dimension::Length(-5.),
                each_line,
                hanging,
            };
            assert_eq!(
                [First, AfterForcedBreak, Continuation].map(|kind| kind.applies(&indent)),
                expected
            );
        }
    }

    #[test]
    fn indent_resume_skips_float_but_remembers_empty_block_or_terminal_br() {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut style = ComputedStyle::default();
        style.text_indent.amount = Dimension::Length(5.);
        dom.world_mut().insert_one(parent, style.clone()).unwrap();
        let mut node = |name: &str, display, float| {
            let child = dom.create_element_ownerless_fixture(name, Attributes::default());
            dom.world_mut()
                .insert_one(
                    child,
                    ComputedStyle {
                        display,
                        float,
                        ..Default::default()
                    },
                )
                .unwrap();
            child
        };
        let block = node("div", Display::Block, Float::None);
        let br = node("br", Display::Inline, Float::None);
        let float = node("div", Display::Block, Float::Left);
        let text = dom.create_text_ownerless_fixture("word");
        let space = dom.create_text_ownerless_fixture(" ");
        let preceding =
            |children: &[Entity]| IndentLine::before_run(&dom, parent, &style, children, None);
        assert_eq!(preceding(&[float]), IndentLine::First);
        assert_eq!(preceding(&[block, float]), IndentLine::AfterForcedBreak);
        assert_eq!(preceding(&[br, float]), IndentLine::AfterForcedBreak);
        assert_eq!(
            preceding(&[br, float, space, float]),
            IndentLine::AfterForcedBreak
        );
        assert_eq!(preceding(&[block, text, float]), IndentLine::Continuation);
    }
}
