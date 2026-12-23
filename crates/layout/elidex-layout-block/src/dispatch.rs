//! The value that takes one formatting context to the others.
//!
//! A formatter lays out boxes whose formatter it does not know. The choice is the
//! orchestrator's (`elidex-layout`), which hands it down as one [`FormattingDispatch`].

use crate::{block, LayoutInput, LayoutOutcome};
use elidex_ecs::{EcsDom, Entity};

/// Lays out one box, by the formatting context of its contents.
pub type LayoutFn = fn(&mut EcsDom, Entity, &LayoutInput<'_>) -> LayoutOutcome;

/// How a formatting context reaches the others: the layout of a box.
#[derive(Clone, Copy)]
pub struct FormattingDispatch {
    layout: LayoutFn,
}

impl FormattingDispatch {
    #[must_use]
    pub const fn new(layout: LayoutFn) -> Self {
        Self { layout }
    }

    /// Lay out `entity`.
    pub fn layout(
        self,
        dom: &mut EcsDom,
        entity: Entity,
        input: &LayoutInput<'_>,
    ) -> LayoutOutcome {
        (self.layout)(dom, entity, input)
    }
}

/// Every box laid out as a block container: for callers with no orchestrator above them.
pub const BLOCK_ONLY: FormattingDispatch = FormattingDispatch::new(layout_block_only);

/// Block layout of `entity` and of every box below it, whatever its `display`: the layout of
/// [`BLOCK_ONLY`].
pub fn layout_block_only(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
) -> LayoutOutcome {
    block::layout_block_inner(dom, entity, input, BLOCK_ONLY)
}
