//! `TreeWalker` and `NodeIterator` implementations (WHATWG DOM §6 Traversal).
//!
//! These provide filtered traversal of the DOM tree, matching the Web API
//! `TreeWalker` and `NodeIterator` interfaces.

use elidex_ecs::{EcsDom, Entity, NodeKind};

// ---------------------------------------------------------------------------
// whatToShow constants (WHATWG DOM §6.3 Interface NodeFilter)
// ---------------------------------------------------------------------------

/// Show all node types.
pub const SHOW_ALL: u32 = 0xFFFF_FFFF;
/// Show only Element nodes.
pub const SHOW_ELEMENT: u32 = 0x1;
/// Show only Attr nodes (legacy; Attr is not a Node in modern DOM but
/// the constant is preserved for spec-conformance).
pub const SHOW_ATTRIBUTE: u32 = 0x2;
/// Show only Text nodes.
pub const SHOW_TEXT: u32 = 0x4;
/// Show only CDATASection nodes.
pub const SHOW_CDATA_SECTION: u32 = 0x8;
/// Show only EntityReference nodes (legacy; never emitted by modern
/// HTML parsers but the constant is preserved per WHATWG DOM §6.3).
pub const SHOW_ENTITY_REFERENCE: u32 = 0x10;
/// Show only Entity nodes (legacy).
pub const SHOW_ENTITY: u32 = 0x20;
/// Show only ProcessingInstruction nodes.
pub const SHOW_PROCESSING_INSTRUCTION: u32 = 0x40;
/// Show only Comment nodes.
pub const SHOW_COMMENT: u32 = 0x80;
/// Show only Document nodes.
pub const SHOW_DOCUMENT: u32 = 0x100;
/// Show only DocumentType nodes.
pub const SHOW_DOCUMENT_TYPE: u32 = 0x200;
/// Show only DocumentFragment nodes.
pub const SHOW_DOCUMENT_FRAGMENT: u32 = 0x400;
/// Show only Notation nodes (legacy).
pub const SHOW_NOTATION: u32 = 0x800;

// ---------------------------------------------------------------------------
// NodeFilter result constants (WHATWG DOM §6.3)
// ---------------------------------------------------------------------------

/// `NodeFilter.FILTER_ACCEPT` — accept the node, return it.
pub const FILTER_ACCEPT: u16 = 1;
/// `NodeFilter.FILTER_REJECT` — reject the node AND skip its descendants.
pub const FILTER_REJECT: u16 = 2;
/// `NodeFilter.FILTER_SKIP` — skip the node but descend into its children.
pub const FILTER_SKIP: u16 = 3;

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

mod filter;
mod node_iterator;
// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;
mod tree_walker;

pub use filter::{FilterAction, FilterError, NodeFilterResult};
pub use node_iterator::{
    adjust_node_iterator_for_removal, step_with_filter_node_iterator_next,
    step_with_filter_node_iterator_previous, NodeIterator, NodeIteratorAdjuster, NodeIteratorState,
};
pub use tree_walker::{
    step_with_filter, step_with_filter_first_child, step_with_filter_last_child,
    step_with_filter_next_sibling, step_with_filter_parent_node, step_with_filter_previous_node,
    step_with_filter_previous_sibling, TreeWalker,
};
