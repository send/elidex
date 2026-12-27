# RC-1b — the engine→host error contract for Range, StaticRange and Selection (E3), with the null-parent step in the engine (per-PR plan-memo)

Slice **RC-1b** of the Range contents program (umbrella `docs/plans/2026-11-range-contents-program.md`, landed by #583
`12ea5dce`; "the umbrella"; cited by section and item, not by line). The umbrella's slice RC-1 is two slices since
its erratum of 2026-12-03 (PM 1374): RC-1a, containment and the live-range reference, planned in
`docs/plans/2026-12-range-rc1a-containment-live-range-ref.md` ("the RC-1a memo"), and **RC-1b**, this memo. Base for
the measurements: `origin/main` `1855906e` (2026-12-02); every code fact below was measured there unless marked, and
line numbers move while the commands do not. RC-1b's code lands **after RC-1a** (PM 1374), so its code PR re-measures
every cited line at its own base. PR #838 (branch `dom-range-comment-cites`, head `0ddc3d2d`, comments only) is
treated as landed. Owner lane: **L3 DOM/form** (PM 1374). Implementer after ratify: DOM-Codex (PM 1356 / 1358),
design lead L3.

**Names.** "RC-1" without a letter is the umbrella's unsplit slice: its rows and the records written before the
split. "Part B" is the name Rev 1 and Rev 2 of the RC-1a memo's file gave to what is now RC-1b.

**What binds this memo.** The umbrella's §1 row for RC-1b (as its erratum of 2026-12-03 writes it), §2 invariant E3
with E1 and the pairs X × E, the E3 items of §5.1 (scope / files / DoD; §5.1 is written for the unsplit RC-1), §0.4
row D16 (out of the program, R61-1), §6's citation rule, §8's row for `#11-selection-error-fold`. Three later
records bind it and are implemented as decided: the architect ruling
`2026-12-02-range-rc1-order-split-null-parent` r3, adopted in full by **PM 1374** — its Q-2 (the split, with two
conditions) and its Q-3 (= A: the null-parent step moves into the engine in RC-1b); **PM 1374**'s own text, which
fixes RC-1b's owner (L3), its scope (Rev 2's §4.5 and §9 Part B, here §4.1 and §9) and what it removes (the
host-side Range decisions that remain, and the old mappers; §1); and the tree-model umbrella
(`docs/plans/2026-11-tree-model-shadow-root-is-a-root-umbrella.md`, #648) as its erratum of 2026-12-03 rewrites the
`tr` row and §7.2 (both orders of RC-1b and `tr`).

**Rev 1** (2026-12-03) — first revision as a memo of its own. It is seeded from Part B of
`docs/plans/2026-12-range-rc1-containment-live-range-ref.md` Rev 2 (that file is now the RC-1a memo): premises
P13-P15, P17 and P18, §0.3 items 4, 6, 7, 8, decisions D-7 and D-8, axes E / O / U and their pairs, three rows of
§3, §4.5, two rows of §5, the Part B cells, mutant M9, the Part B closures and edges, §9 items 11-15. Numbers that
other records cite (P13…, D-7, D-8, M9) are kept. Added here, none of it a new decision: the removal list PM 1374
asks for (§1); the base and interim statement (D-B1); the two orders against `tr` written out (§4.2); the Selection
and Web IDL rows of §3; three mutants that follow from cells Part B already had (§7, M-B2 to M-B4); the
`dom_selection_*.rs` populations (§5). One count is corrected: Rev 2 wrote "the five variants" of `SelectionError`;
at `1855906e` there are four (§0.2 P28). No build was run for this revision; facts added here were read at
`1855906e` in the worktree of branch `range-rc1-plan` (`git diff --stat 1855906e HEAD -- crates` is empty there).

## §0. Frame, premises, decisions

### §0.1 Frame

RC-1b is the umbrella's E3, completed: every DOMException that the VM host decides today for a Range, a StaticRange
constructor or a Selection method is decided by the engine method that runs the spec step, is returned as
`DomApiError`, and is mapped by the one mapper, `dom_api_error_to_vm_error`. Two engine error enums
(`RangePointError`, `SelectionError`) and their two host mappers are deleted. One of the moved steps is the
null-parent step of `setStartBefore` and its siblings and of *select* (`require_attached_node`); with it in the
engine, no Range decision is left in `vm/host/`.

RC-1a landed the mechanism for two errors whose kinds existed (insertNode's `HierarchyRequestError`, extract's
refusal). From RC-1a's landing until RC-1b's, the engine decides those two and the host decides all the others: two
forms side by side. **RC-1a's completion is not E3's completion; RC-1b's is** (ruling r3 Q-2, condition 2). §1 lists
exactly what is left for RC-1b to remove.

### §0.2 Premises re-measured at `1855906e`

Verdicts as in the RC-1a memo's §0.2 (which holds the other premises of the umbrella's RC-1): **SAME**,
**LINES-SHIFTED** (the fact holds; the cite moved), **CHANGED** (the fact differs; the commit or record is named).
The numbers P13-P18 are those of that table.

