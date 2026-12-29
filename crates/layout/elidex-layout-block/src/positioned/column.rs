//! In which column of a multicol container a part of a broken box lies.

use std::collections::HashSet;

use elidex_ecs::{EcsDom, Entity, FragmentNode};
use elidex_plugin::{ComputedStyle, MulticolInfo, WritingMode};

pub use elidex_ecs::column::{ColumnPart, ColumnPlace};

/// Find the part's column with the same form controls as inline collection.
#[must_use]
pub fn column_of(dom: &EcsDom, part: ColumnPart, container: Entity) -> Option<ColumnPlace> {
    elidex_form::ColumnSelection::column_of(dom, part, container)
}

/// The axis along which `slice` cuts is the block-flow direction of the columns, which
/// is that of the container that made the fragments (css-break-3 §2), also if this box
/// has another writing mode. One box is not cut, so there the axis does not matter.
/// For readers after layout.
#[must_use]
pub fn fragment_flow(dom: &EcsDom, style: &ComputedStyle, nodes: &[&FragmentNode]) -> WritingMode {
    let container = nodes.first().map(|node| node.container);
    let info = container.and_then(|node| dom.world().get::<&MulticolInfo>(node).ok());
    info.map_or(style.writing_mode, |info| info.writing_mode)
}

/// Prepare the checked child lists of all parents in the boxes that are broken over columns.
///
/// [`column_of`] asks for the parent of each part and of the boxes around it. With a current
/// list each question is one lookup; without one it reads all siblings. Layout calls this after
/// its last change of the tree, because such a change makes the lists out of date. Children of
/// a shadow root, a shadow host or a slot have no such list and are asked for as before.
pub fn prepare_parents_in_columns(dom: &mut EcsDom) {
    if dom.fragment_tree().is_empty() {
        return;
    }
    let nodes = dom.fragment_tree().nodes();
    let mut open: Vec<Entity> = nodes.iter().filter_map(|node| node.entity).collect();
    // A broken box can be in another one, and each has a node for each of its columns.
    let mut seen = HashSet::new();
    while let Some(parent) = open.pop() {
        if !seen.insert(parent) {
            continue;
        }
        let children = dom.composed_children(parent);
        // One child prepares the list for all, but a `::before` does not, and it comes first.
        for &child in children.iter().take(2) {
            let _ = dom.prepare_flat_tree_parent(child);
        }
        open.extend(children);
    }
}
