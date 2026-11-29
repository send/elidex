//! NodeFilter constants and result types (WHATWG DOM §6.3) and the
//! filter-classification step (§6 *filter a node*).

use elidex_ecs::{EcsDom, Entity};
use elidex_script_session::ScriptFailure;

use super::accepts;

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

// ---------------------------------------------------------------------------
// NodeFilterResult / FilterError / FilterAction trait (engine-indep algorithm hoist)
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
    /// pre-order traversal ([`step_with_filter`](super::step_with_filter)) walks past the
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
    /// value to [`NodeFilterResult`]: `1` → Accept, `2` → Reject, every
    /// other value (incl. `0`, `-1`/`65535`, `3`, `4`+, `NaN`-clamped)
    /// → Skip (DOM §6.3 defines FILTER_ACCEPT 1 / FILTER_REJECT 2 /
    /// FILTER_SKIP 3).
    ///
    /// #11-traversal-filter-nonstandard-results (a): defect against DOM
    /// §6.2 "traverse children" step 3.3, which descends only when the
    /// result is exactly FILTER_SKIP; folding `0` / `4`+ into Skip makes
    /// such a result descend there.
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
    /// the raw `JsValue::Number`), the result enum could be wrong.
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
    /// The callback failed; the engine holds the error and propagates it
    /// when the traversal step returns (DOM §6 *filter a node* step 6).
    Script(ScriptFailure),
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
    /// Invoke the filter for `node`. Returns the parsed result, or
    /// [`FilterError::Script`] when the callback failed (the engine holds
    /// the error and rethrows it when the traversal step returns).
    fn accept(&mut self, node: Entity) -> Result<NodeFilterResult, FilterError>;
}

// ---------------------------------------------------------------------------
// *filter a node* (WHATWG DOM §6)
// ---------------------------------------------------------------------------

/// Internal `Skip` / `Reject` result that respects the spec's
/// "filter callback applied AFTER whatToShow filter" ordering (§6
/// *filter a node* steps 3-6; its callers include §6.2 "traverse
/// children" step 3.1, "traverse siblings" step 3.2.2 and
/// "parentNode" step 2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FilterDecision {
    Accept,
    /// Equivalent to spec FILTER_SKIP — visit descendants but not
    /// this node.
    Skip,
    /// Equivalent to spec FILTER_REJECT — do not visit this node OR
    /// any descendant.  Sibling walks also tell them apart: Skip
    /// descends into the node's children, Reject does not (§6.2
    /// "traverse siblings" steps 3.2.4-3.2.5).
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
