# DOM walkers over ECS links — serializer (per-PR plan)

## §0. Scope

Base `5ced3ae48` (PR-H on PR-X). First serializer slice of
`#11-dom-walkers-iterative-over-ecs-links`. The unit here is the existing
HTML fragment serialization algorithm and its XMLSerializer caller.
Remove both recursive edges in that algorithm together. Other walkers,
parser recursion, tree mutation and VM stack reserves stay with their
respective owners. This does not close the walker program.

## §1. Evidence and boundary

At the base, `crates/dom/elidex-dom-api/src/element/markup.rs` calls
`serialize_node` at lines 277, 342, 458, 551 and 559. Lines 551 and 559
re-enter it directly. Lines 546 → 418 → 458 re-enter it through
`emit_own_shadow_root_if_needed` and `emit_shadow_root_template`.
Replacing only one path still consumes native stack per level.

The child loops at 341, 457, 550 and 558 use `children_iter`.
`crates/core/elidex-ecs/src/dom/tree/navigation.rs:467` initializes
`remaining` to `MAX_ANCESTOR_DEPTH` (10,000 at dom/mod.rs:66).
The iterator spends a step even on a hidden shadow root (dom/mod.rs:889).
HTML §13.3 step 5 visits every child. Removing that width cutoff is the
intended output change. Within the old complete range compare UTF-16
units exactly. Keep the signatures and the API layer unchanged.

## §2. Coupled invariants

- A. Control space is proportional to open depth on the heap. Native stack
  depth and the number of saved continuations per level are constant.
- B. Each exposed child is visited once in sibling order. A selected
  shadow template precedes light content. Redirected content resumes
  at the original host's continuation.
- C. The entry determines wrappers, options and escaping family. The
  immediate serialization parent determines literal HTML text.
- A × B. Keep one pending sibling cursor per open child list. No reversed
  child vectors, ancestor rescans, recursive helpers or depth sentinel.
- A × C. Each cursor carries one literal-text bit. One immutable Walk
  and one UTF-16 output buffer serve the whole operation.
- B × C. Shadow children start with false. A nested element recomputes
  the bit. The saved light and sibling cursors retain their own bits.
  Synthetic templates and ordinary end tags have separate actions.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.5.4 getHTML | getHTML | element or shadow root, explicit or serializable | serialize_inner_html_with_options | ✓ | yes |
| WHATWG HTML §8.5.5 The innerHTML property | getter | children only, default options | serialize_inner_html | ✓ | yes |
| WHATWG HTML §8.5.6 The outerHTML property | getter | element itself | serialize_outer_html | ✓ | yes |
| WHATWG HTML §8.5.9 The XMLSerializer interface | serializeToString | Document or DocumentFragment children, otherwise node | serialize_node_to_string | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | 1–2 | void return or initialize output | children entry | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | 3 | template contents or ordinary children | serialization_children_root | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | 4.1–4.2 | absent, unselected, selected once even if both options match | shadow_root_should_emit | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | 4.2 | template start, shadow children, template end | shadow scheduling | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | 5 | first, subsequent and exhausted child | sibling cursor | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | 5 Element | name, synthetic is, attributes, void stop or contents and end | node action | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | 5 Text | literal or escaped HTML, XML caller uses XML data | push_text_data | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | 5 Comment and DocumentType | data and name | leaf action | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | 5 ProcessingInstruction | retain existing component fallback | node action | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | 6 | first entry through final continuation | output conversion | ✓ | yes |

**Breadth**: K=1 spec, M=14 entries (verified 2026-12-28).
**Split decision**: single serializer PR. Every entry reaches the same
control loop. Full enumeration describes the dispatch branches touched,
not complete XML syntax or new node support.

### §3.1 User-input touch audit

The VM calls in `crates/script/elidex-js/src/vm/host/dom_inner_html.rs`
(lines 116, 317, 339) and `crates/script/elidex-js/src/vm/host/dom_parser.rs:383`
accept script-built trees. Root selection and option conversion stay
there. No native, opcode, callback or borrow across a script boundary
is added. Wide suffixes newly reached use the same name checks, attribute
order, synthetic is handling and escaping as every earlier node.
Output size remains input-dependent. No second copy of each subtree.

## §4. One loop in the DOM API

Change `crates/dom/elidex-dom-api/src/element/markup.rs`. Both existing
private wrappers seed a single driver with a node or a contents action.
Use a private flat vector of actions carrying entity IDs and flags only.
No action owns another action. Pop in a loop. Schedule in reverse output
order. Helpers may append units or return actions but never invoke the
driver or dispatch the next node.

1. Outer starts with one node, literal false, no sibling. Inner starts
   with contents and no end tag. Preserve the XML entry's match at
   lines 204–215. Keep the void test for the inner entry before any output.
