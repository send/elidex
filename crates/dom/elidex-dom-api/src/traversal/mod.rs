//! `TreeWalker` and `NodeIterator` implementations (WHATWG DOM §6 Traversal).
//!
//! These provide filtered traversal of the DOM tree, matching the Web API
//! `TreeWalker` and `NodeIterator` interfaces.

use elidex_ecs::{EcsDom, Entity, NodeKind};

mod filter;
mod node_iterator;
mod tree_walker;

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;

/// Map a `NodeKind` to its `whatToShow` bitmask bit.
fn node_kind_bit(kind: NodeKind) -> u32 {
    match kind {
        NodeKind::Element => SHOW_ELEMENT,
        NodeKind::Attribute => 0x2,
        NodeKind::Text => SHOW_TEXT,
        NodeKind::CdataSection => 0x8,
        NodeKind::ProcessingInstruction => 0x40,
        NodeKind::Comment => SHOW_COMMENT,
        NodeKind::Document => SHOW_DOCUMENT,
        NodeKind::DocumentType => 0x200,
        NodeKind::DocumentFragment => 0x400,
        // Window / WorkerGlobalScope / OffscreenCanvas are not Nodes per
        // WHATWG and are not exposed through NodeIterator / TreeWalker
        // `whatToShow`.
        NodeKind::Window | NodeKind::Worker | NodeKind::OffscreenCanvas => 0,
    }
}

/// Check if a node's kind is accepted by the given `what_to_show` mask.
fn accepts(entity: Entity, what_to_show: u32, dom: &EcsDom) -> bool {
    if what_to_show == SHOW_ALL {
        return true;
    }
    let Some(kind) = dom.node_kind(entity) else {
        return false;
    };
    (what_to_show & node_kind_bit(kind)) != 0
}

// ---------------------------------------------------------------------------
// Pre-order traversal helpers
// ---------------------------------------------------------------------------

/// Return the next node in pre-order traversal, confined within `root`.
fn next_in_preorder(current: Entity, root: Entity, dom: &EcsDom) -> Option<Entity> {
    // First child?
    if let Some(child) = dom.get_first_child(current) {
        return Some(child);
    }
    // Walk up to find next sibling.
    let mut node = current;
    loop {
        if node == root {
            return None;
        }
        if let Some(sib) = dom.get_next_sibling(node) {
            return Some(sib);
        }
        node = dom.get_parent(node)?;
    }
}

/// Return the next node in pre-order traversal but skip `current`'s
/// subtree entirely (WHATWG DOM §6.2 `TreeWalker` filter Reject:
/// rejected nodes have their descendants pruned from the walk).
/// Walks to `current`'s next sibling, falling back to the nearest
/// ancestor's next sibling. Confined within `root`.
fn next_in_preorder_skip_subtree(current: Entity, root: Entity, dom: &EcsDom) -> Option<Entity> {
    let mut node = current;
    loop {
        if node == root {
            return None;
        }
        if let Some(sib) = dom.get_next_sibling(node) {
            return Some(sib);
        }
        node = dom.get_parent(node)?;
    }
}

/// Return the previous node in pre-order traversal, confined within `root`.
fn prev_in_preorder(current: Entity, root: Entity, dom: &EcsDom) -> Option<Entity> {
    if current == root {
        return None;
    }
    // Previous sibling's deepest last descendant, or parent.
    if let Some(sib) = dom.get_prev_sibling(current) {
        return Some(last_descendant(sib, dom));
    }
    dom.get_parent(current)
}

/// Walk to the deepest last-child descendant of `node`.
fn last_descendant(node: Entity, dom: &EcsDom) -> Entity {
    let mut current = node;
    while let Some(last) = dom.get_last_child(current) {
        current = last;
    }
    current
}

pub use filter::{
    FilterAction, FilterActivity, FilterError, NodeFilterResult, TraversalFilter, FILTER_ACCEPT,
    FILTER_REJECT, FILTER_SKIP, SHOW_ALL, SHOW_ATTRIBUTE, SHOW_CDATA_SECTION, SHOW_COMMENT,
    SHOW_DOCUMENT, SHOW_DOCUMENT_FRAGMENT, SHOW_DOCUMENT_TYPE, SHOW_ELEMENT, SHOW_ENTITY,
    SHOW_ENTITY_REFERENCE, SHOW_NOTATION, SHOW_PROCESSING_INSTRUCTION, SHOW_TEXT,
};
pub use node_iterator::{
    adjust_node_iterator_for_removal, step_with_filter_node_iterator_next,
    step_with_filter_node_iterator_previous, NodeIterator, NodeIteratorAdjuster, NodeIteratorState,
};
pub use tree_walker::{
    step_with_filter, step_with_filter_first_child, step_with_filter_last_child,
    step_with_filter_next_sibling, step_with_filter_parent_node, step_with_filter_previous_node,
    step_with_filter_previous_sibling, TreeWalker,
};
