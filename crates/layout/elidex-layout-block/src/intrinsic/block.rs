//! Block and flex intrinsic sizing.

use crate::{inline, total_gap, IntrinsicSizes, LayoutEnv};
use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::WritingModeContext;
use elidex_plugin::{ComputedStyle, Dimension, Display, FlexDirection, FlexWrap, Float, Size};
use elidex_text::ShapeAxis;

use super::floats::Floats;
use super::own::{own_sizing_of, Stated};
use super::{contribution, intrinsic_contribution, participating_children};
use super::{ContentQuestion, ContentSizes, SizingInput};
use crate::block::FlowChild;
use crate::inline::{IndentLine, Wanted};
use crate::items::{next_item, Item};

#[cfg(test)]
thread_local! {
    /// Direct-child entries a run's atomic closure inspects to tell a direct atomic from a
    /// nested one (plan §7.7: the block walk visits each child a bounded number of times).
    pub(crate) static DIRECT_ATOMIC_CHECKS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

/// `children` as one run of `parent`, and the sizes wanted of it.
pub(super) struct Run<'a> {
    pub(super) children: &'a [Entity],
    pub(super) parent: Entity,
    pub(super) parent_style: &'a ComputedStyle,
    pub(super) wanted: Wanted,
}

/// The inline measure of `run` (CSS Sizing 3 §5.1), each atomic giving `atomic`'s contribution
/// of the sizes it is asked for.
pub(super) fn run_content_sizes(
    dom: &mut EcsDom,
    run: &Run<'_>,
    env: &LayoutEnv<'_>,
    line: &mut IndentLine,
    atomic: &mut dyn FnMut(&mut EcsDom, Entity, Wanted) -> ContentSizes,
) -> ContentSizes {
    let parent_style = run.parent_style;
    let (items, ..) =
        inline::collect_inline_items(dom, run.children, parent_style, run.parent, None, false);
    let axis = ShapeAxis::from_mode(parent_style.writing_mode, parent_style.text_orientation);
    let horizontal = parent_style.writing_mode.is_horizontal();
    let wanted = inline::wanted_of_run(&items, run.wanted, &parent_style.text_indent, |atomic| {
        dom.world()
            .get::<&ComputedStyle>(atomic)
            .is_ok_and(|style| {
                let margin = crate::resolve_margins(&style, 0.0);
                let sum = if horizontal {
                    margin.horizontal()
                } else {
                    margin.vertical()
                };
                sum < 0.0
            })
    });
    inline::inline_content_sizes(
        &items,
        env.font_db,
        axis,
        wanted,
        &parent_style.text_indent,
        line,
        &mut |entity| atomic(dom, entity, wanted),
    )
}

/// The percentage reference `style`'s box gives its children where its own style makes its
/// size definite (`AxisSizing::definite_content_size`), from the box's own `reference`.
/// Percentage padding is zero (CSS Sizing 3 §5.2.1 rule 4).
pub(super) fn child_reference(
    style: &ComputedStyle,
    reference: Size<Option<f32>>,
) -> Size<Option<f32>> {
    let padding = crate::sanitize_padding(style);
    let border = crate::sanitize_border(style);
    let axis = |width: bool, reference: Option<f32>, pb: f32| {
        crate::block::AxisSizing::new(style, width).definite_content_size(reference, pb)
    };
    Size {
        width: axis(
            true,
            reference.width,
            crate::horizontal_pb(&padding, &border),
        ),
        height: axis(
            false,
            reference.height,
            crate::vertical_pb(&padding, &border),
        ),
    }
}

/// Block intrinsic sizing: one walk over the children, the way `stack_block_children` lays
/// them out (CSS 2 §9.2.1.1). Consecutive inline-level children are one run, measured by the
/// inline measure; a block-level child (a float included) ends the run and gives its
/// contribution; a child layout does not place (`display: none`, absolutely positioned) is
/// skipped and does not end the run. Sizes add inside a run; between runs and blocks the
/// largest wins.
///
/// The max-content counts the floats beside a child. CSS has no formula for that (CSS 2
/// §10.3.5); this one is derived from CSS Sizing 3 §2.1 (the narrowest size that fits the
/// contents in unlimited space) and CSS 2 §9.5, §9.5.1 rules 2, 3 and 8, and §9.5.2. With L and
/// R what the floats take from the line-left and line-right content edges:
///
/// - a float of the outer size w adds w to its side and gives L + R;
/// - a run, and a block that may not overlap the floats, of the size c gives L + R + c;
/// - any other block shares the floats, and of a block with a definite size only the floats are
///   asked (`Floats::inside`);
/// - `clear` sets its sides to zero.
///
/// It is an estimate from above: a measure knows no heights but a stated one, so a float counts
/// as beside everything up to the next `clear` of its side, and one of no height (`is_flat`) as
/// beside nothing. The min-content stays the largest child.
///
/// The children get the percentage reference the box gives them (`child_reference`).
pub fn compute_block_intrinsic(
    dom: &mut EcsDom,
    question: &ContentQuestion<'_>,
    env: &LayoutEnv<'_>,
) -> ContentSizes {
    let mut floats = Floats::default();
    let mut sizes = block_sizes(dom, question, env, &mut floats);
    // The one place that keeps a sum of finite sizes finite.
    sizes.max = sizes.max.max(floats.widest).min(f32::MAX);
    sizes
}

