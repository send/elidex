//! Engine-independent `Selection` state machine
//! (Selection API §3, Selection interface).
//!
//! The VM-side `dom_selection_proto.rs` is a thin marshalling layer over
//! this state machine — all spec algorithms (direction derivation, anchor /
//! focus computation, tree preconditions, alias dispatch) live here. The same
//! layering mandate as for [`crate::range::live::LiveRangeRegistry`] applies
//! (CLAUDE.md "VM host/ は engine-bound 責務のみ" / lesson #226).
//!
//! # Architecture
//!
//! - [`SelectionState`] is the per-document singleton: a `RangeId` reference
//!   (Selection always backs onto a registered `Range` from
//!   [`crate::range::live::LiveRangeRegistry`]) + a `direction` bias that
//!   records the most recent direction-setting op (`extend` /
//!   `setBaseAndExtent`). All other surface state (anchor / focus / type /
//!   isCollapsed / rangeCount) is **derived at read time** from the
//!   registered Range + bias — never cached — so that live-range adjustments
//!   under the selection are visible immediately.
//!
//! - The single-range disposition (Q1 (a), plan v3) is enforced here:
//!   [`SelectionState::add_range`] aborts when `rangeCount` is not 0
//!   (Selection API §3 `addRange()` step 2). `rangeCount` itself is 0 for a
//!   selection that is empty or whose anchor or focus is not in the
//!   document's tree, so such a selection is replaced by `addRange()`.
//!
//! - The tree preconditions of Selection API §3 are checked here, each in
//!   its spec step order and before any state change: the setters
//!   (`collapse` / `extend` / `setBaseAndExtent`) **abort** (`Ok(false)`, no
//!   exception) unless the associated document is a shadow-including
//!   inclusive ancestor of the node; `selectAllChildren` / `addRange` abort
//!   unless the root is the associated document; `deleteFromDocument`,
//!   `getRangeAt` and the `rangeCount` / `type` / `anchor*` / `focus*`
//!   attributes read "in the document tree" as: the root is the associated
//!   document (tree-model `tsel` plan §0.5).
//!
//! - Direction belongs to the selection and survives changes to its range.
//!
//! # GC interaction
//!
//! `SelectionState` holds `Option<RangeId>` — a u64 — so it has no Entity
//! references of its own to root. The VM roots the `Selection` wrapper and the
//! wrapper of the active range (`HostData::gc_root_object_ids`), so the sweep
//! does not unregister the active `RangeId`. A range without a wrapper is
//! never unregistered by the sweep; `getRangeAt(0)` builds its wrapper on
//! demand — `RangeId` is the source of truth.

use elidex_ecs::{EcsDom, Entity};
use elidex_script_session::MutationRecord;

use crate::range::{
    compare_points,
    live::{LiveRangeRegistry, RangeId},
    node_length, Range,
};

// ---------------------------------------------------------------------------
// SelectionDirection (Selection API §2 Definition)
// ---------------------------------------------------------------------------

/// Direction of a selection (Selection API §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionDirection {
    /// Anchor precedes focus in tree order (range start = anchor).
    Forward,
    /// Focus precedes anchor in tree order (range start = focus).
    Backward,
    /// The selection has no direction.
    #[default]
    Directionless,
}

impl SelectionDirection {
    /// Selection API §3 direction getter.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Forward => "forward",
            Self::Backward => "backward",
            Self::Directionless => "none",
        }
    }
}

// ---------------------------------------------------------------------------
// SelectionType (Selection API §3)
// ---------------------------------------------------------------------------

/// Per Selection API §3, `Selection.type` returns one of three strings
/// derived from the current range state. NOT stored; computed at read
/// time by [`SelectionState::selection_type`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionType {
    /// `rangeCount == 0` (this is empty, or its range is not in the
    /// document tree).
    None,
    /// A range is set in the document tree AND it is collapsed
    /// (`selection_type` returns `None` otherwise).
    Caret,
    /// A range is set in the document tree AND it is non-collapsed
    /// (`selection_type` returns `None` otherwise).
    Range,
}

