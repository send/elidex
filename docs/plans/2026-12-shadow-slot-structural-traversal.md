# P2-A — Checked structural children and shadow attachment

Per-PR plan against 20bb10fc. Parent plan: docs/plans/2026-10-shadow-slot-assignment.md §4 A. L1 owns the private ECS primitives and their tests. Slice B owns the first public definitive traversal, including its assignment branch.

## §1. Observable contract

At the private structural boundary, return an ordered prefix of verified visible child identities and either complete evidence or the first failing edge. Every definitive edge, including edges from future candidate sources, follows the umbrella’s single admission rule. Before forward enumeration or inverse lookup certifies an edge, the same proof must establish the requested owner, the effective enumeration parent and the candidate’s current membership in that branch. The requesting owner and the entity whose physical child list is being enumerated may differ: host H enumerates root R. Neither H nor R may certify itself as a child of H. A caller that has established an eligible fallback enumerates the slot's physical children under the same rules as an ordinary parent. Choosing between assignments and fallback requires B's live assignment evidence.

The base public vector cannot distinguish a complete empty list from a broken redirect or a truncated walk. The held ebc7910a prototype also admits a self-linked owner on the first step and trusts a live unrelated redirect. Reproduce those two failures at the private boundary. Preserve the public base behavior independently until B switches its callers.

## §2. Structural proof and ownership

Use crates/core/elidex-ecs/src/dom/tree/navigation.rs for the checked sibling walk and crates/core/elidex-ecs/src/dom/shadow.rs for the host/root edge. Keep outcomes and helper visibility inside the DOM module. Keep records ephemeral, so a mutation between calls cannot reuse a verified edge. Existing public capped lists, uncapped teardown and forgiving lookup retain their behavior. A private helper only reached by tests until B should have a narrowly scoped transitional annotation if required by lint.

* Shadow attachment: check both entity generations, distinct identities, the host's root pointer, the root component's host pointer and the root's physical parent. The base attaches a root with append_child. Verify actual attachment within the host's physical list, including predecessor/successor agreement and endpoint evidence; a forged parent field alone cannot establish reachability. Use the same physical-edge checks for hidden root entities as for visible children. The downward and upward private lookups validate the same pair. Reject the redirect before enumerating the purported root; a bad redirect yields an empty prefix, even if that other root has valid children. Distinguish absence of an attachment from a present invalid pointer.
* Snapshot first and last on the enumeration parent. Maintain an explicit prior physical sibling, a first-step flag and visited physical identities. Validate existence, parent, predecessor and endpoint consistency before admitting a candidate. Reject either protected identity and repeats before emission. Missing relations fail at the entity whose relation is missing. A physically present internal shadow root is checked and counted for ordering, then excluded from the returned vector. It cannot reset the first-step flag.
* A recorded last child with a successor is an inconsistent terminal edge; a null successor before the recorded last is an inconsistent end. Define the prefix at the boundary: a well-linked child reached through a valid incoming edge can remain in the prefix when its outgoing edge fails. A first candidate with no recorded tail, or one reached past the recorded tail, never enters the prefix. A complete empty list requires both endpoints absent. Check generation-aware identities, including on repeat detection. Running time is linear in inspected physical edges and temporary space linear in distinct visited entities; never restart the walk at the parent for each sibling.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS SHADOW 1 §4.1 | construct children of a shadow host | healthy redirected list, empty, malformed attachment | private attachment validator and child walk | partial: structural | yes: attach, move, destroy |
| CSS SHADOW 1 §4.1 | enumerate ordinary children or fallback content | ordinary parent, already-selected fallback, internal root excluded | private physical walk | partial: structural | yes: append, remove, reorder |
| WHATWG DOM §4.2.2.3 | find flattened slottables, fallback input | enumerate fallback candidates in tree order | private physical walk before downstream slottable filtering | partial: ordering only | yes: slot children |

Structural corruption outcomes are engine integrity contracts. This slice does not assign DOM API semantics to malformed component graphs.

## §4. Acceptance matrix

Build healthy cases with real attach/append/remove operations. Corrupt one relation at a time in ECS tests, retaining the other fields as positive controls. Use exact entity IDs, prefixes and failure categories; check both directions on attachment cases.

| Fixture | Expected private observation |
|---|---|
| P with children A,B,C; also an already-selected slot fallback with the same content | [A,B,C], complete. Two absent endpoints produce [], complete. |
| H with attached R containing A,B; open and closed root modes | H enumerates [A,B], complete; inverse attachment of R is H. The internal R itself is absent from ordinary visible children. |
| Closed host H with an empty attached R and a light child L under H | H enumerates [], complete. The inverse attachment of R is H. L witnesses an erroneous fallthrough to light children. |
| First visible child points back to a different parent, or first has a predecessor | [], inconsistent first edge at A. If B has the wrong predecessor or parent, [A] then stop at B; C is absent. |
| Missing relation at P, first A, or middle B | Respectively [], [], [A], missing relation identifying P, A or B. |
| P first points to P with forged backlink; redirected R first points to H or R | [], inconsistent first edge at the protected identity. Repeat with a verified A before the protected candidate: [A] only. |
| Selected fallback of slot S, with S as requester and physical parent. Forge S as its own first child with a matching parent backlink and a distinct recorded tail. | [], inconsistent first edge at S. |
| After A,B, successor points to A, recorded tail C | [A,B], repeated A; C absent. Include a cycle consisting only of filtered internal nodes so filtering cannot hide a repeat. |
| First absent but tail C; first A with absent tail; terminal A with declared tail B; declared tail A has successor B | Respectively [], [], [A], [A]; stop on the endpoint mismatch or forbidden successor, never complete. |
| Live root pointer references another host's attached root, a non-root, self, or a root with broken physical attachment | [], invalid redirect identifying the target. For each broken pair inverse lookup cannot certify H. Include an unrelated root with a child equal to requester H. |
| Healthy list wider than the public cap | Complete private order through the final sentinel; public capped children equal their historical physical-step prefix. Repeat with one internal root before the cut. |
| Destroy attached R normally, retaining light child L under H | Assert ShadowHost is absent on H. Private lookup reports absent attachment and public composed children returns [L]. |
| Reuse R’s index with a new generation, then restore the dead-generation handle in H’s ShadowHost | Assert the component is present, holds the old handle, and the replacement is a distinct generation. Public composed children returns [L]. Private traversal returns [] and stops at the stale redirect identifying the old R. |
| Malformed live redirect | Pin the base public vector from the unrelated live target and require rejection at the private boundary. |

A sibling-list corruption test must use a healthy common tail where the fault is earlier, to isolate the intended check. Exercise hidden-root followed by first visible child with a valid non-null physical predecessor. Include stale-pointer tests with a reused index and a different entity generation. Count actual steps for wide N and 2N lists, including excluded entries; repeat for redirect validation with the root late in the host list. One attachment walk plus one child walk may contribute to the result.

## §5. Gate and handoff

Run ECS tests for traversal, public shadow DOM behavior and destroy, then Stage 1–2 and the independent implementation gate. At review, inventory visibility and callers of the checked primitives, public children and composed children, shadow lookup in both directions and slot assignment readers. A introduces no public traversal, assignment storage, style writer or P-A0 caller. B repeats the protected-owner and unrelated-root cases on the public definitive entry. In B’s first public test, call S.assign(X,Y), then reparent X under a new ordinary parent P. Before style runs, require S’s definitive list to be [Y] complete, flat_tree_parent(Y) = S and flat_tree_parent(X) = P. B owns the assignment producer, the inverse lookup and this public test. P-A0 resumes at the dependency boundary in the umbrella.