/// `floats` are those beside the first child, and afterwards those beside what follows the last.
pub(super) fn block_sizes(
    dom: &mut EcsDom,
    question: &ContentQuestion<'_>,
    env: &LayoutEnv<'_>,
    floats: &mut Floats,
) -> ContentSizes {
    let (style, children) = (question.style(), question.children(dom));
    let child_reference = child_reference(style, question.reference());
    let kinds: Vec<FlowChild> = children
        .iter()
        .map(|&child| {
            let style = dom.world().get::<&ComputedStyle>(child).ok();
            crate::block::flow_child(style.as_deref())
        })
        .collect();
    let has_block_child = question.beside_blocks
        || kinds
            .iter()
            .any(|kind| matches!(kind, FlowChild::InFlow | FlowChild::Float));
    let walk = BlockWalk {
        parent: question.entity(),
        style,
        flow: env
            .scroll_limits
            .flow_for_children(dom, question.entity(), style),
        reference: child_reference,
        wanted: question.wanted,
        env,
        has_block_child,
    };
    let mut total = ContentSizes::ZERO;
    let mut line = IndentLine::First;
    let mut run: Vec<Entity> = Vec::new();
    for (&child, kind) in children.iter().zip(kinds) {
        match kind {
            FlowChild::Hidden | FlowChild::OutOfFlow => {}
            FlowChild::Inline => run.push(child),
            FlowChild::InFlow | FlowChild::Float => {
                total = total.largest(walk.run_beside(dom, &run, floats, &mut line));
                run.clear();
                if kind == FlowChild::InFlow {
                    line = IndentLine::AfterForcedBreak;
                }
                total = total.largest(walk.block(dom, child, floats));
            }
        }
    }
    total.largest(walk.run_beside(dom, &run, floats, &mut line))
}

/// Whether the outer block size of a float is zero or less by its style alone. Such a float has no
/// line box and no float next to it (CSS 2 §9.5). A percentage that is not known here, or a table,
/// which can be larger than its stated size, answers no.
fn is_flat(dom: &EcsDom, float: Entity, flow: WritingModeContext) -> bool {
    let style = crate::get_style(dom, float);
    let horizontal = !flow.is_horizontal();
    let [margin, padding, min] = if horizontal {
        [
            [&style.margin_left, &style.margin_right],
            [&style.padding.left, &style.padding.right],
            [&style.min_width; 2],
        ]
    } else {
        [
            [&style.margin_top, &style.margin_bottom],
            [&style.padding.top, &style.padding.bottom],
            [&style.min_height; 2],
        ]
    };
    let mut sides = [margin, padding, min].into_iter().flatten();
    let mut own = own_sizing_of(dom, float, &style, horizontal, None);
    if own.table || sides.any(Dimension::depends_on_percentage) {
        return false;
    }
    let block = matches!(style.display, Display::Block | Display::FlowRoot) && !own.replaced;
    if block && own.preferred == Stated::Auto && participating_children(dom, float).is_empty() {
        own.preferred = Stated::Length(0.0);
    }
    own.content_limit_in(None)
        .is_some_and(|size| size + own.edges + own.margins <= 0.0)
}

/// What the children of one block measure share.
struct BlockWalk<'s, 'e> {
    parent: Entity,
    style: &'s ComputedStyle,
    /// The flow the box has as its children's containing block.
    flow: WritingModeContext,
    reference: Size<Option<f32>>,
    /// What the box reads of the block-level children and the runs: what is asked of it, as each
    /// of its sizes is made of the same sizes of theirs.
    wanted: Wanted,
    env: &'s LayoutEnv<'e>,
    has_block_child: bool,
}

impl BlockWalk<'_, '_> {
    /// The sizes of one run, which may be empty, beside `floats`.
    fn run_beside(
        &self,
        dom: &mut EcsDom,
        run: &[Entity],
        floats: &Floats,
        line: &mut IndentLine,
    ) -> ContentSizes {
        if run.is_empty() || floats.skips(None) {
            return ContentSizes::ZERO;
        }
        let mut sizes = self.run(dom, run, line);
        sizes.max += floats.width();
        sizes
    }

