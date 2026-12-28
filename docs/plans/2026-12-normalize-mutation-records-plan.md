# Node.normalize() mutation records

Single PR for #11-normalize-mutation-records. Rechecked at a9f5cd786 after #1549. This revision of c0099f523 supersedes the proposed registration query in the [earlier observer boundary](2026-12-normalize-text-merge.md#observer-boundary-under-pm-1802). It preserves the session producer decision and updates the traversal, old-value ownership and observer prerequisites.

## §1. Scope and choice

The current handler merges text synchronously and ignores its session. The VM test normalize_mutation_records_known_gap_with_old_value_control observes zero records and then sees the independent data edit. Close the normalize carve in [B1.3](2026-06-b1.3-characterdata-records-umbrella.md) through the same producer contract as other CharacterData writes and removals. [ADR 14 and 17](../design/ja/28-adr.md) keep DOM operations in the registered handler and their effects in ScriptSession.

- **X, selected after architect R-1.** Stage each successful effect in SessionCore and keep observer matching in B1. Move the replaced value into the record, including the initial owned survivor. No old-value clone or observer lookup at the write site.
- A pre-write query could avoid unobserved records. It would introduce another registration decision, a borrowed registry in handler dispatch and two removal paths. It adds no asymptotic saving and risks losing transient registrations for observers with subtree but no childList. Discard those slices.
- Replaying from final DOM state loses intermediate data and sibling identities. Repeated replaceData would rebuild growing prefixes. Translating ECS events would duplicate effects for existing producers.

Deliver both record kinds together. Retain synchronous Range transitions and B1 masking, matching and scheduling. Review this update independently before enabling production records.

### Review findings and current boundaries

| Earlier finding | Disposition at a9f5cd786 | Evidence or control |
|---|---|---|
| 6d925beb IMP 1, shadow roots | Iterate authored descendants with an explicit stack. | Retain normalize_respects_shadow_tree_boundary and add record checks for host and root receivers. |
| 6d925beb IMP 2, generated Text | Keep #1549’s EcsDom::visit_authored_children snapshot and derive record neighbors from it. | text_data.rs excludes generated children through the shared boundary until BX-3. |
| 6d925beb IMP 3, transient expiry without edits | Resolved in #1015. | tests_mutation_observer/transient.rs transient_without_records_expires_at_the_first_checkpoint |
| 6d925beb IMP 4, chained transients | Resolved in #1015. | chained_transient_tracks_original_source_until_reobserve and creation_order_decides_whether_callback_edit_precedes_transient_cleanup |
| 2739b9e3 IMP 1, partial delivery at depth | Track the shared ancestor limit under #11-ancestor-walk-depth-cap-default. | Verify the full producer sequence at depth. Keep delivery boundary tests with the shared fix. |
| 2739b9e3 IMP 2, call stack exhaustion | Replace recursive descent with explicit frames. | Check the later branch after a deep descent from JS. |

At this base, crates/dom/elidex-dom-api/src/node_methods/core.rs lines 89–177 already use one authored snapshot per parent and slice-based runs. The remaining recursive call is on the element or fragment branch. The handler still discards its session. The two direct test calls outside the handler are in cssom_collect.rs line 582 and traversal/tests.rs line 294. The real deletion path is crates/script/elidex-script-session/src/mutation/child_list.rs line 219. It reads exposed siblings before removal. CharacterData records take ownership of the old DomString in crates/script/elidex-script-session/src/mutation/mod.rs line 256.

The shared observer registry in crates/api/elidex-api-observers/src/mutation/mod.rs still follows get_parent in add_transient_observers (lines 161 and 178) and notify (lines 391 and 462). The tree-model umbrella's tm (UP-T × MO) owns stopping at a shadow root. The #11-ancestor-walk-depth-cap-default slot owns the 10,000-level guards on both climbs and on EcsDom::is_connected in tree/walkers.rs lines 233–246. MAX_ANCESTOR_DEPTH is 10,000 in crates/core/elidex-ecs/src/dom/mod.rs line 68. Consequently a deep parent's removal can reach a registration that misses the deeper survivor's change. A connected parent can be classified as detached. These limits apply to all record producers. Keep the fixes and their negative controls in the owning work. Tests assert only the specified behaviour.

