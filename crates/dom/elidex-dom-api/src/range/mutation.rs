//! Range content manipulation methods (WHATWG DOM §5.6 "Interface Range").

use elidex_ecs::{EcsDom, Entity, NodeKind, TextContent};
use elidex_plugin::DomString;
use elidex_script_session::{
    apply_append_child, apply_insert_before, apply_remove_child, apply_replace_data, DomApiError,
    DomApiErrorKind, MutationRecord,
};

use super::containment::{
    boundary_after_removal, contained_roots, contained_text_nodes, is_text_node, resolve,
};
use super::{
    children_between_offsets, compare_points, next_in_preorder_global, node_length, LiveRangeRef,
    Range,
};

impl Range {
    /// Concatenate text content within the range.
    #[must_use]
    pub fn to_string(&self, dom: &EcsDom) -> DomString {
        let Some(resolved) = resolve(self.into(), dom) else {
            return DomString::default();
        };
        let (start, from) = resolved.bounds.start;
        let (end, to) = resolved.bounds.end;
        // DOM §5.6 stringifier steps 2–5. Cuts may split a surrogate pair.
        if start == end && is_text_node(start, dom) {
            return dom
                .world()
                .get::<&TextContent>(start)
                .ok()
                .and_then(|text| text.0.slice(from..to))
                .unwrap_or_default();
        }
        let mut units = Vec::new();
        if is_text_node(start, dom) {
            if let Ok(text) = dom.world().get::<&TextContent>(start) {
                units.extend(text.0.units().skip(from));
            }
        }
        for node in contained_text_nodes(&resolved, dom) {
            if let Ok(text) = dom.world().get::<&TextContent>(node) {
                units.extend(text.0.units());
            }
        }
        if is_text_node(end, dom) {
            if let Ok(text) = dom.world().get::<&TextContent>(end) {
                units.extend(text.0.units().take(to));
            }
        }
        DomString::from_units(units)
    }

    /// Among visited candidates, keep contained nodes whose parent is not also
    /// contained (DOM §5.6 deleteContents step 4). The walk stops at the end
    /// container if it encounters it; a range that starts in a child and ends
    /// in its parent never yields the parent going forward, so the walk runs on
    /// to the end of the traversal and filters there. If the end container is
    /// an Element, contained children before its end offset
    /// can be missed by both deletion and extraction
    /// (`#11-range-contained-enumeration-end-element`).
    ///
    /// A node is **contained** (DOM §5.6 [`#contained`]) iff its root is the
    /// range's root, AND `(node, 0)` is after the range start, AND
    /// `(node, node's length)` is before the range end. Each clause has its
    /// enforcer:
    ///
    /// - root clause: for a walk that starts in the light tree, the preorder
    ///   candidate walk's two child steps (`next_in_preorder_global`) stay in
    ///   the node tree, so a shadow tree's nodes are never candidates reached
    ///   by descent. The walk can climb from a shadow root to its host
    ///   (`#11-shadow-root-is-a-tree-root`). With both endpoints in that
    ///   shadow tree and complete ancestor chains, it can then visit later
    ///   siblings and their descendants, never the host or an ancestor.
    ///   Neither an outside candidate nor the end container is an ancestor
    ///   of the other. Thus `compare_points` uses tree order, which places
    ///   the candidate after the end regardless of the host's child indices.
    /// - position clauses: the canonical `compare_points` test below. The walk
    ///   is only an over-approximation of these — it includes nodes *outside*
    ///   the range (e.g. children before an element `start_offset`, Codex
    ///   PR418 R2) and merely-partially-contained nodes — so each candidate is
    ///   filtered through `compare_points` before the omit-nested dominance
    ///   scan. (Codex PR418 R1: the dominance scan alone let a nested
    ///   descendant emit a spurious record; R2: the missing containment test
    ///   let a pre-start sibling do the same.)
    ///
    /// [`#contained`]: https://dom.spec.whatwg.org/#contained
    fn contained_top_level_nodes(&self, dom: &EcsDom) -> Vec<Entity> {
        let mut collected = Vec::new();
        let mut current = self.start_container;
        while let Some(next) = next_in_preorder_global(current, dom) {
            if next == self.end_container {
                break;
            }
            collected.push(next);
            current = next;
        }
        let mut top_level: Vec<Entity> = Vec::new();
        for &node in &collected {
            // DOM §5.6 "contained": (node, 0) strictly after range start and
            // (node, length) strictly before range end. Drops the preorder
            // walk's over-collection (pre-start siblings, partial overlaps).
            let contained = compare_points(self.start_container, self.start_offset, node, 0, dom)
                < 0
                && compare_points(
                    node,
                    node_length(node, dom),
                    self.end_container,
                    self.end_offset,
                    dom,
                ) < 0;
            if !contained {
                continue;
            }
            // §5.6 deleteContents step 4 omit-nested: skip any node dominated by an already-kept
            // node. Preorder guarantees an ancestor is kept before its
            // descendants, so a single forward dominance scan suffices (the
            // spec's "parent is also contained" holds transitively — a kept
            // ancestor is itself contained).
            if top_level
                .iter()
                .any(|&tl| dom.is_ancestor_or_self(tl, node))
            {
                continue;
            }
            top_level.push(node);
        }
        top_level
    }

