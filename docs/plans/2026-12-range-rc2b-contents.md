# RC-2b — Range contents after RC-1a and RC-1b

Delta to docs/plans/2026-11-range-contents-program.md §§1, 2, 4.3, 5.2b, 6 and Appendix A.
Base 5a93790f3 (#1502 and #1519 included), DOM lane, PM 4196/4197. One PR. Measurements
below are source inspections. The implementation PR supplies the red runs, counts and timings.

## §0. What changed at the base

- `range/mutation.rs:53–60,162–205` still has the immutable Range clone stub and a flat
  LiveRangeRef extract. Only Text gets copied, empty slices disappear (:106–113), and a
  doctype can move. No VM clone body exists. The original D6/D7/D9 controls still apply.
- RC-1a supplies a validated partition, ordered maximal roots and the collapse point.
  Its A4 assertions also encode the old fragment shape (§5). Preserve the removal set.
- RC-1b supplies the shared error mapper. `range/live.rs:617–627` repairs a read copy.
  A rejected call must not publish the repair. C0b is present. A6 has one applicable branch.
- RC-2a's event is now SubtreeCreated with CreationCause::Clone(scope).
  `node_methods/mod.rs` keeps the clone module private. Re-export just
  `clone_node_with_shadow_honor` inside the crate. No changes to the cloner or its consumers.

## §1. Engine and VM boundary

Replace both bodies with one function in `crates/dom/elidex-dom-api/src/range/contents.rs` (NEW).
Its inputs are a LiveRangeRef, mutable EcsDom and a mode (Clone or Extract). Expose the two
operations on LiveRangeRef. Remove the Range stub and the fragment arm of delete's splice.
Keep the existing successful extract result (fragment, ordered records). For both methods
carry a DomApiError and the earned record prefix on failure (§4), empty for every normal
refusal. Use one failure type (error, records) for this pair. RC-3 owns surround's late DOM errors.

Check callers with `git grep -nE '(clone_contents|extract_contents)\(' -- crates`.
Update direct Rust tests for the error field. In `vm/host/range_proto_mutation.rs:44–90`
keep receiver and registration checks, pass the mode through the selected engine method,
commit the returned records once on either path, wrap the fragment on success and map
the error through `dom_api_error_to_vm_error` on failure. No VM walk or upgrade pass.
Keep the existing reaction boundary and the umbrella E2 queue limitation. Remove the clone stub comments and its rejection test.

## §2. Coupled invariants

| Pair | Joint requirement | Discriminator |
|---|---|---|
| Partition × publication | Freeze both original cuts before changing either. Publish the outer collapse before any move. | A4, A5 and first event snapshot |
| Partition × identity | Each level owns a disjoint child interval. Partial ancestors are copies in both modes. | mirrored A4 and nested two-sided cut |
| Data × identity | Use UTF-16 code units and retain kind even for a zero-length partial copy. | Comment, CDATASection and lone half |
| Identity × dispatch | Each clone fires at its creation step. Moving an original never fires a clone event. | D-g′ and scope trace |
| Dispatch × order | Finish the first side before siblings and the last side. Transfer each completed subfragment as one batch. | MO trace and nested slots |
| Errors × publication | Check all copy domains and both endpoints before publication. Preserve completed records on structural failure. | second subtree PI and rejected move |
| Ownership × identity | All fragments in the start document. Copies take the canonical owner's rules. | T23 and template contents |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §5.6 Interface Range | extract steps 1–15 | collapsed, same data, partition, doctype, collapse | contents entry | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | extract steps 16–21 | first, contained, last, return | frame loop | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | clone the contents steps 1–17 | same cuts, deep copies, unchanged range | same loop | ✓ | yes |
| WHATWG DOM §4.4 Interface Node | clone a node steps 1–6 | shallow and subtree | existing canonical entry | ✗ (PI unsupported, §4) | yes |
| WHATWG DOM §4.10 Interface CharacterData | replace data | source splices | apply_replace_data | ✗ (existing primitive) | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | insert steps 4 and 7 | fragment transfer and named slots | apply_insertion | ✗ (existing primitive) | yes |
| WHATWG DOM §4.3 Mutation observers | notify mutation observers steps 4–7 | ordered signal set | existing delivery | ✗ (native scheduling deferred, §4) | yes |

Checked via webref body dom concept-range-extract, concept-range-clone, concept-node-insert,
signal-a-slot-change and notify-mutation-observers. In the current text, partial data cloning
is one step. Source replacement is extract 4.3, 16.3 or 19.3. Umbrella references to 16.4
and 19.4 denote that same operation. Step numbers below use the current text.

## §4. Execution decisions

### Resolve once

Extend `range/containment.rs:85–191` so the existing pass can retain the spans used to
build roots. Each span stores the partial source, the half-open indices into the flat
roots vector for its immediately contained children and an optional next partial index.
Record the interval around each extend, including the common list and empty intervals.
Use the start windows in reverse for descent, end windows in their existing order.
Each child frame uses its own original start node for the owner lookup.
A terminal element contributes its suffix or prefix, a terminal data node a saved slice.
Keep delete and stringification on the flat view. Never resolve a subrange again.

The explicit stack holds a level index, output fragment, phase (first, middle cursor,
last, return) and optional return wrapper. The common level can have both sides.
A start-side level has only a first partial and an end-side level only a last partial.
Freeze the lengths before mutation. A subrange collapsed at an element edge contributes
an empty fragment inside its wrapper. A partial data node at its edge still makes a copy.

### Order at every level

1. Read and resolve, perform the checks below, create the fragment with
   `create_document_fragment_with_owner` fed by `node_document_for_new_nodes` on the start
   node. Collapsed returns it empty. Same data uses the data operation below and returns.
2. For other extracts take `boundary_after_removal` and publish both endpoints in one
   checked registry edit before the first clone or move. Release the lock before dispatch.
   Local subranges are private values. Their collapse has no registered observer.
3. First data (extract 16, clone 12) uses the suffix. Otherwise shallow-clone the partial
   child, append it to this fragment, advance the caller phase and push the subrange
   with its own start-document fragment (extract 17.1–4, clone 13.1–4). On return append
   that fragment to the saved wrapper via `apply_insertion` (17.5 / 13.5).
4. For each middle root in order move the original (18) or deep-clone and append (14).
5. Last data (19 / 15) uses the prefix. Otherwise repeat step 3 with the last child's
   start at zero and the original end (20 / 16). Return the completed fragment.
6. Data operation: shallow canonical copy, set the copy's data to the saved DomString
   slice, append it, then only in Extract call `apply_replace_data` on the original with
   the saved old value. Same-container uses [from,to). The replace bridge adjusts live
   endpoints there. No later writeback. No scalar conversion or empty-slice filter.

Append through `apply_insertion` with no reference, retaining records in call order.
A move earns the source removal before its addition. A batch earns the subfragment
removal then the wrapper addition (`mutation/child_list.rs:107–123,162–214`).
The original subtree observer sees only source changes. Clone has no source records.
The live bridge sees each removal before reparenting. A moved descendant's endpoints
have already moved to its old parent. No registered endpoint starts in a new fragment.

### Why keep subfragments

Direct filling saves one creation and one batch insertion per wrapper. It cannot preserve
all observable orders. Take two nested clonable hosts with open roots, each with a default
slot, and start inside the inner host's Text, ending after the outer host. The outer copy
receives the inner host as a slottable. The inner copy receives the Text copy.
Direct filling assigns the outer slot first. Extract 17.2 places the inner copy in a
temporary fragment. Inner 17.5 assigns its Text before outer 17.5 assigns the inner host.
Clone 13 has the same order. DOM §4.2.3 insert 7.4, §4.2.2.5 signal a slot change 1–2
and §4.3 notify 4–7 preserve that distinction. Listeners can be added to the returned
slots before the checkpoint. Native scheduling is deferred under
`#11-slotchange-signal-scheduling`. Test the two insertion targets in dispatch order now.
Use one batch per completed level. This preserves grouped records and costs one call
even when the level contains many siblings.

### Failure boundaries

Run the first three checks before creating output or dispatching events. The fourth
check accompanies publication after creating the empty result.

- Missing registration or failed resolve → InvalidStateError. Keep the invalid interval
  allocation test. For both modes check both PI endpoints before the collapsed return.
  ProcessingInstruction copying is **not yet supported** (NotSupportedError,
  `#11-processing-instruction-clone`). This is local policy. Script cannot create a PI.
- For non-collapsed intervals reject a doctype in a contained interval with
  HierarchyRequestError (step 11). Validate terminal payloads with `get_char_data`,
  kind and slice bounds. Missing kind or inconsistent payload → InvalidStateError.
- Check each planned clone domain with an iterative worklist of (node, deep).
  Always check the root. Follow light children and template content children only
  when deep. Follow children of clonable shadow roots even for shallow hosts. Descendant jobs are deep.
  Use exposed children, inspect the shadow flag and follow template ownership separately.
  Reject PI anywhere in that set before the first copy, including inside the second
  fully contained subtree. Extract moves a fully contained PI unchanged. Skip its
  subtree scan unless cloning. A nonclonable shadow's contents are outside the check.
  The public cloneNode handler refuses PI (`node_methods/clone.rs:128`) but the
  low-level cloner copies kinds. Do not infer support from a successful allocation.
- Check registration again at the publication point using a fallible registry lookup
  instead of the silent missing-entry branch at `range/live.rs:628–643`. A missing
  entry here leaves the tree and records unchanged and the empty fragment detached. No lock spans a DOM callback.
  JS cannot unregister during synchronous execution. If a native subscriber removes
  the entry after publication, finish the frozen work without recreating it. Subsequent
  calls fail lookup. Test with an unregistering subscriber.

For valid trees a fresh destination cannot be under a source child, the copied or moved
roots exist, shadow roots are excluded, and no JS runs between steps. The canonical
entry's outer None requires a missing or kindless root (`tree_clone.rs:118,163`).
Its internal skips on malformed descendant links or refused shadow attachment
(`node_methods/clone.rs:287–315,433–456`) have no returned error. This PR retains
cloneNode's existing behavior there. Verify valid shadow and template output explicitly.

A stale edge after dispatch, corrupt gap, failed adoption or subscriber invalidation
cannot all be predicted. Check the boolean from `apply_insertion` **after** accumulating
its records. A refused source can remain in place, or already be detached after removal.
A fragment can retain an untransferred suffix or have detached children and a linked
prefix. On false, unexpected None from the cloner or data replacement, stop with
InvalidStateError and commit earned records. Earlier moves, adjustments, queued events
and detached output remain. No fragment is returned and no rollback is attempted.
Inject rejection after a source removal and verify that removal is delivered once.
An empty fragment transfer is a successful no-op. Do not infer failure from record count.

## §5. Tests and changes to earlier controls

A4 at `range/tests_contents.rs:150–205` uses p and s as variable names. In the mirror
p is a span and s is a paragraph. Prime denotes a fresh shallow wrapper.

| Case | 17.1–2 | 17.3–4 | 17.5 | 20.1–2 | 20.3–4 | 20.5 |
|---|---|---|---|---|---|---|
| A4 from (ab,1) to (s,1) | append p′ | (ab,1) to (p,1) copies b | p′ holds Text b | append s′ | (s,0) to (s,1) moves original b element | s′ holds b(X) |
| Mirror from (s,1) to (ab,1) | append s′ | (s,1) to (s,2) moves original i | s′ holds i(Y) | append p′ | (p,0) to (ab,1) copies a | p′ holds Text a |

There is no middle child. Check both wrapper kinds, child identity, residual source and
text bX / Ya. Keep delete assertions and A5 collapse unchanged. Strengthen
`range/tests.rs:402` to expect Text "lo" then span′ containing " Wo".
Keep H8 and W7a. Update error assertions in tests_contents, live_tests and tests_position.

Use new sibling test modules for the engine and VM cases. Keep existing test modules
below 1,000 lines. Replace `tests_range_stubs_validation.rs:22` and extend
`tests_insertion_adoption.rs:302` T23 to check fragment and both children in the
DOMParser document for clone and extract. Pin both bound-document results too.
Re-run Appendix A. One owner-aware fragment site for all levels, no ownerless
constructors or special Text allocation. Report the inventory to Layout.

Run D6 nested and mirrored shapes, D7 same and cross Comment, D9 document with
doctype red on the base via extract. Check the actual exception, source, record list,
version and selectionchange. Replace the VM stub control with behavior tests.
Check unchanged clone input and other live ranges after extract. Cover shallow shadow
hosts, deep template copies, no template CE upgrade, ordered sibling upgrades,
moved CE identity and dirty form controls in all three §5.2b positions. Assert no
ClonedFrom marker remains with dispatch installed. Check nested slot insertion order.
Exercise unpaired UTF-16, same and partial CDATASection, and zero-length cuts.
Run the PI fixtures in Rust. Test the retained failure prefix and missing registration.

| Mutant applied alone at green head | Test that must fail | Observation |
|---|---|---|
| Delay clone upgrades until engine return (D-g′) | partial_upgrade_before_disconnect | constructor before moved CE disconnect, no observed attributes |
| Swap SelfOnly and Subtree | contents_creation_scopes | exact ordered event roots and scopes including data and deep child |
| Drop empty partial slice | empty_edge_keeps_data_node | empty node present on each side, collapsed control empty |
| Execute last side first | contents_source_order | bc replacement, i then e removals, f replacement |
| Copy Comment as Text | comment_slice_keeps_kind | nodeType 8 and exact units |
| Publish collapse after moves | collapse_at_first_event | both endpoints already (p,2) at first wrapper event in §5.2b |

## §6. Work bounds and landing checks

Let H count endpoint ancestor paths, W count exposed child entries in partition lists,
C count nodes in the planned copy domains including shadow and template contents.
Count a data copy as one node. Count each endpoint path including the common suffix.
Count string work separately by code units. The common ancestor pass and path capture
each visit each path once (`range/containment.rs:54–73,140–161`). Each list has at most
two boundary searches and one interval copy. Each level pushes and pops once. Each
middle root belongs to one interval. Shallow checks exclude the light children handled
by lower frames. Deep copy domains are disjoint. Each wrapper adds one clone, one
append, one fragment creation and one transfer. Each data cut adds at most one clone,
copy edit, append and source edit. Each middle root costs at most one clone and append.
This bounds Range work and primitive calls by O(H + W + C + 1). Count returned batch
entries too. Each direct output child crosses at most one temporary fragment boundary
as a root, even though an ancestor may later move with it.

In a test build count actual path hops, list entries enumerated/searched/copied,
domain visits, frame pushes/pops and calls at the primitive boundaries. Require one
resolve, at most 4H + 4 hops, 6W + 4 list visits, C domain visits, 2H + 2 push/pop
operations and 12(H + W + C + 1) primitive calls. Derive bounds from fixture dimensions
independently. Vary depth and width separately (8, 32, 128), both modes and both sides,
including a sibling per level. Count calls outside the primitives, without timing assertions.

Existing internal costs are excluded (PM 4197). No Range-specific bypass.

- Width: previous-sibling indexing, `tree/navigation.rs:212`, DOM `#11-mutation-index-linear-sibling-walk`.
- Depth: connection checks, `tree/walkers.rs:233`, DOM `#11-insert-connectedness-walked-per-consumer`.
- Depth: version propagation and source verification, `dom/mod.rs:752` and
  `tree/admission.rs:136`, are current design costs. No new slot. Detached destinations
  still pay for ancestor versions. The hierarchy fast path at `tree/walkers.rs:376`
  only skips the owned-edge search for ordinary detached leaves. Whole calls can be quadratic.

After implementation run one comparison in the same optimized build with dispatch enabled.
Use fresh identical trees, exclude setup, record elapsed times and ratios in the PR.
Use a depth-30 chain with 200 children at the leaf and a depth-1,000 chain with one
right sibling per level. Cut from inside the first leaf Text to the root's end.
Compare cloneContents with cloneNode(true) on the root and extractContents with
deleteContents on the same interval. Report the cause to PM before landing if either
ordinary ratio exceeds 3. Keep this measurement separate from the operation-count tests.

## §7. Exit

Budget 350–400 added production lines including the checked edit and failure path.
Revisit with PM before exceeding 400 or changing cloner, form or CE delivery.
Run both feature configurations, lint, docs and umbrella §6 hygiene. Record each mutant
and test result. Close `#11-range-extract-partial-ancestor-clone`, `#11-range-comment-extract-clone`
and `#11-range-contents-doctype-check`. Close only the clone facet of `#11-range-full-impl`.
RC-3 and RC-4 retain surround and contextual fragment respectively.
