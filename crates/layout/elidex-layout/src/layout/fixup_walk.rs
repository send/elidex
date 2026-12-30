//! Table fixup before layout.
//!
//! CSS Tables 3 §2.2.1 makes fixup part of box generation, and sizes are measured on
//! boxes, so no size may be measured on a tree that fixup has not finished. One walk runs
//! fixup on every parent that layout dispatch reaches, outer before inner, before layout
//! starts. It keeps no description of its own of what layout dispatches: each step asks
//! the function layout uses ([`formatting_context`], [`flow_child`], [`children_are_block`],
//! [`inline_child`], [`is_container_item`], [`split_segments`], [`fixup_table`],
//! [`collect_positioned_descendants`], [`lays_out_fixed_descendants`], [`is_replaced`]).
//! What the walk carries is what the layout input carries that changes the answer: the
//! depth, against [`MAX_LAYOUT_DEPTH`], and whether the viewport is known.
//!
//! After the walk, table layout only reads the rows and cells, except for the tables the
//! walk returns as left out ([`elidex_layout_table::LayoutAfterWalk`]).
//!
//! [`flow_child`]: elidex_layout_block::block::flow_child
//! [`children_are_block`]: elidex_layout_block::block::children_are_block
//! [`inline_child`]: elidex_layout_block::inline::inline_child
//! [`is_container_item`]: elidex_layout_block::helpers::is_container_item
//! [`split_segments`]: elidex_layout_multicol::split_segments
//! [`fixup_table`]: elidex_layout_table::fixup_table
//! [`collect_positioned_descendants`]: elidex_layout_block::positioned::collect_positioned_descendants
//! [`lays_out_fixed_descendants`]: elidex_layout_block::positioned::lays_out_fixed_descendants
//! [`is_replaced`]: elidex_layout_block::helpers::is_replaced

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::block::{children_are_block, flow_child, FlowChild};
use elidex_layout_block::formatting::{formatting_context, FormattingContext};
use elidex_layout_block::inline::{inline_child, InlineChild};
use elidex_layout_block::positioned;
use elidex_layout_block::MAX_LAYOUT_DEPTH;
use elidex_plugin::ComputedStyle;
use std::collections::BTreeSet;

/// Where layout starts on the Document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    /// [`super::layout_document`]: its children are stacked.
    Screen,
    /// [`super::layout_page_entry`]: the Document is dispatched.
    Paged,
}

/// A box that layout dispatches, with the parts of its input that decide what it
/// dispatches in turn.
#[derive(Clone, Copy, Debug)]
struct Visit {
    entity: Entity,
    /// `LayoutInput::depth`.
    depth: u32,
    /// `LayoutInput::viewport.is_some()`.
    viewport: bool,
}

enum Task {
    /// [`super::dispatch_layout_child`] of the box.
    Dispatch(Visit),
    /// `layout_positioned_children` with the box as containing block. Layout runs it after
    /// the box's in-flow content, so the walk does too.
    Positioned(Visit),
    /// Nothing: the walk leaves this table, with everything below it, to layout's own fixup.
    LeftOut(Entity),
}

/// Run table fixup on every parent that layout from `document` reaches, before that layout.
/// Returns the tables it left out.
pub(super) fn fixup_before_layout(
    dom: &mut EcsDom,
    document: Entity,
    entry: Entry,
) -> BTreeSet<Entity> {
    let mut left_out = BTreeSet::new();
    let top = Visit {
        entity: document,
        depth: 0,
        viewport: true,
    };
    let mut tasks = Vec::new();
    match entry {
        // `layout_document` stacks the children, then lays out the positioned
        // descendants (`finish_initial_positions`).
        Entry::Screen => {
            tasks.push(Task::Positioned(top));
            let children = elidex_layout_block::composed_children_flat(dom, document);
            let mut next = Vec::new();
            flow(dom, &children, 0, true, &mut next);
            tasks.extend(next.into_iter().rev());
        }
        Entry::Paged => tasks.push(Task::Dispatch(top)),
    }
    while let Some(task) = tasks.pop() {
        let mut next = Vec::new();
        match task {
            Task::Dispatch(visit) => dispatch(dom, visit, &mut next),
            Task::Positioned(visit) => positioned_descendants(dom, visit, &mut next),
            Task::LeftOut(table) => {
                left_out.insert(table);
            }
        }
        // `next` is in layout's order; the first is popped first.
        tasks.extend(next.into_iter().rev());
    }
    left_out
}

/// [`super::dispatch_layout_child`]: fixup on the box, then the boxes its algorithm
/// dispatches, then its positioned descendants if it lays them out.
fn dispatch(dom: &mut EcsDom, visit: Visit, next: &mut Vec<Task>) {
    let style = elidex_layout_block::get_style(dom, visit.entity);
    if super::wraps_misparented_parts(style.display) {
        elidex_layout_table::wrap_misparented_table_parts(dom, visit.entity);
    }
    let contains = dispatch_children(dom, visit, &style, next);
    // `dispatch_layout_child` finishes the paged document's initial containing block.
    let document = visit.depth == 0 && visit.viewport && dom.is_document_root(visit.entity);
    if contains || document {
        next.push(Task::Positioned(visit));
    }
}

