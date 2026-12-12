# MutationObserver transient registration fidelity

Single PR plan for #11-mutation-transient-registration-fidelity, DOM-Codex, PM 1810. Base a8837de4. This fixes the shared B1 removal path before #11-normalize-mutation-records. All end-to-end cases here use existing removal producers.

## §1. Reproduction and scope

Observe R for subtree characterData only. Remove its child E, an empty Text. Leave E untouched through a microtask checkpoint. The current registry creates a transient on E but notify finds no childList match. The agent schedules no cleanup. A later edit to E incorrectly reaches R's observer.

Now use R → P → E. Remove P and then E before a checkpoint. Re-observe R with the same observer, then edit E. The current second transient points at P's transient registration. Clearing by R's registration misses E. The observer receives a stale edit.

The [B1 transient plan](2026-06-b1.2d-transient-observers-plan.md) established the common path. Keep it for all existing producers under [ADR 17](../design/ja/28-adr.md). Only elidex-api-observers owns registration matching and pending membership. Only elidex-js owns the agent flag, microtask queue and bindings. No changes to DOM handler dispatch, removal producers, normalize, traversal, session records or GC ownership. The two defects share one installation operation and one cleanup algorithm. Splitting would leave either incorrect source removal or stale registrations at the checkpoint.

## §2. Coupled invariants

- **Identity.** Each removed node has at most one transient per originating permanent registration. Multiple permanent registrations of one observer remain distinct. A transient inherits its source's options until cleared.
- **Lifetime.** Installing a transient makes the observer pending and requests the existing checkpoint even with zero queued records. Clear by observer at its delivery turn, including empty queues. Re-observation clears only the selected permanent source's transients immediately.
- **Identity × lifetime.** Two detachments can yield two nodes with the same permanent source and one pending observer. Re-observing that source clears both nodes without canceling the pending turn or discarding queued records. An unrelated source survives until its own cleanup.

### Registration and source

In crates/api/elidex-api-observers/src/mutation/mod.rs keep the bounded inclusive-ancestor walk from the removal parent, subtree check, live registry ownership and separate read and write phases. Skip retired IDs and absent removed entities. For each candidate carry the permanent reg_id (source when transient, own reg_id otherwise), observer and cloned options. An existing transient must have a source. Preserve that invariant at construction and assert it in tests. No parent walk from a detached node and no global ID lookup.

For each removed entity check the current list for the same transient source, including entries just appended in this call. Skip duplicates across ancestors, repeated removal arguments and repeated calls. Allocate a fresh registration ID only for a new entry. Preserve other observers, same-observer permanent entries and distinct sources. Mark pending only after installation succeeds. Existing entity components and the existing by-source and by-observer cleanup scans implement transient membership without retaining detached nodes in a second index.

In observe find only the observer's permanent registration on the target. If found, copy its reg_id, release the component borrow, clear transients with that source across the DOM and reacquire the target to replace only that permanent entry's options. If absent, append a permanent registration even on a transient-only target. Leave all inherited options unchanged. This makes the copied options reliable at every hop because changing the permanent source first removes all its descendants' transients. Preserve disconnect, unregister and retirement behavior. Update superseded step numbers, source comments and tests that currently expect transient entries to be updated.

### Pending and delivery

Use one private pending insertion helper for successful installation and ordinary notify enqueue. Keep unique observer membership. Return a boolean from add_transient_observers meaning at least one entry was installed, including for an already pending observer. Empty sources, missing nodes and duplicates alone return false. Keep notify's return value specific to actual records. No synthetic childList record or callback.

In crates/script/elidex-js/src/vm/host/mutation_observer.rs notify_one first installs transients for removed nodes, ending the mutable DOM borrow. Always run registry notify next and combine the two saved booleans. Short-circuiting the second call would drop matching removal records. queue_mutation_record uses the combined signal and existing shared flag. External deliver_mutation_records runs its own immediate checkpoint after the batch. Preserve its CE conversion and avoid an extra scheduled turn.

Pending membership can now begin before the first matching record. DOM §4.3 notify step 2 orders the delivery snapshot by creation index. Today take_pending_observers drains in insertion order. With PM approval, sort the drained IDs in the registry by raw ID, allocated monotonically by register at the JS constructor in mutation_observer.rs. This preserves each record queue's order and prevents a cleanup-only observer from jumping ahead of an earlier-created observer whose callback edits the detached subtree. Update the two append-order tests and comments in tests_core.rs and tests_transient.rs. No new counter, VM sort or global queue.

