//! The one split of a child list into runs of inline content and the boxes between them.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{ComputedStyle, Position};

use super::{flow_child, FlowChild};
use crate::inline::{inline_child, InlineChild};

/// A part of the children of a block container. A number is the place in the list of the first
/// child of the part.
#[derive(Debug, PartialEq, Eq)]
pub enum FlowPiece<'a> {
    /// Out of flow. It ends no run: one inside a run comes before that run.
    OutOfFlow(Entity),
    Float(usize, Entity),
    /// A block-level box in the flow.
    InFlow(usize, Entity),
    Run(InlineRun<'a>),
}

/// Inline-level children that one anonymous block box contains (CSS 2 §9.2.1.1). Children
/// that are hidden or out of flow are not members.
#[derive(Debug, PartialEq, Eq)]
pub struct InlineRun<'a> {
    pub first_index: usize,
    pub members: &'a [Entity],
}

impl InlineRun<'_> {
    /// The members that are painted with the run. A positioned one is painted in its own layer,
    /// but for generated text: it has no box, and layout puts it in the flow of the run.
    pub fn painted<'a>(&'a self, dom: &'a EcsDom) -> impl Iterator<Item = Entity> + 'a {
        self.members.iter().copied().filter(|&member| {
            let style = dom.world().get::<&ComputedStyle>(member);
            style.map_or(true, |style| {
                style.position == Position::Static
                    || inline_child(dom, member, &style) == InlineChild::Generated
            })
        })
    }

    /// The member that has the [`InlineFlow`](elidex_ecs::InlineFlow) of the run: layout writes
    /// it there, and the painter reads it there.
    #[must_use]
    pub fn key(&self, dom: &EcsDom) -> Option<Entity> {
        self.painted(dom).next()
    }
}

/// The key of the run that `children` are, or begin with.
pub(crate) fn run_key(dom: &EcsDom, children: &[Entity]) -> Option<Entity> {
    let mut pieces = FlowPieces::default();
    loop {
        match pieces.next(dom, children)? {
            FlowPiece::OutOfFlow(_) => {}
            FlowPiece::Run(run) => return run.key(dom),
            FlowPiece::Float(..) | FlowPiece::InFlow(..) => return None,
        }
    }
}

/// Goes over a child list whose `display: contents` elements are flattened. It borrows neither
/// the list nor the DOM between two pieces, so that the caller can lay out a piece.
#[derive(Default)]
pub struct FlowPieces {
    next: usize,
    first_index: usize,
    members: Vec<Entity>,
    /// The caller has the run of these members.
    is_given: bool,
}

impl FlowPieces {
    /// The pieces from the child at `start`, where a run begins or no run is.
    #[must_use]
    pub fn from(start: usize) -> Self {
        Self {
            next: start,
            ..Self::default()
        }
    }

    /// The next piece of `children`, the same list at each call.
    pub fn next(&mut self, dom: &EcsDom, children: &[Entity]) -> Option<FlowPiece<'_>> {
        if std::mem::take(&mut self.is_given) {
            self.members.clear();
        }
        while let Some(&child) = children.get(self.next) {
            let index = self.next;
            let kind = flow_child(dom.world().get::<&ComputedStyle>(child).ok().as_deref());
            if kind.ends_inline_run() && !self.members.is_empty() {
                break;
            }
            self.next += 1;
            match kind {
                FlowChild::Hidden => {}
                FlowChild::OutOfFlow => return Some(FlowPiece::OutOfFlow(child)),
                FlowChild::Float => return Some(FlowPiece::Float(index, child)),
                FlowChild::InFlow => return Some(FlowPiece::InFlow(index, child)),
                FlowChild::Inline => {
                    if self.members.is_empty() {
                        self.first_index = index;
                    }
                    self.members.push(child);
                }
            }
        }
        self.is_given = true;
        (!self.members.is_empty()).then_some(FlowPiece::Run(InlineRun {
            first_index: self.first_index,
            members: &self.members,
        }))
    }
}