    /// Delete the contents of this range.
    ///
    /// Removes nodes returned by `contained_top_level_nodes`, subject to its end-Element
    /// omission (`#11-range-contained-enumeration-end-element`), and splices Text, CDATASection
    /// and Comment data via [`apply_replace_data`]. DOM §4.10 “replace data” steps
    /// 8–11 move boundary points within the deleted span to its start and adjust later
    /// offsets by the change in length. In the cross-container path, DOM §5.6
    /// `deleteContents` step 9 truncates the start only if the original start
    /// node is CharacterData, step 10 removes the nodes, and step 11 truncates
    /// the end only if the original end node is CharacterData.
    pub fn delete_contents(&mut self, dom: &mut EcsDom) -> Vec<MutationRecord> {
        let mut records = Vec::new();
        if self.collapsed() {
            return records;
        }

        // Same container, CharacterData node (Text | CDATASection |
        // Comment): splice [start_offset..end_offset] → empty via
        // `apply_replace_data` (§5.6 deleteContents step 3 = "CharacterData
        // node"; routes Text→replace_text_data for live-range fixup /
        // Comment→replace_comment_data). Queues the §4.10 characterData
        // record with the pre-splice full data as oldValue. F5: the guard
        // is broadened from `TextContent` to `get_char_data` (=CharacterData)
        // so a Range wholly inside a Comment splices + records instead of
        // falling to the vacuous children-removal branch (latent no-op).
        if self.start_container == self.end_container {
            if let Ok(old_full) = crate::char_data::get_char_data(self.start_container, dom) {
                let count = self.end_offset.saturating_sub(self.start_offset);
                records.extend(apply_replace_data(
                    dom,
                    self.start_container,
                    self.start_offset,
                    count,
                    &DomString::default(),
                    old_full,
                ));
                self.end_offset = self.start_offset;
                return records;
            }
            // Non-text container: remove children in range via the
            // record-producing `apply_remove_child` — one childList removal
            // record per child (§5.6 deleteContents step 10).
            for child in children_between_offsets(
                self.start_container,
                self.start_offset,
                self.end_offset,
                dom,
            ) {
                records.extend(apply_remove_child(dom, self.start_container, child));
            }
            self.end_offset = self.start_offset;
            return records;
        }

        // Different containers: §5.6 deleteContents step order is
        // 9 start-trunc → 10 removals → 11 end-trunc. The records are now
        // observable, so this MUST follow spec order (the pre-B1.3-ii impl
        // did start → end → removals, harmless only while truncs were
        // record-silent). F5: the start/end CharacterData guards are
        // broadened from `TextContent` to `get_char_data` (=CharacterData).

        // Step 9. Truncate start CharacterData node — splice
        // [start_offset..] → empty via `apply_replace_data` (Text→
        // replace_text_data live-range fixup / Comment→replace_comment_data).
        if let Ok(old_full) = crate::char_data::get_char_data(self.start_container, dom) {
            let len = old_full.len();
            let count = len.saturating_sub(self.start_offset);
            records.extend(apply_replace_data(
                dom,
                self.start_container,
                self.start_offset,
                count,
                &DomString::default(),
                old_full,
            ));
        }

        // Step 10. Remove fully-contained nodes between start and end via
        // the record-producing `apply_remove_child` — one childList removal
        // record per top-level node (`contained_top_level_nodes` applies the
        // §5.6 deleteContents step 4 omit-nested rule so a nested descendant does not emit its own
        // record).
        for node in self.contained_top_level_nodes(dom) {
            if let Some(parent) = dom.get_parent(node) {
                records.extend(apply_remove_child(dom, parent, node));
            }
        }

        // Step 11. Truncate end CharacterData node — splice [..end_offset]
        // → empty via `apply_replace_data`.
        if let Ok(old_full) = crate::char_data::get_char_data(self.end_container, dom) {
            records.extend(apply_replace_data(
                dom,
                self.end_container,
                0,
                self.end_offset,
                &DomString::default(),
                old_full,
            ));
        }

        // Cross-container deletion uses the original start instead of the point from
        // DOM §5.6 deleteContents step 8 (`#11-range-delete-extract-new-boundary`).
        self.end_container = self.start_container;
        self.end_offset = self.start_offset;
        records
    }

