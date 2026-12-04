//! WHATWG DOM childList mutation family: `appendChild` / `insertBefore` /
//! `removeChild` / `replaceChild` / "replace all" and their move
//! source-removal record helpers; `adoptNode`'s source-removal record.

use elidex_ecs::{EcsDom, Entity};

use super::{empty_record, MutationKind, MutationRecord};

/// The move source-removal context for a node passed to a childList op: its old
/// parent + exposed siblings, captured **before** the relink (which destroys
/// them), or `None` if the node was unparented (a fresh insert). This is the
/// move-vs-fresh source of truth for `appendChild` / `insertBefore` / `replaceChild`
/// (`apply_replace_child` captures it with `old_child` still in place: replace
/// step 6 adopt runs before step 7 remove). The trailing `bool` is
/// the old parent's connectedness (DOM "remove" step-12 `isParentConnected`),
/// captured pre-relink for the source-removal record's `disconnectedCallback`
/// gate.
type MoveSource = Option<(Entity, Option<Entity>, Option<Entity>, bool)>;

/// Capture the [`MoveSource`] for `node` (append/insert/replace): old parent + `node`'s
/// exposed prev/next + the old parent's connectedness. The exposed-sibling
/// helpers skip internal `ShadowRoot` entities (§4.8 encapsulation). Must run
/// before the `EcsDom` relink (both the siblings and — for step-12
/// `isParentConnected` — the connectedness are pre-removal state).
fn capture_move_source(dom: &EcsDom, node: Entity) -> MoveSource {
    dom.get_parent(node).map(|old_parent| {
        (
            old_parent,
            dom.prev_exposed_sibling(node),
            dom.next_exposed_sibling(node),
            dom.is_connected(old_parent),
        )
    })
}

/// The §4.5 adopt source-parent removal record for `node` leaving `old_parent`
/// (siblings captured pre-relink). One builder for the move source-removal shape
/// (One-issue-one-way), shared by `move_record_list`, [`source_removal_record`], and
/// the convert-into-fragment source path.
fn source_removal_record_from(
    old_parent: Entity,
    node: Entity,
    previous_sibling: Option<Entity>,
    next_sibling: Option<Entity>,
    parent_was_connected: bool,
) -> MutationRecord {
    MutationRecord {
        removed_nodes: vec![node],
        previous_sibling,
        next_sibling,
        parent_was_connected,
        ..empty_record(MutationKind::ChildList, old_parent)
    }
}

/// The §4.5 adopt source-parent removal record for `node` if it is currently
/// parented (read live, so call BEFORE the relink), else `None`. The adopt step's
/// remove is NOT covered by an enclosing insert's `suppressObservers` (§4.2.3 step
/// 7.1 → §4.5 adopt step 2 invokes a plain "remove"), so a move's source removal is
/// always observed — even from `replace all` and the "convert nodes into a node"
/// wrapper build.
fn source_removal_record(dom: &EcsDom, node: Entity) -> Option<MutationRecord> {
    dom.get_parent(node).map(|old_parent| {
        source_removal_record_from(
            old_parent,
            node,
            dom.prev_exposed_sibling(node),
            dom.next_exposed_sibling(node),
            dom.is_connected(old_parent),
        )
    })
}

/// Source-side `MutationRecord`s the spec queues when "convert nodes into a node"
/// (WHATWG DOM §4.2.6 step 4) appends `node` into the transient (unobserved) wrapper
/// `DocumentFragment` — the wrapper's own destination records are unobserved, but the
/// source records the spec does NOT suppress must still be queued: a `DocumentFragment`
/// arg's §4.2.3 step-4.2 fragment record (its children leaving it), or an
/// already-parented plain node's §4.5 adopt source-parent removal. Empty for a fresh
/// plain node. **Call BEFORE the raw move** (reads pre-move siblings/children).
pub fn convert_arg_source_records(dom: &EcsDom, node: Entity) -> Vec<MutationRecord> {
    if dom.is_document_fragment(node) {
        // step 4.2 fragment record: removedNodes = the fragment's children (which are
        // about to move out). Empty fragment → no record (count-0 insert, step 3).
        let children = dom.child_list_uncapped(node);
        if children.is_empty() {
            return Vec::new();
        }
        return vec![MutationRecord {
            removed_nodes: children,
            ..empty_record(MutationKind::ChildList, node)
        }];
    }
    source_removal_record(dom, node).into_iter().collect()
}

