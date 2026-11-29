//! `NodeIterator`, its state/adjuster, and the filter-aware iterator steps.

use elidex_ecs::{EcsDom, Entity};

use super::filter::{classify, FilterAction, FilterDecision, FilterError};
use super::{accepts, next_in_preorder, prev_in_preorder};

/// NodeIterator forward step with filter (WHATWG §6.1 "traverse").
///
/// Applies `pointer_before` discipline + filter, mutating
/// `state.reference` / `state.pointer_before` per spec.
pub fn step_with_filter_node_iterator_next<F: FilterAction>(
    state: &mut NodeIteratorState,
    dom: &EcsDom,
    filter: &mut F,
) -> Result<Option<Entity>, FilterError> {
    traverse_node_iterator_filtered(state, dom, filter, true)
}

/// Mirror of [`step_with_filter_node_iterator_next`] in the reverse
/// direction.
pub fn step_with_filter_node_iterator_previous<F: FilterAction>(
    state: &mut NodeIteratorState,
    dom: &EcsDom,
    filter: &mut F,
) -> Result<Option<Entity>, FilterError> {
    traverse_node_iterator_filtered(state, dom, filter, false)
}

fn traverse_node_iterator_filtered<F: FilterAction>(
    state: &mut NodeIteratorState,
    dom: &EcsDom,
    filter: &mut F,
    next: bool,
) -> Result<Option<Entity>, FilterError> {
    let mut node = state.reference;
    let mut before = state.pointer_before;
    loop {
        // Spec §6.1 *traverse* steps 3.1-3.2: if direction matches pointer side,
        // move pointer first; otherwise candidate is current node.
        let candidate = if next {
            if before {
                before = false;
                node
            } else {
                let Some(n) = next_in_preorder(node, state.root, dom) else {
                    return Ok(None);
                };
                node = n;
                node
            }
        } else if before {
            let Some(n) = prev_in_preorder(node, state.root, dom) else {
                return Ok(None);
            };
            if n == state.root {
                // root reached — still process it, then None next.
                node = n;
                node
            } else {
                node = n;
                node
            }
        } else {
            before = true;
            node
        };
        match classify(candidate, state.what_to_show, dom, filter)? {
            FilterDecision::Accept => {
                state.reference = candidate;
                state.pointer_before = before;
                return Ok(Some(candidate));
            }
            // NodeIterator §6.1 has no subtree pruning — Reject ≡ Skip
            // (the algorithm is a flat pre-order walk).
            FilterDecision::Skip | FilterDecision::Reject => {
                // Loop continues with `node` already advanced.
            }
        }
    }
}

// ===========================================================================
// NodeIterator pre-remove steps adjustment (WHATWG DOM §6.1 "NodeIterator pre-remove steps")
// ===========================================================================

