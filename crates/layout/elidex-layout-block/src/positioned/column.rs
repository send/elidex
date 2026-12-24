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
    /// A line, by the first node of its run and the `column` of its
    /// [`InlineFragment`](elidex_ecs::InlineFragment).
    Line(Entity, Option<u32>),
}

/// What [`column_of`] answers.
#[derive(Clone, Copy, Debug)]
pub struct ColumnPlace {
    /// The innermost broken block box that contains the part.
    pub block: Entity,
    /// The column in which the part lies. `block` has a fragment there.
    pub column: u32,
    /// Whether layout recorded that column. If not, it is the last one of `block`, and the
    /// part was laid out against the `LayoutBox` of `block`, which can be beside the columns.
    pub recorded: bool,
    /// Whether the part is a box whose content can be in other columns than the box: an
    /// inline box in a run, or an element with `display: contents`.
    pub is_open: bool,
}

/// The innermost broken block box of the multicol `container` that contains `part`, and the
/// column in which the part lies. `None` if no such box contains it: then no effect of a
/// fragment reaches it.
///
/// The records in the tree can be older than the last layout.
#[must_use]
pub fn column_of(dom: &EcsDom, mut part: ColumnPart, container: Entity) -> Option<ColumnPlace> {
    let (ColumnPart::Node(node) | ColumnPart::Line(node, _)) = part;
    // The part and the boxes around it.
    let mut way = vec![node];
    // An old containing block can be inside the box it is recorded on, so count the steps.
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let current = *way.last()?;
        if let Some(ContainingBlock(block)) = containing_block(dom, current) {
            let block = block?;
            if is_broken_block(dom, block, container) {
                return place_in(dom, block, container, None);
            }
            // The part is where the box is that contains it.
            part = ColumnPart::Node(block);
            way = vec![block];
            continue;
        }
        let parent = dom.flat_tree_parent(current)?;
        if is_broken_block(dom, parent, container) {
            let (column, is_open) = recorded(dom, &way, part);
            let mut place = place_in(dom, parent, container, column)?;
            // Not if the part is an absolute box in the box that this says it of.
            place.is_open = is_open && way[0] == node;
            return Some(place);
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

/// The place in `broken` in this column if it has a fragment there, else in its last one.
fn place_in(
    dom: &EcsDom,
    broken: Entity,
    container: Entity,
    column: Option<u32>,
) -> Option<ColumnPlace> {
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
    let last = last?;
    Some(ColumnPlace {
        block: broken,
        column: last,
        recorded: column == Some(last),
        is_open: false,
    })
}

/// The column that layout recorded for `part`, the first node of `way`, and whether that node
/// is an open box ([`ColumnPlace::is_open`]). The last node is a child of the broken box.
fn recorded(dom: &EcsDom, way: &[Entity], part: ColumnPart) -> (Option<u32>, bool) {
    let world = dom.world();
    let record = |node| world.get::<&InColumn>(node).ok().map(|column| column.0);
    let style = |node| world.get::<&ComputedStyle>(node).ok();
    let is_contents = |node| style(node).is_some_and(|style| style.display == Display::Contents);
    let is_open = is_contents(way[0]);
    // A box with `display: contents` is no box, so what is in it counts as a child.
    let mut boxes = way.iter().rev().copied().filter(|&node| !is_contents(node));
    let Some(child) = boxes.next() else {
        return (None, is_open);
    };
    if style(child).is_some_and(|style| is_block_level(style.display)) {
        return (record(child), is_open);
    }
    // The part is in a run of inline content.
    let mut inline = None;
    for node in std::iter::once(child).chain(boxes) {
        let Some(style) = style(node) else { continue };
        match inline_child(dom, node, &style) {
            // A line is not in the atomic with which its run begins.
            InlineChild::Atomic if matches!(part, ColumnPart::Line(first, _) if first == node) => {}
            InlineChild::Atomic => return (record(node).or_else(|| record(child)), is_open),
            InlineChild::Inline => inline = Some(node),
            _ => {}
        }
    }
    let own = match part {
        ColumnPart::Line(_, column) => column,
        ColumnPart::Node(_) => inline.and_then(record),
    };
    let is_open = is_open || inline == Some(way[0]);
    (own.or_else(|| record(child)), is_open)
}