/// Expand a `DocumentFragment` per WHATWG DOM §4.2.3 "insert" steps 1/4/7: take a
/// **static** snapshot of `fragment`'s children (step 1 binds `nodes` to the
/// fragment's children once, before step 4.1 removes them and step 7 relinks them;
/// iterating the live child chain while moving would skip nodes), emit the
/// step-4.2 fragment record
/// (`addedNodes`=«», `removedNodes`=nodes; queued even when the enclosing insert
/// is suppressed — the step "intentionally does not pay attention to
/// suppressObservers"). ECS validates the full destination batch, runs each
/// insertion's steps, then the destination's children-changed steps once.
/// Empty fragments and invalid batches produce no records.
fn expand_fragment(
    dom: &mut EcsDom,
    fragment: Entity,
    parent: Entity,
    reference: Option<Entity>,
) -> (bool, Vec<MutationRecord>, Vec<Entity>) {
    let batch = dom.insert_fragment_phases(parent, fragment, reference);
    let records = if batch.removed.is_empty() {
        Vec::new()
    } else {
        vec![MutationRecord {
            removed_nodes: batch.removed,
            ..empty_record(MutationKind::ChildList, fragment)
        }]
    };
    (batch.complete, records, batch.inserted)
}

/// A `ShadowRoot` entity is bound to its host by the unique, immovable host edge
/// (WHATWG DOM §4.8) — it is NOT a movable node, and `EcsDom::is_document_fragment`
/// deliberately excludes it, so without this guard the `apply_*` layer would treat a
/// shadow root passed as an insertion `node` as an ordinary node and reparent it out
/// of its host, corrupting the host↔shadow-root invariant. Inserting a shadow root is
/// a HierarchyRequestError; because it is a DOM tree-constraint (not WebIDL
/// marshalling), the guard lives here in the engine-independent record layer so EVERY
/// consumer (VM, boa, wasm) is protected — not only the VM's `normalize_mixin_arg` /
/// `reject_shadow_root_insertion`. Callers map the empty list to the error. (Codex PR393 R5.)
fn rejects_shadow_root_insertion(dom: &EcsDom, node: Entity) -> bool {
    dom.is_shadow_root(node)
}

/// Append `child` to `parent` through the `EcsDom` chokepoint and build the
/// §4.3.2 "queue a tree mutation record" childList record list — empty on
/// failure, one record for a fresh node, **two** for a move (an already-parented
/// `child`: WHATWG DOM §4.5 adopt → §4.2.3 remove source record, NOT suppressed,
/// then the destination insertion record). Shared by the deferred-flush path
/// (`apply_mutation`) and the synchronous VM bridge handler (`AppendChild`) so
/// both runtimes produce the identical record shape — one record source
/// (One-issue-one-way).
pub fn apply_append_child(dom: &mut EcsDom, parent: Entity, child: Entity) -> Vec<MutationRecord> {
    apply_insertion(dom, parent, child, None).1
}

/// Insert before an existing child and return the records earned by the move.
pub fn apply_insert_before(
    dom: &mut EcsDom,
    parent: Entity,
    child: Entity,
    reference: Entity,
) -> Vec<MutationRecord> {
    apply_insertion(dom, parent, child, Some(reference)).1
}

