//! The value that takes one formatting context to the others.
//!
//! A formatter lays out boxes whose formatter it does not know. The choice is the
//! orchestrator's (`elidex-layout`), which hands it down as one [`FormattingDispatch`].

use crate::intrinsic::{compute_block_intrinsic, ContentQuestion, ContentSizes};
use crate::{block, LayoutEnv, LayoutInput, LayoutOutcome};
use elidex_ecs::{EcsDom, Entity};

/// Lays out one box, by the formatting context of its contents.
pub type LayoutFn = fn(&mut EcsDom, Entity, &LayoutInput<'_>) -> LayoutOutcome;

/// Measures the content of one box, by its formatting context. Only `content_sizes_of` builds
/// the question, so a content measure cannot be asked past the depth limit, the box rule and
/// the replaced branch.
pub type ContentSizesFn = fn(&mut EcsDom, &ContentQuestion<'_>, &LayoutEnv<'_>) -> ContentSizes;

/// How a formatting context reaches the others: the layout of a box and its content sizes, as
/// one value, so that a formatter that can lay a box out can also measure it.
#[derive(Clone, Copy)]
pub struct FormattingDispatch {
    layout: LayoutFn,
    content_sizes: ContentSizesFn,
}

impl FormattingDispatch {
    #[must_use]
    pub const fn new(layout: LayoutFn, content_sizes: ContentSizesFn) -> Self {
        Self {
            layout,
            content_sizes,
        }
    }

    /// Lay out `entity`.
    #[track_caller]
    pub fn layout(
        self,
        dom: &mut EcsDom,
        entity: Entity,
        input: &LayoutInput<'_>,
    ) -> LayoutOutcome {
        let caller = std::panic::Location::caller();
        let _at = elidex_plugin::tally::at((caller.file(), caller.line()), input.probe.is_probe());
        (self.layout)(dom, entity, input)
    }

    /// The content sizes that `question` asks for.
    pub(crate) fn content_sizes(
        self,
        dom: &mut EcsDom,
        question: &ContentQuestion<'_>,
        env: &LayoutEnv<'_>,
    ) -> ContentSizes {
        let _at = elidex_plugin::tally::at(("content sizes", 0), true);
        (self.content_sizes)(dom, question, env)
    }
}

/// Every box laid out and measured as a block container: for callers with no orchestrator above
/// them.
pub const BLOCK_ONLY: FormattingDispatch =
    FormattingDispatch::new(layout_block_only, compute_block_intrinsic);

/// Block layout of `entity` and of every box below it, whatever its `display`: the layout of
/// [`BLOCK_ONLY`].
pub fn layout_block_only(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
) -> LayoutOutcome {
    block::layout_block_inner(dom, entity, input, BLOCK_ONLY)
}
