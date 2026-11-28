//! NodeFilter result types and the filter-classification step.

use elidex_ecs::{EcsDom, Entity};

use super::accepts;
#[cfg(doc)]
use super::step_with_filter;

// ---------------------------------------------------------------------------
// FilterAction trait + step_with_filter (engine-indep algorithm hoist)
// ---------------------------------------------------------------------------

/// Outcome of a `NodeFilter` callback per WHATWG DOM §6.3.
///
/// Distinct from raw `u16` so VM-side callers `(1 | 2 | _)` → enum
/// coercion happens at the marshalling boundary (`vm/host/node_filter_dispatch.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeFilterResult {
    /// Accept this node; return it from the traversal.
    Accept,
    /// Reject this node AND skip its descendants. Per WHATWG DOM §6.3:
    /// pre-order traversal ([`step_with_filter`]) walks past the
    /// rejected subtree to the rejected node's next sibling / ancestor
    /// sibling; sibling-only walks (`nextSibling` / `previousSibling`)
    /// skip the rejected node entirely without descending — both rules
    /// reach the same observable result of "no descendant of a
    /// rejected node is visited", but the implementation of
    /// `step_with_filter` ALWAYS prunes descendants regardless of which
    /// walk kicked it off.
    Reject,
    /// Skip this node but descend into its descendants.
    Skip,
}

impl NodeFilterResult {
    /// Map an `unsigned short` ([WebIDL] coercion) NodeFilter return
    /// value to [`NodeFilterResult`]. Per spec §6.3, only `1` (Accept)
    /// and `2` (Reject) are special; every other value (incl. `0`,
    /// `-1`/`65535`, `3`, `4`+, `NaN`-clamped) maps to Skip.
    ///
    /// ## VM-side coercion contract
    ///
    /// The caller (VM-side `node_filter_dispatch.rs` in PR-A2) MUST
    /// apply WebIDL `unsigned short` coercion (see [WebIDL]) BEFORE
    /// invoking this helper: `ToUint16` per ECMA-262 §7.1.11 wraps negative numbers
    /// (`-1` → `65535`), `NaN` / `Infinity` → `0`, fractions truncate
    /// toward zero. Values outside the `{1, 2}` accept/reject set map
    /// to `Skip` regardless of the source bit pattern — this function
    /// only parses the post-coercion `u16` and does NOT itself perform
    /// coercion. If the VM-side dispatch bypasses coercion (e.g. passes
    /// the raw `JsValue::Number`), the result enum could be wrong;
    /// covered by VM-side `tests_traversal::node_filter_coercion_*` in
    /// the follow-up bindings PR.
    ///
    /// [WebIDL]: https://webidl.spec.whatwg.org/
    #[must_use]
    pub fn from_unsigned_short(value: u16) -> Self {
        match value {
            1 => Self::Accept,
            2 => Self::Reject,
            _ => Self::Skip,
        }
    }
}

/// Errors that a [`FilterAction::accept`] callback can surface.
/// VM-side bindings map this to `VmError`; engine-indep callers
/// surface it via `Result`.
#[derive(Debug)]
pub enum FilterError {
    /// The JS callback was already running for this traversal —
    /// per WHATWG DOM §6 "is active" (*filter a node* step 1), re-entrant
    /// invocation throws `InvalidStateError`.
    AlreadyActive,
    /// The JS callback threw — propagated up the traversal step.
    Throw,
}

/// Callback dispatch trait for filtered traversal.
///
/// VM-side bindings (`vm/host/tree_walker_proto.rs` /
/// `node_iterator_proto.rs`) implement this with a closure that
/// resolves the JS `NodeFilter` callback, sets the active-flag,
/// invokes it, parses the return value via
/// [`NodeFilterResult::from_unsigned_short`], and clears the
/// active-flag on drop. WHATWG DOM §6.3 defines the `NodeFilter`
/// callback interface — `acceptNode(node)` returning a
/// `FILTER_ACCEPT` / `FILTER_REJECT` / `FILTER_SKIP` constant.
pub trait FilterAction {
    /// Invoke the filter for `node`. Returns the parsed result or a
    /// re-entrancy / propagated-throw error.
    fn accept(&mut self, node: Entity) -> Result<NodeFilterResult, FilterError>;
}

// ---------------------------------------------------------------------------
// Filter-aware direction-specific traversal (WHATWG DOM §6 *filter a node*; §6.1 / §6.2)
// ---------------------------------------------------------------------------

/// Internal `Skip` / `Reject` result that respects the spec's
/// "filter callback applied AFTER whatToShow filter" ordering (§6.2
/// "traverse children" steps 1.2-1.3 / "traverse siblings" 1.2-1.3 /
/// "parentNode" 2.2-2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FilterDecision {
    Accept,
    /// Equivalent to spec FILTER_SKIP — visit descendants but not
    /// this node.
    Skip,
    /// Equivalent to spec FILTER_REJECT — do not visit this node OR
    /// any descendant.  Sibling-only walks treat Reject like Skip
    /// (no subtree available to prune), but tree walks must prune.
    Reject,
}

/// Apply `whatToShow` THEN `filter` to `node` and return the merged
/// decision per WHATWG DOM §6 *filter a node*.
pub(super) fn classify<F: FilterAction>(
    node: Entity,
    what_to_show: u32,
    dom: &EcsDom,
    filter: &mut F,
) -> Result<FilterDecision, FilterError> {
    if !accepts(node, what_to_show, dom) {
        return Ok(FilterDecision::Skip);
    }
    Ok(match filter.accept(node)? {
        NodeFilterResult::Accept => FilterDecision::Accept,
        NodeFilterResult::Skip => FilterDecision::Skip,
        NodeFilterResult::Reject => FilterDecision::Reject,
    })
}
