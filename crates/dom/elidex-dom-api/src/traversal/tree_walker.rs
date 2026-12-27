//! `TreeWalker` and the filter-aware direction-specific traversal steps.

use elidex_ecs::{EcsDom, Entity};

use super::filter::{classify, FilterAction, FilterError, NodeFilterResult};
use super::{next_in_preorder, next_in_preorder_skip_subtree};

/// `TreeWalker` — filtered tree traversal (WHATWG DOM §6.2).
///
/// `current_node` can be moved by the traversal methods. The walker never
/// moves outside the subtree rooted at `root`.
#[derive(Debug, Clone)]
pub struct TreeWalker {
    /// The root node of the traversal.
    pub root: Entity,
    /// The current position of the walker.
    pub current_node: Entity,
    /// Bitmask of node types to show.
    pub what_to_show: u32,
}

impl TreeWalker {
    /// Create a new `TreeWalker` with `current_node` set to `root`.
    #[must_use]
    pub fn new(root: Entity, what_to_show: u32) -> Self {
        Self {
            root,
            current_node: root,
            what_to_show,
        }
    }
}
/// DOM §6.2 nextNode descends unless the filter returns FILTER_REJECT.
pub fn step_with_filter<F: FilterAction>(
    walker: &mut TreeWalker,
    dom: &EcsDom,
    filter: &mut F,
) -> Result<Option<Entity>, FilterError> {
    let mut node = walker.current_node;
    let mut skip_subtree = false;
    loop {
        let next = if skip_subtree {
            next_in_preorder_skip_subtree(node, walker.root, dom)
        } else {
            next_in_preorder(node, walker.root, dom)
        };
        let Some(next) = next else {
            return Ok(None);
        };
        let decision = classify(next, walker.what_to_show, dom, filter)?;
        if decision == NodeFilterResult::Accept {
            walker.current_node = next;
            return Ok(Some(next));
        }
        node = next;
        skip_subtree = decision == NodeFilterResult::Reject;
    }
}

/// WHATWG DOM §6.2 "traverse children" algorithm — apply filter to
/// first/last child and walk per spec.
///
/// On Accept: moves `walker.current_node` and returns the node.
/// On Reject: skips that subtree, tries siblings.
/// On Skip: descends into children.
pub fn step_with_filter_first_child<F: FilterAction>(
    walker: &mut TreeWalker,
    dom: &EcsDom,
    filter: &mut F,
) -> Result<Option<Entity>, FilterError> {
    traverse_children_filtered(walker, dom, filter, true)
}

/// Mirror of [`step_with_filter_first_child`] in the reverse direction.
pub fn step_with_filter_last_child<F: FilterAction>(
    walker: &mut TreeWalker,
    dom: &EcsDom,
    filter: &mut F,
) -> Result<Option<Entity>, FilterError> {
    traverse_children_filtered(walker, dom, filter, false)
}

fn traverse_children_filtered<F: FilterAction>(
    walker: &mut TreeWalker,
    dom: &EcsDom,
    filter: &mut F,
    first: bool,
) -> Result<Option<Entity>, FilterError> {
    let entry = if first {
        dom.get_first_child(walker.current_node)
    } else {
        dom.get_last_child(walker.current_node)
    };
    let Some(mut node) = entry else {
        return Ok(None);
    };
    loop {
        match classify(node, walker.what_to_show, dom, filter)? {
            NodeFilterResult::Accept => {
                walker.current_node = node;
                return Ok(Some(node));
            }
            NodeFilterResult::Skip => {
                // Descend into children.
                let descend = if first {
                    dom.get_first_child(node)
                } else {
                    dom.get_last_child(node)
                };
                if let Some(child) = descend {
                    node = child;
                    continue;
                }
                // No descendant; fall through to sibling walk.
            }
            NodeFilterResult::Reject | NodeFilterResult::Other => {
                // Skip this subtree entirely — go to sibling.
            }
        }
        // Sibling / ancestor-sibling walk back to the next candidate.
        loop {
            let sib = if first {
                dom.get_next_sibling(node)
            } else {
                dom.get_prev_sibling(node)
            };
            if let Some(s) = sib {
                node = s;
                break;
            }
            let parent = dom.get_parent(node);
            match parent {
                Some(p) if p != walker.root && p != walker.current_node => node = p,
                _ => return Ok(None),
            }
        }
    }
}

/// WHATWG DOM §6.2 "traverse siblings" — apply filter to next/prev sibling.
pub fn step_with_filter_next_sibling<F: FilterAction>(
    walker: &mut TreeWalker,
    dom: &EcsDom,
    filter: &mut F,
) -> Result<Option<Entity>, FilterError> {
    traverse_siblings_filtered(walker, dom, filter, true)
}

/// Mirror of [`step_with_filter_next_sibling`] in the reverse direction.
pub fn step_with_filter_previous_sibling<F: FilterAction>(
    walker: &mut TreeWalker,
    dom: &EcsDom,
    filter: &mut F,
) -> Result<Option<Entity>, FilterError> {
    traverse_siblings_filtered(walker, dom, filter, false)
}