/// The boxes that the layout algorithm of `visit`'s box dispatches, into `next`. Returns
/// whether it then lays out the positioned descendants it contains.
fn dispatch_children(
    dom: &mut EcsDom,
    visit: Visit,
    style: &ComputedStyle,
    next: &mut Vec<Task>,
) -> bool {
    let Visit {
        entity,
        depth,
        viewport,
    } = visit;
    let owns = dom.get_parent(entity).is_none()
        || elidex_layout_block::helpers::BoxTree::owns_positioned_descendants(dom, entity, style);
    match formatting_context(style, super::is_replaced_element(dom, entity)) {
        FormattingContext::Contents => false,
        // `layout_flex`: nothing below an empty container or at the depth limit.
        FormattingContext::Flex => {
            let children = elidex_layout_block::items::item_children(dom, entity);
            if children.is_empty() || depth >= MAX_LAYOUT_DEPTH {
                return false;
            }
            next.extend(items(dom, &children).map(task(depth + 1, viewport)));
            owns
        }
        // `layout_grid`: grid items get no viewport.
        FormattingContext::Grid => {
            if depth >= MAX_LAYOUT_DEPTH {
                return false;
            }
            let children = elidex_layout_block::items::item_children(dom, entity);
            next.extend(items(dom, &children).map(task(depth + 1, false)));
            owns
        }
        // `layout_table` returns before its fixup at the depth limit. Captions and cells
        // get no viewport; the positioned descendants of rows and row groups are laid out
        // with the table's own input. A table with a slot among its parts is left to
        // layout's own fixup calls, with everything below it (`in_left_out_table`).
        FormattingContext::Table => {
            if depth >= MAX_LAYOUT_DEPTH {
                return false;
            }
            let Some(dispatch) = elidex_layout_table::fixup_table(dom, entity) else {
                next.push(Task::LeftOut(entity));
                return false;
            };
            next.extend(dispatch.parts.into_iter().map(task(depth + 1, false)));
            next.extend(dispatch.positioned_owners.into_iter().map(|owner| {
                Task::Positioned(Visit {
                    entity: owner,
                    depth,
                    viewport,
                })
            }));
            owns
        }
        FormattingContext::Multicol => {
            let children = elidex_layout_block::composed_children_flat(dom, entity);
            for segment in elidex_layout_multicol::split_segments(dom, &children) {
                match segment {
                    elidex_layout_multicol::Segment::Spanner(spanner) => {
                        next.push(task(depth + 1, viewport)(spanner));
                    }
                    // Each column stacks its share of the children.
                    elidex_layout_multicol::Segment::Normal(children) => {
                        flow(dom, &children, depth + 1, viewport, next);
                    }
                }
            }
            owns
        }
        // `layout_block_inner`. A replaced element lays out nothing below it.
        FormattingContext::Block => {
            if elidex_layout_block::helpers::is_replaced(dom, entity) {
                return false;
            }
            let root = depth == 0 && dom.get_parent(entity).is_none();
            let document = root && dom.is_document_root(entity);
            let standalone = root && (!document || !viewport);
            let children = elidex_layout_block::composed_children_flat(dom, entity);
            if !children.is_empty() && depth < MAX_LAYOUT_DEPTH {
                if children_are_block(dom, &children) {
                    flow(dom, &children, depth + 1, viewport, next);
                } else {
                    // The inline context's input is the block's own.
                    atomic_inlines(dom, &children, depth + 1, next);
                }
            }
            standalone
                || (!document
                    && elidex_layout_block::helpers::BoxTree::owns_positioned_descendants(
                        dom, entity, style,
                    ))
        }
    }
}

/// The dispatch of a box with an input at `depth` that has the viewport or not.
fn task(depth: u32, viewport: bool) -> impl Fn(Entity) -> Task {
    move |entity| {
        Task::Dispatch(Visit {
            entity,
            depth,
            viewport,
        })
    }
}

/// The children that a flex or grid container lays out as items.
fn items<'a>(dom: &'a EcsDom, children: &'a [Entity]) -> impl Iterator<Item = Entity> + 'a {
    // This walk needs only the element boundaries, never text or its white space.
    children.iter().copied().filter(|&child| {
        elidex_layout_block::helpers::is_container_item(
            elidex_layout_block::try_get_style(dom, child).as_ref(),
        )
    })
}

/// `stack_block_children` with an input at `depth`: in-flow blocks at that depth, floats
/// one deeper without a viewport (`layout_float`), and the atomic inlines of each inline
/// run one deeper (`flush_inline_run` passes the stack's own input to the inline context).
fn flow(dom: &EcsDom, children: &[Entity], depth: u32, viewport: bool, next: &mut Vec<Task>) {
    let mut run = Vec::new();
    for &child in children {
        let kind = flow_child(elidex_layout_block::try_get_style(dom, child).as_ref());
        match kind {
            FlowChild::Hidden | FlowChild::OutOfFlow => {}
            FlowChild::Inline => run.push(child),
            FlowChild::Float | FlowChild::InFlow => {
                atomic_inlines(dom, &run, depth + 1, next);
                run.clear();
                let visit = if kind == FlowChild::Float {
                    Visit {
                        entity: child,
                        depth: depth + 1,
                        viewport: false,
                    }
                } else {
                    Visit {
                        entity: child,
                        depth,
                        viewport,
                    }
                };
                next.push(Task::Dispatch(visit));
            }
        }
    }
    atomic_inlines(dom, &run, depth + 1, next);
}