    /// Extract contents into a document fragment.
    ///
    /// **Simplified cross-container implementation** (mirrors
    /// [`Self::delete_contents`]):
    /// - Same container text node: splits and extracts the middle portion.
    /// - Same container element: detaches children in `[start_offset..end_offset]`.
    /// - Different containers: splits boundary text nodes and **moves
    ///   fully-contained top-level nodes** (`contained_top_level_nodes`) into
    ///   the fragment.
    ///
    /// The boundary **Text** splice now emits its `characterData` record
    /// (B1.3-ii, via `apply_replace_data`). Two gaps remain deferred:
    /// - DOM §5.6 “extract” steps 17 and 20 shallow-clone a partially contained
    ///   ancestor and recursively extract into the clone. This implementation moves
    ///   contained descendants without that wrapper (`#11-range-extract-partial-ancestor-clone`).
    /// - **Comment / CDATASection** boundary containers: unlike `delete_contents`
    ///   (broadened to all CharacterData in B1.3-ii F5), extract keeps the
    ///   `NodeKind::Text` guards below because the spec clones the boundary node
    ///   into the fragment (steps 4.1/16.1/19.1) and the clone here uses
    ///   `create_text_with_owner` — a Comment needs a `create_comment_with_owner`
    ///   clone (non-trivial).
    ///   Deferred to `#11-range-comment-extract-clone` (B1.3-ii plan §8); a
    ///   same-container Comment `extractContents` is a no-op this slice
    ///   (`deleteContents` on the same range DOES splice + record).
    #[allow(clippy::too_many_lines)]
    pub fn extract_contents(&mut self, dom: &mut EcsDom) -> (Entity, Vec<MutationRecord>) {
        // *extract* step 1: a new DocumentFragment whose node document is
        // range's start node's node document.
        let owner = dom.node_document_for_new_nodes(self.start_container);
        let frag = dom.create_document_fragment_with_owner(owner);
        let mut records = Vec::new();

        if self.collapsed() {
            return (frag, records);
        }

        // Case 1: Same container.
        if self.start_container == self.end_container {
            // `NodeKind::Text`-only (NOT broadened to CharacterData like
            // delete_contents F5) — Comment extract-clone deferred, see the
            // method docstring / `#11-range-comment-extract-clone`.
            if dom.node_kind(self.start_container) == Some(NodeKind::Text) {
                // Text node: extract substring + splice via
                // replace_text_data so live ranges in this node
                // get the correct boundary adjustment (Copilot R8).
                let text = dom
                    .world()
                    .get::<&TextContent>(self.start_container)
                    .map(|tc| tc.0.clone())
                    .unwrap_or_default();
                let start = self.start_offset.min(text.len());
                let end = self.end_offset.min(text.len());
                let extracted = text.slice(start..end).unwrap_or_default();
                let count = self.end_offset.saturating_sub(self.start_offset);
                // §5.6 extractContents step 4.3 = replace data on the
                // original (oldValue = pre-splice full data) → characterData
                // record via `apply_replace_data`.
                records.extend(apply_replace_data(
                    dom,
                    self.start_container,
                    self.start_offset,
                    count,
                    &DomString::default(),
                    text,
                ));
                if !extracted.is_empty() {
                    // *extract* step 4.1: a clone of the original start node
                    // (its node document by *clone a node*'s default: `owner`).
                    let text_node = dom.create_text_with_owner(extracted, owner);
                    // Fresh clone appended to the (unobserved) fragment —
                    // childList on the fragment, no observed record.
                    let _ = dom.append_child(frag, text_node);
                }
                self.end_offset = self.start_offset;
                return (frag, records);
            }

            // Non-text container: MOVE children in range into the fragment via
            // a single `apply_append_child` per child (§5.6 extractContents
            // step 18 "append contained child to fragment" = a move). This
            // emits the B1.2a 2-record move: an OBSERVED source-removal (target
            // = original parent) + an UNOBSERVED fragment-insertion. F2: replace
            // the remove+append pair with ONE apply_append_child so
            // `capture_move_source` reads the old parent pre-move.
            for child in children_between_offsets(
                self.start_container,
                self.start_offset,
                self.end_offset,
                dom,
            ) {
                records.extend(apply_append_child(dom, frag, child));
            }
            self.end_offset = self.start_offset;
            return (frag, records);
        }

        // Case 2: Different containers.
        // 2a. Split start text node: extract tail portion via
        //     replace_text_data so live-range boundaries inside it
        //     collapse to start_offset (Copilot R8).
        if dom.node_kind(self.start_container) == Some(NodeKind::Text) {
            let text = dom
                .world()
                .get::<&TextContent>(self.start_container)
                .map(|tc| tc.0.clone())
                .unwrap_or_default();
            let start = self.start_offset.min(text.len());
            let tail = text.slice(start..text.len()).unwrap_or_default();
            let total = text.len();
            let count = total.saturating_sub(self.start_offset);
            // When this Text is the first partially contained child, DOM §5.6 “extract”
            // step 16.3 splices it here. Nested endpoints require recursion in step 17
            // (`#11-range-extract-partial-ancestor-clone`).
            records.extend(apply_replace_data(
                dom,
                self.start_container,
                self.start_offset,
                count,
                &DomString::default(),
                text,
            ));
            if !tail.is_empty() {
                // Copy the tail into the outer fragment.
                let text_node = dom.create_text_with_owner(tail, owner);
                let _ = dom.append_child(frag, text_node);
            }
        }

        // 2b. Move fully-contained top-level nodes into the fragment
        //     (`contained_top_level_nodes` applies the §5.6 deleteContents step 4 omit-nested rule,
        //     shared with `delete_contents`).
        for node in self.contained_top_level_nodes(dom) {
            // DOM §5.6 “extract” steps 10 and 18 move contained children of the common
            // ancestor here. This loop also flattens descendants of partially contained
            // children that steps 17 and 20 extract recursively into shallow clones
            // (`#11-range-extract-partial-ancestor-clone`).
            records.extend(apply_append_child(dom, frag, node));
        }

        // 2c. Split end text node: extract head portion via
        //     replace_text_data (Copilot R8 — same rationale as 2a).
        if dom.node_kind(self.end_container) == Some(NodeKind::Text) {
            let text = dom
                .world()
                .get::<&TextContent>(self.end_container)
                .map(|tc| tc.0.clone())
                .unwrap_or_default();
            let end = self.end_offset.min(text.len());
            let head = text.slice(0..end).unwrap_or_default();
            // When this Text is the last partially contained child, DOM §5.6 “extract”
            // step 19.3 splices it here. Nested endpoints require recursion in step 20
            // (`#11-range-extract-partial-ancestor-clone`).
            records.extend(apply_replace_data(
                dom,
                self.end_container,
                0,
                self.end_offset,
                &DomString::default(),
                text,
            ));
            if !head.is_empty() {
                // Copy the head into the outer fragment.
                let owner = dom.node_document_for_new_nodes(self.end_container);
                let text_node = dom.create_text_with_owner(head, owner);
                // Fresh clone appended to the (unobserved) fragment.
                let _ = dom.append_child(frag, text_node);
            }
        }

        // Cross-container extraction uses the original start instead of the computed
        // collapse point (DOM §5.6 “extract”, `#11-range-delete-extract-new-boundary`).
        self.end_container = self.start_container;
        self.end_offset = self.start_offset;
        (frag, records)
    }