## §2. Coupled invariants and implementation

- **Exposed walk.** Only ordinary descendants participate. Sibling adjacency, run boundaries and removal neighbors all use the same tree. The session sequence follows successful writes and removals in descendant order. Existing ECS events and version changes fire once each.
- **Ordered snapshot.** The record describes the pre-write UTF-16 value or pre-detach exposed neighbors. Retained prefixes remain immutable at linear total capture cost.
- **Exposed walk × ordered snapshot.** A physical shadow link cannot split an exposed run, become a recorded sibling or contribute a target. Take a fresh snapshot at each actual mutation after all preceding successful effects. For A, empty, B, C the empty removal sees A and B, B removal sees A and C, and C merges into AB. Use the prefix immediately before each append and account for earlier removals when reading the snapshot.

### Handler and mutations

Thread the mutable SessionCore from Normalize.invoke through the handler and route the fixtures in cssom_collect.rs and traversal/tests.rs through Normalize.invoke. Make normalize_entity private. Keep a stack of frames, each with parent, authored child snapshot, cursor and last retained child. Retain the authored snapshot introduced by the preceding normalize change. Use visit_authored_children once per visited parent. Skip generated nodes and shadow roots even inside a run. A root supplied as receiver still exposes its own children. Advance the cursor before descending or removing. For a removal the previous child is the last survivor and the next child is the next unprocessed entry. Never search the full snapshot for a neighbor.

1. Empty exclusive Text at the start or between appends goes directly to removal. A lone nonempty Text has no mutation. Preserve Comment and CDATA boundaries and existing traversal of nested elements and fragments.
2. Keep the current index and survivor's pre-append UTF-16 length. Factor EcsDom::set_text_data in dom/text_data.rs through a shared setter that returns the old DomString by std::mem::replace and the new length. Preserve the original public return type and dispatch order. Release the component borrow before version propagation and TextChange. After success push character_data_record with the moved payload via session.push_notify_record, then fire_normalize_merge for steps 6–9 before the step 10 removal. The shared setter does not construct records or inspect registrations.
3. Use elidex-script-session apply_remove_child for each removal. It captures connectedness before detach, runs ordinary Range pre-removal and returns one childList record. Its physical exposed neighbors can include generated Text until BX-3. Assign previous_sibling and next_sibling from the frame's current authored neighbors before pushing that same record. After success keep rev_version_preserving_assignment once. No registration check or coalescing.
4. Retain the existing untouched-run return on prefix preparation failure. On an invariant failure after preparation (survivor payload unavailable, setter returns None or removal returns None), debug-assert the violated invariant and in release return the saved boundary from normalize_run, propagating removal failure through a boolean. For a failed leading empty removal, set the frame’s last retained child to that empty Text before advancing to the saved next sibling. If E1 remains in [E1, E2], E2’s removal has E1 as its previous sibling. Skip migration and removal on a failed write. On a failed removal keep any completed append and migration, with no removal record or parent bump. Preserve earlier session entries. No rollback or invented script exception. These failures require a broken internal tree or consumer contract. Put the removal assertion in the caller after evaluating the helper in all builds. Exercise the helper with a wrong-parent Rust fixture and assert false, unchanged tree and parent version, and no extra record.

### Existing contracts to preserve

DomString::prefixes produces immutable views backed by shared storage for every intermediate append and an ordinary final value. The final value is never an old value in the same run. For N nodes and U input units each old value moves once and the intermediate values share backing storage, and at most 2N records plus singleton removal lists are staged. Do not decode, stringify or enumerate historical prefixes during production. Check demanded JS strings separately because reading all prefixes can itself require quadratic output.