    /// The contribution of a block-level child beside `floats`, which then has the floats
    /// beside what follows it.
    fn block(&self, dom: &mut EcsDom, child: Entity, floats: &mut Floats) -> ContentSizes {
        let (flow, room) = (self.flow, floats.room);
        let input = SizingInput {
            reference: self.reference,
            room,
            wanted: self.wanted,
        };
        // A child without a style is in a run (`flow_child`).
        let Ok((clear, float, establishes_bfc)) =
            dom.world().get::<&ComputedStyle>(child).map(|style| {
                let establishes_bfc = crate::block::establishes_bfc(&style, flow.writing_mode);
                (style.clear, style.float, establishes_bfc)
            })
        else {
            return ContentSizes::ZERO;
        };
        floats.clear(clear);
        let mut env = self.env.deeper();
        // CSS 2 §9.5: a box that establishes a block formatting context and a replaced one may
        // not overlap a float.
        if !establishes_bfc && crate::helpers::replaced_size(dom, child, None).is_none() {
            return contribution(dom, child, flow, input, &env, Some(floats));
        }
        let side = (float != Float::None).then(|| usize::from(float == Float::Right));
        if floats.skips(side) {
            return ContentSizes::ZERO;
        }
        if room.size.is_some() {
            // The size of this box did not need the float. The question adds no way into a
            // layout: an orthogonal box in it without a stated size counts zero, in a table
            // cell too.
            env = self.env.deeper_without_probes();
        }
        if side.is_some() {
            // Layout lays a float out one deeper than a block.
            env = env.deeper();
        }
        let mut sizes = contribution(dom, child, flow, input, &env, None);
        if let Some(side) = side {
            if is_flat(dom, child, flow) {
                floats.place_flat(side, sizes.max);
                return sizes;
            }
            floats.place(side, sizes.max);
            sizes.max = 0.0;
        }
        sizes.max += floats.width();
        sizes
    }