    /// WHATWG DOM §5.6 `Range.insertNode` core (steps 2-12).
    ///
    /// Returns the parent, the offset after the inserted nodes, and mutation records.
    /// DOM §5.6 “insert” steps 10–11 compute this offset before pre-insertion.
    /// Here it is read from the reference node’s index or the parent’s length afterward.
    ///
    /// The cycle check precedes the text split. Full pre-insertion validity is
    /// tracked by `#11-range-insert-node-validity`. Mutation hooks update registered
    /// boundaries during the split (DOM §4.11) and insertion (DOM §4.2.3).
    pub fn insert_node(
        &self,
        dom: &mut EcsDom,
        node: Entity,
    ) -> Option<(Entity, usize, Vec<MutationRecord>)> {
        let start_container = self.start_container;
        let start_offset = self.start_offset;
        let is_text = dom.node_kind(start_container) == Some(NodeKind::Text);

        // Spec step 2-5: compute referenceNode + parent.
        let (mut reference_node, parent) = if is_text {
            let parent = dom.get_parent(start_container)?;
            (Some(start_container), parent)
        } else {
            let children = dom.child_list_uncapped(start_container);
            let r = children.get(start_offset).copied();
            (r, start_container)
        };

        // DOM §5.6 “insert” step 11 increases the offset by the fragment’s child
        // count for a DocumentFragment, or by one for any other node. Capture the
        // children before DOM §4.2.3 insertion empties the fragment.
        //
        // `child_list_uncapped` (NOT `children_iter`, which truncates at
        // `MAX_ANCESTOR_DEPTH`): `apply_*` expands the fragment via the
        // uncapped fragment machinery, so the cycle check + length here MUST
        // see the same full child set — otherwise a fragment wider than the
        // cap moves all children but the bookkeeping (and the new_offset
        // below) under-counts, placing the range end short of the tail
        // (Codex PR418 R2).
        let is_fragment = dom.node_kind(node) == Some(NodeKind::DocumentFragment);
        let nodes: Vec<Entity> = if is_fragment {
            dom.child_list_uncapped(node)
        } else {
            vec![node]
        };

        // Spec step 6: pre-insertion validity (cycle / self-as-parent).
        // DOM §4.2.3 pre-insertion validity step 2 checks whether the original
        // node is a host-including inclusive ancestor of the parent. Checking
        // only the expanded children would miss an empty
        // DocumentFragment inserted into itself (or a fragment whose
        // children don't reach back up to the parent), bypassing
        // the cycle check and silently succeeding as a no-op (Copilot
        // R16).  Run BEFORE step 7's split so a rejection never
        // leaves a dangling tail node.
        if dom.is_ancestor_or_self(node, parent) {
            return None;
        }
        for &n in &nodes {
            if dom.is_ancestor_or_self(n, parent) {
                return None;
            }
        }
        // Engine restriction (`#11-range-insert-node-validity`): reject every ShadowRoot
        // before splitting Text. DOM §4.8 makes ShadowRoot a DocumentFragment. An unrelated
        // host, element parent, and null reference child can pass DOM §5.6 insert step 6
        // and §4.2.3 pre-insertion validity, allowing insertion of the fragment’s children.
        if dom.is_shadow_root(node) {
            return None;
        }

        // Spec step 7: split if start is Text.  Safe to mutate DOM now —
        // all rejection paths above have returned.  If split fails
        // (orphan / missing TextContent), keep reference_node at
        // start_container so the insert lands at the original slot.
        // The split's records (childList new-tail + characterData head-trunc)
        // are queued in spec order BEFORE the step-12 insert records (spec
        // step 7 < step 12), so they are collected here and prepended below.
        let mut split_records: Vec<MutationRecord> = Vec::new();
        if is_text {
            if let Ok((tail, recs)) = crate::char_data::split_text::split_text_at_offset(
                start_container,
                start_offset,
                dom,
            ) {
                reference_node = Some(tail);
                split_records = recs;
            }
        }

        // DOM §5.6 “insert” step 8 advances the reference only when it is
        // the node being inserted. Read its next tree sibling: the host's
        // internal ShadowRoot is in a separate tree (DOM §4.8).
        if !is_fragment && reference_node == Some(node) {
            reference_node = dom.next_exposed_sibling(node);
        }

        // Spec step 12: pre-insert `node` into `parent` before
        // `reference_node` (or append when null) through the
        // record-producing `apply_*` primitive — passing the ORIGINAL
        // `node` (fragment or single) so `apply_*`'s own §4.2.3
        // fragment-expand record shape is reused (the §4.2.3 step-4.2
        // fragment record + the destination record), rather than
        // re-fanning the children here and emitting one move-record per
        // child.  The step-6 cycle pre-check above already excluded the
        // cycle-reject `apply_*` performs internally
        // (`apply_append_child` / `apply_insert_before` in the session's
        // `mutation/child_list.rs`), so this does not double-reject;
        // an empty fragment is a legitimate §4.2.3 step-3 no-op, NOT a
        // failure (distinguished below via `is_empty_fragment`).
        let is_empty_fragment = is_fragment && nodes.is_empty();
        let insert_records = match reference_node {
            Some(rn) => apply_insert_before(dom, parent, node, rn),
            None => apply_append_child(dom, parent, node),
        };
        // Genuine insertion failure (orphan parent / invalid reference
        // child) yields an empty record list for a non-empty input — the
        // DOM was NOT mutated; surface as rejection.  An empty fragment
        // also yields an empty list but is a successful no-op.
        if insert_records.is_empty() && !is_empty_fragment {
            return None;
        }

        // Final record order: split records (step 7) precede the step-12
        // insert records.
        let mut records = split_records;
        records.extend(insert_records);

        // Spec step 10-11: newOffset = referenceNode's pre-step-12
        // index + nodes.len() (= spec's pre-bump value + step-11
        // bump).  Read AFTER step 12 so the result is correct even
        // when the inserted node (or a fragment child) was already
        // an earlier sibling of `reference_node` in the same parent
        // — `insert_before` implicitly removes such siblings via
        // `detach_with_hook`, which would have shifted
        // `reference_node` left by one before insertion.  Computing
        // pre-step-12 + nodes.len() over-counts by exactly that
        // shift (Copilot R21).  Post-step-12 refNode.position is
        // unambiguous regardless of same-parent moves: it equals
        // ref_idx_pre_step_9 + nodes.len() - (same-parent-move
        // count), which matches spec's step-10/11 numbering.
        // `child_list_uncapped` (NOT `children_iter`): after expanding a
        // fragment wider than `MAX_ANCESTOR_DEPTH`, `parent` has more children
        // than the cap, so a capped `position`/`count` would under-count and
        // step 13 would set the range end short of the inserted tail (Codex
        // PR418 R2). Match the uncapped `apply_*` expansion.
        let parent_children = dom.child_list_uncapped(parent);
        let new_offset = match reference_node {
            Some(rn) => parent_children.iter().position(|&c| c == rn).unwrap_or(0),
            None => parent_children.len(),
        };

        Some((parent, new_offset, records))
    }

