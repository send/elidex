//! `TreeWalker` and the filter-aware direction-specific traversal steps.

use elidex_ecs::{EcsDom, Entity};

use super::filter::{classify, FilterAction, FilterDecision, FilterError, NodeFilterResult};
use super::{accepts, next_in_preorder, next_in_preorder_skip_subtree, prev_in_preorder};

// ===========================================================================
// TreeWalker
// ===========================================================================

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

    /// Move to the parent node (stops at root).
    pub fn parent_node(&mut self, dom: &EcsDom) -> Option<Entity> {
        let mut node = self.current_node;
        while node != self.root {
            let parent = dom.get_parent(node)?;
            if accepts(parent, self.what_to_show, dom) {
                self.current_node = parent;
                return Some(parent);
            }
            node = parent;
        }
        None
    }

    /// Move to the first accepted child.
    pub fn first_child(&mut self, dom: &EcsDom) -> Option<Entity> {
        self.traverse_children(dom, true)
    }

    /// Move to the last accepted child.
    pub fn last_child(&mut self, dom: &EcsDom) -> Option<Entity> {
        self.traverse_children(dom, false)
    }

    /// Move to the next accepted sibling.
    pub fn next_sibling(&mut self, dom: &EcsDom) -> Option<Entity> {
        self.traverse_siblings(dom, true)
    }

    /// Move to the previous accepted sibling.
    pub fn previous_sibling(&mut self, dom: &EcsDom) -> Option<Entity> {
        self.traverse_siblings(dom, false)
    }

    /// Move to the next node in pre-order traversal.
    pub fn next_node(&mut self, dom: &EcsDom) -> Option<Entity> {
        let mut node = self.current_node;
        loop {
            node = next_in_preorder(node, self.root, dom)?;
            if accepts(node, self.what_to_show, dom) {
                self.current_node = node;
                return Some(node);
            }
        }
    }

    /// Move to the previous node in pre-order traversal.
    pub fn previous_node(&mut self, dom: &EcsDom) -> Option<Entity> {
        let mut node = self.current_node;
        loop {
            if node == self.root {
                return None;
            }
            node = prev_in_preorder(node, self.root, dom)?;
            if accepts(node, self.what_to_show, dom) {
                self.current_node = node;
                return Some(node);
            }
        }
    }

    /// Helper: traverse to first or last accepted child of `current_node`.
    fn traverse_children(&mut self, dom: &EcsDom, first: bool) -> Option<Entity> {
        let child = if first {
            dom.get_first_child(self.current_node)?
        } else {
            dom.get_last_child(self.current_node)?
        };

        let mut node = child;
        loop {
            if accepts(node, self.what_to_show, dom) {
                self.current_node = node;
                return Some(node);
            }
            // Try children of this node (descend into filtered-out nodes).
            let sub = if first {
                dom.get_first_child(node)
            } else {
                dom.get_last_child(node)
            };
            if let Some(sub_node) = sub {
                node = sub_node;
                continue;
            }
            // Try siblings.
            loop {
                if node == self.current_node {
                    return None;
                }
                let sib = if first {
                    dom.get_next_sibling(node)
                } else {
                    dom.get_prev_sibling(node)
                };
                if let Some(sib_node) = sib {
                    node = sib_node;
                    break;
                }
                let parent = dom.get_parent(node)?;
                if parent == self.current_node {
                    return None;
                }
                node = parent;
            }
        }
    }

    /// Helper: traverse to next or previous accepted sibling.
    fn traverse_siblings(&mut self, dom: &EcsDom, next: bool) -> Option<Entity> {
        let mut node = self.current_node;
        loop {
            let sib = if next {
                dom.get_next_sibling(node)
            } else {
                dom.get_prev_sibling(node)
            };
            if let Some(sib_node) = sib {
                if accepts(sib_node, self.what_to_show, dom) {
                    self.current_node = sib_node;
                    return Some(sib_node);
                }
                // Descend into filtered-out sibling to find an accepted descendant.
                let sub = if next {
                    dom.get_first_child(sib_node)
                } else {
                    dom.get_last_child(sib_node)
                };
                if sub.is_some() {
                    node = sib_node;
                    continue;
                }
                node = sib_node;
                continue;
            }
            // Walk up to parent.
            let parent = dom.get_parent(node)?;
            if parent == self.root {
                return None;
            }
            node = parent;
        }
    }
}

