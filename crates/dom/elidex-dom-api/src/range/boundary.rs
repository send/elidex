//! Range boundary manipulation methods (WHATWG DOM §5.6).

use elidex_ecs::{EcsDom, Entity};

use super::{child_index, compare_points, node_length, Range};
use super::{END_TO_END, END_TO_START, START_TO_END, START_TO_START};

use super::LiveRangeRef;
use elidex_script_session::{DomApiError, DomApiErrorKind};

/// DOM §5.5 StaticRange constructor step 1 (DocumentType) and §5.6 set a boundary step 1.
/// Attr arguments still fail Node conversion (#11-dom-api-attr-entity-model-unification).
pub fn check_boundary_node(node: Entity, dom: &EcsDom) -> Result<(), DomApiError> {
    if dom.is_document_type(node) {
        return Err(DomApiError {
            kind: DomApiErrorKind::InvalidNodeTypeError,
            message: "A DocumentType cannot be a boundary container.".into(),
        });
    }
    Ok(())
}

pub(crate) fn check_offset(node: Entity, offset: usize, dom: &EcsDom) -> Result<(), DomApiError> {
    if offset > node_length(node, dom) {
        return Err(DomApiError {
            kind: DomApiErrorKind::IndexSizeError,
            message: "The offset exceeds the node's length.".into(),
        });
    }
    Ok(())
}

pub(crate) fn check_boundary(node: Entity, offset: usize, dom: &EcsDom) -> Result<(), DomApiError> {
    check_boundary_node(node, dom)?;
    check_offset(node, offset, dom)
}

fn wrong_document() -> DomApiError {
    DomApiError {
        kind: DomApiErrorKind::WrongDocumentError,
        message: "The boundary points are in different trees.".into(),
    }
}

// DOM §5.6 Before/After and select steps 1–3. The position is derived,
// not a caller-supplied offset. Keep the stored relation until tree-model tr.
fn parent_position(node: Entity, dom: &EcsDom) -> Result<(Entity, usize), DomApiError> {
    let parent = dom.get_parent(node).ok_or_else(|| DomApiError {
        kind: DomApiErrorKind::InvalidNodeTypeError,
        message: "The node has no parent.".into(),
    })?;
    Ok((parent, child_index(node, dom)))
}

// A standalone Range and a live registration share the same algorithms.
// Only the final infallible edit needs access to the stored endpoints.
macro_rules! boundary_setters {
    () => {
        /// DOM §5.6 set the start of a range.
        pub fn set_start_to_boundary(
            &mut self,
            node: Entity,
            offset: usize,
            dom: &EcsDom,
        ) -> Result<(), DomApiError> {
            check_boundary(node, offset, dom)?;
            self.apply_boundary(dom, |range| range.assign_start(node, offset, dom))
        }
        /// DOM §5.6 setStartBefore.
        pub fn set_start_before(&mut self, node: Entity, dom: &EcsDom) -> Result<(), DomApiError> {
            let (parent, index) = parent_position(node, dom)?;
            self.apply_boundary(dom, |range| range.assign_start(parent, index, dom))
        }
        /// DOM §5.6 setStartAfter.
        pub fn set_start_after(&mut self, node: Entity, dom: &EcsDom) -> Result<(), DomApiError> {
            let (parent, index) = parent_position(node, dom)?;
            self.apply_boundary(dom, |range| range.assign_start(parent, index + 1, dom))
        }
        /// DOM §5.6 set the end of a range.
        pub fn set_end_to_boundary(
            &mut self,
            node: Entity,
            offset: usize,
            dom: &EcsDom,
        ) -> Result<(), DomApiError> {
            check_boundary(node, offset, dom)?;
            self.apply_boundary(dom, |range| range.assign_end(node, offset, dom))
        }
        /// DOM §5.6 setEndBefore.
        pub fn set_end_before(&mut self, node: Entity, dom: &EcsDom) -> Result<(), DomApiError> {
            let (parent, index) = parent_position(node, dom)?;
            self.apply_boundary(dom, |range| range.assign_end(parent, index, dom))
        }
        /// DOM §5.6 setEndAfter.
        pub fn set_end_after(&mut self, node: Entity, dom: &EcsDom) -> Result<(), DomApiError> {
            let (parent, index) = parent_position(node, dom)?;
            self.apply_boundary(dom, |range| range.assign_end(parent, index + 1, dom))
        }
        /// DOM §5.6 select steps 1–5. Commit both endpoints together.
        pub fn select_node(&mut self, node: Entity, dom: &EcsDom) -> Result<(), DomApiError> {
            let (parent, index) = parent_position(node, dom)?;
            self.apply_boundary(dom, |range| {
                range.set_start(parent, index);
                range.set_end(parent, index + 1);
            })
        }

        /// DOM §5.6 selectNodeContents steps 1–4.
        pub fn select_node_contents(
            &mut self,
            node: Entity,
            dom: &EcsDom,
        ) -> Result<(), DomApiError> {
            check_boundary_node(node, dom)?;
            let length = node_length(node, dom);
            self.apply_boundary(dom, |range| {
                range.set_start(node, 0);
                range.set_end(node, length);
            })
        }
    };
}