/// DOM §4.2.3 pre-insert and insert. An empty fragment is a successful no-op.
/// A rejection after a completed source removal retains its record.
pub fn apply_insertion(
    dom: &mut EcsDom,
    parent: Entity,
    child: Entity,
    reference: Option<Entity>,
) -> (bool, Vec<MutationRecord>) {
    if rejects_shadow_root_insertion(dom, child)
        || reference.is_some_and(|r| dom.get_parent(r) != Some(parent))
    {
        return (false, Vec::new());
    }
    let reference = if reference == Some(child) {
        if !dom.admit_move_source(child) {
            return (false, Vec::new());
        }
        dom.next_exposed_sibling(child)
    } else {
        reference
    };
    let previous_sibling = reference.map_or_else(
        || dom.children_iter_rev(parent).next(),
        |r| dom.prev_exposed_sibling(r),
    );
    let parent_was_connected = dom.is_connected(parent);
    let (complete, mut records, added_nodes) = if dom.is_document_fragment(child) {
        expand_fragment(dom, child, parent, reference)
    } else {
        let source = source_removal_record(dom, child);
        let inserted = match reference {
            Some(next) => dom.insert_before(parent, child, next),
            None => dom.append_child(parent, child),
        };
        let records = source
            .filter(|r| inserted || dom.get_parent(child) != Some(r.target))
            .into_iter()
            .collect();
        (
            inserted,
            records,
            if inserted { vec![child] } else { Vec::new() },
        )
    };
    if !added_nodes.is_empty() {
        records.push(MutationRecord {
            added_nodes,
            previous_sibling,
            next_sibling: reference,
            parent_was_connected,
            ..empty_record(MutationKind::ChildList, parent)
        });
    }
    (complete, records)
}

/// Remove `child` from `parent` through the `EcsDom` chokepoint and build the
/// §4.3.2 childList record (or `None` if `child` is not a child). Shared by the
/// deferred-flush path and the VM `removeChild` handler.
pub fn apply_remove_child(
    dom: &mut EcsDom,
    parent: Entity,
    child: Entity,
) -> Option<MutationRecord> {
    let prev_sibling = dom.prev_exposed_sibling(child);
    let next_sibling = dom.next_exposed_sibling(child);
    // DOM "remove" step 12 `isParentConnected`: capture the parent's
    // connectedness BEFORE the removal. Removing a child does not change the
    // parent's own connectedness, but capturing here (not at record delivery)
    // is what makes the record leg's disconnectedCallback gate survive a later
    // same-batch record detaching `parent`.
    let parent_was_connected = dom.is_connected(parent);
    if !dom.remove_child(parent, child) {
        return None;
    }
    Some(MutationRecord {
        removed_nodes: vec![child],
        previous_sibling: prev_sibling,
        next_sibling,
        parent_was_connected,
        ..empty_record(MutationKind::ChildList, parent)
    })
}

/// Remove nodes from last to first, emitting one childList record per removal.
pub fn apply_remove_children_reversed(
    dom: &mut EcsDom,
    nodes: &[Entity],
    mut emit: impl FnMut(MutationRecord),
) {
    dom.remove_children_reversed(nodes, |dom, node| {
        if let Some(record) = source_removal_record(dom, node) {
            emit(record);
        }
    });
}

/// DOM §4.5 `adoptNode(node)` step 3 (`#dom-document-adoptnode`): *adopt*
/// `node` into `document` through [`EcsDom::adopt`] and return the records
/// it queues — the source-parent removal record when `node` is parented
/// (adopt step 2 runs *remove*, whose step 16 queues it, DOM §4.2.3
/// `#concept-node-remove`; not suppressed), else none. Adoption itself queues
/// no record: the node-document change is not a mutation record.
///
/// Steps 1–2 (a Document → `NotSupportedError`, a shadow root →
/// `HierarchyRequestError`) are the caller's (`elidex-dom-api`'s
/// `AdoptNode`); `node` reaching here is neither.
pub fn apply_adopt_node(dom: &mut EcsDom, node: Entity, document: Entity) -> Vec<MutationRecord> {
    apply_adopt_node_checked(dom, node, document).1
}

/// Report failed adoption independently of whether a source record was earned.
pub fn apply_adopt_node_checked(
    dom: &mut EcsDom,
    node: Entity,
    document: Entity,
) -> (bool, Vec<MutationRecord>) {
    // Captured before the write: the removal destroys the siblings.
    let record = source_removal_record(dom, node);
    let complete = dom.adopt(node, document);
    let records = record
        .filter(|r| dom.get_parent(node) != Some(r.target))
        .into_iter()
        .collect();
    (complete, records)
}