fn traverse_siblings_filtered<F: FilterAction>(
    walker: &mut TreeWalker,
    dom: &EcsDom,
    filter: &mut F,
    next: bool,
) -> Result<Option<Entity>, FilterError> {
    // WHATWG DOM §6.2 "traverse siblings" step 2: if node is root, return
    // null.  Without this early-out, `get_next_sibling` /
    // `get_prev_sibling` on the root would walk OUT of the walker's
    // subtree — the inner loop's `parent != walker.root` check below
    // only catches the walk-up fallback, not the initial direct
    // sibling lookup (Copilot R15).
    if walker.current_node == walker.root {
        return Ok(None);
    }
    let mut node = walker.current_node;
    loop {
        let sib = if next {
            dom.get_next_sibling(node)
        } else {
            dom.get_prev_sibling(node)
        };
        let Some(mut candidate) = sib else {
            // DOM §6.2 traverse siblings steps 3.3–3.5.
            let Some(parent) = dom.get_parent(node) else {
                return Ok(None);
            };
            if parent == walker.root
                || classify(parent, walker.what_to_show, dom, filter)? == NodeFilterResult::Accept
            {
                return Ok(None);
            }
            node = parent;
            continue;
        };
        // Inner loop: descend through Skip-decision nodes into their
        // first/last child, but treat Reject like "no descent, try
        // next sibling".
        loop {
            match classify(candidate, walker.what_to_show, dom, filter)? {
                NodeFilterResult::Accept => {
                    walker.current_node = candidate;
                    return Ok(Some(candidate));
                }
                NodeFilterResult::Skip | NodeFilterResult::Other => {
                    let descend = if next {
                        dom.get_first_child(candidate)
                    } else {
                        dom.get_last_child(candidate)
                    };
                    if let Some(child) = descend {
                        candidate = child;
                        continue;
                    }
                    // Skip with no child — try sibling of this candidate.
                    node = candidate;
                    break;
                }
                NodeFilterResult::Reject => {
                    // Reject prunes subtree — try sibling of this candidate.
                    node = candidate;
                    break;
                }
            }
        }
    }
}

/// WHATWG DOM §6.2 "parentNode" — walk ancestors and apply filter.
/// Per spec, parentNode treats Reject as Skip (no subtree pruning in
/// ancestor walks; the rejected ancestor has no descendant of
/// `currentNode` that we'd avoid by pruning).
pub fn step_with_filter_parent_node<F: FilterAction>(
    walker: &mut TreeWalker,
    dom: &EcsDom,
    filter: &mut F,
) -> Result<Option<Entity>, FilterError> {
    let mut node = walker.current_node;
    while node != walker.root {
        let Some(parent) = dom.get_parent(node) else {
            return Ok(None);
        };
        if classify(parent, walker.what_to_show, dom, filter)? == NodeFilterResult::Accept {
            walker.current_node = parent;
            return Ok(Some(parent));
        }
        node = parent;
    }
    Ok(None)
}

/// WHATWG DOM §6.2 "previousNode" — reverse pre-order with filter.
/// Implements the spec algorithm: for each prev-sibling chain, classify
/// the candidate; if Accept, return; if not Reject AND it has a child,
/// descend to last child and reclassify; loop.  If sibling chain
/// exhausts, walk to parent (which is also classified).  Per spec
/// `previousNode`, Reject on a candidate prunes its subtree (do NOT
/// descend), while Skip allows descent.
pub fn step_with_filter_previous_node<F: FilterAction>(
    walker: &mut TreeWalker,
    dom: &EcsDom,
    filter: &mut F,
) -> Result<Option<Entity>, FilterError> {
    let mut node = walker.current_node;
    loop {
        if node == walker.root {
            return Ok(None);
        }
        // Walk prev-siblings of `node` (and descend into each through
        // its filtered-last-descendant chain) per spec §6.2
        // previousNode step 2.2.
        let mut maybe_sibling = dom.get_prev_sibling(node);
        while let Some(mut candidate) = maybe_sibling {
            // Classify candidate.  Reject prunes the subtree (do not
            // descend); Skip permits descent; Accept returns.
            let mut decision = classify(candidate, walker.what_to_show, dom, filter)?;
            while decision != NodeFilterResult::Reject {
                if let Some(child) = dom.get_last_child(candidate) {
                    candidate = child;
                    decision = classify(candidate, walker.what_to_show, dom, filter)?;
                } else {
                    break;
                }
            }
            if decision == NodeFilterResult::Accept {
                walker.current_node = candidate;
                return Ok(Some(candidate));
            }
            // Reject / Skip with no further descent — try the
            // candidate's prev-sibling.
            maybe_sibling = dom.get_prev_sibling(candidate);
            // Update outer `node` so the parent-walk below can
            // ascend from the deepest visited node.
            node = candidate;
        }
        // No more siblings — ascend to parent.
        let Some(parent) = dom.get_parent(node) else {
            return Ok(None);
        };
        // DOM §6.2 previousNode steps 2.4–2.5 also filter the root.
        match classify(parent, walker.what_to_show, dom, filter)? {
            NodeFilterResult::Accept => {
                walker.current_node = parent;
                return Ok(Some(parent));
            }
            _ => node = parent,
        }
    }
}