Keep vm/host/dom_bridge.rs Phase 2.5 drain_notify_records → queue_mutation_record → notify_one. Removal replay installs [B1 transients](2026-06-b1.2d-transient-observers-plan.md) before matching childList. Only exclusive Text leaves disappear. All record targets are surviving parents or surviving Text with unchanged ancestor chains. The synchronous walk admits no script between mutation and drain. New transients on removed leaves are in place before the next script operation. Existing VM code owns masking, pending observers, takeRecords and callbacks. No production changes to VM, registry, session builders or plugin storage.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
| --- | --- | --- | --- | --- | --- |
| DOM §1.1 [descendant](https://dom.spec.whatwg.org/#concept-tree-descendant) | child closure | exposed siblings and iterative descent | normalize_entity and normalize_run | no | yes |
| DOM §4.2.2 [shadow tree](https://dom.spec.whatwg.org/#concept-shadow-tree) | tree root | host versus explicit root receiver | authored snapshot and explicit root | no | yes |
| DOM §4.4 [normalize](https://dom.spec.whatwg.org/#dom-node-normalize) | 1, 2–5, 6–9, 10 | empty, survivor, append, migrate, remove | Normalize handler and normalize_run | no | yes |
| DOM §4.10 [replace data](https://dom.spec.whatwg.org/#concept-cd-replace) | 4 | exact pre-append data | character_data_record and the shared ECS setter | no | yes |
| DOM §4.2.3 [remove](https://dom.spec.whatwg.org/#concept-node-remove) | 3, 5–6, 11, 15, 16 | live endpoints, old siblings, parent connectedness, transient source, unsuppressed removal | apply_remove_child and notify_one | no | yes |
| DOM §5.6 [pre-remove](https://dom.spec.whatwg.org/#live-range-pre-remove-steps) | 4–7 | inside removed Text and later parent offsets | existing Range consumers | no | yes |
| DOM §4.3.2 [queue](https://dom.spec.whatwg.org/#queue-a-mutation-record) | 1–3 including 3.2.3, enqueue and schedule | kind, subtree, old value, ordered union | existing registry notify | yes, MutationKind including fallback | yes |
| DOM §4.3 [notify](https://dom.spec.whatwg.org/#notify-mutation-observers) | 2–3, 6.1–6.4 | drain, transient cleanup, callback | existing VM checkpoint | no | yes |
| DOM §4.3.1 [takeRecords](https://dom.spec.whatwg.org/#dom-mutationobserver-takerecords) | all | synchronous consume | existing observer native | no | yes |

### §3.1 User-input touch audit

Script selects the receiver, descendants, UTF-16 data, registrations and timing of queue reads. Node.prototype.normalize enters native_node_normalize, the registered DOM handler and the single session drain. No new JS option, opcode or conversion. Verify unchanged dispatch of other methods, including attributes with filters and existing exact-old-value producers.

## §4. Acceptance and closure

Use identities for A, E (empty), B and C under P, with values A, empty, B and C. Observe after setup. For subtree plus childList and characterDataOldValue require exactly the following sequence.

| Order | Type | Target | Removed | Previous / next | oldValue |
| --- | --- | --- | --- | --- | --- |
| 1 | childList | P | E | A / B | null |
| 2 | characterData | A | none | null / null | A |
| 3 | childList | P | B | A / C | null |
| 4 | characterData | A | none | null / null | AB |
| 5 | childList | P | C | A / null | null |

All added lists are empty. Check removed list length, null attributeName, wrapper identity and synchronous final data ABC. Repeat normalize for no effects. The attributeNamespace field remains in the [B1 follow-up](2026-06-b1-mutationobserver-plan.md#L367) tracked under #11-attribute-namespace-model.

### Regression matrix

- **Session.** With no observer consume take_notify_records immediately after invoke. Assert the entire table, exact old values, connected and detached parent flags, singleton lists, leading and trailing empties, all empty, lone survivor, nested preorder, Comment and CDATA boundaries and exposed neighbors near a shadow root. Check that earlier queued effects survive and a second drain is empty. Include a split surrogate pair and a lone half. Edit the survivor after capture and verify retained units.
- **VM.** In crates/script/elidex-js/src/vm/tests/tests_normalize.rs replace the named silence test first. Require four effects for A/B/C, preserving the later independent edit with oldValue ABC. Require the five-row case above by takeRecords and separately by one callback after a checkpoint. Check no synchronous callback and no duplicate after consumption. Compare direct survivor, parent without subtree, subtree with childList only, masked and requesting observers, and one observer matching twice with the old-value union.
- **Transient delivery through the VM.** Observe P containing only empty E with subtree and characterData. Normalize P, then immediately edit E.data. Require exactly one characterData record targeting E. Consume it, run the checkpoint and edit E again. Require zero further records and no callback.
- **Creation order.** Extend the registry coverage in pending_observers_follow_creation_order_despite_reverse_enqueue to the VM using P.normalize() on A,B. Create X watching P for childList first and Y watching A for characterData second. The append queues Y before the removal queues X. Require callbacks X then Y, X receiving exactly B's removal, Y receiving exactly A's change, and X.takeRecords() empty inside Y.
- **Deep descent.** Build an ordinary chain at least 10,000 elements deep with a nonempty run at the bottom and another run after the branch at the top. Include an intermediate level with a following run to exercise multiple pending returns. Use iterative fixture construction and direct identity checks. Invoke on the top parent and require bottom, intermediate, then top characterData/removal pairs exactly once, with surviving data and exposed siblings intact. Register directly on each run’s parent to isolate descent from the shared ancestor bound. Exercise the JS entry and avoid recursive assertions or serialization.

- **Shadow boundary.** With A,B inside an open or closed root, host.normalize() neither changes them nor queues effects there. Direct root.normalize() emits both effects for the root observer. Leave assertions about observers across the boundary to tm. Also normalize two light Text children separated by a stored root, checking adjacency, unchanged shadow children, exposed index and null next sibling. Include a nested host and an ordinary fragment.
- **Generated content.** With actual generated ::before and ::after output present after style resolution, one real A remains unchanged with zero records. With A,B followed by ::after, only A and B participate and the B removal has null nextSibling. For [::before, E, A] require E’s removal to report null and A as previous and next sibling. Verify both empty and nonempty generated content. Resolve styles before the call and verify the generated content fixture is active.
- **Range and versions.** Preserve the existing index_in_parent convention for NormalizeMerge and Remove. Until BX-3, generated Text contributes to parent Range offsets across readers, insertion and removal. Do not use the authored snapshot cursor as a Range index. For [::before, A, B] with single-unit A, use dom.index_in_parent(A) and dom.index_in_parent(B) before the call to place two collapsed Ranges on P. Both endpoints just before B must move to (A, 1). Both endpoints just before A must remain at their original position on P. Retain prefix_trace including #1013 both endpoints after each removal, wrapper, partial Range, form text and assignment tests. Check the version effects against the existing setter and removal sequence. Empty removal followed by Comment leaves endpoints on the parent. A following nonempty Text migrates them only at its own merge.

### Allocation gate

Extend crates/dom/elidex-dom-api/tests/text_content_allocations.rs. Use elidex-api-observers as a workspace dev-dependency only and include the corresponding Cargo.lock edge. For scalar, initial unpaired unit, split pairs, empty followers and a separate 16 ASCII units per node case to expose copying above fixed record costs, run fresh 512, 1024 and 2048 node fixtures both with no registration and with one real MutationObserverRegistry registration on the parent requesting subtree, childList, characterData and characterDataOldValue. Set up outside the existing thread-local counting allocator window.

1. Reset requested bytes, invoke Normalize and sample the producer with session records still live. Require both modes to stage width minus one removals and one characterData per nonempty follower.
2. Continue counting through take_notify_records and the existing registry methods add_transient_observers for removals then notify for each record. Sample cumulative bytes before JS conversion or test inspection. Keep the registry queue live. Verify zero deliveries without registration and all effects with exact old values when registered. Inspect lengths and selected units outside the window. This test uses existing registry methods as a consumer fixture. Production delivery stays in B1.
3. For each mode and fixture require both producer and cumulative samples to satisfy twice the larger byte count ≤ five times the smaller at each doubling. Print all counts. Keep fixture creation, assertions and output outside the measurement. Verify the existing final tree and text. Compare a local deliberately deep-copying negative control during development and discard that change before commit.

Run focused DOM handler and allocation tests, VM normalize and observer regressions, then the lane gates with the PM cargo slot. Report landed evidence to PM for closure of #11-normalize-mutation-records only.