    /// Clone the contents of this range into a document fragment.
    ///
    /// The VM reports `NotSupportedError` until the DOM §5.6 clone algorithm is
    /// implemented (`#11-range-full-impl`).
    #[must_use]
    pub fn clone_contents(&self, _dom: &EcsDom) -> Option<Entity> {
        None
    }

    /// Surround the range contents with a new parent node.
    ///
    /// The VM reports `NotSupportedError` until the DOM §5.6 `surroundContents`
    /// algorithm is implemented (`#11-range-full-impl`).
    pub fn surround_contents(&mut self, _dom: &mut EcsDom, _new_parent: Entity) -> Option<()> {
        None
    }

    /// HTML §8.5.8 `createContextualFragment()` obtains a trusted input string
    /// and options. Steps 3–6 choose the context element. A null context, or an
    /// HTML-namespace `html` element in an HTML document, selects a new HTML
    /// `body` element. Step 7 returns the fragment parsing result.
    /// The VM reports NotSupportedError until implemented (`#11-range-full-impl`).
    #[must_use]
    pub fn create_contextual_fragment(&self, _markup: &str, _dom: &mut EcsDom) -> Option<Entity> {
        None
    }
}

fn invalid_range() -> DomApiError {
    DomApiError {
        kind: DomApiErrorKind::InvalidStateError,
        message: "Range boundaries do not describe an ordered tree interval".into(),
    }
}