2. Node retains the current probe priority (TextContent, CommentData,
   DocTypeData, TagType, fallback). Each data case writes and finishes.
   Do not infer a new processing-instruction representation. For a tag,
   emit the existing start tag including the attribute loop. If void,
   stop this action only. Otherwise push end-element, then contents.
   Fallback schedules only exposed children, literal false.
3. Contents saves the light cursor first, using
   `serialization_children_root` for the list and `text_children_literal`
   on the element. Empty light lists still allow shadow output. Reuse
   `get_shadow_root`, the component probe and `shadow_root_should_emit`
   once on the host. On selection write the synthetic start immediately,
   push end-template, then the shadow child cursor with literal false.
   Do not visit the internal root as a light child. A ShadowRoot passed
   as the entry has its own children and no synthetic wrapper of its own.
4. A nonempty cursor holds the next exposed entity and literal bit.
   Start with `first_exposed_child`, advance with `next_exposed_sibling`
   (navigation.rs:154 and 307). Push the successor if present before
   pushing the current node. An outer node never inherits a cursor for
   its own siblings. Template content fragments and shadow roots need
   no parent climb. Neither their host links nor a slot's assigned nodes
   participate in sibling advancement.
5. End-element reads TagType again by entity under the same immutable
   DOM borrow. Emit the closing name without cloning it. End-template
   writes the fixed close. Release every component borrow within its
   action. Empty stack returns the one buffer as a DomString.

Termination relies on the existing well-formed ECS tree contract:
finite sibling chains, a single internal shadow link per host and no
host-including cycle. Template attachment records the reverse host in
`crates/core/elidex-ecs/src/dom/template_owner.rs:39`. The admission test
`template_link_rejects_host_including_cycle_before_adoption` exercises
that edge. No topology writes or reentrancy occur during serialization.
Invalid links fabricated by structural fault fixtures are outside this
contract. Do not use a fixed counter to approximate valid topology.
Each cursor advances once per edge. Traversal work is linear in visited
nodes plus existing output and attribute ordering costs. Auxiliary
control space excludes the result and the current start tag's attribute
scratch. Neither wide lists nor finished subtrees accumulate there.

## §5. Compatibility

Keep PR-H's HTML namespace, void and text predicates, including the
noscript decision in `#11-scripting-disabled-predicate-no-document`.
Keep shadow attribute order and the registry boundary in
`#11-shadow-scoped-custom-element-registry`. Leave PR-X's XML escaping
and `#11-domparser-xml-real-parsing` boundary intact. No new ECS
component, iterator API, dependency, parser path or VM special case.
Remove stale recursion comments and all old child-dispatch loops and
shadow recursion. No recursive reference implementation in tests.

## §6. Tests and falsification

Put a dedicated test module beside tests_markup in the element module.
Use ECS fixtures and exact independently constructed UTF-16 expectations.

- Deep ordinary chain, nested template contents, and nested selected
  shadows with distinct light tails. Build and serialize inside a 256 KiB
  Rust thread (EcsDom stays on that thread). Use at least 1,024 levels
  for each chain. Assert each insertion. Include a leaf and check every
  close. Execute all public entries on the ordinary and template chains.
  Only getHTML with selection descends through internal shadow links.
  Check the other entries stop at the light tree. Include mixed nesting
  and a following sibling outside the host. A native stack overflow
  aborts the test process, so exercise any old recursive control only
  in a separate test process, never as an in-process expected panic.
- Use the batch pattern in
  `crates/dom/elidex-dom-api/src/range/tests_position.rs:248`.
  At 9,999, 10,000 and 10,001 exposed children assert the entire output
  including a distinct final child with and without a shadow root.
  Include wide template contents and selected shadow contents. An old
  capped iterator must lose the suffix. Verify bounded pending actions
  at fixed depth with a test-only peak count from the same loop.
- Small cases cover empty roots, outer sibling exclusion, script text
  followed by ordinary text, foreign names, void followed by nonvoid,
  surrogate units, comments, doctype, Document and fragment, synthetic
  is, template light decoys, open and closed shadow selection by each
  option and by both. Compare existing PR-X and PR-H expectations.
- Mutate successor order, omit each close, swap light and shadow, lose
  the template redirect, leak a literal bit, omit a selected empty
  template, and restore the width cutoff. Require a failing assertion
  for each. Check both recursion edges are gone by inspecting the call
  graph, including helpers, alongside the small-stack tests.

## §7. Landing

After independent plan review, implement on PR-H. Recheck the delta
against its landed tree. Run all-feature and default-off tests for the
DOM API and JS VM, both Clippy configurations, docs, formatting, ECS
ratchet and trip-wires. Preserve the project CI gate. Report the
serializer slice only. No change to the VM reserve or claim about
unrelated walkers follows from these tests.