/// Replace `old_child` with `new_child` under `parent` through the `EcsDom`
/// chokepoint and build the §4.2.3 "replace" childList record list — empty on
/// failure, the **single coalesced** record for a fresh `new_child`, and **two**
/// when `new_child` is already parented (a move into the replace slot): the
/// coalesced record (step 10) **plus** a source-parent removal record from
/// `new_child`'s adopt (step 6: adopt step 2 → remove, with
/// `suppressObservers` left at its default, so the source removal is observed).
///
/// Capture follows `#concept-node-replace` literally and is **distinct** from the
/// append/insert node-relative post-write rule — replace reads siblings
/// pre-removal, `old_child`-relative (steps 2–4). Shared by the deferred-flush
/// path and the VM `replaceChild` handler.
pub fn apply_replace_child(
    dom: &mut EcsDom,
    parent: Entity,
    new_child: Entity,
    old_child: Entity,
) -> Vec<MutationRecord> {
    apply_replace_child_checked(dom, parent, new_child, old_child).1
}

/// Report completed records independently of admission of the final link.
pub fn apply_replace_child_checked(
    dom: &mut EcsDom,
    parent: Entity,
    new_child: Entity,
    old_child: Entity,
) -> (bool, Vec<MutationRecord>) {
    // A shadow root is not a movable node (see `rejects_shadow_root_insertion`) —
    // reject before removing `old_child`, so a failed `replaceChild(shadowRoot, old)`
    // leaves the tree intact.
    if rejects_shadow_root_insertion(dom, new_child) {
        return (false, Vec::new());
    }
    if new_child == old_child {
        return (
            dom.get_parent(old_child) == Some(parent) && dom.admit_move_source(old_child),
            Vec::new(),
        );
    }
    // DOM "remove" step 12 `isParentConnected` for the coalesced record's
    // `removedNodes = «old_child»` disconnected gate: `parent`'s connectedness
    // is unchanged by replacing its children, so capture once up front (before
    // any mutation) and reuse in both the fragment and non-fragment arms.
    let parent_was_connected = dom.is_connected(parent);
    if dom.is_document_fragment(new_child) {
        // DocumentFragment newChild — §4.2.3 "replace" steps 2–10 with expansion.
        // §4.2.3 replace step 1 (ensure pre-insert validity step 2; atomic, before
        // removing oldChild): a fragment that is a host-including inclusive
        // ancestor of `parent` is a HierarchyRequestError. See `apply_append_child`.
        if dom.is_host_including_ancestor_or_self(new_child, parent) {
            return (false, Vec::new());
        }
        // Deferred-flush safety: `apply_mutation(Mutation::ReplaceChild)` skips the
        // dom-api handler's oldChild∈parent precheck, and this branch bypasses
        // `EcsDom::replace_child` (which would otherwise validate), so re-check here
        // (replace step 1: ensure pre-insert validity step 3).
        if dom.get_parent(old_child) != Some(parent) {
            return (false, Vec::new());
        }
        // step 2: referenceChild = oldChild's next sibling. Step 3's
        // "if referenceChild is node" adjustment cannot fire — a fragment is
        // detached, never a sibling of oldChild (a fragment is never a live child;
        // the only producer of a live fragment child is the legacy variadic path,
        // converged in B1.2b — see PR #387 Codex R1 F4 defer).
        if dom.admit_child_list(new_child).is_none() || dom.admit_child_list(parent).is_none() {
            return (false, Vec::new());
        }
        let reference_child = dom.next_exposed_sibling(old_child);
        // step 4: previousSibling = oldChild's previous sibling (pre-removal).
        let previous_sibling = dom.prev_exposed_sibling(old_child);
        // *replace* step 6: adopt node (the fragment itself) into parent's node
        // document. The fragment is parentless (adopt step 2 is a no-op), so
        // this re-homes the fragment and its children before step 7; the
        // children's own insertions at step 9 then find them in place.
        if let Some(document) = dom.node_document(parent) {
            if !dom.adopt(new_child, document) {
                return (false, Vec::new());
            }
        }
        // step 7: remove oldChild (suppressObservers — no standalone record).
        if !dom.remove_child(parent, old_child) {
            return (false, Vec::new());
        }
        // steps 8–9: nodes = fragment's children; insert each before referenceChild
        // (or append when oldChild was last). Step 9's insert is suppressObservers,
        // so its destination record is withheld; its step-4.2 fragment record is not.
        let frag_and_nodes = expand_fragment(dom, new_child, parent, reference_child);
        // step 10: one coalesced record (addedNodes = expanded children, removedNodes
        // = «oldChild»). Build it inside each arm so the expanded `nodes` move in (no
        // extra clone). For an empty fragment `addedNodes` is «» but the record is
        // still queued — oldChild was removed at step 7.
        let coalesced = |added_nodes: Vec<Entity>| MutationRecord {
            added_nodes,
            removed_nodes: vec![old_child],
            previous_sibling,
            next_sibling: reference_child,
            parent_was_connected,
            ..empty_record(MutationKind::ChildList, parent)
        };
        let (complete, mut records, nodes) = frag_and_nodes;
        records.push(coalesced(nodes));
        return (complete, records);
    }
    // Coalesced-record siblings (steps 2–4), captured pre-removal, old_child-relative:
    //  - previousSibling = step 4 = old_child's prev. NO adjustment exists, so this
    //    MAY legitimately equal `new_child` (e.g. `[A,B,C].replaceChild(A,B)` →
    //    previousSibling == A == new_child) — spec-faithful, do not "fix" it.
    let coalesced_prev = dom.prev_exposed_sibling(old_child);
    //  - nextSibling = step 2 (old_child's next) WITH the step-3 adjustment: if that
    //    next is `new_child` itself (a move where new_child was old_child's next
    //    sibling), referenceChild becomes new_child's next sibling instead. Step 3
    //    only fires on a move, so it is first observable here (B1 deferred moves).
    let coalesced_next = match dom.next_exposed_sibling(old_child) {
        Some(next) if next == new_child => dom.next_exposed_sibling(new_child),
        other => other,
    };
    // Source-removal record context from new_child's adopt (replace step 6 ->
    // adopt step 2 -> remove), captured pre-write with `old_child` still in place:
    // the spec removes `old_child` at step 7, after the adopt. Self-replace
    // (`replaceChild(X, X)`) is rejected by `EcsDom::replace_child` below (returns
    // false -> empty list), so it produces no record at all; elidex queues no record
    // here while the spec queues two (`#11-replace-child-self-records`: Chromium
    // unmeasured, C0a memo section 7); this context is simply discarded in that case.
    let source = capture_move_source(dom, new_child);
    let (removed, inserted) = dom.replace_child_phases(parent, new_child, old_child);
    let mut records = Vec::new();
    if let Some((old_parent, prev, next, connected)) = source {
        if inserted || dom.get_parent(new_child) != Some(old_parent) {
            records.push(source_removal_record_from(
                old_parent, new_child, prev, next, connected,
            ));
        }
    }
    if removed {
        records.push(MutationRecord {
            added_nodes: if inserted {
                vec![new_child]
            } else {
                Vec::new()
            },
            removed_nodes: vec![old_child],
            previous_sibling: coalesced_prev,
            next_sibling: coalesced_next,
            parent_was_connected,
            ..empty_record(MutationKind::ChildList, parent)
        });
    }
    (inserted, records)
}

