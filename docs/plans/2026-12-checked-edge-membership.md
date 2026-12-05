# Shared ECS checked-edge membership for P2-D

Per-PR prerequisite of the landed [P2-D plan](2026-12-shadow-slot-downstream-integration.md), PM 1516. Base 94f9308f. The independent gate at 022b4225 continues to cover the P2-D behavior. Its cost probe found 1,152 physical edges for 32 ordinary declarations and 4,352 for 64. Re-reading each declaration currently repeats this work.

## §1. Edge matrix and ownership

| Observer | State and mutation | Required evidence |
|---|---|---|
| Ordinary inverse, cold and warm | Unchanged siblings, nested ancestors, empty parent | Read each sibling in order, reverse order and repeated order. Cold construction visits the sum of widths of distinct entered lists. A warm round inspects zero sibling edges. Parent hops may still scale with depth. |
| Ordered prefix and stop | Wrong parent, broken predecessor, repeated ID, early last, missing relation | Compare membership for every child and suffix decoy to the existing walk. An admitted child's bad outgoing edge preserves that child. A locally reciprocal pair beyond an earlier stop stays excluded. |
| Structural mutation, same call | Insert, detach, reorder, replace, cross-parent move, fragment insertion and failed admission | Warm both parents. Read before each edit, at observable removal/insertion phases and on return. Compare each intermediate result to a fresh walk. A rejection that leaves the graph intact preserves answers. |
| Teardown and reuse | Direct destroy, orphaned survivors, subtree rollback, shadow detach and deferred version propagation | Read in removal callbacks, while suppression is active and after unwinding. Reuse an index with a different generation. Require agreement with the walk and no old ID hit. |
| Slot or shadow routing | Manual assignment, clearing, suppressed fallback, generated pseudo, redirection, damaged attachment and owner/ancestor cycles | Preserve the current composed-parent answer and termination; warm ordinary evidence cannot grant a composed edge across a slot change. Compare first and repeated reads. |
| Fault injection and recovery | A checked prefix warmed before a raw edit, restored graph after the first stop | Edit through the component’s structural-write boundary, then test positive and negative answers immediately after corruption and repair. Include a foreign list whose broken links mention the edited node. |

## §2. Contract and implementation boundary

L1 owns the shared reader in elidex-ecs. Its reference implementation is walk_structural_children in dom/tree/navigation.rs. That walk verifies each incoming edge before admission. dom/shadow.rs applies redirection and filters internal roots. dom/slot/mod.rs substitutes assignment or fallback before returning a composed inverse. Keep these choices at those existing layers. The DOM handler on the downstream branch requests membership from ECS at read time. VM wrappers and CSS declarations own no topology evidence.

Implement a reusable membership index for the ordinary physical prefix, keyed by full child Entity, attached to the owning parent as an ECS component. Build it on demand in a reader with mutable DOM access by calling the existing verifier with owner equal to parent. Store its exact admitted IDs and first stop. Publish the completed index only after the walk returns. Shared-reference callers can consume a valid index or use the existing verifier without installing one. Keep the existing ordered enumeration and stop available. A membership query must avoid allocating or copying a child vector on a hit. Restrict this first fast path to ordinary parents and children, and use existing slot substitution, pseudo filtering and shadow redirect checks at the other branches. Keep ancestor cycle detection on the full flat-parent chain.

Use a DOM-wide physical-link revision for this first implementation. One edit can affect a malformed list whose recorded parent points elsewhere. Advancing one scalar covers such observers without discovering owners through untrusted backlinks. Each parent index records its build revision. A mismatch triggers lazy reconstruction only when that parent is queried. Despawn releases the component with its owner. Bound retained membership by the lists queried since their last rebuild; a read of an unrelated parent must never eagerly rebuild anything else. On revision wrap discard all installed evidence before reusing a stamp.

Advance this revision on changes to first/last, next/previous or parent, and on structural relation removal or entity destruction. Invalidation belongs at the primitive write boundary before any re-entrant observer can read the changed topology. It proceeds during deferred descendant-version propagation and teardown. A subscriber that rebuilds between phases sees a new revision again on the next structural write. Inclusive descendant versions also change on nonstructural edits and can be deferred. Keep them and existing slot-publication versions serving their existing consumers.

Before implementation, inventory every production writer of TreeRelation or entity lifetime, including direct replacement, removal, orphaning and destruction outside update_rel. Separate version-only writes to the same component. Route the structural writers through the common invalidation boundary. Audit tree/mutation.rs, tree/teardown.rs, shadow.rs, tree_clone.rs and initialization. Brand-new unlinked entities cannot occur in a live list with the same generation. Exercise existing damage helpers through an invalidating fixture edit; retain a fresh-walk control independent of the index. world_mut is documented for non-tree writes; any production structural write discovered there must be brought under the contract before enabling reuse. Ordinary style-component writes and property serialization do not advance the physical-link revision.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| DOM §1.1 | ordered parent and children | ordinary, move and detached tree | ECS prefix and inverse | partial | prepend, replace, remove and reinsert |
| CSS SHADOW 1 §4.1 | flattened element tree | host, slot, fallback and exclusion | preserve existing composed inverse on specialized paths | partial | attach and reassign |
| CSSOM §7.2 | getComputedStyle step 5 | membership changes while the live declaration survives | downstream CSSOM reader | partial | read, move, read again |

The specifications define public tree and style semantics. Prefix verification on inconsistent ECS links and revision publication are repository robustness contracts. Repository webref body lookups verified the corresponding sections. [DOM trees](https://dom.spec.whatwg.org/#concept-tree) · [CSS Shadow flattening](https://drafts.csswg.org/css-shadow-1/#flattening) · [CSSOM getComputedStyle](https://drafts.csswg.org/cssom-1/#dom-window-getcomputedstyle)

## §4. Acceptance and landing order

1. On the prerequisite branch, run the matrix through the shared ECS inverse. Compare every cached result to uncached verification before and after edits. Independently count actual sibling IDs inspected and index builds; a cached Vec followed by a linear contains scan fails the cost contract. Trace both valid and stopped prefixes. Measure cold and unchanged warm rounds at widths 32 and 64 at fixed depth, then at doubled depth to isolate parent hops. Check that a nonstructural style write leaves the warm count at zero.
2. Review this memo in an independent Codex session, then implement the shared reader and writer contract in its own PR. Run Stage 1–2 and the independent implementation gate. A writer that can escape invalidation or a changed consumer-visible stop blocks landing.
3. After that PR lands, integrate P2-D on top of it. Replay p2d-cssom-sibling-cost.patch with two rounds over the same retained declarations. Assert unchanged property strings, cold work linear in width and zero sibling rescans in the second round. Move an element out and back between reads and check eligibility at each step. Re-run the public assignment, suppressed fallback and parser-document controls from 022b4225. Request Stage 5 on the integrated head, then run CI and request merge approval.
