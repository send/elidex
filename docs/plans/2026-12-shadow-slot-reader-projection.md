# Share verified direct slot membership across readers

Draft for P2, based on #850 at 4b2c3e7c. L1 owns this slice. Layout reviews the traversal contract and L3 checks ECS writer coverage. The architect's writer audit is an input to plan review.

## Reader contract

A stable DOM phase supplies one verified direct projection per attached shadow tree. The ECS producer builds the ordered members, inverse lookup and integrity evidence together. Publish the result at a single-writer boundary before any observer of the new links can run. Parallel readers borrow the published evidence. A read must never populate a shared cache. Use the existing inclusive-descendant version maintained by EcsDom::rev_version to distinguish DOM states. Validate the original root and reciprocal host as well as the version. A generation change, transfer or teardown must prevent reuse of the old attachment's evidence.

Carry the verified prefix and the reason traversal stopped. An interrupted empty bucket suppresses fallback. Keep DOM stored assignment and event history on their specified publication timelines; neither can certify current membership.

## Writer evidence to complete before ratification

| Input | Evidence on the base | Required witness |
|---|---|---|
| Physical links and shadow attachment | tree/mutation.rs bumps parent versions, including the old parent on reparent. shadow.rs constructs the attachment separately. | Move between hosts, observing after unlink and after relink. Destroy and recreate an attachment; reject stale IDs. Check the order of version bumps against every observable slot step. |
| Slot name and slottable name | dom/attribute.rs bumps versions in the set and remove paths. | Rename, remove and repeat an unchanged value. Audit direct component writers and parser paths. |
| Manual membership | dom/slot/mod.rs replaces ManualNodes and ManualSlot and calls publication. The replacement itself has no rev_version call. | Transfer a member between slots under different hosts without editing either tree. Check both hosts and both inverse reads. |
| UA assignment | dom/slot/mutation.rs installs SummarySlots and updates manual intent before publishing. | Re-evaluate details after insertion and removal, including the intermediate observable assignment. |
| Root mode and teardown | dom/shadow.rs installs the mode; slot/mutation.rs removes manual links during teardown. | Compare named and manual roots; enumerate production writes to ShadowRoot, ShadowHost, relations and attributes, including writes through world(). |

The architect's audit must identify every production writer and its publication phase. For any uncovered writer, specify the affected roots and first observable read. A matching host version alone is insufficient until the writer contract is verified.

## Acceptance

- At 16 and 32 distinct slots, measure structural edges, name lookups and writes for hit testing, paint, table collection and formatter/intrinsic reads. Include one display:contents slot reached by each sibling's flattener under the same root. Assert hit entity, paint order and assigned-cell order as well as bounded work. Scale ordinary wrappers independently of slot count.
- Repeat with two roots, duplicate names, manual members and a broken edge. Verify order, absence of cross-root reuse, verified prefix, stop and zero reader writes. After repair the first observer must see the repaired projection.
- Repeat across style, geometry-only changes, anonymous table reparenting and a new paint/input pass. Compare output against fresh derivation. Count work across the whole pass, including construction at publication, to detect merely moving the quadratic scan to the producer.
- Inventory all 16 production flat-helper sites from #850 and direct compatibility readers at implementation and landing. Remove or absorb the temporary hit-test, paint and table passes when ECS owns reuse. Keep layout dispatch and plugin signatures stable.

## Review dependency

Obtain the writer audit, resolve uncovered phases with L3, and check the reader inventory with Layout. Submit the resulting per-PR memo to the architect for structural review and to the independent plan-review gate before implementation. The P-A0 worktree remains held through the remaining P2 landings.