fn invalid_insertion() -> DomApiError {
    DomApiError {
        kind: DomApiErrorKind::HierarchyRequestError,
        message: "Cannot insert this node at the range start".into(),
    }
}

/// Remove a UTF-16 interval, optionally appending its Text copy to the
/// fragment first (DOM §5.6 extract steps 4, 16 and 19).
fn splice(
    dom: &mut EcsDom,
    node: Entity,
    from: usize,
    to: Option<usize>,
    fragment: Option<Entity>,
) -> Option<MutationRecord> {
    let old = crate::char_data::get_char_data(node, dom).ok()?;
    let end = to.unwrap_or(old.len());
    if let Some(frag) = fragment {
        let data = old.slice(from..end)?;
        if !data.is_empty() {
            let owner = dom.node_document_for_new_nodes(node);
            let copy = dom.create_text_with_owner(data, owner);
            let _ = dom.append_child(frag, copy);
        }
    }
    apply_replace_data(dom, node, from, end - from, &DomString::default(), old)
}

impl LiveRangeRef {
    /// DOM §5.6 deleteContents. An invalid engine interval is a no-op.
    pub fn delete_contents(&self, dom: &mut EcsDom) -> Vec<MutationRecord> {
        let mut records = Vec::new();
        let Some(range) = self.read(dom) else {
            return records;
        };
        if range.collapsed() {
            return records;
        }
        let Some(resolved) = resolve((&range).into(), dom) else {
            return records;
        };
        let (start, from) = resolved.bounds.start;
        let (end, to) = resolved.bounds.end;
        // Step 3: replace data itself adjusts the registered boundaries.
        if start == end
            && matches!(
                dom.node_kind(start),
                Some(
                    NodeKind::Text
                        | NodeKind::CdataSection
                        | NodeKind::Comment
                        | NodeKind::ProcessingInstruction
                )
            )
        {
            records.extend(splice(dom, start, from, Some(to), None));
            return records;
        }
        // Steps 4–8: publish the collapse before the bridge sees a mutation.
        let roots = contained_roots(&resolved);
        let (node, offset) = boundary_after_removal(&resolved);
        self.set_start_and_end(node, offset);
        // Steps 9–11.
        records.extend(splice(dom, start, from, None, None));
        for &child in roots {
            if let Some(parent) = dom.get_parent(child) {
                records.extend(apply_remove_child(dom, parent, child));
            }
        }
        records.extend(splice(dom, end, 0, Some(to), None));
        records
    }