    /// The sizes of one run. Each atomic gives its contribution under the "no probe" mark
    /// (plan §7.2), except where the box has a block-level child: there an atomic that is a
    /// direct child is measured in full, probes included, and each other direct inline-level
    /// element floors the run's sizes by its own edges plus its own items with atomics
    /// counted zero. Both keep what main's child loop gave such a child; the floor goes with
    /// the edges of an inline box in the run's sizes (the line-box memo's PR-1b).
    fn run(&self, dom: &mut EcsDom, run: &[Entity], line: &mut IndentLine) -> ContentSizes {
        let flow = self.flow;
        let direct_atomics: Vec<Entity> = if self.has_block_child {
            run.iter()
                .copied()
                .filter(|&child| {
                    crate::try_get_style(dom, child).is_some_and(|style| {
                        inline::inline_child(dom, child, &style) == inline::InlineChild::Atomic
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        // Layout lays a run beside blocks, or in columns, out one deeper than one that is alone.
        let env = if self.has_block_child || elidex_plugin::is_multicol(self.style) {
            self.env.deeper()
        } else {
            *self.env
        };
        let marked = env.deeper_for_atomics();
        let full = env.deeper();
        let mut next_direct = 0;
        let mut sizes = run_content_sizes(
            dom,
            &Run {
                children: run,
                parent: self.parent,
                parent_style: self.style,
                wanted: self.wanted,
            },
            self.env,
            line,
            &mut |dom, atomic, wanted| {
                let input = SizingInput {
                    wanted,
                    ..SizingInput::new(self.reference)
                };
                // The collector emits each direct atomic once, in child order, with the
                // atomics nested in a run's inline boxes between them; so the next direct
                // atomic is the only one this atomic can be.
                #[cfg(test)]
                DIRECT_ATOMIC_CHECKS.set(DIRECT_ATOMIC_CHECKS.get() + 1);
                let env = if direct_atomics.get(next_direct) == Some(&atomic) {
                    next_direct += 1;
                    &full
                } else {
                    &marked
                };
                contribution(dom, atomic, flow, input, env, None)
            },
        );
        if self.has_block_child {
            for &child in run {
                if let Some(floor) = self.inline_box_floor(dom, child) {
                    sizes = sizes.largest(floor);
                }
            }
        }
        sizes
    }

    /// The floor a direct inline-level element that is not atomic (`inline_child`) gives its
    /// run: its padding, border and margins on the run's inline axis plus the sizes of its own
    /// items with atomics counted zero. It reads no sizing property of the element.
    fn inline_box_floor(&self, dom: &mut EcsDom, child: Entity) -> Option<ContentSizes> {
        let mut style = crate::try_get_style(dom, child)?;
        if inline::inline_child(dom, child, &style) == inline::InlineChild::Atomic {
            return None;
        }
        let padding = crate::sanitize_padding(&style);
        let border = crate::sanitize_border(&style);
        let margin = crate::resolve_margins(&style, 0.0);
        let edges = if self.style.writing_mode.is_horizontal() {
            padding.horizontal() + border.horizontal() + margin.horizontal()
        } else {
            padding.vertical() + border.vertical() + margin.vertical()
        };
        let own = crate::composed_children_flat(dom, child);
        // The floor measures the inline's own content without the block's
        // indentation. Line-box PR-1b will replace it with edge advances.
        style.text_indent = elidex_plugin::TextIndent::default();
        let mut first = IndentLine::First;
        let content = run_content_sizes(
            dom,
            &Run {
                children: &own,
                parent: child,
                parent_style: &style,
                wanted: self.wanted,
            },
            self.env,
            &mut first,
            &mut |_, _, _| ContentSizes::ZERO,
        );
        Some(content.plus(edges))
    }
}

/// Flex intrinsic sizing (CSS Sizing Level 3 §5.1).
pub fn compute_flex_intrinsic(
    dom: &mut EcsDom,
    question: &ContentQuestion<'_>,
    env: &LayoutEnv<'_>,
) -> IntrinsicSizes {
    let style = question.style();
    // CSS Flexbox 1 §5.1: row follows the inline axis in every writing mode.
    let row = matches!(
        style.flex_direction,
        FlexDirection::Row | FlexDirection::RowReverse
    );
    let nowrap = matches!(style.flex_wrap, FlexWrap::Nowrap);

    let child_sizes_list = collect_child_intrinsic_sizes(dom, question, env);

    if child_sizes_list.is_empty() {
        return IntrinsicSizes::default();
    }

    if row {
        let gap = crate::resolve_gap(&style.column_gap, None, 0.0);
        let gap_total = total_gap(child_sizes_list.len(), gap);
        let sum_min: f32 = child_sizes_list.iter().map(|s| s.min_content).sum();
        let sum_max: f32 = child_sizes_list.iter().map(|s| s.max_content).sum();
        let max_min = child_sizes_list
            .iter()
            .map(|s| s.min_content)
            .fold(0.0_f32, f32::max);
        // CSS Sizing L3 §5.1:
        // nowrap: min = sum(items min) + gaps, max = sum(items max) + gaps
        // wrap: min = max(items min) (no gap — single item per line), max = sum + gaps
        if nowrap {
            IntrinsicSizes {
                min_content: sum_min + gap_total,
                max_content: sum_max + gap_total,
            }
        } else {
            IntrinsicSizes {
                min_content: max_min,
                max_content: sum_max + gap_total,
            }
        }
    } else {
        // In a column, main-axis gaps do not contribute to intrinsic inline size.
        let max_min = child_sizes_list
            .iter()
            .map(|s| s.min_content)
            .fold(0.0_f32, f32::max);
        let max_max = child_sizes_list
            .iter()
            .map(|s| s.max_content)
            .fold(0.0_f32, f32::max);
        IntrinsicSizes {
            min_content: max_min,
            max_content: max_max,
        }
    }
}

pub(crate) fn text_sizes(
    dom: &mut EcsDom,
    text: &[Entity],
    style: &ComputedStyle,
    parent: Entity,
    env: &LayoutEnv<'_>,
) -> IntrinsicSizes {
    let mut line = IndentLine::First;
    let run = Run {
        children: text,
        parent,
        parent_style: style,
        wanted: Wanted::Both,
    };
    run_content_sizes(dom, &run, env, &mut line, &mut |_, _, _| ContentSizes::ZERO).both()
}

/// Collect per-child outer contributions (`intrinsic_contribution`), and the sizes of each
/// group of adjacent text nodes.
fn collect_child_intrinsic_sizes(
    dom: &mut EcsDom,
    question: &ContentQuestion<'_>,
    env: &LayoutEnv<'_>,
) -> Vec<IntrinsicSizes> {
    let parent_style = question.style();
    let flow = env
        .scroll_limits
        .flow_for_children(dom, question.entity(), parent_style);
    let mut result = Vec::new();
    let mut remaining = question.item_children();
    while let Some(item) = next_item(dom, &mut remaining) {
        result.push(match item {
            // No percentage reference until PR 5 hands the flex container's (plan §7.1(b)).
            Item::Element(child)
                if !crate::helpers::is_container_item(
                    crate::try_get_style(dom, child).as_ref(),
                ) =>
            {
                continue
            }
            Item::Element(child) => intrinsic_contribution(
                dom,
                child,
                flow,
                Size {
                    width: None,
                    height: None,
                },
                &env.deeper(),
            ),
            Item::Text(text) => text_sizes(dom, &text, parent_style, question.entity(), env),
        });
    }
    result
}
