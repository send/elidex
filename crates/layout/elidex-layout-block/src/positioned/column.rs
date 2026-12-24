//! In which column of a multicol container a part of a broken box lies.

use elidex_ecs::{ContainingBlock, EcsDom, Entity, InColumn, MAX_ANCESTOR_DEPTH};
use elidex_plugin::{ComputedStyle, Display};

use super::is_absolutely_positioned;
use crate::block::is_block_level;
use crate::inline::{inline_child, InlineChild};

/// What is painted or hit as one piece.
#[derive(Clone, Copy, Debug)]
pub enum ColumnPart {
    /// A box, or a text that is in no recorded line.
    Node(Entity),
    /// A line, by a node that has content on it and the `column` of its
    /// [`InlineFragment`](elidex_ecs::InlineFragment).
    Line(Entity, Option<u32>),
}

/// The innermost broken block box of the multicol `container` that contains `part`, and the
/// column of the fragment of that box in which the part lies. `None` if no such box contains
/// it: then no effect of a fragment reaches it.
///
/// The records in the tree can be older than the last layout. The box always has a fragment
/// in the column that this returns.
#[must_use]
pub fn column_of(dom: &EcsDom, mut part: ColumnPart, container: Entity) -> Option<(Entity, u32)> {
    let (ColumnPart::Node(node) | ColumnPart::Line(node, _)) = part;
    // The part and the boxes around it.
    let mut way = vec![node];
    // An old containing block can be inside the box it is recorded on, so count the steps.
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let current = *way.last()?;
        if let Some(ContainingBlock(block)) = containing_block(dom, current) {
            let block = block?;
            if is_broken_block(dom, block, container) {
                return fragment_column(dom, block, container, None);
            }
            // The part is where the box is that contains it.
            part = ColumnPart::Node(block);
            way = vec![block];
            continue;
        }
        let parent = dom.flat_tree_parent(current)?;
        if is_broken_block(dom, parent, container) {
            return fragment_column(dom, parent, container, recorded(dom, &way, part));
        }
        way.push(parent);
    }
    None
}

fn containing_block(dom: &EcsDom, node: Entity) -> Option<ContainingBlock> {
    let style = dom.world().get::<&ComputedStyle>(node).ok()?;
    if !is_absolutely_positioned(&style) {
        return None;
    }
    dom.world()
        .get::<&ContainingBlock>(node)
        .ok()
        .map(|block| *block)
}

/// Whether the columns of `container` break this box, and it is a block container. A flex,
/// grid or table container that breaks is painted as one box.
fn is_broken_block(dom: &EcsDom, node: Entity, container: Entity) -> bool {
    dom.fragment_tree()
        .fragments_for(node)
        .any(|fragment| fragment.container == container)
        && dom.world().get::<&ComputedStyle>(node).is_ok_and(|style| {
            !matches!(
                style.display,
                Display::Flex
                    | Display::InlineFlex
                    | Display::Grid
                    | Display::InlineGrid
                    | Display::Table
                    | Display::InlineTable
            )
        })
}

/// `broken` with this column if it has a fragment there, else with its last one.
fn fragment_column(
    dom: &EcsDom,
    broken: Entity,
    container: Entity,
    column: Option<u32>,
) -> Option<(Entity, u32)> {
    let mut last = None;
    for fragment in dom.fragment_tree().fragments_for(broken) {
        if fragment.container == container {
            if Some(fragment.fragmentainer) == column {
                last = column;
                break;
            }
            last = last.max(Some(fragment.fragmentainer));
        }
    }
    Some((broken, last?))
}

/// The column that layout recorded for `part`, the first node of `way`. The last node is a
/// child of the broken box.
fn recorded(dom: &EcsDom, way: &[Entity], part: ColumnPart) -> Option<u32> {
    let world = dom.world();
    let record = |node| world.get::<&InColumn>(node).ok().map(|column| column.0);
    let style = |node| world.get::<&ComputedStyle>(node).ok();
    // A box with `display: contents` is no box, so what is in it counts as a child.
    let nodes = way.iter().rev().copied();
    let mut boxes =
        nodes.filter(|&node| style(node).is_none_or(|style| style.display != Display::Contents));
    let child = boxes.next()?;
    if style(child).is_some_and(|style| is_block_level(style.display)) {
        return record(child);
    }
    // The part is in a run of inline content.
    let mut inline = None;
    for node in std::iter::once(child).chain(boxes) {
        let Some(style) = style(node) else { continue };
        match inline_child(dom, node, &style) {
            InlineChild::Atomic => return record(node).or_else(|| record(child)),
            InlineChild::Inline => inline = Some(node),
            _ => {}
        }
    }
    let own = match part {
        ColumnPart::Line(_, column) => column,
        ColumnPart::Node(_) => inline.and_then(record),
    };
    own.or_else(|| record(child))
}