    /// DOM §5.6 extract. Partially contained elements still contribute
    /// their contents without wrappers (RC-2b, `#11-range-full-impl`).
    ///
    /// # Errors
    /// Returns InvalidStateError before allocation for an invalid interval.
    pub fn extract_contents(
        &self,
        dom: &mut EcsDom,
    ) -> Result<(Entity, Vec<MutationRecord>), DomApiError> {
        let range = self.read(dom).ok_or_else(invalid_range)?;
        let resolved = resolve((&range).into(), dom).ok_or_else(invalid_range)?;
        let (start, from) = resolved.bounds.start;
        let (end, to) = resolved.bounds.end;
        let owner = dom.node_document_for_new_nodes(start);
        let frag = dom.create_document_fragment_with_owner(owner);
        let mut records = Vec::new();
        if range.collapsed() {
            return Ok((frag, records));
        }
        if start == end && dom.node_kind(start) == Some(NodeKind::Text) {
            records.extend(splice(dom, start, from, Some(to), Some(frag)));
            return Ok((frag, records));
        }
        // Steps 12–15. No snapshot is written back after the moves.
        let (node, offset) = boundary_after_removal(&resolved);
        self.set_start_and_end(node, offset);
        let children = if start == end {
            &resolved.partition.contained[..]
        } else {
            if dom.node_kind(start) == Some(NodeKind::Text) {
                records.extend(splice(dom, start, from, None, Some(frag)));
            }
            contained_roots(&resolved)
        };
        for &child in children {
            records.extend(apply_append_child(dom, frag, child));
        }
        if start != end && dom.node_kind(end) == Some(NodeKind::Text) {
            records.extend(splice(dom, end, 0, Some(to), Some(frag)));
        }
        Ok((frag, records))
    }