/// WHATWG DOM §4.2.3 "replace all" (`#concept-node-replace-all`): remove **all** of
/// `parent`'s children (step 5, `suppressObservers` — no per-child removal records),
/// then insert `node` (step 6, `suppressObservers` — destination record folded into
/// the step-7 combined record), then queue the **one** coalesced `ChildList` record
/// for `parent` (step 7) **iff** `addedNodes ∪ removedNodes` is non-empty:
/// `removedNodes` = the prior children, `addedNodes` = `node`'s children (a
/// `DocumentFragment`) or «`node`» (any other) or «» (`None`), prev/next both null.
///
/// `suppressObservers` only suppresses the step-8 **destination** record. The records
/// the insert (step 6) still queues are emitted **before** the combined record:
/// a `DocumentFragment`'s step-4.2 fragment record (§4.2.3 "intentionally does not pay
/// attention to suppressObservers"), and an already-parented `node`'s §4.5 adopt
/// source-parent removal (the adopt's "remove" is unsuppressed). So a cross-parent
/// `replaceChildren(existingChild)` reports the source removal, and
/// `replaceChildren(frag)` reports `frag` emptying — both observable, matching spec.
///
/// The algorithm makes no tree-constraint checks (the spec note); callers
/// (`replaceChildren`, later `textContent`) run `ensure_pre_insertion_validity` first.
/// The sole b-1 consumer is `replaceChildren`; B1.2c reuses it for `textContent`.
pub fn apply_replace_all(
    dom: &mut EcsDom,
    parent: Entity,
    node: Option<Entity>,
) -> Vec<MutationRecord> {
    apply_replace_all_checked(dom, parent, node).1
}