/// Step a [`TreeWalker`] forward in pre-order with `filter` applied
/// (algorithm hoist per PR-A plan v3 §A8).
///
/// On `Accept`: moves `walker.current_node` to the matched node and
/// returns it. On `Reject` / `Skip`: continues to the next candidate
/// (Reject is equivalent to Skip for pre-order forward; for
/// `next_sibling`-style walks Reject would also skip the subtree,
/// but `next_node` already only visits subtree-walked nodes once).
///
/// Returns `None` when traversal exits the subtree rooted at
/// `walker.root` without finding an accepted node.
///
/// `vm/host/tree_walker_proto.rs::native_tree_walker_next_node`
/// wraps this with a `FilterAction` impl that drives the JS
/// callback.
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
        if accepts(next, walker.what_to_show, dom) {
            match filter.accept(next)? {
                NodeFilterResult::Accept => {
                    walker.current_node = next;
                    return Ok(Some(next));
                }
                NodeFilterResult::Reject => {
                    // Spec §6.2: Reject prunes the subtree. Next
                    // iteration must skip `next`'s descendants.
                    node = next;
                    skip_subtree = true;
                }
                NodeFilterResult::Skip => {
                    // Skip the node but still descend into its
                    // children on the next iteration.
                    node = next;
                    skip_subtree = false;
                }
            }
        } else {
            // The `whatToShow` mask rejected the node; spec §6.2 treats
            // this as Skip (descend into children).
            node = next;
            skip_subtree = false;
        }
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

pub(super) fn traverse_children_filtered<F: FilterAction>(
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
            FilterDecision::Accept => {
                walker.current_node = node;
                return Ok(Some(node));
            }
            FilterDecision::Skip => {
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
            FilterDecision::Reject => {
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
                Some(p) if p != walker.current_node => node = p,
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

pub(super) fn traverse_siblings_filtered<F: FilterAction>(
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
            // Walk up.
            let parent = dom.get_parent(node);
            match parent {
                Some(p) if p != walker.root => {
                    node = p;
                    continue;
                }
                _ => return Ok(None),
            }
        };
        // Inner loop: descend through Skip-decision nodes into their
        // first/last child, but treat Reject like "no descent, try
        // next sibling".
        loop {
            match classify(candidate, walker.what_to_show, dom, filter)? {
                FilterDecision::Accept => {
                    walker.current_node = candidate;
                    return Ok(Some(candidate));
                }
                FilterDecision::Skip => {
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
                FilterDecision::Reject => {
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
        // Copilot R19: WHATWG DOM §6.2 parentNode steps 2-3 — after
        // ascending to `parent`, filter it FIRST.  The walker's
        // root is in-scope: if it passes whatToShow + filter, it
        // is a valid return value.  The loop's `node != root`
        // guard then prevents the next iteration from ascending
        // above root.  Earlier (R7) impl short-circuited on
        // `parent == root` BEFORE filtering, which was a spec
        // violation (DOM §6.2 TreeWalker `parentNode()` step 2.2 DOES return the
        // root when the root passes the filter).
        //
        // Reject ≡ Skip in ancestor walks per spec §6.2 (parentNode).
        if accepts(parent, walker.what_to_show, dom) {
            match filter.accept(parent)? {
                NodeFilterResult::Accept => {
                    walker.current_node = parent;
                    return Ok(Some(parent));
                }
                NodeFilterResult::Reject | NodeFilterResult::Skip => {}
            }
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
        // previousNode steps 2-3.
        let mut maybe_sibling = dom.get_prev_sibling(node);
        while let Some(mut candidate) = maybe_sibling {
            // Classify candidate.  Reject prunes the subtree (do not
            // descend); Skip permits descent; Accept returns.
            let mut decision = classify(candidate, walker.what_to_show, dom, filter)?;
            while decision != FilterDecision::Reject {
                if let Some(child) = dom.get_last_child(candidate) {
                    candidate = child;
                    decision = classify(candidate, walker.what_to_show, dom, filter)?;
                } else {
                    break;
                }
            }
            if decision == FilterDecision::Accept {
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
        // Copilot R7: per WHATWG DOM §6.2 previousNode steps 4-5, when
        // the ancestor walk reaches the walker's root the traversal
        // terminates without yielding the root itself.  Stop here
        // before classifying.
        if parent == walker.root {
            return Ok(None);
        }
        match classify(parent, walker.what_to_show, dom, filter)? {
            FilterDecision::Accept => {
                walker.current_node = parent;
                return Ok(Some(parent));
            }
            _ => node = parent,
        }
    }
}
