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

/// DOM §6.3 constants after Web IDL unsigned short conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeFilterResult {
    /// FILTER_ACCEPT (1).
    Accept,
    /// FILTER_REJECT (2).
    Reject,
    /// FILTER_SKIP (3).
    Skip,
    /// A result matching none of the three constants.
    Other,
}

impl NodeFilterResult {
    /// DOM §6.2 traverse children step 3.3 tests specifically for FILTER_SKIP.
    #[must_use]
    pub fn from_unsigned_short(value: u16) -> Self {
        match value {
            1 => Self::Accept,
            2 => Self::Reject,
            3 => Self::Skip,
            _ => Self::Other,
        }
    }
}

/// Filtering failures surfaced by DOM §6.
#[derive(Debug)]
pub enum FilterError {
    /// Step 1 throws InvalidStateError on recursive filtering.
    AlreadyActive,
    /// The engine retains the original exception for step 6.
    Script(ScriptFailure),
}

/// Per-traverser flag shared by snapshots, including reentrant steps.
/// The iterator registry is Send + Sync. No lock is held across script.
#[derive(Clone, Debug, Default)]
pub struct FilterActivity(std::sync::Arc<std::sync::atomic::AtomicBool>);

/// A traverser's callback identity and its independent reentry flag.
/// Two traversers using the same callback have distinct flags.
#[derive(Clone, Debug)]
pub struct TraversalFilter {
    /// Opaque callback identity for host dispatch and GC.
    pub callback_bits: u64,
    /// Shared by snapshots of this traverser.
    pub activity: FilterActivity,
}

impl TraversalFilter {
    /// Bind a callback to a new traverser.
    #[must_use]
    pub fn new(callback_bits: u64) -> Self {
        Self {
            callback_bits,
            activity: FilterActivity::default(),
        }
    }
}

/// Callback dispatch for a traverser (DOM §6).
pub trait FilterAction {
    /// The same activity handle on each invocation, or None for a null filter.
    fn activity(&self) -> Option<&FilterActivity>;

    /// Invoke acceptNode and convert its result to unsigned short.
    fn accept(&mut self, node: Entity) -> Result<NodeFilterResult, FilterError>;
}

/// DOM §6 filter a node, steps 1–8. The VM runs a traverser on one thread.
pub(super) fn classify<F: FilterAction>(
    node: Entity,
    what_to_show: u32,
    dom: &EcsDom,
    filter: &mut F,
) -> Result<NodeFilterResult, FilterError> {
    use std::sync::atomic::Ordering;
    let activity = filter.activity();
    if activity.is_some_and(|flag| flag.0.load(Ordering::Relaxed)) {
        return Err(FilterError::AlreadyActive);
    }
    if !accepts(node, what_to_show, dom) {
        return Ok(NodeFilterResult::Skip);
    }
    let Some(flag) = activity.cloned() else {
        return Ok(NodeFilterResult::Accept);
    };
    flag.0.store(true, Ordering::Relaxed);
    let result = filter.accept(node);
    flag.0.store(false, Ordering::Relaxed);
    result
}