    /// DOM §5.6 insert a node into a live range.
    ///
    /// # Errors
    /// Rejects a missing registration or an invalid insertion point.
    pub fn insert_node(
        &self,
        dom: &mut EcsDom,
        node: Entity,
    ) -> Result<Vec<MutationRecord>, DomApiError> {
        let range = self.read(dom).ok_or_else(invalid_range)?;
        let start = range.start_container;
        let offset = range.start_offset;
        if start == node
            || matches!(
                dom.node_kind(start),
                Some(NodeKind::Comment | NodeKind::ProcessingInstruction)
            )
        {
            return Err(invalid_insertion());
        }
        let text = is_text_node(start, dom);
        let (parent, mut reference) = if text {
            (
                dom.get_parent(start).ok_or_else(invalid_insertion)?,
                Some(start),
            )
        } else {
            (start, dom.child_list_uncapped(start).get(offset).copied())
        };
        // Step 6 precedes splitting, including the session's shadow-root refusal.
        crate::child_node::ensure_pre_insertion_validity(parent, node, reference, dom)?;
        if dom.is_shadow_root(node) {
            return Err(invalid_insertion());
        }
        let mut records = Vec::new();
        if text {
            let (tail, split) =
                crate::char_data::split_text::split_text_at_offset(start, offset, dom)
                    .map_err(|_| invalid_range())?;
            reference = Some(tail);
            records = split;
        }
        // Steps 8–9 apply even when the move restores the same child order.
        if reference == Some(node) {
            reference = dom.next_exposed_sibling(node);
        }
        if let Some(source) = dom.get_parent(node) {
            records.push(apply_remove_child(dom, source, node).ok_or_else(invalid_insertion)?);
        }
        // Steps 10–11 use the post-removal position and pre-insertion width.
        let children = dom.child_list_uncapped(parent);
        let index = match reference {
            Some(child) => children
                .iter()
                .position(|&n| n == child)
                .ok_or_else(invalid_range)?,
            None => children.len(),
        };
        let width = if dom.node_kind(node) == Some(NodeKind::DocumentFragment) {
            dom.child_list_uncapped(node).len()
        } else {
            1
        };
        let inserted = match reference {
            Some(child) => apply_insert_before(dom, parent, node, child),
            None => apply_append_child(dom, parent, node),
        };
        if inserted.is_empty() && width != 0 {
            return Err(invalid_insertion());
        }
        records.extend(inserted);
        if self.read(dom).is_some_and(|r| r.collapsed()) {
            self.set_end(parent, index + width);
        }
        Ok(records)
    }
}