impl SelectionType {
    /// Stable spec string for `Selection.type`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Caret => "Caret",
            Self::Range => "Range",
        }
    }
}

// ---------------------------------------------------------------------------
// SelectionError
// ---------------------------------------------------------------------------

/// Errors returned by the selection engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionError {
    /// `node` is a `DocumentType` (DOM §5.6, setting a range boundary point).
    InvalidNodeType,
    /// `offset` exceeds `node`'s length per WHATWG DOM "length of a node".
    IndexSize,
    /// This selection is empty.
    InvalidState,
    /// The range passed to removeRange is not associated with this selection.
    NotFound,
    /// `getRangeAt(index)` with `index >= rangeCount`.
    OutOfRange,
}

// ---------------------------------------------------------------------------
// SelectionState
// ---------------------------------------------------------------------------

/// Per-document Selection state. Singleton: there is exactly one
/// `SelectionState` per Document. Holds the registry id of the current
/// range (if any) plus the direction bias from the most recent
/// direction-setting op.
#[derive(Debug, Clone, Default)]
pub struct SelectionState {
    active_range_id: Option<RangeId>,
    observed_version: u64,
    direction: SelectionDirection,
}

impl SelectionState {
    /// Fresh empty Selection: no range, directionless.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn associate(&mut self, id: RangeId, registry: &LiveRangeRegistry) {
        self.active_range_id = Some(id);
        self.observe_boundaries(registry);
    }

    /// Selection API §6.2. Compare at a task checkpoint without scanning other ranges.
    #[must_use]
    pub fn boundaries_changed(&self, registry: &LiveRangeRegistry) -> bool {
        self.active_range_id
            .and_then(|id| registry.boundary_version(id))
            .is_some_and(|version| version != self.observed_version)
    }

    /// Coalesce changes up to dispatch, leaving listener edits for the next task.
    pub fn observe_boundaries(&mut self, registry: &LiveRangeRegistry) {
        if let Some(version) = self
            .active_range_id
            .and_then(|id| registry.boundary_version(id))
        {
            self.observed_version = version;
        }
    }

    /// Currently-set `RangeId`, if any.
    #[must_use]
    pub fn current_range_id(&self) -> Option<RangeId> {
        self.active_range_id
    }

    /// `Selection.rangeCount` per Selection API §3: "0 if this is empty or
    /// either focus or anchor is not in the document tree, and 1
    /// otherwise" (single-range ship per plan-v3 Q1 (a)). One definition,
    /// shared with `type`, `getRangeAt()`, `deleteFromDocument()` and
    /// `addRange()` step 2.
    #[must_use]
    pub fn range_count(
        &self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
    ) -> u32 {
        u32::from(
            self.range_in_document_tree(registry, dom, owner_document)
                .is_some(),
        )
    }

    /// `true` when there is no current range.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.active_range_id.is_none()
    }

    /// `Selection.isCollapsed` per spec §3 — `true` when there is no
    /// range OR the range is collapsed. Read from the live registry to
    /// reflect any mutation-hook adjustments.
    pub fn is_collapsed(&self, registry: &mut LiveRangeRegistry, dom: &EcsDom) -> bool {
        let Some(id) = self.active_range_id else {
            return true;
        };
        registry
            .with_range(id, dom, |range, _| range.collapsed())
            .unwrap_or(true)
    }

    /// `Selection.type` per Selection API §3: `None` if this is empty or
    /// either focus or anchor is not in the document tree, `Caret` if the
    /// range is collapsed, `Range` otherwise.
    pub fn selection_type(
        &self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
    ) -> SelectionType {
        let Some(id) = self.range_in_document_tree(registry, dom, owner_document) else {
            return SelectionType::None;
        };
        let collapsed = registry
            .with_range(id, dom, |range, _| range.collapsed())
            .unwrap_or(true);
        if collapsed {
            SelectionType::Caret
        } else {
            SelectionType::Range
        }
    }

    /// Selection API §§2–3. Collapsing the associated range by editing
    /// its boundaries does not change the selection's direction.
    #[must_use]
    pub fn current_direction(&self) -> SelectionDirection {
        self.direction
    }

    /// The Selection API §2 *anchor* concept: `(node, offset)` derived from
    /// the current range + direction. `None` when this is empty. It need not
    /// be in the document tree (it "could be in a shadow tree of the same
    /// document", §2); the `anchorNode` / `anchorOffset` attributes read
    /// [`Self::anchor_in_document_tree`] instead.
    ///
    /// Per Selection API §2 Definition (anchor / focus):
    /// - `Forward` direction: anchor = range start, focus = range end.
    /// - Otherwise, anchor = range end and focus = range start.
    pub fn anchor(
        &self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
    ) -> Option<(Entity, usize)> {
        let id = self.active_range_id?;
        registry.with_range(id, dom, |range, _| self.anchor_of(range))
    }

    /// The anchor end of `range` under the current direction: the one
    /// home of the direction → anchor mapping, shared by [`Self::anchor`]
    /// and [`Self::extend`] (which reads it together with the range's
    /// root in one registry lookup).
    fn anchor_of(&self, range: &Range) -> (Entity, usize) {
        if self.direction == SelectionDirection::Forward {
            (range.start_container, range.start_offset)
        } else {
            (range.end_container, range.end_offset)
        }
    }

    /// The Selection API §2 *focus* concept, `(node, offset)`. Inverse of
    /// [`Self::anchor`]; see that doc-comment for the per-direction
    /// mapping and for why it need not be in the document tree.
    pub fn focus(&self, registry: &mut LiveRangeRegistry, dom: &EcsDom) -> Option<(Entity, usize)> {
        let id = self.active_range_id?;
        registry.with_range(id, dom, |range, _| {
            if self.direction == SelectionDirection::Forward {
                (range.end_container, range.end_offset)
            } else {
                (range.start_container, range.start_offset)
            }
        })
    }

    /// Selection API §3 (`anchorNode`, `anchorOffset`): the anchor, or
    /// `None` if it is null or not in the document tree.
    pub fn anchor_in_document_tree(
        &self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
    ) -> Option<(Entity, usize)> {
        self.anchor(registry, dom)
            .filter(|&(node, _)| root_is_document(node, owner_document, dom))
    }

    /// Selection API §3 (`focusNode`, `focusOffset`): the focus, or `None`
    /// if it is null or not in the document tree.
    pub fn focus_in_document_tree(
        &self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
    ) -> Option<(Entity, usize)> {
        self.focus(registry, dom)
            .filter(|&(node, _)| root_is_document(node, owner_document, dom))
    }

    /// Selection API §3 (`rangeCount`, `type`, `getRangeAt()`,
    /// `deleteFromDocument()`; paraphrased): this is not empty and both
    /// anchor and focus are in the document tree, read as the associated
    /// document's tree (tsel plan §0.5, rung 2). The one home of that
    /// condition; returns the current range's id when it holds, else `None`.
    fn range_in_document_tree(
        &self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
    ) -> Option<RangeId> {
        let id = self.active_range_id?;
        registry
            .with_range(id, dom, |range, dom| {
                range_roots_are_document(range, owner_document, dom)
            })
            // The active range stays registered while the selection names it;
            // an unregistered `RangeId` would read as "not in the document tree".
            .unwrap_or(false)
            .then_some(id)
    }

    /// `Selection.collapse(node, offset)` per Selection API §3 (`setPosition`
    /// is an alias — the VM-side proto installs both names pointing at this
    /// impl). Steps, each before any state change: DocumentType → throw
    /// (step 2); offset beyond the node's length → throw (step 3); the
    /// associated document is not a shadow-including inclusive ancestor of
    /// `node` → abort (step 4); else set the range (step 6, through DOM
    /// *set the start or end of a range to a boundary point*).
    ///
    /// Returns `Ok(true)` when a range was set and `Ok(false)` on the
    /// abort (no state change, no exception), so the VM-side caller
    /// schedules `selectionchange` only when something happened. On an
    /// exception the Selection state is left bit-identical.
    pub fn collapse(
        &mut self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
        node: Entity,
        offset: usize,
    ) -> Result<bool, SelectionError> {
        if dom.is_document_type(node) {
            return Err(SelectionError::InvalidNodeType);
        }
        if offset > node_length(node, dom) {
            return Err(SelectionError::IndexSize);
        }
        if !crate::focus::is_in_document(dom, node, owner_document) {
            return Ok(false);
        }
        let mut range = Range::new_with_owner(node, owner_document);
        range.set_start_to_boundary(node, offset, dom);
        range.set_end_to_boundary(node, offset, dom);
        let id = registry.register(range);
        self.associate(id, registry);
        self.direction = SelectionDirection::Directionless;
        Ok(true)
    }

    /// Selection API §3 collapseToStart replaces the associated range.
    pub fn collapse_to_start(
        &mut self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
    ) -> Result<bool, SelectionError> {
        self.collapse_to_boundary(registry, dom, true)
    }

    /// Selection API §3 collapseToEnd replaces the associated range.
    pub fn collapse_to_end(
        &mut self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
    ) -> Result<bool, SelectionError> {
        self.collapse_to_boundary(registry, dom, false)
    }

    fn collapse_to_boundary(
        &mut self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        start: bool,
    ) -> Result<bool, SelectionError> {
        let id = self.active_range_id.ok_or(SelectionError::InvalidState)?;
        let mut range = registry
            .with_range(id, dom, |range, _| range.clone())
            .ok_or(SelectionError::InvalidState)?;
        range.collapse(start);
        let id = registry.register(range);
        self.associate(id, registry);
        self.direction = SelectionDirection::Directionless;
        Ok(true)
    }

    /// `Selection.extend(node, offset)` per Selection API §3. Moves the
    /// focus to `(node, offset)` while keeping the anchor. Steps, each
    /// before any state change: the associated document is not a
    /// shadow-including inclusive ancestor of `node` → abort (step 1);
    /// empty → `InvalidStateError` (step 2); DocumentType → throw and
    /// offset beyond the length → throw (DOM *set the start or end*
    /// steps 1-2, run by the writes of steps 5-7); `node`'s root is not the
    /// range's root → both points to `(node, offset)` (step 5); otherwise
    /// forward / backward through DOM *set the start* / *set the end*
    /// (steps 6-7). Step 9 sets backwards if the new focus precedes the old
    /// anchor and forwards otherwise.
    ///
    /// Returns `Ok(true)` when the range was replaced, `Ok(false)` on the
    /// step 1 abort.
    pub fn extend(
        &mut self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
        node: Entity,
        offset: usize,
    ) -> Result<bool, SelectionError> {
        if !crate::focus::is_in_document(dom, node, owner_document) {
            return Ok(false);
        }
        let id = self.active_range_id.ok_or(SelectionError::InvalidState)?;
        if dom.is_document_type(node) {
            return Err(SelectionError::InvalidNodeType);
        }
        if offset > node_length(node, dom) {
            return Err(SelectionError::IndexSize);
        }
        // Capture the current anchor BEFORE allocating any new range so
        // we keep the pre-extend boundary semantics.
        let ((anchor_node, anchor_offset), range_root) = registry
            .with_range(id, dom, |range, dom| {
                (
                    self.anchor_of(range),
                    dom.find_tree_root(range.start_container),
                )
            })
            .ok_or(SelectionError::InvalidState)?;
        let new_direction = direction_between(anchor_node, anchor_offset, node, offset, dom);
        let mut range = Range::new_with_owner(anchor_node, owner_document);
        if dom.find_tree_root(node) != range_root {
            // Step 5: set newRange's start and end to newFocus. The
            // boundary-point setters alone would collapse a backward
            // cross-root extend at oldAnchor.
            range.set_start(node, offset);
            range.set_end(node, offset);
        } else if new_direction == SelectionDirection::Backward {
            range.set_start_to_boundary(node, offset, dom);
            range.set_end_to_boundary(anchor_node, anchor_offset, dom);
        } else {
            range.set_start_to_boundary(anchor_node, anchor_offset, dom);
            range.set_end_to_boundary(node, offset, dom);
        }
        // Old RangeId is left in the registry — `mutate_selection`
        // unregisters it when no wrapper holds it.
        let id = registry.register(range);
        self.associate(id, registry);
        self.direction = new_direction;
        Ok(true)
    }

    /// `Selection.setBaseAndExtent(anchor, anchorOffset, focus, focusOffset)`
    /// sets both boundary points. Selection API §3 step 7 sets backwards
    /// if focus precedes anchor and forwards otherwise.
    ///
    /// Per WebIDL §3.7.7 Operations, the VM-side wrapper coerces all four
    /// args in declared order (overload resolution converts left to right)
    /// before any spec step runs. Steps, each before any state change:
    /// an offset beyond its node's length → `IndexSizeError` (step 1);
    /// the associated document is not a shadow-including inclusive
    /// ancestor of either node → abort (step 2); DocumentType for either
    /// node → throw (DOM *set the start or end* step 1, inside step 5);
    /// then forward / backward through the DOM setters (step 5).
    ///
    /// Returns `Ok(true)` when the range was replaced, `Ok(false)` on the
    /// step 2 abort.
    #[allow(clippy::too_many_arguments)]
    pub fn set_base_and_extent(
        &mut self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
        anchor_node: Entity,
        anchor_offset: usize,
        focus_node: Entity,
        focus_offset: usize,
    ) -> Result<bool, SelectionError> {
        if anchor_offset > node_length(anchor_node, dom)
            || focus_offset > node_length(focus_node, dom)
        {
            return Err(SelectionError::IndexSize);
        }
        if !crate::focus::is_in_document(dom, anchor_node, owner_document)
            || !crate::focus::is_in_document(dom, focus_node, owner_document)
        {
            return Ok(false);
        }
        if dom.is_document_type(anchor_node) || dom.is_document_type(focus_node) {
            return Err(SelectionError::InvalidNodeType);
        }
        let new_direction =
            direction_between(anchor_node, anchor_offset, focus_node, focus_offset, dom);
        let mut range = Range::new_with_owner(anchor_node, owner_document);
        if new_direction == SelectionDirection::Backward {
            range.set_start_to_boundary(focus_node, focus_offset, dom);
            range.set_end_to_boundary(anchor_node, anchor_offset, dom);
        } else {
            range.set_start_to_boundary(anchor_node, anchor_offset, dom);
            range.set_end_to_boundary(focus_node, focus_offset, dom);
        }
        let id = registry.register(range);
        self.associate(id, registry);
        self.direction = new_direction;
        Ok(true)
    }

    /// `Selection.selectAllChildren(parentNode)` per Selection API §3.
    /// Steps: DocumentType → throw (step 1); `parentNode`'s root is not
    /// the associated document → abort (step 2). Step 3 counts the node's
    /// children. Steps 4–5 set the start and end offsets to zero and that count.
    /// Step 7 sets the direction to forwards.
    ///
    /// Returns `Ok(true)` when the range was replaced, `Ok(false)` on the
    /// step 2 abort.
    pub fn select_all_children(
        &mut self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
        parent: Entity,
    ) -> Result<bool, SelectionError> {
        if dom.is_document_type(parent) {
            return Err(SelectionError::InvalidNodeType);
        }
        if !root_is_document(parent, owner_document, dom) {
            return Ok(false);
        }
        let len = dom.exposed_child_count(parent);
        let mut range = Range::new_with_owner(parent, owner_document);
        range.set_start(parent, 0);
        range.set_end(parent, len);
        let id = registry.register(range);
        self.associate(id, registry);
        self.direction = SelectionDirection::Forward;
        Ok(true)
    }

    /// `Selection.addRange(range)` per Selection API §3. Steps: the root of
    /// the range's boundary points is not the associated document → abort
    /// (step 1); `rangeCount` is not 0 → abort (step 2; `rangeCount` the
    /// attribute's value, so a selection outside the document tree is
    /// replaced); else set this's range to `range` (step 3).
    ///
    /// Returns `true` when the range was set, `false` on an abort (so
    /// VM-side can decide whether to schedule `selectionchange`). The
    /// displaced range, if any, is freed by the VM-side caller.
    pub fn add_range(
        &mut self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
        range_id: RangeId,
    ) -> bool {
        let rooted = registry
            .with_range(range_id, dom, |range, dom| {
                range_roots_are_document(range, owner_document, dom)
            })
            .unwrap_or(false);
        if !rooted {
            return false;
        }
        if self
            .range_in_document_tree(registry, dom, owner_document)
            .is_some()
        {
            return false;
        }
        self.associate(range_id, registry);
        self.direction = SelectionDirection::Directionless;
        true
    }

    /// `Selection.removeRange(range)` per Selection API §3.
    /// A different range throws `NotFoundError`.
    pub fn remove_range(&mut self, range_id: RangeId) -> Result<bool, SelectionError> {
        match self.active_range_id {
            Some(current) if current == range_id => {
                self.active_range_id = None;
                self.direction = SelectionDirection::Directionless;
                Ok(true)
            }
            _ => Err(SelectionError::NotFound),
        }
    }

    /// `Selection.removeAllRanges()` per Selection API §3 — drops the
    /// current range. Old RangeId is left in the registry;
    /// `mutate_selection` unregisters it when no wrapper holds it.
    ///
    /// Returns whether a range was dissociated (Selection API §6.2).
    pub fn remove_all_ranges(&mut self) -> bool {
        self.direction = SelectionDirection::Directionless;
        self.active_range_id.take().is_some()
    }

    /// Selection API §3 alias of [`Self::remove_all_ranges`].
    pub fn empty(&mut self) -> bool {
        self.remove_all_ranges()
    }

    /// `Selection.deleteFromDocument()` per Selection API §3: invoke
    /// `deleteContents()` on this's range "if this is not empty and both
    /// focus and anchor are in the document tree. Otherwise the method must
    /// do nothing." The document tree is the associated document's.
    ///
    /// Returns `None` for the "do nothing" branch, and `Some(records)` when
    /// `deleteContents()` ran (a collapsed range included:
    /// `Some(vec![])`): the `MutationRecord`s produced by
    /// `Range::delete_contents` (childList removals + characterData
    /// text-splice records) so the VM-side caller routes them through the
    /// same `commit_notify_records` chokepoint as the Range natives
    /// (One-issue-one-way: a record-producing primitive's records are never
    /// silently dropped).
    pub fn delete_from_document(
        &mut self,
        registry: &mut LiveRangeRegistry,
        dom: &mut EcsDom,
        owner_document: Entity,
    ) -> Option<Vec<MutationRecord>> {
        let id = self.range_in_document_tree(registry, dom, owner_document)?;
        // `with_range_mut` would need `&mut EcsDom` to call
        // `delete_contents` from inside the closure, but `with_range_mut`'s
        // closure receives `&EcsDom`. Clone the boundary state out under
        // a shared borrow, run `delete_contents(&mut dom)` outside the
        // closure, then write the post-deletion boundaries back via
        // `with_range_mut`.
        let snapshot = registry.with_range(id, dom, |range, _| range.clone());
        let mut records = Vec::new();
        if let Some(mut range) = snapshot {
            records = range.delete_contents(dom);
            // Live-range mutation hooks have already updated registered
            // boundaries for any text-splice / removal; the deletion
            // collapses our range to its start, so write that back.
            registry.with_range_mut(id, dom, |reg_range, _| {
                reg_range.start_container = range.start_container;
                reg_range.start_offset = range.start_offset;
                reg_range.end_container = range.start_container;
                reg_range.end_offset = range.start_offset;
            });
        }
        // Selection API §2 preserves direction when the range is mutated.
        Some(records)
    }

    /// `Selection.getRangeAt(index)` per Selection API §3: throw
    /// `IndexSizeError` (here [`SelectionError::OutOfRange`]) "if index is
    /// not 0, or if this is empty or either focus or anchor is not in the
    /// document tree"; otherwise the current range (a reference, not a
    /// copy: the caller wraps the same `RangeId`).
    pub fn range_at(
        &self,
        index: usize,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
    ) -> Result<RangeId, SelectionError> {
        if index != 0 {
            return Err(SelectionError::OutOfRange);
        }
        self.range_in_document_tree(registry, dom, owner_document)
            .ok_or(SelectionError::OutOfRange)
    }

    /// `Selection.containsNode(node, allowPartialContainment)` per
    /// Selection API §3: `false` if this is empty or `node`'s root is not
    /// the associated document (no throw); else full-contain (default) or
    /// partial-overlap containment per `allowPartialContainment`.
    pub fn contains_node(
        &self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
        owner_document: Entity,
        node: Entity,
        allow_partial: bool,
    ) -> bool {
        let Some(id) = self.active_range_id else {
            return false;
        };
        if !root_is_document(node, owner_document, dom) {
            return false;
        }
        registry
            .with_range(id, dom, |range, dom| {
                if !range_roots_are_document(range, owner_document, dom) {
                    return false;
                }
                let end = node_length(node, dom);
                let (first, last) = if allow_partial { (end, 0) } else { (0, end) };
                compare_points(range.start_container, range.start_offset, node, first, dom) <= 0
                    && compare_points(range.end_container, range.end_offset, node, last, dom) >= 0
            })
            .unwrap_or(false)
    }

    /// Uses the contained Range's DOM text. Selection §3 requires rendered text
    /// (#11-selection-stringifier-rendered-text).
    pub fn to_string(
        &self,
        registry: &mut LiveRangeRegistry,
        dom: &EcsDom,
    ) -> elidex_plugin::DomString {
        let Some(id) = self.active_range_id else {
            return elidex_plugin::DomString::default();
        };
        registry
            .with_range(id, dom, Range::to_string)
            .unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------
// Helpers (engine-indep, not exposed)
// ---------------------------------------------------------------------------

/// DOM §1.1 / §4.2.1: `node`'s root is the associated document (`node` is
/// in its document tree; the associated document, not any document:
/// tree-model tsel plan §0.5).
/// Both this walk (`find_tree_root`) and `focus::is_in_document` are bounded
/// by `MAX_ANCESTOR_DEPTH`; they differ in the comparison (`find_tree_root`
/// breaks at `depth > MAX_ANCESTOR_DEPTH`, `is_in_document` returns at
/// `depth >= MAX_ANCESTOR_DEPTH`) and in the result at the bound
/// (`find_tree_root` yields the intermediate ancestor it stopped at, so this
/// reads `false`; `is_in_document` returns `false` outright):
/// `#11-capped-walker-deep-element-processing`.
fn root_is_document(node: Entity, owner_document: Entity, dom: &EcsDom) -> bool {
    dom.find_tree_root(node) == owner_document
}

/// Selection API §3 extend step 9 and setBaseAndExtent step 7.
/// DOM §5.2 orders boundary points only within a single root.
fn direction_between(
    a_node: Entity,
    a_offset: usize,
    b_node: Entity,
    b_offset: usize,
    dom: &EcsDom,
) -> SelectionDirection {
    if dom.find_tree_root(a_node) != dom.find_tree_root(b_node) {
        // DOM §5.2 leaves cross-root order undefined. Boundary placement belongs to tidx.
        return SelectionDirection::Forward;
    }
    if compare_points(a_node, a_offset, b_node, b_offset, dom) > 0 {
        SelectionDirection::Backward
    } else {
        SelectionDirection::Forward
    }
}

/// The one home of "both boundary roots of `range` are the associated
/// document" (Selection API `addRange()` step 1; the document-tree gate of
/// [`SelectionState::range_in_document_tree`]).
fn range_roots_are_document(range: &Range, owner_document: Entity, dom: &EcsDom) -> bool {
    root_is_document(range.start_container, owner_document, dom)
        && root_is_document(range.end_container, owner_document, dom)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