/// Apply WHATWG DOM §6.1 "NodeIterator pre-remove steps" to a
/// single registered iterator state, called by
/// `crate::mutation_bridge::MutationBridge` (its
/// `after_remove_with_descendants` impl).
///
/// #11-nodeiterator-candidate-reference: defect against the current WHATWG DOM §6.1 text, which also adjusts a
/// "candidate reference" (no such state here); the recap below follows an older text.
///
/// **Spec recap (WHATWG DOM §6.1, 2-branch algorithm):**
///
/// - Branch (a) — `removed` is an inclusive ancestor of
///   `state.reference`: walk forward in tree order past `removed`'s
///   subtree boundary (skip all `descendants`).  Set
///   `state.reference` to the first node found, or fall back to
///   the last node preceding `removed`, or collapse to `state.root`
///   if neither exists.  Update `pointer_before` per spec.
/// - Branch (b) — `removed` is NOT an inclusive ancestor of
///   `state.reference`: no-op.
///
/// The "inclusive ancestor" test reduces to `state.reference ==
/// removed || descendants.contains(&state.reference)` per the
/// pre-snapshotted `descendants` slice (which is **inclusive** of
/// `removed` per `EcsDom::collect_inclusive_descendants`).
///
/// **Post-detach invariant (Copilot R3 doc-correction)**: at fire
/// time the engine has ALREADY detached `removed` from `parent`
/// (`EcsDom::remove_child` / `detach_with_hook` / `replace_child`
/// run `detach()` first, then fire).  So `parent.children` no
/// longer contains `removed`; the slot at `removed_index` is the
/// FIRST FOLLOWER of `removed` in tree order (or `None` past the
/// end).  The `descendants` snapshot (taken pre-detach) is the
/// only handle on the removed subtree at fire time.
///
pub fn adjust_node_iterator_for_removal(
    state: &mut NodeIteratorState,
    removed: Entity,
    parent: Entity,
    removed_index: usize,
    descendants: &[Entity],
    dom: &EcsDom,
) {
    // Spec edge case: when the node being removed IS the iterator's
    // root, the iterator remains anchored at that root — do not run
    // the descendant adjustment (otherwise the fallback path falls
    // through to `parent`, which lives outside the iterator's root
    // subtree).  Copilot R1.
    if removed == state.root {
        return;
    }
    // Copilot R18: when an ANCESTOR of the iterator's root is
    // removed, `state.root` is itself inside the `descendants`
    // snapshot.  Running the §6.1 fallback would pick candidates
    // from `parent`'s siblings (all OUTSIDE the iterator's subtree),
    // so subsequent `nextNode` / `previousNode` would escape the
    // configured root.  Leave the iterator's reference unchanged —
    // it's still a valid entity inside the detached subtree, and
    // walking the detached tree is the closest match to spec
    // behaviour on an orphaned iterator.
    if descendants.contains(&state.root) {
        return;
    }
    // Branch (b): `removed` is NOT an inclusive ancestor of
    // `state.reference` — no-op.
    if !descendants.contains(&state.reference) {
        return;
    }

    // Branch (a): adjust per WHATWG DOM §6.1 NodeIterator pre-remove steps.
    //
    // Post-detach invariant (Copilot R3): `fire_after_remove_with_
    // descendants` runs AFTER the engine has detached `removed`
    // from `parent` (see `EcsDom::remove_child` / `detach_with_hook`
    // / `replace_child`), so `parent.children` no longer contains
    // `removed`.  The slot at `removed_index` is therefore already
    // the FIRST FOLLOWER of `removed` in tree order (or `None` if
    // the subtree was the last child).
    //
    // The spec branches on `pointer_before`:
    // - `pointer_before == true` (next-side anchor): select the first
    //   following node (the slot at `removed_index`, or its
    //   pre-order successor if that slot itself was inside
    //   `descendants`), keeping `pointer_before = true`.  If none
    //   exists, fall back to the last preceding node and flip
    //   `pointer_before` to `false`.
    // - `pointer_before == false` (prev-side anchor): select the
    //   last preceding node (the slot at `removed_index - 1`, or
    //   `parent` when `removed_index == 0`), keeping
    //   `pointer_before = false`.  If none exists, fall back to the
    //   first following node and flip to `true`.
    let follower_seed = dom.children_iter(parent).nth(removed_index);
    let preceding_seed = if removed_index == 0 {
        Some(parent)
    } else {
        dom.children_iter(parent).nth(removed_index - 1)
    };

    let try_follower = |state: &mut NodeIteratorState| -> bool {
        let Some(seed) = follower_seed else {
            return false;
        };
        let mut node = Some(seed);
        while let Some(n) = node {
            if !descendants.contains(&n) {
                state.reference = n;
                state.pointer_before = true;
                return true;
            }
            node = next_in_preorder(n, state.root, dom);
        }
        false
    };
    let try_preceding = |state: &mut NodeIteratorState| -> bool {
        let Some(seed) = preceding_seed else {
            return false;
        };
        // Copilot R7: when the previous-side seed is a sibling of the
        // removed subtree (not `parent` itself when `removed_index ==
        // 0`), WHATWG DOM §6.1 NodeIterator pre-remove steps choose that sibling's
        // LAST INCLUSIVE DESCENDANT — `previousNode()` resumes from
        // the deepest in-tree position before the removed subtree.
        // Descend through `last_child` to reach that node, skipping
        // any descendant that is itself in `descendants` (defensive
        // — should not happen because `preceding_seed` is the slot
        // BEFORE the removed subtree, but a degenerate caller could
        // pass a snapshot containing more entities than expected).
        let mut current = seed;
        if seed != parent {
            while let Some(last) = dom.get_last_child(current) {
                if descendants.contains(&last) {
                    break;
                }
                current = last;
            }
        }
        let mut node = Some(current);
        while let Some(n) = node {
            if !descendants.contains(&n) {
                state.reference = n;
                state.pointer_before = false;
                return true;
            }
            node = prev_in_preorder(n, state.root, dom);
        }
        false
    };

    if state.pointer_before {
        if try_follower(state) {
            return;
        }
        if try_preceding(state) {
            return;
        }
    } else {
        if try_preceding(state) {
            return;
        }
        if try_follower(state) {
            return;
        }
    }

    // Neither side has a candidate — collapse to root.
    state.reference = state.root;
    state.pointer_before = true;
}