impl LiveRangeRef {
    boundary_setters!();
}

// Standalone ranges can always be edited. A live handle may have lost
// its registration, in which case no registered row may be touched.
pub(super) trait BoundaryTarget {
    fn apply_boundary(
        &mut self,
        dom: &EcsDom,
        write: impl FnOnce(&mut Range),
    ) -> Result<(), DomApiError>;
}

impl BoundaryTarget for Range {
    fn apply_boundary(
        &mut self,
        _dom: &EcsDom,
        write: impl FnOnce(&mut Range),
    ) -> Result<(), DomApiError> {
        write(self);
        Ok(())
    }
}

impl Range {
    boundary_setters!();

    /// Set the start boundary WITHOUT spec collapse-on-cross-root /
    /// after-end logic.  Engine-indep primitive used by in-crate
    /// callers (live-range hooks, tests).  VM-side spec algorithm
    /// uses [`Self::set_start_to_boundary`] instead.
    pub fn set_start(&mut self, node: Entity, offset: usize) {
        self.start_container = node;
        self.start_offset = offset;
    }

    /// Set the end boundary WITHOUT spec collapse-on-cross-root /
    /// before-start logic.  See [`Self::set_start`] for rationale.
    pub fn set_end(&mut self, node: Entity, offset: usize) {
        self.end_container = node;
        self.end_offset = offset;
    }

    /// WHATWG §5.6 "set the start or end of a range to a boundary point"
    /// (as "set the start") step 4 sub-steps 1-2: if the new start is
    /// after end OR in a different root, collapse end to (node, offset);
    /// then write start. The caller has validated or derived the point.
    pub(crate) fn assign_start(&mut self, node: Entity, offset: usize, dom: &EcsDom) {
        let new_root = dom.find_tree_root(node);
        let after_end = dom.find_tree_root(self.end_container) != new_root
            || compare_points(node, offset, self.end_container, self.end_offset, dom) > 0;
        if after_end {
            self.end_container = node;
            self.end_offset = offset;
        }
        self.start_container = node;
        self.start_offset = offset;
    }

    /// WHATWG §5.6 "set the start or end of a range to a boundary point"
    /// (as "set the end") step 4 sub-steps 1-2: mirror of
    /// [`Self::set_start_to_boundary`].
    pub(crate) fn assign_end(&mut self, node: Entity, offset: usize, dom: &EcsDom) {
        let new_root = dom.find_tree_root(node);
        let before_start = dom.find_tree_root(self.start_container) != new_root
            || compare_points(node, offset, self.start_container, self.start_offset, dom) < 0;
        if before_start {
            self.start_container = node;
            self.start_offset = offset;
        }
        self.end_container = node;
        self.end_offset = offset;
    }

    /// Collapse the range to one of its boundary points.
    pub fn collapse(&mut self, to_start: bool) {
        if to_start {
            self.end_container = self.start_container;
            self.end_offset = self.start_offset;
        } else {
            self.start_container = self.end_container;
            self.start_offset = self.end_offset;
        }
    }

    /// Clone this range (independent copy).
    #[must_use]
    pub fn clone_range(&self) -> Self {
        self.clone()
    }

    /// WHATWG DOM §5.6 `isPointInRange(node, offset)` algorithm.
    ///
    /// Returns:
    /// - `Ok(true)` if `(node, offset)` lies within `[start, end]` (inclusive).
    /// - `Ok(false)` if the point is outside the range OR `node`'s root
    ///   differs from this range's root (spec step 1 returns false).
    /// - `InvalidNodeTypeError` if `node` is a `DocumentType`
    ///   (spec step 2 throws `InvalidNodeTypeError`).
    /// - `IndexSizeError` if `offset > length(node)`
    ///   (spec step 3 throws `IndexSizeError`).
    ///
    /// Copilot R4: spec step ORDER is root → doctype → offset.  Root
    /// check returns false BEFORE doctype rejection so a cross-tree
    /// DocumentType yields `false` rather than throw.
    pub fn is_point_in_range(
        &self,
        node: Entity,
        offset: usize,
        dom: &EcsDom,
    ) -> Result<bool, DomApiError> {
        // Step 1: roots must match — short-circuit to false BEFORE any
        // other spec step (incl. doctype rejection in step 2).
        if dom.find_tree_root(node) != dom.find_tree_root(self.start_container) {
            return Ok(false);
        }
        check_boundary(node, offset, dom)?;
        // Spec step 4: if (node, offset) is before start or after end, false.
        if compare_points(node, offset, self.start_container, self.start_offset, dom) < 0 {
            return Ok(false);
        }
        if compare_points(node, offset, self.end_container, self.end_offset, dom) > 0 {
            return Ok(false);
        }
        Ok(true)
    }