Preserve the existing flag reset before callbacks, pending snapshot drain, per-observer take_records then clear_transient_observers then empty check. An earlier callback may mutate before a later observer's cleanup. A callback's own new transient belongs to the next turn. takeRecords drains only records. Keep record keepalive based on nonempty queues and registration membership via ECS. Empty pending membership alone carries no new GC root.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
| --- | --- | --- | --- | --- | --- |
| DOM §4.2.3 [remove](https://dom.spec.whatwg.org/#concept-node-remove) | 15–16 | transient installation before record matching | notify_one | no | yes |
| DOM §4.3 [add transients](https://dom.spec.whatwg.org/#add-transient-registered-observers) | 1.1–1.8 | subtree, source, duplicate, pending, schedule | add_transient_observers | no | yes |
| DOM §4.3.1 [observe](https://dom.spec.whatwg.org/#dom-mutationobserver-observe) | 7–9 | permanent match, source cleanup, new entry | registry observe | no | yes |
| DOM §4.3.2 [queue](https://dom.spec.whatwg.org/#queue-a-mutation-record) | 4–6 | empty interested set or actual queue | registry notify | no | yes |
| DOM §4.3 [queue microtask](https://dom.spec.whatwg.org/#mutation-observers) | 1–3 | shared flag and scheduling | queue_mutation_record | no | yes |
| DOM §4.3.1 [constructor](https://dom.spec.whatwg.org/#dom-mutationobserver-mutationobserver) | 2–3 | creation index | registry register | no | yes |
| DOM §4.3 [notify](https://dom.spec.whatwg.org/#notify-mutation-observers) | 1–3, 6.1–6.4 | ordered snapshot, cleanup before optional callback | take_pending_observers and deliver_pending_mutation_records | no | yes |
| DOM §4.3.1 [takeRecords](https://dom.spec.whatwg.org/#dom-mutationobserver-takerecords) | 1–3 | empty queue still pending | take_records | no | yes |

### §3.1 User-input touch audit

Script controls registration order and options, tree moves, edits, queue reads and re-entry. Exercise the real VM entry from removeChild through the existing session drain and checkpoint. No new binding, option, mutation kind or second delivery path. One canonical algorithm with the two axes above. The scope excludes changes to how DOM ancestry is exposed.

## §4. Acceptance

Start with failing VM tests in crates/script/elidex-js/src/vm/tests/tests_mutation_observer/transient.rs and registry tests under crates/api/elidex-api-observers/src/mutation. Use fresh fixtures, register after setup, assert wrapper identity, exact counts and old data. Drive an actual microtask checkpoint between phases without unrelated writes that could schedule cleanup.

| Case | Oracle |
| --- | --- |
| R removes E with only subtree characterData | No records, one pending ID, one notify microtask. No edit until checkpoint, no callback, then E.data edit yields zero records and callbacks. |
| Edit before checkpoint | Same removal followed immediately by E.data edit yields exactly one characterData record on E with old empty string when requested. Consume via takeRecords and verify cleanup still runs. Also test callback-only delivery. |
| R removes P, P removes E | Before checkpoint an edit reaches R once. In a fresh run re-observe R before editing and require silence. Re-observe after queuing an edit and retain that edit only. |
| P has its own permanent registration plus R's transient | E receives two sources for one observer. Re-observing P clears only P's source. R still receives one edit with R's options. Re-observing R clears the remainder. |
| Observe transient-only P | Append a lasting permanent registration and retain the transient's original options. A sibling with the same inherited source survives. After checkpoint only P's permanent observation remains. |
| Duplicate and coalesced input | Repeated source on one node creates one transient. Two distinct removed nodes each get one. One pending observer, no duplicate callbacks. Missing nodes and non-subtree ancestors install nothing. |
| Matching childList plus subtree | The removal record still arrives once. Multiple removals share a scheduled turn. External batch delivery clears empty transients immediately. |
| Reverse pending order | Create A before B. Install only B's transient first, then queue A's matching record. A's callback edits B's detached Text. B sees the edit in its turn. Reverse creation order for the control where B cleans first. |
| Reverse record enqueue | Create X observing childList on P, then Y observing characterData on A. Set A.data to AB and remove B from P in one task. Require X then Y, each with its own record, and an empty X.takeRecords() inside Y. |
| Re-entry and teardown | A callback's new removal schedules the next cleanup. Preserve disconnect, GC transient-only membership, pending-record keepalive and slotchange coalescing tests. |

Replace obsolete expectations in observe_on_transient_only_node_keeps_other_transients and reobserve_matching_both_registrations_clears_both_chained_sources. Assert both per-source counts and actual delivery. Run focused elidex-api-observers mutation tests, elidex-js mutation observer and observer keepalive tests, then the lane gates with PM cargo allocation. Send landed evidence for PM closure before enabling normalize records.
