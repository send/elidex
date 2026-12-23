//! Block and flex intrinsic sizing.

use crate::{get_style, inline, total_gap, IntrinsicSizes, LayoutEnv};
use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{ComputedStyle, FlexDirection, FlexWrap, Size};
use elidex_text::ShapeAxis;

use super::intrinsic_contribution;
use crate::block::FlowChild;

#[cfg(test)]
thread_local! {
    /// Direct-child entries a run's atomic closure inspects to tell a direct atomic from a
    /// nested one (plan §7.7: the block walk visits each child a bounded number of times).
    pub(crate) static DIRECT_ATOMIC_CHECKS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

/// The inline measure of `children` as one run of `parent` (CSS Sizing 3 §5.1), each atomic
/// giving `atomic`'s contribution.
pub(super) fn run_content_sizes(
    dom: &mut EcsDom,
    children: &[Entity],
    parent_style: &ComputedStyle,
    parent: Entity,
    env: &LayoutEnv<'_>,
    atomic: &mut dyn FnMut(&mut EcsDom, Entity) -> IntrinsicSizes,
) -> IntrinsicSizes {
    let (items, ..) = inline::collect_inline_items(dom, children, parent_style, parent, false);
    let axis = ShapeAxis::from_mode(parent_style.writing_mode, parent_style.text_orientation);
    inline::inline_content_sizes(
        &items,
        env.font_db,
        axis,
        inline::Wanted::Both,
        &mut |entity| atomic(dom, entity),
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
/// `reference` is the box's own percentage reference, the asked axis already `None`; the
/// children get the reference the box gives them ([`child_reference`]).
pub(super) fn compute_block_intrinsic(
    dom: &mut EcsDom,
    entity: Entity,
    children: &[Entity],
    reference: Size<Option<f32>>,
    env: &LayoutEnv<'_>,
    grid: super::GridIntrinsicFn,
) -> IntrinsicSizes {
    let style = get_style(dom, entity);
    let child_reference = child_reference(&style, reference);
    let kinds: Vec<FlowChild> = children
        .iter()
        .map(|&child| crate::block::flow_child(crate::try_get_style(dom, child).as_ref()))
        .collect();
    let has_block_child = kinds
        .iter()
        .any(|kind| matches!(kind, FlowChild::InFlow | FlowChild::Float));
    let walk = BlockWalk {
        parent: entity,
        style: &style,
        reference: child_reference,
        env,
        grid,
        has_block_child,
    };
    let mut total = IntrinsicSizes::default();
    let mut run: Vec<Entity> = Vec::new();
    for (&child, kind) in children.iter().zip(kinds) {
        match kind {
            FlowChild::Hidden | FlowChild::OutOfFlow => {}
            FlowChild::Inline => run.push(child),
            FlowChild::InFlow | FlowChild::Float => {
                if !run.is_empty() {
                    total = largest(total, walk.run(dom, &run));
                    run.clear();
                }
                let sizes = intrinsic_contribution(
                    dom,
                    child,
                    style.writing_mode,
                    child_reference,
                    &env.deeper(),
                    grid,
                );
                total = largest(total, sizes);
            }
        }
    }
    if !run.is_empty() {
        total = largest(total, walk.run(dom, &run));
    }
    total
}

/// The larger of two pairs of sizes, each size apart.
fn largest(a: IntrinsicSizes, b: IntrinsicSizes) -> IntrinsicSizes {
    IntrinsicSizes {
        min_content: a.min_content.max(b.min_content),
        max_content: a.max_content.max(b.max_content),
    }
}

/// What the runs of one block measure share.
struct BlockWalk<'s, 'e> {
    parent: Entity,
    style: &'s ComputedStyle,
    reference: Size<Option<f32>>,
    env: &'s LayoutEnv<'e>,
    grid: super::GridIntrinsicFn,
    has_block_child: bool,
}

impl BlockWalk<'_, '_> {
    /// The sizes of one run. Each atomic gives its contribution under the "no probe" mark
    /// (plan §7.2), except where the box has a block-level child: there an atomic that is a
    /// direct child is measured in full, probes included, and each other direct inline-level
    /// element floors the run's sizes by its own edges plus its own items with atomics
    /// counted zero. Both keep what main's child loop gave such a child; the floor goes with
    /// the edges of an inline box in the run's sizes (the line-box memo's PR-1b).
    fn run(&self, dom: &mut EcsDom, run: &[Entity]) -> IntrinsicSizes {
        let mode = self.style.writing_mode;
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
        let marked = self.env.deeper_without_probes();
        let full = self.env.deeper();
        let (reference, grid) = (self.reference, self.grid);
        let mut next_direct = 0;
        let mut sizes = run_content_sizes(
            dom,
            run,
            self.style,
            self.parent,
            self.env,
            &mut |dom, atomic| {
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
                intrinsic_contribution(dom, atomic, mode, reference, env, grid)
            },
        );
        if self.has_block_child {
            for &child in run {
                if let Some(floor) = self.inline_box_floor(dom, child) {
                    sizes = largest(sizes, floor);
                }
            }
        }
        sizes
    }

    /// The floor a direct inline-level element that is not atomic (`inline_child`) gives its
    /// run: its padding, border and margins on the run's inline axis plus the sizes of its own
    /// items with atomics counted zero. It reads no sizing property of the element.
    fn inline_box_floor(&self, dom: &mut EcsDom, child: Entity) -> Option<IntrinsicSizes> {
        let style = crate::try_get_style(dom, child)?;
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
        let content = run_content_sizes(dom, &own, &style, child, self.env, &mut |_, _| {
            IntrinsicSizes::default()
        });
        Some(IntrinsicSizes {
            min_content: content.min_content + edges,
            max_content: content.max_content + edges,
        })
    }
}

/// Flex intrinsic sizing (CSS Sizing Level 3 §5.1).
pub(super) fn compute_flex_intrinsic(
    dom: &mut EcsDom,
    entity: Entity,
    children: &[Entity],
    env: &LayoutEnv<'_>,
    grid: super::GridIntrinsicFn,
) -> IntrinsicSizes {
    let style = get_style(dom, entity);
    // CSS Flexbox 1 §5.1: row follows the inline axis in every writing mode.
    let row = matches!(
        style.flex_direction,
        FlexDirection::Row | FlexDirection::RowReverse
    );
    let nowrap = matches!(style.flex_wrap, FlexWrap::Nowrap);

    let child_sizes_list = collect_child_intrinsic_sizes(dom, entity, children, env, grid, &style);

    if child_sizes_list.is_empty() {
        return IntrinsicSizes::default();
    }

    if row {
        let gap = style
            .column_gap
            .used_value(None)
            .unwrap_or_default()
            .max(0.0);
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

/// Collect per-child outer contributions (`intrinsic_contribution`), and the sizes of each
/// group of adjacent text nodes.
fn collect_child_intrinsic_sizes(
    dom: &mut EcsDom,
    parent: Entity,
    children: &[Entity],
    env: &LayoutEnv<'_>,
    grid: super::GridIntrinsicFn,
    parent_style: &elidex_plugin::ComputedStyle,
) -> Vec<IntrinsicSizes> {
    let mut result = Vec::new();
    // Adjacent text nodes form one anonymous flex item (Flexbox 1 §4).
    let mut remaining = children;
    while let Some((&child, rest)) = remaining.split_first() {
        if crate::try_get_style(dom, child).is_some() {
            // No percentage reference until PR 5 hands the flex container's (plan §7.1(b)).
            let indefinite = Size {
                width: None,
                height: None,
            };
            result.push(intrinsic_contribution(
                dom,
                child,
                parent_style.writing_mode,
                indefinite,
                &env.deeper(),
                grid,
            ));
            remaining = rest;
        } else {
            let end = 1 + rest
                .iter()
                .take_while(|&&node| crate::try_get_style(dom, node).is_none())
                .count();
            let (text, tail) = remaining.split_at(end);
            let visible = text.iter().any(|&node| {
                dom.world()
                    .get::<&elidex_ecs::TextContent>(node)
                    .is_ok_and(|t| {
                        !t.0.to_scalar()
                            .trim_matches([' ', '\t', '\r', '\n', '\x0c'])
                            .is_empty()
                    })
            });
            if visible {
                // Text only: no atomic reaches this run.
                result.push(run_content_sizes(
                    dom,
                    text,
                    parent_style,
                    parent,
                    env,
                    &mut |_, _| IntrinsicSizes::default(),
                ));
            }
            remaining = tail;
        }
    }
    result
}