    /// WHATWG DOM §5.6 `comparePoint(node, offset)` algorithm.
    ///
    /// Returns -1 / 0 / 1 when the point precedes / equals / follows
    /// this range's start (or follows its end).  Per spec:
    /// - `-1` if `(node, offset)` is before the range start.
    /// - `0` if the point lies in `[start, end]`.
    /// - `1` if it is after the range end.
    /// - `WrongDocumentError` if `node`'s root differs from the range's root.
    /// - `InvalidNodeTypeError` if `node` is a `DocumentType`.
    /// - `IndexSizeError` if `offset > length(node)`.
    ///
    /// Copilot R4: spec step ORDER is root → doctype → offset.  Root
    /// mismatch throws `WrongDocumentError` before doctype rejection
    /// (unlike `isPointInRange` where root mismatch returns false).
    pub fn compare_point(
        &self,
        node: Entity,
        offset: usize,
        dom: &EcsDom,
    ) -> Result<i8, DomApiError> {
        if dom.find_tree_root(node) != dom.find_tree_root(self.start_container) {
            return Err(wrong_document());
        }
        check_boundary(node, offset, dom)?;
        if compare_points(node, offset, self.start_container, self.start_offset, dom) < 0 {
            return Ok(-1);
        }
        if compare_points(node, offset, self.end_container, self.end_offset, dom) > 0 {
            return Ok(1);
        }
        Ok(0)
    }

    /// WHATWG DOM §5.6 `intersectsNode(node)` algorithm.
    ///
    /// Returns true when `node` overlaps any part of this range:
    /// - If `node`'s root differs from the range's root → false.
    /// - If `node` has no parent → true (root-of-tree case per spec
    ///   step 3 — a Range whose root contains `node` always intersects
    ///   when `node` is the root itself).
    /// - Otherwise compare `(parent, child_index)` and
    ///   `(parent, child_index + 1)` against the range boundaries.
    #[must_use]
    pub fn intersects_node(&self, node: Entity, dom: &EcsDom) -> bool {
        if dom.find_tree_root(node) != dom.find_tree_root(self.start_container) {
            return false;
        }
        let Some(parent) = dom.get_parent(node) else {
            // Spec step 3: if `node`'s parent is null, return true.
            return true;
        };
        let offset = child_index(node, dom);
        // Spec step 5: (parent, offset) before range end AND
        // (parent, offset + 1) after range start.
        let before_end =
            compare_points(parent, offset, self.end_container, self.end_offset, dom) < 0;
        let after_start = compare_points(
            parent,
            offset + 1,
            self.start_container,
            self.start_offset,
            dom,
        ) > 0;
        before_end && after_start
    }

    /// Compare boundary points.
    ///
    /// Returns -1, 0, or 1 based on the relative position of the boundary
    /// points specified by `how`.
    pub fn compare_boundary_points(
        &self,
        how: u16,
        other: &Range,
        dom: &EcsDom,
    ) -> Result<i8, DomApiError> {
        // DOM §5.6 compareBoundaryPoints steps 1–4. Reject how before comparing roots.
        let (this_container, this_offset, other_container, other_offset) = match how {
            START_TO_START => (
                self.start_container,
                self.start_offset,
                other.start_container,
                other.start_offset,
            ),
            START_TO_END => (
                self.end_container,
                self.end_offset,
                other.start_container,
                other.start_offset,
            ),
            END_TO_END => (
                self.end_container,
                self.end_offset,
                other.end_container,
                other.end_offset,
            ),
            END_TO_START => (
                self.start_container,
                self.start_offset,
                other.end_container,
                other.end_offset,
            ),
            _ => {
                return Err(DomApiError {
                    kind: DomApiErrorKind::NotSupportedError,
                    message: "Unsupported boundary comparison mode.".into(),
                })
            }
        };
        if dom.find_tree_root(self.start_container) != dom.find_tree_root(other.start_container) {
            return Err(wrong_document());
        }
        Ok(compare_points(
            this_container,
            this_offset,
            other_container,
            other_offset,
            dom,
        ))
    }
}