// ===========================================================================
// NodeIterator
// ===========================================================================

/// `NodeIterator` — flat pre-order traversal with filtering (WHATWG DOM §6.1).
#[derive(Debug, Clone)]
pub struct NodeIterator {
    /// The root node of the iteration.
    pub root: Entity,
    /// The reference node for the iterator position.
    pub reference_node: Entity,
    /// Whether the pointer is before the reference node.
    pub pointer_before_reference: bool,
    /// Bitmask of node types to show.
    pub what_to_show: u32,
}

impl NodeIterator {
    /// Create a new `NodeIterator`.
    #[must_use]
    pub fn new(root: Entity, what_to_show: u32) -> Self {
        Self {
            root,
            reference_node: root,
            pointer_before_reference: true,
            what_to_show,
        }
    }

    /// Validate that `reference_node` still exists in the DOM tree rooted at
    /// `root`. If it has been removed (e.g. by a DOM mutation), reset the
    /// iterator to `root`.
    ///
    /// Per WHATWG DOM §6.1, when a node is removed, any `NodeIterator` whose
    /// `reference_node` is that node must update its reference. This safety
    /// check is a simplified version: instead of tracking all mutations via
    /// hooks, we validate on each traversal step.
    fn validate_reference(&mut self, dom: &EcsDom) {
        // Check if reference_node is still a descendant of (or equal to) root.
        if self.reference_node == self.root {
            return;
        }
        if !dom.is_ancestor_or_self(self.root, self.reference_node) {
            // The reference node is no longer in our subtree; reset to root.
            self.reference_node = self.root;
            self.pointer_before_reference = true;
        }
    }

    /// Handle a node removal: if `reference_node` is the removed node, advance
    /// to an adjacent node per WHATWG DOM §6.1.
    ///
    /// Call this before actually removing `removed` from the DOM.
    pub fn pre_remove_check(&mut self, removed: Entity, dom: &EcsDom) {
        if self.reference_node != removed {
            return;
        }
        // Try to advance to next accepted node.
        if let Some(next) = next_in_preorder(removed, self.root, dom) {
            self.reference_node = next;
            self.pointer_before_reference = true;
        } else if let Some(prev) = prev_in_preorder(removed, self.root, dom) {
            // Fall back to previous node.
            self.reference_node = prev;
            self.pointer_before_reference = false;
        } else {
            // Only node was root; reset.
            self.reference_node = self.root;
            self.pointer_before_reference = true;
        }
    }

    /// Return the next accepted node.
    pub fn next_node(&mut self, dom: &EcsDom) -> Option<Entity> {
        self.validate_reference(dom);
        if self.pointer_before_reference {
            self.pointer_before_reference = false;
            if accepts(self.reference_node, self.what_to_show, dom) {
                return Some(self.reference_node);
            }
        }
        let mut node = self.reference_node;
        loop {
            node = next_in_preorder(node, self.root, dom)?;
            self.reference_node = node;
            if accepts(node, self.what_to_show, dom) {
                return Some(node);
            }
        }
    }