| # | Umbrella premise (where) | Now, at `1855906e` | Verdict |
|---|---|---|---|
| P1 | DOM §5.5 = Interface Range (§3, §0.2, throughout) | `webref heading dom 5.6` = Interface Range; `5.5` = Interface StaticRange. Every "§5.5 Range" cite of the umbrella is one section stale, and its "§5.4 StaticRange" likewise | **CHANGED** (spec renumber) |
| P13 | `RangePointError` (`range/boundary.rs:12-19`) mapped in `vm/host/range_proto.rs:820-840` | enum `boundary.rs:12-19` (three variants: `WrongDocument`, `InvalidNodeType`, `IndexSize`); mapper `point_error_to_vm` `range_proto.rs:824-853` | LINES-SHIFTED |
| P14 | Host-decided Range DOMExceptions in `range_proto.rs`: `reject_doctype` `:788-811`, `validate_boundary_node_and_offset` `:488-513`, `require_attached_node` `:519-539`, compareBoundaryPoints `:676-733`; the `dom_exc_` grep has 9 hits (§2 E3, §5.1 DoD) | `:801-822`, `:502-527`, `:533-553`, `:690-746`; the grep has 9 hits: `:317`, `:519`, `:545`, `:714`, `:738`, `:814`, `:832`, `:839`, `:846` | LINES-SHIFTED |
| P15 | compareBoundaryPoints: the engine's `how` arms (`range/boundary.rs`) are as the spec's step 4 | at `27b50dfe` the START_TO_END / END_TO_START arms were swapped; fixed at `boundary.rs:264-281` | **CHANGED** by #836 `ab43d57e` (slot `#11-range-compare-boundary-points-mixed-modes-swapped` closed). RC-1b folds the `how` and root checks onto the fixed arms; the `_ => return 0` arm (`:282`) becomes the NotSupportedError's home |
| P17 | StaticRange step 1: `reject_invalid_container` `static_range_proto.rs:266-290`, throw at `:284`, comment "forward-stub" (§6 row) | `:261-276`, throw at `:271`; the comment already names the D16 facet (`:264-268`) | **CHANGED** (the §6 row's rewrite is done; the function still goes with RC-1b) |
| P18 | `DomApiErrorKind` lacks `WrongDocumentError` / `InvalidNodeTypeError` (`types.rs:195-219`); `dom_api_error_to_vm_error` is a private `fn` (`dom_bridge.rs:390-429`), unmapped kinds → `VmError::internal` | `crates/script/elidex-script-session/src/types.rs:197-220` (ten variants, neither present: `git grep -c -E 'WrongDocumentError\|InvalidNodeTypeError'` on the file → 0; control, `InvalidStateError` on the same file → hits); `dom_bridge.rs:387-427`, private, `_ => VmError::internal` at `:425`. RC-1a makes the mapper `pub(super)`; RC-1b finds it so | LINES-SHIFTED |
| P28 (new) | `SelectionError` (`selection.rs:119-133`, **five** variants) with its host mapper `map_selection_error` (`dom_selection_proto.rs:304-335`) (§8 row) | enum `selection.rs:134-143`, **four** variants (`InvalidNodeType`, `IndexSize`, `InvalidState`, `OutOfRange`); mapper `dom_selection_proto.rs:307-333`, four arms (`:313`, `:317`, `:321`, `:325`); `OutOfRange` and `IndexSize` both map to IndexSizeError | **CHANGED** (the variant count; the commit was not traced) |
| P29 (new) | the umbrella counts 18 production `SelectionError::` lines in `selection.rs` (§8 row, at `27b50dfe`) | 17 (`git grep -n 'SelectionError::' -- crates/dom/elidex-dom-api/src/selection.rs`) | **CHANGED** (tsel / tq edited the file) |

The umbrella's E3 DoD grep, re-run (`git grep -n 'dom_exc_' -- <file>` under `crates/script/elidex-js/src/vm/host/`):
`range_proto.rs` 9, `range_proto_mutation.rs` 4, `static_range_proto.rs` 1 (umbrella: 9 / 5 / 1). The 4 is RC-1a's
(after RC-1a: the three stub NotSupportedErrors). Not in the umbrella's grep, and RC-1b's because of D-7:
`dom_selection_proto.rs` 6 (`:314`, `:318`, `:322`, `:326` the mapper's arms; `:364`, `:396` the unbound-host
InvalidStateError), `dom_selection_mutation.rs` 2 (`:76`, `:135`, both the unbound-host InvalidStateError).

### §0.3 Premise errors and superseded statements

Numbered as in the RC-1a memo's §0.3, where items 1-3, 5 and 9 stay.

4. **"The StaticRange constructor's comment is a forward stub" (umbrella §6 row).** Already re-pointed at `1855906e`
   (P17).
6. **Umbrella §2 E3 "RC-1 edits that file anyway (the `RangePointError` mapper), so the fold is one PR".** The only
   reason the unsplit RC-1 edited `range_proto.rs` was the fold itself (`Range::to_string` keeps its signature, so
   the toString native is untouched), so the sentence was circular as a reason for one PR. With the split, it is
   moot: `range_proto.rs` is RC-1b's file and not RC-1a's.
7. **Two ratified texts named different owners for one step.** Umbrella §2 E3 folds `require_attached_node` (the
   null-parent step of `setStartBefore` and its siblings, and of *select*) into the engine in RC-1. The tree-model
   umbrella's `tr` row said that step "stays where it is today, in the VM host … Its move into dom-api … belongs to
   R-NAT's host chapter and `#11-dom-api-handlers-unreachable-from-production`". Decided by ruling r3 Q-3 = A (D-8);
   the `tr` row is rewritten by the tree-model umbrella's erratum of 2026-12-03.
8. **A slot the umbrella did not know.** `#11-selection-api-algorithm-conformance` (registered 2026-11-22, PM 939)
   facet (f): DOM *set the start or end* steps 1-2 are "checked in three places across two crates"; its trigger is "a
   PR touching `range/boundary.rs` or `range_proto.rs`'s boundary natives". RC-1b is that PR (D-7).
10. **(new) "Five variants".** P28: the umbrella's §8 row and Rev 2's §4.5 both say `SelectionError` has five
    variants. It has four. The fold's mapping (§4.1) is written for the four.

### §0.4 Decisions (this PR)

Basis rungs are CLAUDE.md's 根拠の順位: (1) spec, (2) the design principles, (3) measured evidence. A **ratified
record** (the umbrella, a PM ruling) is not a rung: this memo follows it and does not re-decide it.

- **D-B1 (base and interim; ratified record: ruling r3 Q-2 condition 2, PM 1374).** RC-1b's code PR is based on a
  main that contains RC-1a. What it relies on from RC-1a: `dom_api_error_to_vm_error` is `pub(super)`;
  `range_proto_mutation.rs` holds no host-decided exception but the three stubs; `SelectionState::delete_from_document`
  already calls the handle. RC-1b's DoD is the end of the interim: after it, the greps of §9 find no host-side
  decision and no second error type. RC-1b does not land in pieces (one method folded and the next left would be the
  same interim again, inside one slice).
- **D-5 (pointer; decided in the RC-1a memo).** No records-plus-error carrier is added here either: every error RC-1b
  moves is raised before any mutation (the setters and comparisons mutate no tree), so `Result<_, DomApiError>` is
  the whole contract. The carrier arrives with its first consumer, surroundContents (RC-3), which is why the program
  has the edge {RC-2b, RC-1b} → RC-3 (§8).
- **D-7 (RC-1b folds `SelectionError` too, and closes facet (f); rung 2).** Once *set the start or end* runs its
  steps 1-2 itself and returns `Result<(), DomApiError>` (one home, facet (f)'s stated direction), its ten Selection
  call sites (`selection.rs:369-536`) must carry that error, and `setBaseAndExtent()`'s DocumentType throw is exactly
  the inner step 1 (facet (f)'s own text). Converting `DomApiError` into `SelectionError` there would be a third
  mapping. So the umbrella's condition for folding `SelectionError` in RC-1 ("if its diff already touches those
  methods") holds, and RC-1b folds it: one engine error type, one host mapper. Lens: *One issue, one way* selects the
  fold; *Layering mandate* selects it (`map_selection_error` decides nothing after it); no principle selects keeping
  a second mapper. Facets (a)-(e) of `#11-selection-api-algorithm-conformance` are behaviour changes of the Selection
  API and are not taken (§8); in particular `removeRange()` with a foreign range keeps today's InvalidStateError
  (the mapper's own comment names the spec's NotFoundError as that slot's defect), so the fold changes no exception
  name.
- **D-8 (the null-parent step moves to the engine in RC-1b; ratified record: ruling r3 Q-3 = A, PM 1374; two
  precedents, as put to the architect).**
  - *Umbrella §2 E3* (ratified PM 215-249, landed #583): `require_attached_node` "is a step of a DOM §5.5 algorithm,
    so it belongs to the engine method" (§5.5 there is today's §5.6, P1). Keeps: one home per spec step. Overturns:
    nothing in the tree-model program but the location `tr` expected.
  - *Tree-model umbrella §5 `tr`* (ratified PM 848, #648), as it read before its erratum: the step "stays where it
    is today, in the VM host (`range_proto.rs:529`): `tr` changes the relation that line reads and does not move the
    step"; the move "belongs to R-NAT's host chapter and `#11-dom-api-handlers-unreachable-from-production`". Keeps:
    `tr`'s scope small. Overturns, if followed: E3's fold of that one function, leaving one host-decided Range
    DOMException.
  - Ruling: A. *Layering mandate*: `vm/host/` is marshalling only. *One issue, one way*: the other host decisions
    move in the same PR, and leaving one is a strangler. The reason the `tr` row gave for sending the move to R-NAT
    (the dom-api handler registry is not reachable from production) does not apply: the step's destination is not a
    registry handler but the `Range` methods the VM natives already call directly.
  - Order against `tr`: either (§4.2). R-NAT's host chapter keeps the dispatch path only.

## §1. Shape and verdict

**Edge-dense**: four axes intersect (§2: the error contract, error precedence against WebIDL conversion and the
Selection API's own order, the unbound VM, layering), and a fifth is shared with the tree-model program (which
parent relation the null-parent step reads). A terminal unit under the approved umbrella once this plan passes
`/elidex-plan-review` (CLAUDE.md "Edge-dense work", base case).

**Owner, scope, removal list (fixed with the split: PM 1374; ruling r3 Q-2 condition 2).** Owner: L3. Scope: the
table of §4.1 and the DoD of §9. What RC-1b removes is every host-side decision in the list below; the list is the
population of §5's first two rows, and it is closed (a `dom_exc_` line of these files that is not in it stays and is
named in the right column).

| # | Host-side decision at `1855906e` | Site | Exception | After RC-1b |
|---|---|---|---|---|
| R1 | `validate_boundary_node_and_offset` (offset > length), before `setStart` / `setEnd` | `range_proto.rs:502-527` (`:519`) | IndexSizeError | *set the start or end* step 2, in `range/boundary.rs` |
| R2 | `reject_doctype`, before `setStart` / `setEnd` / `selectNodeContents` | `range_proto.rs:801-822` (`:814`) | InvalidNodeTypeError | *set the start or end* step 1; `selectNodeContents` step 1 |
| R3 | `require_attached_node`, before the four Before / After setters and `selectNode` (the null-parent step, D-8) | `range_proto.rs:533-553` (`:545`) | InvalidNodeTypeError | the setters' step 2 and *select* step 2, in `range/boundary.rs` |
| R4 | the `how` test of `native_range_compare_boundary_points` | `range_proto.rs:690-746` (`:714`) | NotSupportedError | `compare_boundary_points` step 1 |
| R5 | the root test of the same native | same function (`:738`) | WrongDocumentError | `compare_boundary_points` step 2 |
| R6 | `point_error_to_vm`, three arms (the decision is already the engine's; the second mapper is what goes) | `range_proto.rs:824-853` (`:832`, `:839`, `:846`) | WrongDocumentError, InvalidNodeTypeError, IndexSizeError | `dom_api_error_to_vm_error`; `RangePointError` deleted |
| R7 | `reject_invalid_container` (StaticRange step 1, the doctype half) | `static_range_proto.rs:261-276` (`:271`) | InvalidNodeTypeError | the engine check *set the start* step 1 calls |
| R8 | `map_selection_error`, four arms (a second mapper) | `dom_selection_proto.rs:307-333` | InvalidNodeTypeError, IndexSizeError ×2, InvalidStateError | `dom_api_error_to_vm_error`; `SelectionError` deleted |

Stays in the host, and is not a Range decision: `range_proto.rs:317` (`detached_range_error_on`, the VM-defined
detached / unbound InvalidStateError); the unbound-host InvalidStateError of the Selection helpers
(`dom_selection_proto.rs:364`, `:396`; `dom_selection_mutation.rs:76`, `:135`); brand checks and argument conversion
(TypeError); the three stub NotSupportedErrors of `range_proto_mutation.rs` (RC-2b / RC-3 / RC-4 remove them).

**Not in RC-1b.** Containment, `LiveRangeRef`, toString / deleteContents / insertNode (RC-1a). The boundary-point
index and length derivations (`tidx`). The climbs' relation (`ta` / `tr`; §4.2 says where RC-1b meets `tr`). An
engine Attr branch for the StaticRange check (D16; a facet of `#11-dom-api-attr-entity-model-unification`, R61-1).
Facets (a)-(e) of `#11-selection-api-algorithm-conformance`. The records-plus-error carrier (RC-3, D-5).
`#11-range-interface-prototype-chain`. Routing natives through the dom-api handler registry (R-NAT,
`#11-dom-api-handlers-unreachable-from-production`).

## §2. Coupled invariants

Axes: **E** the error contract (umbrella E3), **O** error precedence (spec step order against WebIDL conversion
order and the Selection API's own order), **U** the unbound VM, **X** layering, **P** the parent relation the
null-parent step reads (the tree-model program's `tr`). RC-1a's axes (B, M, L, V, R, H, I) are in its memo's §2; the
two memos share one pair, X × E.

- **E**: an engine method that can throw returns `DomApiError`; the host maps through the one mapper. There is one
  engine error type for Range, StaticRange and Selection.
- **O**: the engine decides in the algorithm's step order; the host converts arguments first (WebIDL), in declared
  order, as today.
- **U**: a Range or Selection used after `Vm::unbind` throws the VM-defined InvalidStateError before any engine
  call.
- **X**: `vm/host/` holds brand checks, argument conversion, the handle lookup, the mapper call, the record commit
  and wrapper creation.
- **P**: "node's parent" in the setters' step 1 and *select* step 1 is read once, by the engine method, through
  whichever parent accessor `range/` uses at RC-1b's base; the null test of step 2 and the index of step 3 use that
  one read.

Pairs (one line each; pairs not listed do not interact):

| Pair | Intersection |
|---|---|
| E × O | each engine method checks in its algorithm's order (`comparePoint`: root, doctype, offset; `isPointInRange`: root returns false first; *set the start*: doctype, offset), and the host's argument conversion still precedes all of it (`compareBoundaryPoints(999, {})` stays a TypeError) |
| E × U | the unbound gate each host helper carries today (`reject_doctype`, `validate_boundary_node_and_offset`, `require_attached_node` each begin with `host_if_bound`) moves to the natives' shared read / write helpers, which already carry it (`read_range` `:346`, `write_range` `:370`); no engine call runs unbound |
| O × Selection | the Selection setters keep their own step order (offset checks, then the document check, then *set the start*); the inner DocumentType error now propagates from the engine instead of being pre-checked a second time |
| X × E | the engine returns the error; the host calls `dom_api_error_to_vm_error` and nothing else. RC-1a needed this for two errors whose arms existed; RC-1b for all the rest, with two new arms |
| E × P | the null-parent error is raised where the parent is read, so there is one read and one decision: today the host reads the parent to decide (`range_proto.rs:543`) and the engine reads it again to compute the index (`boundary.rs:75-104`), and the second read's `None` is a silent no-op |
| P × `tr` | `tr` changes which relation that read uses (a shadow root's parent becomes null). It edits one place whichever lands first: the host function if `tr` is first, the engine setters if RC-1b is first (§4.2). In neither order does a step have two homes |
| E × mapper totality | every kind an engine Range / Selection method can return has an arm; the `_ => VmError::internal` arm is not reached by any of them (the mapper cell, §6) |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §5.6 Interface Range | set the start or end steps 1-4; `setStartBefore` / `setStartAfter` / `setEndBefore` / `setEndAfter` steps 1-3; *select* steps 1-5; `selectNodeContents` steps 1-4 | doctype / offset beyond length / null parent | `range/boundary.rs` setters return `Result` | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | `compareBoundaryPoints` steps 1-2; `comparePoint` steps 1-3; `isPointInRange` steps 1-3 | invalid `how` / different roots; root / doctype / offset | `range/boundary.rs` | ✓ | yes |
| WHATWG DOM §5.5 Interface StaticRange | `new StaticRange(init)` step 1 | DocumentType / Attr | one engine check shared with *set the start* step 1 | ✗ (Attr half: D16, facet of `#11-dom-api-attr-entity-model-unification`) | yes |
| WHATWG DOM §5.2 Boundary points | position of a boundary point | read by the comparisons after their checks; not edited | `compare_points` (`range/mod.rs`) | ✗ (not edited; its host index is `tidx`'s) | yes |
| WHATWG DOM §1.1 Trees | *parent*; *index*; *root* | null parent | the engine setters' one parent read (axis P); the relation is `tr`'s | ✗ (the relation: tree-model program) | yes |
| SELECTION API §3 Selection interface | the methods that set a boundary or return an error (`collapse`, `extend`, `setBaseAndExtent`, `selectAllChildren`, `getRangeAt`, `removeRange`, `collapseToStart` / `collapseToEnd`, …) | each method's existing error arms; the error type changes, no arm's exception name does | `SelectionState` methods return `DomApiError` (`selection.rs`); `dom_selection_proto.rs`, `dom_selection_mutation.rs` call the one mapper | ✗ (facets (a)-(e) of `#11-selection-api-algorithm-conformance` are not taken) | yes |
| Web IDL §2.8.1 Base DOMException error names | the names "WrongDocumentError", "InvalidNodeTypeError" | — | `DomApiErrorKind` (two variants) and the mapper's two arms | ✓ (for the two names) | no |

Numbers and titles (`.claude/tools/webref`, 2026-12-03): `heading dom 5.6` Interface Range, `5.5` Interface
StaticRange, `5.2` Boundary points, `1.1` Trees; `heading selection-api 3` Selection interface; `heading webidl
2.8.1` Base DOMException error names (`dfn webidl InvalidNodeTypeError`, `dfn webidl WrongDocumentError` → §2.8.1).
Prose: `body dom concept-range-bp-set` (set the start or end, steps 1-4: step 1 doctype → InvalidNodeTypeError, step
2 offset → IndexSizeError; the Before / After setters, steps 1-3: step 1 "Let parent be node's parent", step 2 null
→ InvalidNodeTypeError; *select*; `selectNodeContents`), `dom-range-compareboundarypoints`, `dom-range-comparepoint`,
`dom-range-ispointinrange`, `concept-range-bp-position`, `dom-staticrange-staticrange`. The Selection API step text
is not reachable through `webref body` (the tq memo records the limit); the Selection row's branches are the
engine's doc comments in `selection.rs`, which tsel wrote from the cached source. The method list in that row is
indicative; §5's population row is the exact one, and the code PR lists each method it re-types.
`coverage-map dom 5.6 dom 5.5 dom 5.2 dom 1.1 selection-api 3 webidl 2.8.1` → spec = 3, "ok → single PR scope".
**Breadth: K = 3, M = 7.**

Preflight (`python3 .claude/skills/elidex-plan-review/preflight.py <this file>`, 2026-12-03): exit 0; M = 7, K = 3,
citation verify ok (5 unique), grep-pass 0 hard. Two soft warnings are left: the label `SELECTION API` is not in the
script's label table (one unmapped row, as in the tq memo), and the `Type::method` spelling
`Range::set_start_to_boundary` is not a literal string in the code (an inherent method: `impl Range`,
`range/boundary.rs:45`).

### §3.1 User-input touch audit

All inputs are script-controlled: the node and offset arguments, `how`, the tree shape. RC-1b changes no result:
the same exception names from the same inputs (§6 pins each), raised by the engine instead of the host. One case
changes inside the engine and is not script-visible: `Range::set_start_before` and its siblings on a parentless node
are a silent no-op today (`boundary.rs:75-104`) and become `Err`; script never reached that no-op, because the host
threw first. The messages become the engine's (VM-defined wording either way; the name is what the tests pin).

## §4. Mechanism

### §4.1 The error contract

| Today (host) | After (engine, `elidex-dom-api`) |
|---|---|
| `reject_doctype` + `validate_boundary_node_and_offset` before `setStart` / `setEnd` (R1, R2) | `Range::set_start_to_boundary` / `set_end_to_boundary` run steps 1-2 and return `Result<(), DomApiError>` |
| `require_attached_node` before the four Before / After setters and `selectNode` (R3) | `set_start_before` / `set_start_after` / `set_end_before` / `set_end_after` / `select_node` return `Result`; step 2's null parent is `InvalidNodeTypeError` (today they silently do nothing on a null parent, `boundary.rs:75-104`) |
| `reject_doctype` before `selectNodeContents` (R2) | `select_node_contents` returns `Result` |
| the `how` test and the root test in `native_range_compare_boundary_points` (R4, R5) | `compare_boundary_points` returns `Result<i8, DomApiError>`: `NotSupportedError`, `WrongDocumentError`; its `_ => return 0` arm is gone |
| `RangePointError` + `point_error_to_vm` (R6) | `compare_point` / `is_point_in_range` return `DomApiError`; the enum and its re-exports (`range/mod.rs:10`, `lib.rs:112`) are deleted |
| `reject_invalid_container` (StaticRange, R7) | one `pub` engine check for "a boundary node is not a doctype", the same one *set the start* step 1 calls; no Attr branch (D16) |
| `SelectionError` + `map_selection_error` (R8, D-7) | Selection methods return `DomApiError`; the four variants map to kinds: `InvalidNodeType` → `InvalidNodeTypeError` (new), `IndexSize` and `OutOfRange` → `IndexSizeError`, `InvalidState` → `InvalidStateError` (both exist) |

`DomApiErrorKind` gains `WrongDocumentError` and `InvalidNodeTypeError` with their `Display` arms and their
`dom_api_error_to_vm_error` arms (`wk.dom_exc_wrong_document_error`, `wk.dom_exc_invalid_node_type_error`). The other
internal callers of `compare_boundary_points` (`selection.rs:790`, `:832-833`, `static_range_proto.rs:385`) pass a
fixed valid `how` over ranges they built on one node or already root-checked; each states that at its call. What
stays in the host: `detached_range_error`, the unbound-host errors of the Selection helpers, brand checks, argument
conversion (§1).

### §4.2 The null-parent step, and the two orders against `tr`

Today the step is split across the boundary: the host reads the parent and throws (`require_attached_node`,
`range_proto.rs:533-553`, the read at `:543`), then the engine setter reads the parent again and computes the index
(`boundary.rs:75-104`). After RC-1b the engine setter does steps 1-3 on one read: `None` is step 2's
`InvalidNodeTypeError`, `Some(parent)` goes on to step 3. `select_node` likewise.

Both orders against the tree-model slice `tr` work, and in each the step has one home at every landing (ruling r3
Q-3; the tree-model umbrella's erratum of 2026-12-03 writes the same two orders in its `tr` row and §7.2):

- **`tr` first.** `tr` replaces the parent read where the step is at that time, in `require_attached_node`, and the
  engine setters' read with the rest of `range/`. RC-1b then moves the step into the engine as it is: it deletes the
  host function and keeps whatever relation `tr` left in the engine read.
- **RC-1b first.** The step is already in `range/boundary.rs`; `tr` replaces the parent read inside the engine and
  finds no line to edit in `range_proto.rs` for this step.

The script-visible effect of `tr` on this step (a shadow root argument has a null parent and throws) is `tr`'s in
both orders; RC-1b keeps the stored-parent relation it finds and adds no shadow-root test of its own. R-NAT's host
chapter is left with the dispatch path of these natives and no step of the algorithm.

### §4.3 ECS-native check and layering

| Spec / OO notion | elidex form |
|---|---|
| exceptions thrown by interface methods | a value (`DomApiError`) returned by the engine function and mapped once at the Script↔ECS boundary |
| a per-interface exception family (Range's, Selection's) | one error type with a kind; no per-interface enum, no per-interface mapper |

No component, no system, no event variant, no side-store, no HostData accessor, no new type. Two `DomApiErrorKind`
variants are added; two error enums (`RangePointError`, `SelectionError`) and two host mappers (`point_error_to_vm`,
`map_selection_error`) are deleted, with four host decision helpers (`reject_doctype`,
`validate_boundary_node_and_offset`, `require_attached_node`, `reject_invalid_container`). `vm/host/` loses every
Range / StaticRange / Selection exception decision and gains none (Layering mandate). Range objects are not
entities, so the side-store rule does not apply (umbrella X2).

## §5. Populations

| Population (property) | Command at `1855906e` | Result | Complement |
|---|---|---|---|
| host-decided Range / StaticRange DOMExceptions | `git grep -n 'dom_exc_' -- crates/script/elidex-js/src/vm/host/range_proto.rs crates/script/elidex-js/src/vm/host/static_range_proto.rs` | 9 + 1 (P14, P17) = R1-R7 of §1 plus `:317` | `:317` (`detached_range_error_on`) is VM state and stays; `range_proto_mutation.rs`'s hits are RC-1a's and the stubs |
| host-mapped Selection DOMExceptions | `git grep -n 'dom_exc_' -- crates/script/elidex-js/src/vm/host/dom_selection_proto.rs crates/script/elidex-js/src/vm/host/dom_selection_mutation.rs`; `git grep -n 'SelectionError::' -- crates/dom/elidex-dom-api/src/selection.rs` | 6 + 2; 17 | the unbound-host InvalidStateError (`dom_selection_proto.rs:364`, `:396`; `dom_selection_mutation.rs:76`, `:135`) is VM state and stays; the other four are R8 |
| every mention of the two enums | `git grep -n -w 'RangePointError' -- crates`; `git grep -c -w 'SelectionError' -- crates` | 15 lines in 4 files (`lib.rs`, `range/boundary.rs`, `range/mod.rs`, `range_proto.rs`); 50 lines in 5 files (`lib.rs` 1, `selection.rs` 27, `selection_tests.rs` 12, `dom_selection_mutation.rs` 3, `dom_selection_proto.rs` 7) | none: both names go to zero (§9 item 1) |
| callers of the methods that become fallible | `git grep -n -E '\.set_(start\|end)(_to_boundary\|_before\|_after)\(\|select_node(_contents)?\(\|compare_boundary_points\(\|compare_point\(\|is_point_in_range\(' -- crates ':!*tests*'` | 13 lines in `selection.rs` (10 setter calls, 3 comparisons), 16 in `range_proto.rs` (the natives' own `fn` lines match too), 1 in `static_range_proto.rs`, 11 in `boundary.rs` itself | the raw `set_start` / `set_end` (no step) stay infallible; their callers are the temporaries of `selection.rs` and tests. Test callers are re-typed by the compiler |
| the null-parent read | `git grep -n 'get_parent(node)' -- crates/dom/elidex-dom-api/src/range/boundary.rs crates/script/elidex-js/src/vm/host/range_proto.rs` | 6 lines: the host's `range_proto.rs:543`; the four setters' `boundary.rs:76`, `:84`, `:92`, `:100` (`select_node` calls two of them, `:118-121`); and `boundary.rs:232`, `intersects_node`'s own step (a null parent returns true), which is not this step and is not edited | after RC-1b: none in `range_proto.rs`; the engine's five stay, each one read per method |

## §6. Test and coverage plan

No WPT subset is claimed (umbrella §5). VM cells go to `tests_range_stubs_validation.rs` (528) and `tests_range.rs`
(572), Selection cells stay where they are (`tests_selection.rs` 905, `tests_selection_preconditions.rs` 520),
engine cells to `range/tests.rs` (681) and `selection_tests.rs` (845); the code PR re-counts each at its base (RC-1a
adds cells to some of them) and puts new cells in a new file if one would cross 1000.

RC-1b changes no script-visible result, so its cells are **pins of the exception name**, green before and after;
the red-first rule of the umbrella's §5 applies to silent-wrong fixes and RC-1b has none. What makes them
meaningful is §7's mutants.

- **VM cells, one per folded throw:** `setStart` oversize offset (IndexSizeError; exists:
  `set_start_throws_on_oversize_offset`); `setStart(doctype, 0)` (InvalidNodeTypeError; add if absent); `selectNode`
  / `setStartBefore` on a parentless node (exist); `selectNodeContents(doctype)`; `compareBoundaryPoints` invalid
  `how` (exists) and different roots (WrongDocumentError); the argument-conversion order cell (exists:
  `compare_boundary_points_arg_conversion_order`); `comparePoint` root / doctype / offset; `isPointInRange`
  cross-root returns false (exists); `new StaticRange` with a doctype container; each Selection method's existing
  exception cells, unchanged.
- **Engine cells:** every newly fallible method returns the kind of §4.1 and leaves the range untouched on error;
  `set_start_before` (and each of its three siblings, and `select_node`) on a parentless node is `Err`, not a silent
  no-op; the `selection_tests.rs` assertions that name a `SelectionError` variant (12 lines of that file match
  `-w SelectionError` at `1855906e`, its import among them) are re-typed to the `DomApiErrorKind` and keep their
  inputs.
- **The mapper cell:** the two new kinds map to DOMExceptions of their names, not `VmError::internal`.
- **Unbound:** a Range setter and a Selection setter after `Vm::unbind` throw the VM-defined InvalidStateError and
  reach no engine method (E × U); existing cells if present, added if not.

## §7. Mutants (run at the final head only; two at a time)

| Mutant | Site | Killed by |
|---|---|---|
| M9 | `compare_point`: doctype test before the root test | the `comparePoint` cross-root doctype cell (WrongDocumentError expected) |
| M-B2 | `set_start_before`: step 2's `Err` replaced by today's silent return | the engine parentless cell; the VM `setStartBefore` parentless cell (no throw) |
| M-B3 | `compare_boundary_points`: the root test (step 2) removed | the different-roots cell (WrongDocumentError expected) |
| M-B4 | `dom_api_error_to_vm_error`: the `WrongDocumentError` arm removed | the mapper cell (`VmError::internal` instead of the DOMException) |

M9 is Part B's; M-B2 to M-B4 are added in this revision from cells Part B already listed. Plan-review may ask for
more (one per row R1-R8 is the natural bound).

## §8. Slots, edges, hand-offs

**Closed by RC-1b (closure texts for the PM; the memo edits no ledger).** `#11-selection-error-fold` (D-7);
facet (f) of `#11-selection-api-algorithm-conformance` (the slot stays open for (a)-(e)). Both were written against
"RC-1"; their close target is RC-1b (ruling r3 Q-2 condition 2; the umbrella's erratum re-points its
`#11-selection-error-fold` row, and facet (f)'s row is the ledger's, for the PM). E3 of the umbrella is complete at
RC-1b's landing.

**Not closed.** `#11-selection-api-algorithm-conformance` facets (a)-(e). D16 (the Attr half of the StaticRange
check). `#11-range-comment-claims-vs-behaviour`: no row is RC-1b's. Rows R-a (6), (7), (10), which the first draft
named for the unsplit RC-1, are all in `range/mutation.rs` (toString, `insert_node`) and are RC-1a's (its memo's
§8; the ledger row as the driver read it, 2026-12-03).

**Trigger notice.** `#11-selection-api-algorithm-conformance` facets (a)-(e): the trigger "the next PR touching
`SelectionState`" fires on RC-1b as it fired on RC-1a. Disposition: not folded. They change what the Selection API
returns; RC-1b changes only the type its errors travel in, and folding a behaviour change into it would remove the
property §6 rests on (every cell green before and after).

**Edges.**

- **RC-1a → RC-1b** (PM 1374). D-B1 states what RC-1b relies on. Shared files: `dom_bridge.rs`, `selection.rs`,
  `dom_selection_mutation.rs` (disjoint functions in the last two).
- **{RC-2b, RC-1b} → RC-3** (ruling r3 Q-2 condition 1; PM 1374). surroundContents uses extract and RC-1a's insert,
  and its own step 2 throws InvalidNodeTypeError: the kind and its host mapping are RC-1b's deliverable. The
  records-plus-error carrier is RC-3's (D-5). RC-2b does not wait on RC-1b; RC-4 waits on neither RC-1a nor RC-1b.
- **Tree-model `tr`**: either order (§4.2; D-8). The `tr` row's erratum is in the tree-model umbrella.
- **Tree-model `tidx`, `ta`, `tc`**: no edge. `tidx` edits `range/mod.rs`'s three derivations, which RC-1b calls
  and does not edit; `ta` re-types the parent reads RC-1b moves; whichever of `ta` and RC-1b lands second rebases
  the setters' five lines.
- **VM P4 / R-NAT** (the `vm-native-construct-plan` branch): its host chapter and RC-1b both edit `range_proto.rs`'s
  natives; whichever lands second rebases (the tree-model umbrella's standing rule for that file). After RC-1b the
  natives hold no algorithm step, which is the state R-NAT's dispatch path wants to find.
- **PM 1372's slot** (`#11-range-public-adjust-for-removal-dead-and-divergent`): both edit the re-export block
  `lib.rs:110-113` (the slot drops `adjust_ranges_for_removal`, RC-1b drops `RangePointError`); either order, the
  second rebases two lines.
- **PR #838** lands first.

**Hand-offs.** H-1 (PM): the closure texts above. H-2 (done): the tree-model umbrella's `tr` row and §7.2 are
rewritten by its erratum of 2026-12-03 (L3's; carried by the plan PR of branch `range-rc1-plan`). H-4 (implementer):
DOM-Codex implements after ratify (PM 1356 / 1358); the code PR records, for each row R1-R8, the cell that pins it.

**Items for plan-review.**

1. *The claim that an RC-1a axis meets an RC-1b axis only at X × E* (ruling r3 sends it to plan-review), read
   against the pair tables of both memos.
2. *E × U*: that moving the unbound gate from the three host helpers to `read_range` / `write_range` leaves no native
   that reaches an engine method unbound (each native of `range_proto.rs:555-800` is checked against the helper it
   calls).
3. *The Selection row of §3*: the exact list of `SelectionState` methods whose return type changes, and that no
   exception name changes (D-7's last clause).
4. *Mutant coverage* (§7): whether one mutant per removed decision is wanted.

## §9. 1000-line audit and definition of done

**1000-line audit** (`wc -l` at `1855906e`; #838's head in parentheses where it differs). Edited: `range/boundary.rs`
292; `range/mod.rs` 585 (581; one re-export line); `selection.rs` 842; `lib.rs` 133; `types.rs`
(`elidex-script-session`) 327; `dom_bridge.rs` 693; `range_proto.rs` 917 (906) — shrinks; `static_range_proto.rs` 396
(402); `dom_selection_proto.rs` 746 — shrinks; `dom_selection_mutation.rs` 328. Tests: `range/tests.rs` 681;
`selection_tests.rs` 845; `tests_range.rs` 572; `tests_range_stubs_validation.rs` 528; `tests_selection.rs` 905;
`tests_selection_preconditions.rs` 520. No file is over 1000 at `1855906e`; `range_proto.rs` (917) and
`tests_selection.rs` (905) are the nearest, the first shrinks and the second gets no new cell. The code PR re-counts
at its base (after RC-1a) and splits first if an edit would cross.

**Definition of done.** Greps use `-w` or `-P` where a word boundary matters (`git grep -E` drops `\b` silently);
every grep that must return nothing has a positive control that returns a known hit with the same expression. Items
1-5 are items 11-15 of the unsplit memo's Rev 2.

0. *Base (D-B1).* The PR's base contains RC-1a: `git grep -n 'pub(super) fn dom_api_error_to_vm_error' --
   crates/script/elidex-js/src/vm/host/dom_bridge.rs` → 1 line, and `git grep -n 'dom_exc_' --
   crates/script/elidex-js/src/vm/host/range_proto_mutation.rs` → the three stubs only. If either fails, the code PR
   stops.
1. `git grep -n -w 'RangePointError' -- crates` → nothing; `git grep -n -w 'SelectionError' -- crates` → nothing;
   `git grep -n -w -E 'point_error_to_vm|map_selection_error|reject_doctype|validate_boundary_node_and_offset|require_attached_node|reject_invalid_container'
   -- crates` → nothing. Controls at `1855906e`: 15, 50 and 25 lines (re-run 2026-12-03).
2. `git grep -n 'dom_exc_' -- crates/script/elidex-js/src/vm/host/range_proto.rs` → `detached_range_error_on`'s
   line only; the same on `static_range_proto.rs` → nothing; the same on `dom_selection_proto.rs` and
   `dom_selection_mutation.rs` → the unbound-host InvalidStateError lines only. Controls at `1855906e`: 9, 1, 6 and
   2.
3. `DomApiErrorKind` has `WrongDocumentError` and `InvalidNodeTypeError`, each with a `dom_api_error_to_vm_error`
   arm, and the mapper cell of §6 passes.
4. Every exception-name cell of §6 passes, the pre-existing ones unchanged (their names and inputs are not edited
   by the PR; a cell whose assertion text had to change is listed in the PR body with the reason).
5. `cargo test -p elidex-script-session --all-features`, `cargo test -p elidex-dom-api --all-features`, `cargo test
   -p elidex-js --all-features`, then `mise run ci`.
6. *The removal list.* For each row R1-R8 of §1 the PR body names the deleted host site and the engine line that
   now decides, and the cell that pins the name. *The null-parent step* (D-8): `git grep -n -w 'get_parent' --
   crates/script/elidex-js/src/vm/host/range_proto.rs` → nothing (control: the same grep at `1855906e` → 1 line,
   `:543`, inside `require_attached_node`); if `tr` has landed first, the accessor name in this grep is `tr`'s and
   the PR says so.
7. Hygiene (umbrella §6's citation rule): every § and step on a line this PR writes was looked up with `webref`;
   comments cite DOM §5.6 for Range and §5.5 for StaticRange (P1), and name the algorithm with the step.
8. M9 and M-B2 to M-B4 are killed at the final head.

## Questions — status

None is open. Q-2 (the split) and Q-3 (the null-parent step) were put to the PM by the unsplit memo and are decided
(ruling r3, adopted PM 1374); this memo applies them. Open items are §8's four for plan-review.