/// Result of replace-all together with records earned before a rejected phase.
pub fn apply_replace_all_checked(
    dom: &mut EcsDom,
    parent: Entity,
    node: Option<Entity>,
) -> (bool, Vec<MutationRecord>) {
    if node.is_some_and(|n| {
        rejects_shadow_root_insertion(dom, n) || dom.is_host_including_ancestor_or_self(n, parent)
    }) {
        return (false, Vec::new());
    }
    let Some(original) = dom.admit_child_list(parent) else {
        return (false, Vec::new());
    };
    if let Some(n) = node {
        if !dom.admit_move_source(n)
            || (dom.is_document_fragment(n) && dom.admit_child_list(n).is_none())
        {
            return (false, Vec::new());
        }
    }
    let parent_was_connected = dom.is_connected(parent);
    let mut removed_nodes = Vec::with_capacity(original.len());
    let mut complete = true;
    for (index, &child) in original.iter().enumerate() {
        let dispatch = dom.last_dispatch_edit();
        if !dom.admit_removal_front(parent, child, original.get(index + 1).copied())
            || !dom.remove_child(parent, child)
        {
            complete = false;
            break;
        }
        removed_nodes.push(child);
        if dispatch != dom.last_dispatch_edit()
            && !dom.admit_pending_children(parent, &original[index + 1..])
        {
            complete = false;
            break;
        }
    }
    if complete
        && !dom
            .admit_child_list(parent)
            .is_some_and(|children| children.is_empty())
    {
        complete = false;
    }
    // step 6 insert: the unsuppressed source records (fragment step-4.2 record /
    // adopt source-parent removal) precede the step-7 combined record.
    let mut records: Vec<MutationRecord> = Vec::new();
    let added_nodes: Vec<Entity> = match node.filter(|_| complete) {
        None => Vec::new(),
        Some(n) if dom.is_document_fragment(n) => {
            // Fragment: its children move into parent (the fragment is never linked).
            // `expand_fragment` is the canonical snapshot+relink+moved-filter home
            // (#387 `child_list_uncapped`/never-truncate discipline); its step-4.2
            // fragment record (`frag` emptied) is NOT suppressed, so emit it.
            let (finished, source, moved) = expand_fragment(dom, n, parent, None);
            complete = finished;
            records.extend(source);
            moved
        }
        Some(n) => {
            // adopt source-parent removal (unsuppressed) for an already-parented node,
            // captured before the relink and pushed only once the relink lands.
            let source = source_removal_record(dom, n);
            if dom.append_child(parent, n) {
                records.extend(source);
                vec![n]
            } else {
                complete = false;
                Vec::new()
            }
        }
    };
    // step 7: queue the combined record iff either set is non-empty.
    if !(added_nodes.is_empty() && removed_nodes.is_empty()) {
        records.push(MutationRecord {
            added_nodes,
            removed_nodes,
            parent_was_connected,
            ..empty_record(MutationKind::ChildList, parent)
        });
    }
    (complete, records)
}