    /// Return the previous accepted node.
    pub fn previous_node(&mut self, dom: &EcsDom) -> Option<Entity> {
        self.validate_reference(dom);
        if !self.pointer_before_reference {
            self.pointer_before_reference = true;
            if accepts(self.reference_node, self.what_to_show, dom) {
                return Some(self.reference_node);
            }
        }
        let mut node = self.reference_node;
        loop {
            node = prev_in_preorder(node, self.root, dom)?;
            if node == self.root {
                // root is included.
                self.reference_node = node;
                if accepts(node, self.what_to_show, dom) {
                    return Some(node);
                }
                return None;
            }
            self.reference_node = node;
            if accepts(node, self.what_to_show, dom) {
                return Some(node);
            }
        }
    }
}

// ===========================================================================
// NodeIterator state + dispatcher-side adjuster
// ===========================================================================

/// Per-iterator state for `NodeIterator` (WHATWG DOM §6.1).
///
/// Held in `HostData::node_iterator_states_shared`'s
/// `Arc<Mutex<HashMap<u64, NodeIteratorState>>>`, shared with
/// [`NodeIteratorAdjuster`] so the dispatch-fire path can apply
/// WHATWG DOM §6.1 "NodeIterator pre-remove steps" synchronously.
///
/// `filter_object_id` is an **opaque** `Option<u64>` carrying the
/// VM-side `ObjectId` bits.  This crate is engine-indep and must
/// NOT depend on `vm/object_kind.rs::ObjectId`; the VM-side filter
/// dispatch (`vm/host/node_filter_dispatch.rs`) converts back via
/// `ObjectId::from_bits(filter)` at access time.
#[derive(Debug, Clone)]
pub struct NodeIteratorState {
    /// `root` per spec §6.1 — never mutates after construction.
    pub root: elidex_ecs::Entity,
    /// `whatToShow` bitmask per spec §6 (its bits are §6.3's constants).
    pub what_to_show: u32,
    /// VM-side filter callback `ObjectId` bits, or `None` for
    /// "no filter" (every node ACCEPTed).
    pub filter_object_id: Option<u64>,
    /// `referenceNode` per spec §6.1 — adjusted by NodeIterator
    /// pre-remove steps when its tree position is invalidated.
    pub reference: elidex_ecs::Entity,
    /// `pointerBeforeReferenceNode` per spec §6.1.
    pub pointer_before: bool,
    /// Active-flag for filter re-entrancy detection (spec §6 "is active", *filter a node*
    /// step 1 — throw `InvalidStateError` if a filter callback
    /// re-enters the iterator).
    pub active: bool,
}

/// `MutationEvent::Remove`-handling adjuster for NodeIterator
/// NodeIterator pre-remove steps (WHATWG DOM §6.1).
///
/// Holds the shared `Arc<Mutex<HashMap<u64, NodeIteratorState>>>`
/// (cloned from `HostData::node_iterator_states_shared` at
/// `Vm::bind` time).  Composed by `elidex_js::vm::consumer_dispatcher::ConsumerDispatcher` as
/// one of its typed fields.
#[derive(Default)]
pub struct NodeIteratorAdjuster {
    node_iterators:
        std::sync::Arc<std::sync::Mutex<std::collections::HashMap<u64, NodeIteratorState>>>,
}

impl NodeIteratorAdjuster {
    #[must_use]
    pub fn new(
        node_iterators: std::sync::Arc<
            std::sync::Mutex<std::collections::HashMap<u64, NodeIteratorState>>,
        >,
    ) -> Self {
        Self { node_iterators }
    }

    /// Single-method dispatch entry invoked by
    /// `elidex_js::vm::consumer_dispatcher::ConsumerDispatcher`.  Only [`elidex_ecs::MutationEvent::Remove`]
    /// is relevant; other variants are ignored.
    pub fn handle(&mut self, event: &elidex_ecs::MutationEvent<'_>, dom: &mut elidex_ecs::EcsDom) {
        if let elidex_ecs::MutationEvent::Remove {
            node,
            parent,
            removed_index,
            descendants,
            ..
        } = *event
        {
            let mut iterators = self
                .node_iterators
                .lock()
                .expect("NodeIterator state mutex poisoned");
            for state in iterators.values_mut() {
                adjust_node_iterator_for_removal(
                    state,
                    node,
                    parent,
                    removed_index,
                    descendants,
                    dom,
                );
            }
        }
    }
}
