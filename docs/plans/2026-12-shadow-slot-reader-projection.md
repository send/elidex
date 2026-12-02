# Share verified direct slot membership across readers

Draft for P2, based on #850 at 4b2c3e7c. L1 owns this slice. Layout reviews the traversal contract and L3 checks ECS writer coverage. The architect's writer audit is an input to plan review.

## Reader contract

A stable DOM phase supplies one verified direct projection per attached shadow tree. The ECS producer builds the ordered members, inverse lookup and integrity evidence together. Publish the result at a single-writer boundary before any observer of the new links can run. Parallel readers borrow the published evidence. A read must never populate a shared cache. Use the existing inclusive-descendant version maintained by EcsDom::rev_version to distinguish DOM states. Validate the original root and reciprocal host as well as the version. A generation change, transfer or teardown must prevent reuse of the old attachment's evidence.

Carry the verified prefix and the reason traversal stopped. An interrupted empty bucket suppresses fallback. Keep DOM stored assignment and event history on their specified publication timelines; neither can certify current membership.

## Reader entry points and evidence

| Starting point at 4b2c3e7c | What the caller reads | Observable contract |
|---|---|---|
| ECS slot_projection(host), current_assigned_slot(node), style/walk.rs host entry | The root's ordered buckets or the inverse for one member | A member has the same slot in the forward and inverse reads. Two roots with the same slot name stay distinct. |
| ComposedTraversal::children, including generated_content.rs | Checked structural children plus direct membership | A healthy nonempty bucket replaces fallback; a complete empty bucket admits fallback; an interrupted bucket returns only its verified prefix. |
| EcsDom::composed_children, ComposedTraversal::compatibility_children, layout-block composed_children_flat / flatten_contents | Direct membership with the existing ordinary-child compatibility vector and display flattening | Ordinary/fallback width caps and display:contents flattening keep their current results. A compatibility read cannot upgrade an interrupted bucket to complete. |
| Both hit-test child walkers, PaintContext including inline text, table row/group collection and cell-grid construction | The same ECS lookup when visiting a slot | Remove the slot tables held by local passes. A nested flattener or separate formatter call reads the same published evidence. Table wrapping starts a new topology phase. |
| Script assignedNodes, event dispatch | Stored list for the ordinary script query; historical assignment on the event path | Keep the manual removal/reinsert fixture where stored and live lists diverge. A lookup for style or layout must not overwrite the stored list, historical slot, change queue or signal order. |

**Derived state.** Use an attachment-owned ECS component containing the generation-aware root and host identities, the version used for publication and the producer's result. Reuse SlotProjection's tree-ordered buckets, inverse and discovery stop. Each bucket keeps its ordered member IDs and completion or exact StructuralStop. A failure validating the attachment precedes all bucket access. Reader queries borrow the component for the lookup and release the borrow before callbacks, recursive traversal or another mutation. Returning a child vector copies that bucket's members only; a lookup must never clone every bucket of the root.

Producer order within an observable phase is: apply input changes, establish the version for every affected attachment, derive and install complete phase evidence, then expose the phase to its consumers. Partial structural evidence may be installed with its stop. Only eligible complete buckets may update stored assignment under the existing publication rules. The reader cannot repair a missing or outdated component by rebuilding it. An affected but unobserved tree and a detached slot need explicit producer handling; U2 will identify the first observable read on each path before the writer schedule is ratified.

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

## Regression fixtures and work accounting

| Fixture | Before | Required result |
|---|---|---|
| N sibling blocks each flattens a display:contents slot in one root, one matching light child per name | Fresh flattener per block gives N scans of N slot and N child names (derived). | At N=16/32 the last box is hit, red boxes paint in order, and the read-only phase adds zero projection constructions, slot-name lookups and stored writes. Count publisher work separately. |
| Two consecutive traversals through different formatter/paint entry points, identical DOM and no writer between them | Independent traversal objects may inspect the same assignment again. | The second traversal adds zero constructions; ordered child IDs and geometry equal the first traversal. Count producer, reader and ordinary physical enumeration separately. |
| One slot name changes after evidence was read, then two readers run | Two readers must observe the new assignment before style. | Both read the new forward/inverse relation, never the old bucket. One affected root requires at most one construction per observable phase; an unrelated root requires zero. |
| Corrupt middle edge of S=[X,Y], then repair through the verified writer contract | Existing checked producer provides a prefix and stop. | Forward=[X], inverse(Y) absent, exact stop preserved, fallback suppressed. After repair forward=[X,Y]. Stored lists and signal counts follow B's publication rules at each phase. |
| Anonymous table wrapper reparents a slottable between two row reads | A pre-wrap snapshot becomes stale. | First row matches a fresh pre-wrap derivation; the next row and built cell grid match a fresh post-wrap derivation. For no-wrap rows the producer count stays constant through the whole grid. |

Use the existing physical-edge, name-lookup and stored-write counters. Add a fixture-only count at the common projection construction point to distinguish reconstruction from copying an already published result. Take separate snapshots at setup, after a single observable mutation phase, and after each public reader. Do not charge N fixture-setup mutations as one publication. Compare source and results against a fresh producer in a separate oracle run so oracle work cannot contaminate the measured path.

## Review dependency

**Open input U2.** The architect owns the writer-coverage audit (due December 10); PM will supply its path and L3’s contract check. The rows above identify candidates and witnesses, not a completed inventory. Obtain the writer audit, resolve uncovered phases with L3, and check the reader inventory with Layout. Submit the resulting per-PR memo to the architect for structural review and to the independent plan-review gate before implementation. The P-A0 worktree remains held through the remaining P2 landings.