/// The atomic inlines of an inline run, at any depth of inline elements, in the order the
/// inline item collection meets them. `layout_atomic_items` gives them no viewport.
fn atomic_inlines(dom: &EcsDom, run: &[Entity], depth: u32, next: &mut Vec<Task>) {
    // Each entry is a node and the collection's recursion level of the list it is in.
    let mut pending: Vec<(Entity, u32)> = run.iter().rev().map(|&node| (node, 0)).collect();
    while let Some((node, level)) = pending.pop() {
        let Some(style) = elidex_layout_block::try_get_style(dom, node) else {
            continue;
        };
        match inline_child(dom, node, &style) {
            InlineChild::Atomic => next.push(Task::Dispatch(Visit {
                entity: node,
                depth,
                viewport: false,
            })),
            InlineChild::Inline if level + 1 < MAX_LAYOUT_DEPTH => {
                let children = dom.composed_children(node);
                pending.extend(children.into_iter().rev().map(|child| (child, level + 1)));
            }
            _ => {}
        }
    }
}

/// `layout_positioned_children` of a containing block: its absolutely positioned
/// descendants, and its fixed ones if it lays them out, one deeper with its viewport.
///
/// The walk visits no parent that [`in_left_out_table`] names. Below a table it stops at
/// a left-out one, so every box it reaches through its own tasks is outside; a positioned
/// descendant is collected through the flat tree from its containing block and can lie
/// below a left-out table between the two, so it is asked here, with the climb stopping at
/// the containing block, which the walk reached and so is outside.
///
/// [`in_left_out_table`]: elidex_layout_table::in_left_out_table
fn positioned_descendants(dom: &EcsDom, visit: Visit, next: &mut Vec<Task>) {
    if visit.depth >= MAX_LAYOUT_DEPTH {
        return;
    }
    let (absolute, fixed) = positioned::collect_positioned_descendants(dom, visit.entity);
    let fixed = if positioned::lays_out_fixed_descendants(dom, visit.entity, visit.viewport) {
        fixed
    } else {
        Vec::new()
    };
    next.extend(absolute.into_iter().chain(fixed).map(|entity| {
        let outside = Some(visit.entity);
        match elidex_layout_table::in_left_out_table(dom, entity, outside) {
            Some(table) => Task::LeftOut(table),
            None => Task::Dispatch(Visit {
                entity,
                depth: visit.depth + 1,
                viewport: visit.viewport,
            }),
        }
    }));
}

#[cfg(test)]
mod item_tests {
    use super::{dispatch_children, Task, Visit};
    use elidex_ecs::{Attributes, EcsDom, PseudoElementMarker, ShadowRootMode};
    use elidex_layout_block::items::item_children;
    use elidex_plugin::{ComputedStyle, Display, Position};

    #[test]
    fn projected_positioned_pair_separates_text_before_filtering_items() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let host = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(doc, host));
        let b = dom.create_text_ownerless_fixture("B");
        assert!(dom.append_child(host, b));
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let a = dom.create_text_ownerless_fixture("A");
        assert!(dom.append_child(root, a));
        let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
        assert!(dom.append_child(root, slot));
        dom.world_mut()
            .insert_one(
                slot,
                ComputedStyle {
                    display: Display::Contents,
                    ..Default::default()
                },
            )
            .unwrap();
        let before = dom.create_text_ownerless_fixture("");
        assert!(dom.append_child(slot, before));
        dom.world_mut()
            .insert_one(before, PseudoElementMarker::Before)
            .unwrap();
        dom.prepare_slot_projections();
        for position in [Position::Absolute, Position::Relative, Position::Sticky] {
            dom.world_mut()
                .insert_one(
                    before,
                    ComputedStyle {
                        position,
                        display: Display::Block,
                        ..Default::default()
                    },
                )
                .unwrap();
            let children = item_children(&dom, host);
            assert_eq!(children, [a, before, b]);
            let expected = (position != Position::Absolute).then_some(before);
            let visit = Visit {
                entity: host,
                depth: 1,
                viewport: true,
            };
            for display in [Display::Flex, Display::Grid] {
                let style = ComputedStyle {
                    display,
                    ..Default::default()
                };
                let mut next = Vec::new();
                dispatch_children(&mut dom, visit, &style, &mut next);
                let dispatched = next.iter().map(|task| match task {
                    Task::Dispatch(child) => child.entity,
                    _ => panic!("unexpected task for {display:?}"),
                });
                assert!(dispatched.eq(expected), "{display:?}, {position:?}");
            }
        }
    }
}
