# Share verified direct slot membership across readers

Draft for P2, based on #850 at 4b2c3e7c. L1 owns this slice. Layout reviews the traversal contract and L3 checks ECS writer coverage. The architect's U2 writer audit covers base 4b2c3e7c at site granularity. L3's independent contract check is pending.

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

## Writer contract and publication phases

**Decision.** Advance the existing host inclusive-descendant version on assignment-input changes. It is already observed by the shell redraw check, live collections and CSSOM. A separate assignment counter would require each consumer to combine two clocks and would leave assignment-only redraw dependent on a second notification. Extra invalidations of physical collections are acceptable. The version is a change notification, not proof that an edge exists. The producer must still validate attachment identity, membership and completion.

Use a single affected-host set for one observable mutation phase. Capture former owners before clearing manual backlinks, then union them with new owners; deduplicate hosts. Include live ancestors with projections whose version also advances. Apply all version changes before stamping any component, since one affected host may be an ancestor of another. When only unrelated text or attributes changed, the writer may re-stamp proven unchanged evidence at that boundary. Freshness requires explicit input classification; an unexpected mismatch cannot authorize re-stamping. The implementation must cover the version walk's depth cap, teardown suppression and stale entity generations. In particular an affected root beyond the cap must still receive an explicit invalidation, and the dirty document must be visible to the shell.

| Input | Version and publication boundary | Control |
|---|---|---|
| Link, unlink, reparent | Existing tree writers bump the respective parent. Publish the current attachment evidence after each link change and before the first callback that can read it; keep stored assignment at B's specified step. Never coalesce unlink and relink across an observer. | Inspect both hosts after each phase, including same-host reordering and failed validation. |
| Set/remove slot or name | Attribute writers bump the entity before slot_attribute_changed. Publish affected roots once per observable attribute phase. Preserve the existing normalized-name and signal no-ops. | Rename/remove across duplicate names; inspect both directions before style. |
| Manual assignment | Validate all nodes first. Compare ordered, deduplicated intent; a changed order or previous owner is a change. On change bump every affected host and publish live evidence before returning, while preserving B's receiver-tree scope for stored lists and signals. Detached slots retain intent; attaching later consumes it. | Transfer a member A→B across hosts, including an ineligible member and repeated identical intent. Check versions at both hosts, inverse membership and signal counts separately. |
| UA details declaration | Validate both slots before writing. Batch the primary/secondary intent updates within the UA step and publish after both, before returning changed IDs. An earlier observable generic mutation step retains its own publication. | Transfer first summary, no-op reevaluation, invalid foreign slot pair. |
| Attach, clone, destroy | shadow.rs:202–214 appends the new root before installing the host's reciprocal link. Final attachment evidence can be published only after both links exist. During teardown retire evidence before entity reuse, updating surviving hosts after suppression ends. Clone starts without copied projection state. | Reject stale and foreign roots; compare named/manual after reattachment and confirm the clone acquires independent evidence. |
| Text, ordinary attributes, direct writes | U2 found existing bumps for tree/text and the normal attribute writers. Their version changes must leave a readable projection at the next observer even when membership is unchanged. U2 did not audit every world_mut call. | Change text after warming two roots; neither reader constructs a projection. Preserve existing layout-only behavior and live collection answers. |

**Audit limits.** The U2 audit is recorded in the architect handoff as audits/2026-12-03-version-counter.md. Its zero rev_version hits under dom/slot identify the manual/UA gap. Its iframe attribute inventory includes one production src write (lifecycle.rs:356) and one test-only write (:514, inside the test module starting at :456). Neither writes slot/name. The production lifecycle issue stays with #11-iframe-lifecycle-direct-attribute-writes. U2 did not prove coverage for every branch, component replacement or arbitrary raw mutation. Recheck projection-affecting writes at implementation and landing, including pseudo eligibility and attachment components.

**Redraw witness.** Warm the current frame of a connected document with two manual slots. Run only script assignment, without tree/attribute edits, animations, scrolling, caret, canvas or iframe changes. Record both host and document versions, the redraw decision at content/event_loop.rs:444, and the assigned child's new visible location after the tick. The audit's stale-frame scenario is a static hypothesis: measure base behavior and distinguish another dirty trigger from the version transition. Repeat with identical intent and with a cross-host transfer.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.12.4 | assign steps 1–5 | ordered intent, transfer, unchanged inputs | manual input writer and affected hosts | yes | yes |
| WHATWG DOM §4.2.2.3 | find a slot / find slottables | named, manual, detached, no match | shared forward and inverse evidence | yes | yes |
| WHATWG DOM §4.2.2.4 | assign slottables | changed and unchanged stored lists | live evidence publication and stored list boundary | yes | yes |
| WHATWG DOM §4.2.3 | insert/remove/move slot steps | old and new observable link phases | version and publication order | partial: slot phases | yes |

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

U2 has been incorporated. L3 checks the writer contract and Layout checks the reader boundary. Submit this memo for architect structural review and independent five-axis plan review before implementation. P-A0 remains held through the remaining P2 landings.
