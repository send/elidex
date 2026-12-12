# render-constructs umbrella plan-memo — the record (revision history, plan-review maps)

The record part of `docs/plans/2026-12-render-constructs-out-of-dom-tree.md` (the umbrella plan-memo for `#11-render-constructs-in-dom-tree`), moved **verbatim** from its rev 2.3 (`11ef2a61`) by a touch-time split (CLAUDE.md *1000-line debt = touch-time split*). The live design stays in that memo. Rev 2.4 adds two things here: the memo's "Rev 2.3 folds in" list, moved verbatim from `cff94389`, and the plan-review R3 map, written here directly. Section numbers are the memo's: an unqualified § number below names the memo's section, except §8.1, §8.3 and §9.1, which are in this file (§8.1 and §9.1 moved verbatim at rev 2.4).

## Revision history (the memo's preamble: rev 2, rev 2.1, rev 2.2; rev 2.3's list added at rev 2.4)

**Rev 2 folds in** (§8 has the record; nothing below reopens them):

- The rulings on rev 1's four open questions, `rulings/2026-12-03-render-constructs-umbrella-oq.md` r1: OQ-1 =
  **PM 1409** (pseudo position is a box rule), OQ-2 = **PM 1410** (user decision, 「OQ-2 は b です」: a new
  rendering-owned crate, three conditions on BX-2), OQ-3 = **PM 1406** (the answer type before BX-2's memo, the
  per-reader rules with BX-3), OQ-4 = **PM 1406** (BX-3 Layout, BX-4 L1, in parallel).
- The architect's structural review of rev 1 (PASS, `reviews/2026-12-render-constructs-out-of-dom-tree.md-4632868a.md`
  r1) and its four items for plan-review: the F-4 edge (§5.1), accessibility and the shell handler as BX-2 readers
  (§5, §5.3), what "behaviour-neutral" means for BX-2 and how it is measured (§5.4), the checker's exit 2 (§9).
- The second opinion's three items (`second-opinion/2026-12-03-render-constructs-umbrella-oq.md@r1.answer.md`): the
  slice-C × BX-3 cell, the resolution order of counters and strings, the teardown → read → rebuild example (§4, §6).
- Scout answers to rev 1's §9 questions (§9.1), and three facts recorded since rev 1 as inputs to BX-3 (§5.3).

**Rev 2.1 folds in** (record in §8.1; nothing below reopens it):

- OQ-5 = **PM 1561**, a third option, neither OQ-5 reading (a) nor (b): the slot of PM 1510 passes first, as a
  prerequisite, in the single home BX-2 will own, and BX-2 only inherits it (§5.1, §8.1).
- The architect's structural review of rev 2 (PASS, `reviews/2026-12-render-constructs-out-of-dom-tree.md-b032e4f3.md`
  r1): its criterion for PM 1561's condition, as the requirement on the slot's per-PR plan (§5.1), and its note
  that condition 2's ECS generation is the same surface as X32's version contract (§4, §5.1).

**Rev 2.2 folds in** plan-review R1 on `267d4c93` (CRIT 0 / IMP 11 / MIN 20; fixes F1–F32, §8.3 has the map) and
the inputs that followed it on the same day. Nothing in §8.1 is reopened.

- *One entry, both directions* (F1, F2): the single entry answers box children, box parent and "is box root". Its
  reader population is defined by concept, with a census command (§4, §5.3).
- *One writer of pseudo boxes* (F3): box construction creates, keeps and reclaims the pseudo box and its
  `PseudoBoxes` / `BoxProvenance::Pseudo` links. Style supplies the resolved pseudo-element style as data on the
  originating element. A reading within PM 1410 (§4 "Pseudo style and pseudo box"). The style target and the box are
  two identities; the contract offered to the animation umbrella's slice 5 is in §4.
- *No DOM write after the stamp* (F7): new invariant I-window. Agreed with L1 via the PM (2026-12-06): Layout, in
  BX-2, moves `ensure_table_wrappers` to box construction and removes the old call from layout dispatch, together
  (§2, §5, §5.1).
- *Writer authority as an invariant* (F19): I-writer (§2).
- *Accessibility* (F4): generated text in the name is required by ACCNAME 1.2 and, in the tree, recommended by CSS
  Content 3 §1.1 and adopted (the split of the two citations is rev 2.3's, R2 F3); BX-3 owns the readers (§3, §5,
  §5.3).
- *Hit results* (F5): the public-target mapping is applied once, at `PipelineResult::hit_test` (§4, §5.3).
- *Anonymous identity* (F6): keyed `{rule, context, anchor}` (§2, §4, C-xy).
- *BX-4's fallback split is removed* (F8); the F-4 edge gains its table-fixup face (F10); the two records of the
  PM 1510 slot's order are cited together (F11, §5.1, §7).
- The architect's scope ruling on these changes (`reviews/2026-12-render-constructs-out-of-dom-tree.md-267d4c93.scope.md`
  r1): F7 and F3 are structural revisions, F1 + F2 is not; a structural review of this revision precedes
  plan-review R2. Its six "what the review reads" items are answered in §4, §5, §5.1 and §7.

Against rev 1 the slice set is unchanged (BX-0 … BX-5). What changed in the graph: BX-2 gains one predecessor outside
the program (L3's answer type, PM 1406), BX-4's owner is L1, the P2 slice C edge is settled, and four edges are new
(F-4, L1's P2-D, L3's ECS generation for condition 2, the slot of PM 1510 — settled in rev 2.1 by PM 1561). Rev 2.2
adds no slice and no order. It moves one item between two slices of different owners (the invocation of table fixup:
BX-4 → BX-2, agreed with L1 via the PM), names the BX-2 → BX-4 handoff as the receiver of PM 1393 condition (2),
gives the F-4 edge a BX-4 face, and adds one counterpart contract (the animation umbrella's slice 5). No question is
open.

**Rev 2.3 folds in** plan-review R2 on `5d831175` (CRIT 0 / IMP 8 / MIN 15; fixes F1–F23, §8.3 has the map), PM
1574 (two slots) and PM 1576, which adopts two architect records: the scope ruling on these fixes
(`reviews/2026-12-render-constructs-out-of-dom-tree.md-5d831175.scope.md` r1) and the ruling on the three
cross-program rows (`rulings/2026-12-06-render-constructs-r2-cross-program-rows.md` r1). Nothing rev 2.2 recorded
is reopened; no slice and no ordering edge is added.

- *Every box member carries `ComputedStyle`* (R2 F1): box construction derives it on a pseudo box from the pair's
  resolved style, as it does for an anonymous box. Readers of a member's style do not move (§4, C-abs-gen,
  C-scroll-gen). The scope ruling's three points — how the copy is updated, which reader reads which, the slice 5
  contract — are answered in §4 ("How the derived copy is kept current", "Two reads", the `display: none` item).
- *Accessibility questions are classified by source* (R2 F2, F3): document semantics stay on the flat / document
  tree; only generated text is read through the box side (§2, §5, §5.2, §5.3, three new cells).
- *Pair data has one reconciler* (R2 F4): the style stage removes pair data from holders it did not visit and
  publishes **disappear** (§4, C-fallback-gen, C-unassigned-gen).
- *Receivers* (R2 F5, F13; PM 1574): `#11-get-computed-style-pseudo-element` and `#11-accname-marker-text`, both
  Owner L3 (§3, §4, §7). The pair component's home must be reachable from `elidex-dom-api` (§4).
- *Three cross-program rows, ruled without an edge* (R2 F6, F8, F16; PM 1576): the replaced-origin slot is a
  contract on one predicate and one call site; the key is **target ID** and L1's ADR 30 plan owns the storage
  shape; X01 stays "risk, not order" with a note (§4, §5.1, §7).
- BX-2's breadth and split rule (R2 F7); the layout-publishing entries (F11); the outcome under `display: none`
  (F12); every re-prepare inside table layout (F14); citations and records (F9, F10, F15, F17–F23).

### §8.3 Plan-review R1 (2026-12-06, on `267d4c93`), R2 (on `5d831175`), R3 (on `cff94389`) and what followed — where each item landed

R1: CRIT 0 / IMP 11 / MIN 20 / FP 2 after dedup. All 32 fixes are applied in rev 2.2. FP1 (the repository rule
cites CSS Tables 3 §2.2, not HTML §17) and FP2 (each interim names its remover) need nothing.

| Fix | What | Where |
|---|---|---|
| F1 + F2 | the entry is bidirectional; population by concept with a census command | §2 I-source × I-order; §4 "The single entry"; §5 BX-0, BX-2; §5.3; §5.4; §9.1 #3, #5; C-abs-gen, C-empty-cell, C-root, C-frag |
| F3 | one writer of pseudo boxes; style supplies data on the originating element | §2 I-writer pairs, I-phase × I-node, I-order × I-node; §4 table, condition 3, "Pseudo style and pseudo box", "Resolution order"; §5 BX-3; C-idem, C-fallback-gen |
| F4 | accessibility is spec-required and owned | §2 I-public, I-source × I-public; §3 ACCNAME row; §3.1; §5 BX-3, BX-4; §5.2; §5.3; C-a11y-gen, C-a11y-anon |
| F5 | public-target mapping once, at the hit boundary | §4 table, "The public mapping"; §5 BX-2; §5.2; §5.3; C-hit |
| F6 | anonymous identity `{rule, context, anchor}` | §2 I-source, I-source × I-phase; §4 table; §5 BX-4; C-xy |
| F7 | no DOM write after the stamp; the invocation moves in BX-2 | §2 I-window and its pairs; §4 "Box construction is a phase"; §5 BX-2, BX-4, "What rev 2.2 moves"; §5.1; §5.4; C-window, C-reprepare |
| F8 | BX-4's fallback split withdrawn | §5, paragraph after the table |
| F9, F21 | `attr()` rule is CSS Values 5 §8.7; CSS Content 3 §2 by number | §3 rows and trailing paragraph; §4; C-attr, C-order-res |
| F10 | F-4's table-fixup face | §5.1; §5 BX-4; C-tbl-walk; §7 proposal 6 |
| F11 | two records of the slot's order | §5.1 slot row; §7 proposal 7 |
| F12 | homes of the public-target query and the node predicate | §4 table |
| F13 | geometry seam in the invalid-window entries | §5.3 |
| F14 | facts the slot's plan starts from | §5.1 slot row |
| F15 | style generation; order against the animation phase | §4 "Box construction is a phase", "Style generation" |
| F16 | Text nodes are members | §4 table and the paragraph after condition 3 |
| F17 | K7; K rows at `78c34407` | §1, §1.3; §5 BX-3 Removes |
| F18 | E5 in the ratchet | §4 "Structural enforcement"; §5 BX-0 |
| F19 | writer authority as an invariant | §2 I-writer and its pairs |
| F20 | receiver of the checker gap | §7 table; §9 |
| F22, F23 | Pseudo 4 §4.1 replaced origin; Lists 3 §4.5 branches | §3 |
| F24, F25 | Tables 3 wording; re-mapping of rule numbers | §0; §3 trailing paragraph |
| F26 | `mutation.rs` is over 1000 lines | §5 file-size rule |
| F27 | sibling states | §5 BX-2 Depends; §5.1 (X29, slice C, P2-D, F-4); §5.3 |
| F28, F31 | proposal 3 applied; L1 plan `:153`, `:52` | §7 proposals 2, 3, 4 |
| F29 | LC-1's file and counterpart line | §5.1; §7 proposal 8 |
| F30 | lane attributions | §5.2 |
| F32 | folded slot | §7 table |

After R1, on the same day:

- The architect's scope ruling (`…-267d4c93.scope.md` r1): F7 and F3 are structural, F1 + F2 is not. Its items: 1
  (who moves) and 2 (the edge with L1's plan) → §5 BX-2, §5.1; 3 (a W-row that cannot be moved) → §5 BX-2; 4 (the
  style target's identity and lifetime) → §4 "Pseudo style and pseudo box", §7 proposal 9; 5 (other readers) → §4,
  C-counter-nobox, C-gcs-pseudo; 6 (edges) → §7 proposals 6, 7.
- Agreed with L1 via the PM (2026-12-06), F7: Layout, in BX-2, moves `ensure_table_wrappers` to box construction and
  removes the old call from layout dispatch, together. The mid-table re-prepare is removed only after every entry
  is confirmed to give the same result without it; that confirmation is the handoff of PM 1393 condition (2),
  agreed with BX-4. The other W-rows inside `layout_table` keep the return-to-the-PM rule.
- L1's statement of what slice 5 needs from X33, via the PM (2026-12-06), F3: the target's full ID, origin, pseudo
  kind, and continue / replace / disappear, with the three state rules of §4.
- Driver decisions recorded with their rung: the style target is the pair (originating element, pseudo kind), data
  on the originating element (rung 1: Web Animations 1 §5.3, CSS Animations 1 §2; rung 2: a component on the entity
  the fact is about).

**Plan-review R2 (2026-12-06, on `5d831175`)**: CRIT 0 / IMP 8 / MIN 15 / FP 1 after dedup; all 23 fixes are
applied in rev 2.3. FP1 (the checker row's trigger) was settled by R1 F20. R2 confirmed R1's F1–F32 as landed.

| Fix | What | Where |
|---|---|---|
| F1 | every box member carries `ComputedStyle`; box construction derives the pseudo box's | §2 I-writer and pairs; §4 table, paragraph after condition 3, "Style generation", "The single entry"; §5 BX-3; C-abs-gen, C-hit, C-scroll-gen |
| F2, F3 | accessibility classified by source; name = ACCNAME 1.2 §4.3.2, tree = CSS Content 3 §1.1 | header; §2 I-source × I-order, I-source × I-public; §3 rows; §3.1; §4; §5 BX-2, BX-3, BX-4; §5.2; §5.3; §5.4; C-a11y-gen, C-a11y-anon, C-a11y-contents, C-a11y-section, C-a11y-labelledby-hidden |
| F4 | one reconciler of pair data; disappear for an unvisited origin | §2 I-writer and I-writer × I-source; §4 table, "One reconciler", contract, "Resolution order"; §5 BX-3; C-fallback-gen, C-unassigned-gen |
| F5 | `getComputedStyle` with a pseudo argument: home constraint, read path, slot (PM 1574) | §4 table, "Other readers"; §5 BX-3; C-gcs-pseudo; §7 table; §9 |
| F6 | the replaced-origin slot is cited; a contract and no edge (ruling (b), PM 1576) | §3 Pseudo 4 §4.1 row; §4 table and "The box"; §5 BX-3; §5.1; C-idem; §7 table |
| F7 | BX-2's breadth check and split rule | §5 BX-2 and the paragraph after the table |
| F8 | "target ID"; identity here, storage shape L1's (ruling (c), PM 1576) | §4 contract; §5.1; §7 proposal 9; C-anim-target |
| F9, F10, F11 | style-phase readers by rule; `find_roots` in BX-1; a phase of every layout-publishing entry | §5.3; §5 BX-1; §4 "Box construction is a phase", C-window |
| F12, F23 | disappear under `display: none`; reachability of replace | §4; §5 BX-3; C-anim-target |
| F13 | `::marker` text in the name: a MUST, with a slot (PM 1574) | §0 (b); §3 ACCNAME row; §7 table |
| F14, F15, F16 | both re-prepares; F-4's UA-rule check; X01 counterpart | §2 I-window × I-order, §5 BX-2, §5.1, C-reprepare; §4 "Other readers", §5 BX-3; §5.1 X01 row (ruling (e), PM 1576) |
| F17–F20 | fixup numbering; citation census; removing steps; "associated element" | §3 trailing paragraph; §3 HTML §2.1.4 row; §3 CSSOM View row, §4 "The public mapping" |
| F21, F22 | the raw-primitives slot; proposals 3 / 6 / 9 against `dependency-order.md` v19 | §4 "Structural enforcement", §7 table; §7 proposals |

PM 1574 (2026-12-06), after R2: the two receivers of F5 and F13 are registered slots with Owner L3. PM 1576
(2026-12-06) adopts the architect's ruling on F6, F8 and F16 (file in the header; user gate none) and its scope
ruling: a structural review of rev 2.3 precedes plan-review R3 and reads three points, answered in §4 — how the
derived copy is kept current (the driver's decision, rung 2), which reader reads the pair and which the copy, and
that *disappear* under `display: none` is CSS Animations 1 §2's element rule on the reconciler's channel. Routed to per-PR memos and not in this umbrella: L1 as the
style generation's counterpart, with the counters' form, and the timing of the re-prepare's deletion (BX-2's memo), one "does this generate
a box" predicate (BX-3's and LC-1c2's memos).

**Plan-review R3 (2026-12-06, on `cff94389`)**: CRIT 0 / IMP 5 / MIN 15 / FP 2 after dedup; all 20 fixes are
applied in rev 2.4. FP1 (`host/` only marshals `pseudoElt`; parsing it is the slot's) and FP2 (an anonymous box's
copy is derived after the animation sample: the base already derives that way, R3's citation
`anonymous_table.rs:150-153`, `grid.rs:91`) need nothing. R3 confirmed R2's F1–F23 as landed and this file as a
verbatim move. This block was written here at rev 2.4; it was never in the memo.

| Fix | What | Where |
|---|---|---|
| F1 | today's name joins generated text with the child separator ("x y z"), a defect against ACCNAME's MUST; BX-3 removes the separator next to generated text (named behaviour change); the generated-text node's identity derives from the target ID | header; §2 I-source × I-public; §3 ACCNAME row; §4 "Generated content"; §5 BX-3; §5.3 accessibility; C-a11y-gen |
| F2 | the pair resolves independently of the origin's own `display`; the guard goes with BX-3's removal; outcome *disappear* | §4 "The box", the `display: none` item; §5 BX-3 (change and Removes); C-gcs-pseudo, C-none-self (new) |
| F3 | I-writer split: relation / provenance / inverse denied by type; the derived `ComputedStyle` copy single-writer by phase rule, type-level denial on the existing slot `#11-ecs-component-write-capability`, interim cell | §2 I-writer, I-writer × I-source; §4 table, condition 1, "Structural enforcement"; §7 table; C-copy-writer (new) |
| F4 | pair data is two facts with one writer each; resolution clears content by a query over holders without pair style | header; §2 I-writer, I-writer × I-source; §4 table, "One reconciler per fact", contract; §5 BX-3; C-fallback-gen |
| F5 | the routed items and their receivers are live text | §5 "Routed to per-PR memos" (a)–(f); §5 BX-2 (change and Removes), BX-3, BX-4; §4 "Style generation", "How the derived copy is kept current", "Other readers"; §5.1 rows (re-prepare; L3, L1 ↔ BX-2; LC-1); §7 proposal 8 |
| F6 | the CSSOM View row covers the mapping rule only; a script-facing hit query is not this program's | §3 CSSOM View 1 §5 row |
| F7 | the reconciler acts only where the pass completed; a structural stop is not reconciled | §4 "One reconciler per fact", contract; §5 "Routed" (f) |
| F8 | *disappear* for a destroyed origin is delivered by teardown, not by the style pass | §4 contract |
| F9 | *continue* defined; a first resolution or one after *disappear* is a fresh target; no new outcome name | §4 contract; §7 proposal 9 |
| F10 | the pair's style has the two ordered writers of an element's `ComputedStyle`; the copy is derived after both | §2 I-writer; §4 table, "How the derived copy is kept current"; C-copy-writer |
| F11 | trigger and re-eval of the two slots as the ledger has them | §7 table; §9 |
| F12 | accessibility reads generated text from the pair's content on the originating element, not through `PseudoBoxes` | header; §2 I-source × I-order; §3.1; §4 table, "Generated content", "The single entry"; §5 BX-3; §5.2; C-a11y-labelledby-hidden; §5 "Routed" (e) |
| F13 | BX-4 owns the anonymous half of the derived copy | §5 BX-4; §4 "How the derived copy is kept current"; §5 "Routed" (a) |
| F14 | which comments number without a stage | §3 trailing paragraph |
| F15 | the outcome under `display: none` applied to the pair is a rung-2 reading | §3 CSS Animations 1 §2 row; §4 the `display: none` item |
| F16 | Display 3 §2.5: `contents` computes to `none` on unusual elements; the placement of generated text in the tree is elidex-defined | §3 rows (Display 3 §2.5, Content 3 §1.1); C-a11y-gen; §9 |
| F17 | "one contract, two reads"; a proposal for the architect's row | §4 "Style generation", "How the derived copy is kept current"; §5.1 L3, L1 ↔ BX-2; §7 proposal 10 |
| F18 | the asymmetry of an unassigned light child (its own target continues, its `::before` target disappears) | §5.1 ADR 30 row; C-unassigned-gen |
| F19 | the slot of PM 1510 is on hold in the ledger | §5.1 slot row; §5.3 (c) |
| F20 | "fact 2 and ruling item 6" of the raw-primitives ruling | §4 "Structural enforcement" |

The architect's structural review of rev 2.3 (`reviews/2026-12-render-constructs-out-of-dom-tree.md-cff94389.md` r1,
PASS): its notes 1 and 2 and its item for plan-review are the memo's §5 "Routed to per-PR memos" (a), (c) and (d).
The sentence that closes the R2 block above ("Routed to per-PR memos and not in this umbrella …") is history: the
live list is the memo's (R3 F5). Readings the driver's fix decisions did not specify, made at rev 2.4: *replace*'s
"ceased and was declared again" is qualified "within the pass" so that it does not contradict F9; the F-4 check
and the structural-stop detail sit in routed (f) with the reachability of *replace*; line citations that differ
from R3's records are in the memo's §9.

**Step 4.5 on `1a9dbf15`** (focused re-review of the rev 2.4 delta: CRIT 0 / IMP 2 / MIN 8; F1–F20: 18 applied, F9
and F17 partial, closed by N-2 and N-5). All ten are applied in rev 2.4.1, with PM 1590 and PM 1591.

| N | What | Where |
|---|---|---|
| N-1 | generated text mirrors box generation: resolution writes where it visits and clears the content of each holder it did not visit in a completed pass (structural-stop exception); routed (e) answered | header; §2 I-writer (c), I-writer × I-source; §4 table "Generated text", "One reconciler per fact", the `display: none` item; §5 BX-3; §5 "Routed" (e); C-a11y-labelledby-hidden, C-none-self |
| N-2 | outcomes keyed on routed (c)'s predicate; a disappeared target publishes nothing until it generates again, then fresh | §4 the `display: none` item, contract; §7 proposal 9; C-none-self, C-anim-target |
| N-3 | the pair's style has one writer per phase window; shell order at `78c34407`; animated `content` is slice 5's | header; §2 I-writer (c); §7 proposal 9 |
| N-4 | the phase capability gates I-writer (a) only | §2 I-writer × I-phase |
| N-5 | "one contract, two queries" = the two box-construction queries; "pair readers / copy readers"; the X32 pair no longer called "two reads" | §4 "Pair readers / copy readers", "Style generation", "How the derived copy is kept current"; §5 "Routed" (a); §5.1 L3, L1 ↔ BX-2; §7 proposal 10 |
| N-6 | F12's reversal of rev 2.3's "only generated text is read through the box side"; §7 intro names the p9 clause | header; §7 intro |
| N-7 | Display 3 §2.5: Touch adds the style pass; implementation state to BX-3's memo | §3 row; §5 "Routed" (f); §9 |
| N-8 | BX-3's inputs list refers to §5.3 (a)–(c) without its own letters (this file's §8.1 is verbatim and keeps "BX-3 (c)") | §5 BX-3 |
| N-9 | `names.rs:126-135` (push `:132-135`); `generated_content.rs:106-108` | §3 ACCNAME row; §5 BX-3; §5.3; §5 "Routed" (e); C-a11y-gen; §9 |
| N-10 | "except under a structural stop" | §4 "One reconciler per fact" |

PM 1590 (1): the sentence after PM 1410's quotation (§4 "Home of the box relation"); (2): the home of generated
text in the §4 table; proposal 10 applied in `dependency-order.md` v23 (§7). PM 1591: X32 is the receiver of the
copy's writer rule (§2 I-writer (b), I-writer × I-phase; §4 condition 1, "Structural enforcement"; §7 table;
C-copy-writer). Readings added at rev 2.4.1: at a visited origin whose pair generates no box (routed (c)), resolution removes
it (the clearing covers holders it wrote nothing to, not only unvisited ones); C-none-self also changes `content`
and re-shows `p`; routed (e) keeps its row, marked answered, so the letters of (f) and the references stay.

**Second Step 4.5 on `6727ee74` (rev 2.4.2).** CRIT 0 / IMP 1 / MIN 5. NF-2: the contract publishes at most one outcome per pass, nothing for a target that stays disappeared (§4). NF-3: "a pair that generates no box" replaces "an element that generates no box" (§4 table, the `display: none` item). NF-4: removal at a visited origin is keyed on routed (c) (§4 table, §2 I-writer × I-source). NF-6: CSS Display 3 §2.5 quoted in full. NF-5 is folded into NF-1. NF-1 (the box-generation predicate has more callers than ruling (b) item (2)'s one call site) is held for the architect's ruling on that item's wording (PM, 2026-12-06). NF-1 applied at rev 2.4.3 per PM 1595 (`rulings/2026-12-06-replaced-origin-suppression-one-predicate.md` r1: 2′, 3′, item 6; NF-5 with it): §4 contract table (replacedness row), §4 "The box" and the outcome key, §2 I-writer (c), §3 Pseudo 4 §4.1 row, §5 "Routed" (c) (callers, home, item 6), §5.1 slot row ((2′), (3′), (6)), §6 C-idem, new C-replaced-gen and the slot's defer row, §7 intro and proposal 9's clause.

**Final focused check on `f7036350` (rev 2.4.4).** CRIT 0 / IMP 1 / MIN 5. NF3-3 (C-a11y-labelledby-hidden wording), NF3-4 (the visited-origin removal in "One reconciler per fact" and the BX-3 row), NF3-5 (C-replaced-gen: the instance check is slice 5's), NF3-6 (header clause for rev 2.4.2) applied. NF3-1 (the predicate's inputs cannot see a `display: none` ancestor) and NF3-2 (element and pair forms) are held for the architect's ruling on 2′'s wording (PM, 2026-12-06). NF3-1 / NF3-2 applied at rev 2.4.5 per PM 1600 (`rulings/2026-12-06-box-generation-predicate-forms-and-inputs.md` r1: 2″ replaces 2′, item 7 added): §5 "Routed", (c) rewritten to 2″-a (R, the element form, the pair form; the suppression in R), 2″-b (five input sources; the walking caller passes the parent's R, the style walk R = false under `none`), 2″-c (callers per form), 2″-d (LC-1c2's question) and item 7; §4 replacedness row, "The box", the `display: none` item and the outcome key; the LC-1 counter reader; §3 Pseudo 4 §4.1 row; §5.1 replaced-origin slot row ((2″), (3′) read as R's clause, (7)) and LC-1 row; §7 proposal 8 (third line), the defer row and the §7 intro (v25); header.

**Focused check on `fdce1560` (rev 2.4.5; its fixes are rev 2.4.6, `52ee0cf8`).** CRIT 0 / IMP 0 / MIN 5. The check found NF3-1 … NF3-6 applied (rev 2.4.4 and 2.4.5). Its five MINs: N4-1 (§3 Lists 3 §4.5 row: receiver LC-1c2's memo), N4-2 (replaced descendants' counters: rung-2 reading, §5 "Routed" (c)), N4-3 (header and §5.1 slot row: "one function of the module"), N4-4 (box construction's own-box omission added to the element form's callers, §5 "Routed" (c); routed (c) is the authoritative caller list by 2″-c), N4-5 (§7 proposal 8: `box_generation` takes the parent's R), all applied in rev 2.4.6 by the driver. Plan-review converged: no CRIT or IMP open.

**Pre-push /code-review xhigh on `25d7cd4d` (rev 2.4.7).** IMP 5 / nit 9 (`handoff/layout/render-constructs-prepush-25d7cd4d.md`), applied as the driver decided them (`…-decisions.md`, same directory; PM 1733 resume). Sections are the memo's.

| Item | What | Where |
|---|---|---|
| IMP-1 | the visited-origin removal is resolution's (the pair's content) only; the style stage removes the pair's style only from holders a completed pass did not visit (R3 F2) | §2 I-writer × I-source |
| IMP-2 | the predicate module is created by the first slice that lands with a caller (the PM 1561 slot's PR or BX-2) with R and G_el, BX-3 adds G_pair; that slice's memo picks the crate, agreed with BX-3's and LC-1c2's; forbidden form (y) meanwhile. Memo text only: the items of PM 1595 and PM 1600 are unchanged | §5 "Routed" (c); §5 BX-2; §5.1 PM 1510 slot row, replaced-origin slot row ((3′)'s "home of that time") |
| IMP-3 | BX-1 defines roots positively (document roots by a component query), so the parentless W2 wrapper is never a root; C-roots' BX-1 part is the roots | §2 I-author × I-node, I-window × I-node; §5 BX-1; §6 C-roots; §7 browsing-context row |
| IMP-4 | the re-prepare in `PipelineResult::hit_test` (`elidex-shell/src/lib.rs:278` at `78c34407`) is BX-2's to remove; a hit reads the last completed pass's output and drops an entity that is not alive or not connected | §2 I-phase × I-public; §4 public-target row, condition 2; §5 BX-2 Removes; §5.3 hit results, invalid-window list; §6 C-neutral, new C-hit-stale |
| IMP-5 | "zero versions" = DOM-tree versions (`inclusive_descendants_version`) and dispatcher events | §2 I-author; §5 BX-5; §6 C-window |
| nit 6 | the hoisted fixup visits exactly the parents dispatch reached | §5.4; §6 C-window sub-cases |
| nit 7 | both walks drop the completion signal today (`walk.rs:382-385`, `generated_content.rs:166`); resolution's structural-stop detection to BX-3 | §4 "One reconciler per fact"; §5 "Routed" (f) |
| nit 8 | the pair's own `display: none` | §6 C-idem |
| nit 9 | CSSOM §7.2 step 3's conditions and step 3.2 in the host comment. The `CSSOMString?` conversion's receiver: `#11-nullable-domstring-undefined-is-null`, widened to operation arguments (PM 1735); `#11-get-computed-style-pseudo-element` stays on the algorithm side | `elidex-js/src/vm/host/css_style_declaration.rs` doc of `native_window_get_computed_style`; §4 (the `getComputedStyle` reader) |
| nit 10 | K7's full path; the stale base remarks dropped; §9 revision range | §1.3 K7; §9 |
| nit 11 | header revision SHAs (rev 2.3 = `11ef2a61`, rev 2.4.6 = `52ee0cf8`); fold-in clauses for 2.4.4, 2.4.6, 2.4.7; the 2.4.6 block above | header; this file |
| nit 12 | `walk.rs:185-200`; `names.rs:120-123`; `grid.rs:247` labelled by commit; `collect.rs:293` | §4 the `display: none` item; §5 BX-3; §6 C-reprepare; §5.1 line-box row |
| nit 13 | LC-1's element side asks G_el or R per 2″-d; one root term ("the rendering root") | §5 "Routed" (c); §5.1 LC-1 row; §4 "Other readers of the pair" |
| nit 14 | the generation rule's code stays in `elidex-style` with no writer; box construction writes under its capability | §4 "Home of the box relation" |

Also at rev 2.4.7: the text-characterdata line (`dependency-order.md` §4 CharacterData row, v26 / v27; PM 1630, PM 1631): BX-3's generated text is a scalar producer, no ordering edge, the later lander adapts (§5.1, new row).

**Step 4.5 on `efc802c0` (rev 2.4.8).** CRIT 0 / IMP 4 / MIN 3 (`handoff/layout/render-constructs-step45-efc802c0.md`), applied as the driver decided them (`render-constructs-prepush-25d7cd4d-decisions.md`, section "Step 4.5 on efc802c0", same directory). Sections are the memo's.

| Item | What | Where |
|---|---|---|
| S45-1 | condition 2 is the ruling's text again ("After invalidation no old geometry or target is returned"), with no exception inside it | §4 condition 2; §2 I-phase × I-public |
| S45-2 | no "last completed pass" output and no hit-time copy: the hit boundary is a geometry reader that, in the invalid window, brings layout up to date through the same entry the other geometry readers use, then answers. The memo had no such entry and the code has none (`layout_query.rs` reads `LayoutBox` as found; X01 is open), so BX-2's memo pins it: one entry shared with X01's script reads, its call in place of `lib.rs:278`, and which lands it first — since PM 1740, whichever of BX-2 / X01 lands first creates it (memo §5.1 X01 row) | §4 public-target row; §5 BX-2 Removes; §5.3 hit results, invalid-window list; §5.1 X01 row; §6 C-hit-stale |
| S45-3 | the generation rule stays in `elidex-style` with no writer and calls G_pair; G_pair lives in the predicate module, whose crate the first creator picks; the paragraph is marked memo text | §4 "Home of the box relation" |
| S45-4 | the creator rule at every party: BX-2 (whichever of the four lands first), the PM 1561 slot ("agreed with BX-3's and LC-1c2's memos"), (3′)'s home of that time, a creator line for the prerequisite PR, §7 proposal 8's fourth line; each form lands with its first caller | §5 BX-2, "Routed" (c); §5.1 PM 1510 slot row, replaced-origin slot row; §7 proposal 8 |
| S45-5 | Not neutral at the hit boundary, in two slices (driver, `aad4168b`): a removed element stops being a hit target at BX-1 (positive roots; `hit_test.rs:86` walks `root_entities()`), a moved element is hit at its new place at BX-2 (the flush) | §5 BX-1, BX-2; §6 C-hit-stale, C-neutral |
| S45-6 | the `find_roots` fallback under positive roots: no Document, no root; production parses create the Document; fixtures that lack one are BX-1's change | §5 BX-1 |
| S45-7 | one term: "rendering root" = the Document entity the pass renders, identified by BX-1's root component | §5 "Routed" (c); §5 BX-1; §7 browsing-context row |

**IMP-4 re-decided.** Rev 2.4.7 had the hit boundary answer from the last completed pass's output, owner-transferred, with a liveness / connectedness check, as an exception inside condition 2. Step 4.5 found that this made an exception to a user-approved ruling condition (PM 1410, condition 2; S45-1) and needed a hit-time copy of laid-out data with no home, writer or owner in the §4 table (S45-2). The driver's new decision keeps condition 2 as the ruling wrote it and makes the hit boundary a geometry reader that flushes through the shared entry: no copied state (Concurrency by ownership: the main thread stays the single writer, the reader asks for the phase), no side-store (Ideal over pragmatic), and the hit target is what is rendered now. `lib.rs:278`'s re-prepare stays BX-2's to remove; the flush replaces it.

**Step 4.5 on `aad4168b` and `a1427653` (rev 2.4.8 / 2.4.9, driver).** N5 (`handoff/layout/render-constructs-step45-aad4168b.md`): N5-1 → PM 1740 (§5.1 X01 row, §5.3, §7 proposal 11); N5-2 header and the S45-5 row; N5-3 C-roots (BX-1's display-list change); N5-4 Routed (c) caller list; N5-5 C-teardown; N5-6 revision list; N5-7 the rendering root's Document. N6 (`…-step45-a1427653.md`): N6-1 "the entry that publishes layout (the frame's function)" at four sites, "names no such entry" removed; N6-2 "the other side's owner", "X01 (FU-4)"; N6-3 header fold-in and this block; N6-4 the S45-2 row; N6-5 BX-1 row and C-roots owner; N6-6 "until BX-3"; N6-7 "a box-only entity not yet reclaimed" (the ruling's words read so that an element's own `LayoutBox` stays X01's defect — reported to the PM).

**Pre-push /code-review round 2 on `f0431c6b` (rev 2.4.10).** IMP 6 / nit 0 (`handoff/layout/render-constructs-prepush-f0431c6b.md`). Items 3–6 applied as the driver decided them; items 1–2 (R's base case and Text members; R's replaced clause against IBP I1) changed ruling text of PM 1600 2″-a, so they went to the PM, and PM 1745 decided them (row 1–2, applied in `d92e9568`). Sections are the memo's.

| Item | What | Where |
|---|---|---|
| 3 | one entry publishes layout: `re_render`'s frame, the initial build (`pipeline.rs:378-387`, its own `layout_tree` call at the base) and the paged path become callers of the one function (PM 1740; One issue, one way); paged layout is a mode of it; each call's content is the creating side's memo's | §4 "Box construction is a phase of every entry"; §6 C-window |
| 4 | the predicate module identifies the rendering root through one accessor: `EcsDom::document_root()` (`dom/mod.rs:532`) until BX-1, whose root component changes the accessor's body, not the module; the browsing-context slot later picks which Document; no edge. Memo text; which slice creates the module is unchanged | §5 "Routed" (c); §7 browsing-context row |
| 5 | BX-1's second named change: a removed element is no longer laid out (`find_roots`, `layout/mod.rs:450-455`), so its `LayoutBox` keeps old connected geometry for the seam's fallback (`geometry.rs:256-261`) and the scroll extent (`content/scroll.rs:133-141`). Receiver `#11-layout-box-retained-after-display-none` (PM 1561): the cell is "passes once fixed", no edge — PM 1561 orders that slot before BX-2 only, and §5.1 requires its plan to state the "drops out of the flat tree" case (wording N7-6) | §5 BX-1; §6 C-roots |
| 5 (§5.1) | the slot's plan also states how its stage finds an element that no walk reaches (a removed element): a query of `LayoutBox` holders, as generated-content resolution finds its holders; receiver the slot's plan (routed per PM 1744). Moved out of the 1–2 row at N7-6 | §5.1 PM 1561 slot row |
| 6 | the rendering root (the Document) is a box member and the box root, as `layout_root`'s "Document root" branch (`layout/mod.rs:517-527`); it is the one member without `ComputedStyle`; `<html>` stays a non-root | §4 table (`BoxRelation`, member style) and the member paragraph; §5.4; §6 C-root |
| 1–2 | PM 1745 (ruling `rulings/2026-12-12-box-generation-predicate-base-case-and-replaced-gate.md` r1, A–F; corrects PM 1600 2″-a) applied: R(rendering root) = true, G_el without the root branch, the Text form G_text, input (iii) reworded, R's replaced clause reads IBP's answer (F4 minus I1's exemption, written in IBP only; an earlier creator includes the same exemption) | §4 replacedness row, member paragraph, pseudo-box item; §5 "Routed" (c); §5.1 replaced-origin slot row; §7 replaced-origin row and proposal note; header |

**Step 4.5 on `d92e9568` (rev 2.4.10, driver).** N7 (`handoff/layout/render-constructs-step45-d92e9568.md`), CRIT 0 / IMP 3 / MIN 6. Applied as the driver decided them; sections are the memo's.

| Finding | What | Where |
|---|---|---|
| N7-1 | every member but the rendering root and Text members carries `ComputedStyle` (the style pass skips non-elements, `elidex-style/src/walk.rs:143-145` at `78c34407`); "the one member without" dropped; a member without style is a Text or the root | §4 table (member style row) and member paragraph |
| N7-3 | the rendering-root accessor keeps returning the Document `create_document_root` registered (`EcsDom::document_root()`) until the browsing-context slot replaces the choice; BX-1 only marks it as a root and does not choose among several Documents | §5 "Routed" (c) (the term and the accessor paragraph); §7 browsing-context row |
| N7-4 (wording) | (2″) counts the clauses as R and the pair form's two own clauses (F of PM 1745) and the forms as G_el, G_pair, G_text; the (c) label is "Clauses and forms (2″-a; A–C, F of PM 1745)" | §5.1 replaced-origin slot row (2″); §5 "Routed" (c) — superseded at `2ed8ac37` by PM 1749 (the parts wording, the paragraph below) |
| N7-5 | "every entry" → the entry that publishes layout / every caller of the entry; the rev 2.4.10 claims "paged layout is a mode of the one function" and "none keeps its own `layout_paged`" removed; the paged path's code at `78c34407` stated (`page.rs:207-230`, `paged.rs:181`, `:202`, `layout/mod.rs:377-384`, `:421-436`; `layout_paged` test callers only) | §4 heading and paragraph; §5 BX-2 row; §5.1 L1 reader-projection row; §5.3 hit results; §5.4 hoist; §6 C-window, C-reprepare; header |
| N7-6 | BX-1 row: a requirement on the PM 1561 slot's plan, not a fact; record: the unreached-element sentence in its own row, the 1–2 intro updated | §5 BX-1; this record's round-2 block |
| N7-7 | IBP: what was read (I1, `:244-245`, `:1214`; spec-fixed content sources `:1216-1224`) and what was not (F4's row `:1174`, the final home) | §4 replacedness row |

PM 1749 (rulings `rulings/2026-12-12-paged-entry-not-publishing.md` r1 for N7-2; `rulings/2026-12-12-box-generation-predicate-cause-homes.md` r1 for N7-4's count and G_el's condition, N7-8, N7-9; `dependency-order.md` v39) applied in the commit after `4152490b` — where: paged is a separate entry that does not publish; two rules (one entry publishes layout; box construction is a phase of every caller that runs layout); the paged exit invalidates the screen pass and the box relation's view, style generation included; overwrite receiver `#11-paged-layout-overwrites-shared-components` → §4 entry paragraph; §5 BX-2 row; §5.1 L1 reader-projection row and X01 row; §5.3 hit results and invalid-window list; §5.4 hoist; §6 C-window (paged-exit sub-case), C-reprepare; §7 new slot row and proposal 11; header. The predicate as parts M, S, C, R and three forms, count out of the invariant, M in G_pair and G_text, S(Text) empty today, item 7 restated → §5 "Routed" (c); §5.1 replaced-origin slot row (1), (2″), (3′), (7); §4 replacedness row, member paragraph, pseudo-box item; §7 replaced-origin row and proposal note; header.

**Step 4.5 on `2ed8ac37` (rev 2.4.10, driver).** N8 (`handoff/layout/render-constructs-step45-2ed8ac37.md`), CRIT 0 / IMP 1 / MIN 2. Applied as the driver decided them; sections are the memo's.

| Finding | What | Where |
|---|---|---|
| N8-1 | the paged exit closes the exposure of the *published* products only (the screen pass and the box relation's view); readers of the overwritten components themselves (script geometry getters until X01, `getComputedStyle`, `re_render`'s transition baseline, `elidex-shell/src/lib.rs:638-639`, `animation.rs:17-30`, `:36-54` at `78c34407`) are the overwrite's consequence and belong to `#11-paged-layout-overwrites-shared-components`; none happens in production today (`build_paged_pipeline` is `#[allow(dead_code)]`, callers in `#[cfg(test)]` only) | §4 entry paragraph; §6 C-window paged-exit sub-case; §7 paged slot row; header |
| N8-1 (c) | answered (architect, ruling file `rulings/2026-12-12-paged-entry-not-publishing.md`, its last item; the ruling's content and version unchanged) — applied in the commit after `5788c06d`: the baseline belongs to item 4, the overwrite slot; item 3 closes the exposure of reads through the publishing entry; the slot covers every path where the next screen pass reads an overwritten component as input (the transition baseline first; state that persists across passes); trigger before the paged entry gets a production caller | §4 entry paragraph; §7 paged slot row; header |
| N8-2 | today's invalidation covers geometry writes only; when `paged.rs:136-152` returns early, print `ComputedStyle` (`page.rs:223`) is written while the screen pass stays published; the early-return fixture is a requirement on BX-2's per-PR plan | §4 entry paragraph; §6 C-window paged-exit sub-case |
| N8-3 | the N7-4 (wording) row marked superseded at `2ed8ac37` by PM 1749 | this record, the `d92e9568` block |

**PM 1750 successor predicate ruling (rev 2.4.10, commit after `5788c06d`).** `rulings/2026-12-12-box-generation-predicate-participation-and-own-box.md` r1 (PM 1750; `dependency-order.md` v40) succeeds `rulings/2026-12-12-box-generation-predicate-cause-homes.md` r1 (PM 1749) for the predicate; PM 1749's paged ruling (`rulings/2026-12-12-paged-entry-not-publishing.md` r1) is not superseded. The PM 1749 paragraph above, for its predicate half (parts M, S, C, R; forms G_el, G_pair, G_text; S(Text) empty today), is superseded by this block. This block is in turn superseded by the PM 1753 block below where PM 1753 changes it: the formula is no longer ruling text (it is memo text owned by Layout, first version = this block's items with the second opinion's findings applied), and item 8's two mappings "style pass continue / disappear → P" and "the PM 1561 slot's key → B" are withdrawn; the item 8 row's other mappings and the other rows stand as the formula's first version.

| Item | What | Where |
|---|---|---|
| items 1–2 | per subject (element, pair, Text) P (participates) and B (own box = P ∧ `display` is not `contents`; B(T) = P(T)); `display: contents` once, in B; P from M, S, Cp and the parent's D; D(X) = rendering root or P(X) ∧ ¬Cc(X), D(rendering root) = true | §5 "Routed" (c); §5.1 replaced-origin slot row (2″); §4 pseudo-box item, crate paragraph; header |
| item 3 | replacedness is IBP's one content-source decision read two ways, Cc (content source is not the flat-tree children) and Cp (the pair is suppressed); `button`: Cc false, Cp true if F4 answers it replaced; `input`: Cc true; requirement on IBP's plan (two readings) | §4 replacedness row; §5 "Routed" (c) and its receiver column; §5.1 replaced-origin slot row (1), (3′); §3 Pseudo 4 §4.1 row; §7 replaced-origin row |
| item 4 | S(Text)'s specified cause (white-space-only sequence in a flex / grid container) stays at text-sequence assembly; a Text with B true is a candidate member; home when moved: S(Text) | §4 member paragraph; §5 "Routed" (c) |
| item 5 | top layer outside the parts, receiver `#11-dialog-top-layer`; `content-visibility`, fixup-discarded boxes, collapse are other stages | §5 "Routed" (c); §5.1 replaced-origin slot row (2″) |
| item 6 | M false for a non-element directly under the Document | §5 "Routed" (c) |
| item 7 | a new cause goes where its meaning fits (M, S, Cc / Cp); one that fits none returns to the architect | §5 "Routed" (c); §5.1 replaced-origin slot row (7) |
| item 8 | callers: P — content keep / clear, style pass continue / disappear, `counter()` reads; B — box construction's own box, the PM 1561 slot's key, counter set / reset / increment; D — descent to children | §5 "Routed" (c) (authoritative list); §4 Generated text row, I-writer × I-source, outcome contract, LC-1 reader item; §5 BX-2 row; §5.1 PM 1561 slot row, LC-1 row (requirement on LC-1c2's memo); §3 Lists 3 §4.5 row; §6 C-idem and C-counter-nobox (pair with own `display: contents`), C-a11y-labelledby-hidden; §7 proposals 8, 9 |
| differences | the four answers that differ from PM 1749 (pair with `display: contents`; pair when F4 answers `button` replaced; script-added children of `input`; counters of a `contents` element) | §5 "Routed" (c) |
| v40 | the `dependency-order.md` predicate row | §7 proposal note |

**PM 1753 (rev 2.4.10, commit after `fbefa0ce`).** `rulings/2026-12-12-box-generation-predicate-invariants-and-memo-ownership.md` r1 (PM 1753; `dependency-order.md` v41, rows :48 and :121) replaces the PM 1750 ruling as a whole: the ruling fixes six invariants, and the formula is memo text owned by Layout. Code facts read at `78c34407`.

| Item | What | Where |
|---|---|---|
| A (six invariants), B (memo ownership) | the six invariants stated; the formula lives in §5 "Routed" (c) until the memo of the PR that first creates the module exists, then there; first version = PM 1750's formula with findings 2, 3, 5, 6, 8, 9 applied; later gaps are memo deltas, back to a ruling only when an invariant changes, an IBP / slice 5 / LC-1 contract moves, or the top layer is implemented; the "memo text, not ruling text" and "successor of PM 1750" framings removed | §5 "Routed" (c) heading, top layer, new cause, creator and accessor paragraphs; §5.1 replaced-origin slot row (2″), (7); header |
| C (two withdrawn mappings) | whether a pass derived a box = the set of members the completed pass constructed (counterexample: a `display: table-column`'s child, B true, discarded by fixup); the PM 1561 slot's key no longer B(E), so the slot's PR is no creator by its key (three creators remain); a style target's continue / disappear = comparison with the previous publication, P one input, P false does not remove the target identity (receiver: the animation umbrella's slice 5, L1, PM 1503 / PM 1508) | §5 "Routed" (c) callers list and "Not predicate questions"; §5.1 PM 1561 slot row; §5 BX-2 row; §4 outcome contract; §7 proposal 9 |
| finding 4 | the four (Cc, Cp) combinations, `img` with alt text = (true, false) (HTML §15.4.2); formula unchanged | §5 "Routed" (c) replaced paragraph |
| finding 5 | a pair's box construction asks B and P; where B is false the content is generated Text members that map back to (origin element, kind) by the provenance reverse lookup | §4 Generated text row, pseudo-box item, generation-rule paragraph; §5 "Routed" (c); §5 BX-3 row |
| finding 6 | B(T) is eligibility to enter assembly; an empty Text generates no text sequence (CSS Display 3 §1) | §5 "Routed" (c) Text paragraph |
| finding 8 | direction of D: a pair's P reads P(origin) and Cp(origin); no pair call nested inside D(origin); a pair has no M of its own | §5 "Routed" (c); §4 pseudo-box item |
| finding 9 | divergence (i) holds: `content: normal` stays `Normal` (`elidex-style/src/resolve/box_model/mod.rs:408`, `:416`, `:421`; compensated at `pseudo.rs:59-63`); divergence (ii) holds: `generated_content.rs:115-120` returns before the pseudo-content resolution `:158-162` (cited `:124-127` until N10-2), and the spawner is guarded only by the origin's `display: none` (`walk.rs:185-186`), so a pair with its own `display: contents` loses its text today; SVG / MathML normalization: divergence (iii), added by N10-4 below | §5 "Routed" (c) divergences paragraph |
| findings 7, 10 (requirements on other memos) | LC-1c2: a counter read can have side effects (Lists 3 §4.7), a `contents` element's `counter-reset` creates no scope, replaced elements' descendants are undefined (§4.5) with elidex's choice by B (N4-2's sentence rewritten); IBP: the four content-source cases and a per-element table | §5 "Routed" (c) and its receiver column; §5.1 LC-1 row; §4 replacedness row; §7 proposal 8 third line |
| v41 | the `dependency-order.md` predicate row | §7 proposal note |

**Step 4.5 on `fbefa0ce` (rev 2.4.10, driver).** N9 (`handoff/layout/render-constructs-step45-fbefa0ce.md`), CRIT 0 / IMP 2 / MIN 4. Applied as the driver decided them, in the same commit as the PM 1753 block; sections are the memo's.

| Finding | What | Where |
|---|---|---|
| N9-1 | a `display: contents` origin's pair is asked as any other pair; its B follows its own `display` (CSS Display 3 §2.5, `valdef-display-contents`) | §5 "Routed" (c); §4 Generated text row |
| N9-2 | a pair with its own `display: contents` (P true, B false): its content is generated Text members, box parent = nearest ancestor box, mapped back to (origin element, kind) by the provenance reverse lookup; the shape is a requirement on BX-3's per-PR plan | §4 Generated text row, pseudo-box item; §5 BX-3 row; §5 "Routed" (c); §6 C-idem, C-counter-nobox |
| N9-3 | the rendering root is "used by D", not R | §5 "Routed" (c) |
| N9-4 | `getComputedStyle` reads the overwritten style only until X01 (the geometry getters' clause); after X01 ruling item 3 closes it; the slot keeps next-pass inputs | §4 paged entry paragraph; §7 paged slot row |
| N9-5 | P wording: "stops participating", "participates (P) in this pass", "participated (P) in the previous publication" | §4 `display: none` item, outcome contract |
| N9-6 | the prerequisite's creator line asks B, which reads P and so Cp, consistent with (c)'s call-site list | §5.1 replaced-origin slot row; §5 "Routed" (c) creator paragraph |
| C-a11y-gen (driver) | the cell moves to a non-replaced `span role="button"` (expected name "xyz" after BX-3); a `button` sub-case whose expectation follows IBP's Cp answer ("xyz" or "y"), owned by IBP | §6 C-a11y-gen |

**Step 4.5 on `db3d2f07` (rev 2.4.10, driver).** N10 (`handoff/layout/render-constructs-step45-db3d2f07.md`), CRIT 0 / IMP 1 / MIN 4. Applied as the driver decided them, in one more rev 2.4.10 commit; sections are the memo's. Code facts read at `78c34407`.

| Finding | What | Where |
|---|---|---|
| N10-1 | the cross-lane contract text returns to the standing contract: disappear → cancel (ruling (c) item 3, PM 1576; the memo's "Identity and lifetime are decided here (X33, BX-3)"). Kept from PM 1753: continue / disappear is judged by comparison with the previous publication, not by P alone. Removed: "effect by effect as slice 5 decides" and "not cancelled for that P alone" (rev 2.4.10's first commit). Added: the exception question below, pending | §4 `display: none` item and outcome contract; §7 proposal 9 |
| N10-1 exception question with the architect | whether an animation whose last sample sets `display: none` is an exception to disappear → cancel (second opinion finding on PM 1750, table 3 of PM 1753); went to the architect via the PM under PM 1753 B. **Answered by PM 1757** (block below): not an exception; the judgment's input is the style without the animation and transition origins | §4 outcome contract |
| N10-2 | divergence (ii)'s pseudo-content resolution is `generated_content.rs:158-162` (`:124-128` is the `is_list_tag` probe) | §5 "Routed" (c) divergences; this record's PM 1753 finding 9 row |
| N10-3 | the S(Text) home clause dropped: whether a text sequence forms is the later stage's writer's (PM 1753 invariant 3), and moving the flex / grid rule into the predicate would change that invariant, so it returns to a ruling (PM 1753 B) | §4 member paragraph; §5 "Routed" (c) Text paragraph |
| N10-4 | divergence (iii) holds: an SVG / MathML element keeps a computed `display: contents` (`walk.rs:95-126`, namespace test `:98`; `resolve/mod.rs:189-195`, arm `:192`); a style fact read by S and B, receiver the predicate's memo (BX-3's per-PR plan, or the first creator's memo); the routing to IBP's Appendix B question and the "not read" mark removed | §5 "Routed" (c) divergences |
| N10-5 | the side effect belongs to the `counter()` read that P permits (Lists 3 §4.7), not to P; the predicate stays pure (invariant 1) | §5 "Routed" (c) LC-1c2 requirement |

**PM 1757 (rev 2.4.10, commit after `48ffb3f1`).** `rulings/2026-12-12-generated-target-disappear-reads-base-style.md` r1 (PM 1757; `dependency-order.md` v42, row :123) answers the N10-1 exception question: option B, not an exception. Code facts read at `78c34407`.

| Item | What | Where |
|---|---|---|
| 1 | no exception and no list of exceptions; disappear → cancel stands; the pending sentence replaced by the answer | §4 outcome contract; header |
| 2 | the generation history compares on pre-sample values (the style without the animation and transition origins): own sample to `display: none` → continue; author style or ancestor `none` → disappear, cancel. P as the history's input is evaluated on those values | §4 outcome contract (the P-input sentence, the answer, the Disappear rule); §4 `display: none` item; §7 proposal 9 |
| 3 | the same rule for the pair's `content` and an ancestor's `display` (the originating element's included — a reading); grounds written in two tiers: spec for `display` (CSS Animations 2 §2.1 `#owning-element` and its Note; CSS Display 4 §2.9 `#display-animation`, both looked up with webref; Stage 5 A4-1 corrected the second: §2.9 governs inertness, not termination, so Animations 2 §2.1 is the only spec-tier source), design principle for the rest (an effect's output is never an input to its own target's lifetime) | §4 outcome contract; §4 `display: none` item |
| 4 | box generation reads the post-sample computed style; no box in a frame whose sample is `none`. Every predicate caller in a pass keeps one input (PM 1595 item 6), the post-sample style, and the history is the one other reading (outside the predicate, PM 1753 invariant 3); NF-5 answered | §5 "Routed" (c); §7 proposal 9; C-anim-sample-none |
| 5 | slice 5 reads disappear → cancel with no per-effect exception; declaring `display` animatable is L1's animation plan's | §7 proposal 9; C-anim-sample-none (the `display` rows are skipped when not declared) |
| 6 | the pre-sample read is Layout's: the shape is a requirement on BX-3's per-PR plan. Judge in the style pass, before the sample; the one style walk writes the cascade's `ComputedStyle` (`walk.rs:173`) before `apply_active_animations` overwrites it (`lib.rs:667-674`, `:686`; `animation.rs:557-563`); the previous publication is a component on the originating element per pseudo kind, written only by the style pass. Requirements on L1's memos: the sample stage runs after the publication, does not write the history component, and puts a pseudo target's sampled values where box construction reads the pair's style. ADR 30 storage is not taken over | §5 BX-3; §5.1 ADR 30 row (5); §7 proposal 9 |
| v42 | the dependency-order row's new clause cited | §7 preamble (the v-list) |

**Step 4.5 on `e1e3dd86` (rev 2.4.10, driver).** N11 (`handoff/layout/render-constructs-step45-e1e3dd86.md`), CRIT 0 / IMP 2 / MIN 5. Applied as the driver decided them, in one more rev 2.4.10 commit; sections are the memo's. Code facts read at `78c34407`.

| Finding | What | Where |
|---|---|---|
| N11-1 | PM 1757 item 4 (a ruling newer than the v23 row) followed: a sample that crosses `none` on a box-construction input (the `display` of an element or a pair, a pair's `content`) is a box-construction input change, reading (i), and the relation is rebuilt in that frame; other sampled values stay reading (ii), copy only. "as v23" at the outcome contract replaced (lifetime vs box is not v23's relation-rebuild vs copy-rewrite) | §4 "Style generation" and the derived-copy paragraph; §4 outcome contract; §5 "Routed" (a) (fixed, not open); §5 "Routed" (c) NF-5 sentence; §7 proposal 10 |
| N11-1 with the architect (via the PM) | `dependency-order.md` :121 (v23) lists "animation の sample" under (ii) only; its wording, and the effect on time-only frames (`#11-animation-time-only-frame-gate`, U21): a time-only frame that samples such a crossing must run box construction | §4 derived-copy paragraph; §7 proposal 10 |
| N11-1 cross-lane (L1, L3, via the PM) | the version counter counts such a crossing as reading (i) | §4 derived-copy paragraph |
| N11-2 | at `78c34407` resolution and counters run inside the style resolve, before the sample (`elidex-style/src/lib.rs:419`, reached from `resolve_with_mode`, `elidex-shell/src/lib.rs:667-674`, before `:686`); named change: after BX-3 they read post-sample values and move after the sample stage; the split (walk vs resolution) is a requirement on BX-3's per-PR plan, the counter half LC-1c2's memo's (via the PM); the `list-style-type` pre-/post-sample mismatch (`interpolate.rs:228`, `generated_content.rs:73-98`, `elidex-render/src/builder/walk.rs:744`) is a pre-existing defect, receiver BX-3's per-PR plan (no new slot ID); L1 requirement "the sample stage runs before resolution and counters" | §5 BX-3; §2 I-writer (c) (the cite); §7 proposal 9 (four requirements) |
| N11-3 | the history's pre-sample call rests on PM 1753 invariant 1 read per call (each call answers one settled input); PM 1757 items 2 and 4 allow it; PM 1595 item 6 stays history | §5 "Routed" (c); §2 I-writer (c) |
| N11-4 | the disappear input written in the ruling's general form, the style without the animation and transition origins, with author style and the UA sheet (`hidden`) as examples | §4 outcome contract; §7 proposal 9 |
| N11-4 with the architect (via the PM, low priority) | the ruling's 作者 (item 2) is narrower than its own general form | — |
| N11-5 | the CSS Animations 2 §2.1 cite carries the owning element only; the ancestor and `content` cases are design-principle tier | §4 `display: none` item |
| N11-6 | skips per property (neither `display` nor `content` in `ANIMATABLE_PROPERTIES` at `78c34407`, `interpolate.rs:157-236`; `list-style-type` is, `:228`); a row for the origin `p` made `none` by its own sample: the pair continues, no cancel, no box for `p` or the pair (design-principle tier, PM 1757 item 3; `p`'s own animation runs on, spec tier, CSS Animations 2 §2.1); each crossing also in a frame with no style or DOM change (N11-1) | §6 C-anim-sample-none |
| N11-6 cross-lane (L1, via the PM) | declaring `content` animatable is L1's animation plan's, as `display` (PM 1757 item 5) | §6 C-anim-sample-none |
| N11-7 | a pass without a style pass publishes nothing; the previous publication stands (PM 1757); the L1 requirement says "within a pass that has a style pass" | §5 BX-3; §7 proposal 9 |

**Step 4.5 on `6dfa5adc` + v43 (rev 2.4.10, driver).** N12 (`handoff/layout/render-constructs-step45-6dfa5adc.md`), CRIT 0 / IMP 3 / MIN 2, and `dependency-order.md` v43 (PM 1757 correction), read at row `:123` (the version / generation row) and its version row `:50`. Applied as the driver decided them, in one more rev 2.4.10 commit; sections are the memo's. Code facts read at `78c34407`.

| Finding | What | Where |
|---|---|---|
| v43 | reading (i) vs (ii) is decided by the value that changed, not its writer: a change of a value box construction reads, cascaded or sampled, is (i); crossing `none` is one example. The rule widened from "crosses `none`" at every site; N11-1's text in the header stays as what N11 applied | header; §2 I-writer (c); §4 outcome contract; §4 "Style generation" and the derived-copy paragraph; §5 "Routed" (a), (c); §7 proposal 10 |
| v43, the (i) list | owned by the predicate's memo, in §5 "Routed" (c) until the first creator's memo; first version: the formula's inputs — computed `display` of any element or pair, a pair's computed `content` (any change), the inputs of IBP's content-source decision (Cc, Cp); M and the parent chain are structure (condition 2) | §5 "Routed" (c) |
| N12-4 | the time-only question is no longer pending with the architect: row `:123` (v43) states it; `:121` citations replaced | §4 derived-copy paragraph; §7 proposal 10 |
| N12-1 | a time-only frame whose sample changes an (i) value runs generated-content resolution and counters, then box construction; C-anim-sample-none gains a reverse-crossing row (`content: none` → `"x"` yields the text; a sampled `display: none` on the second `li` re-counts the third's marker) | §4 derived-copy paragraph; §5 "Routed" (a); §5 BX-3; §6 C-anim-sample-none, reverse crossing |
| N12-1 with the architect (via the PM) | that v43's time-only sentence names the whole chain (input to U21) | §4 derived-copy paragraph; §7 proposal 10 |
| N12-2 (slice-boundary change) | the generated-content walk is one unit at `78c34407` (`generated_content.rs:55` `resolve_tree` with one `CounterState`; marker `:155`; `:164-165`; `resolve_pseudo_content` `:177`): BX-3 moves the whole walk (counters, list markers, pseudo content) after the sample; LC-1c2 keeps only the counter operations decided by B and PM 1753's three facts; the `counter()` read by P is the walk's. No new edge | §5 BX-3; §5 "Routed" (c) LC-1c2 requirement; §5.1 LC-1 row; §7 proposals 8 and 9; header |
| N12-3 | any change of a pair's `content` is (i), not only a crossing of `none` (closed by the (i) list) | §5 "Routed" (c) |
| N12-5 | §2 I-writer (c) states PM 1757 item 4 as decided; only its shape (the history's pre-sample call, the walk's move) is BX-3's per-PR plan's | §2 I-writer (c) |

**Pre-push Stage 5 on `45380b6d` (rev 2.4.10, driver).** `/elidex-review` (`handoff/layout/render-constructs-stage5-45380b6d.md`), CRIT 0 / IMP 6 / MIN 11, dispositions by the driver (PM 1759): UMBRELLA items edited, PER-PR items routed with one receiver line each, ARCHITECT items stated as with the architect via the PM. Applied in one more rev 2.4.10 commit; sections are the memo's. Code facts read at `78c34407`; #911 and #948 by sha on `origin/main`.

| Finding | What | Where |
|---|---|---|
| A3-1 | the interim replaced source named: `is_replaced` (`elidex-layout-block/src/helpers.rs:443`, crate-private; components `:426-440`); the creator's memo states how the module reaches it; the requirement on IBP's plan gains "the IBP PR that lands the decision switches the module's Cc / Cp readings to it" | §4 "Whether an element is replaced" row; §5 "Routed" (c) (IBP requirement; "Which slice creates the module"); §5.1 replaced-origin row |
| A4-1 | CSS Animations 2 §2.1 is the only spec-tier source for termination; CSS Display 4 §2.9 dropped from the `display: none` item and reworded to inertness in the outcome contract (both looked up with webref); this record's PM 1757 item 3 row annotated | §4 `display: none` item; §4 outcome contract; this record's PM 1757 block |
| A3-m1 | "for now" / "until it moves" dropped from the Text cause (PM 1753 invariant 3: placement is fixed; moving it returns to a ruling) | §5 "Routed" (c) |
| A3-m3 | re-eval dates as the ledger reads 2026-12-12: `#11-get-computed-style-pseudo-element` and `#11-accname-marker-text` 2026-12-31 (PM 1581), `#11-paged-layout-overwrites-shared-components` 2027-01-15 | §7 table |
| A5-1 | `#11-animation-state-adr30-side-store` closed by #911 (`71b725fb`); the per-kind storage on the origin is received by the animation umbrella's slice 5 (`2026-12-animation-sampled-value-dependencies.md:56`, PM 1576(c)) | §4 contract; §5 BX-3 row; §5.1 ADR 30 row |
| host comment | `getComputedStyle`'s doc comment: CSSOM §7.2 returns a `[NewObject]` live `CSSStyleProperties` (webref), not "a fresh read-only `CSSStyleDeclaration`" | `vm/host/css_style_declaration.rs`, doc comment of `native_window_get_computed_style` |
| A2-1, A2-2, A2-3, A5-2 (per-PR) | one receiver line each, no design delta: the history on the not-visited path; the paged entry's `apply_document_style` (`page.rs:223` → `lib.rs:405-419`) and the overwrite slot's component list; the walk as a phase of every caller that resolves style; #948 (`87e08848`) as first lander | §5 "Routed" (g)–(j), BX-3's memo |
| A2-5 (per-PR) | `ImageData` inserted by the loader advances no version (`loader.rs:286`) | §5 "Routed" (k), BX-2's memo |
| A2-4 (architect, via the PM) | a time-only frame reruns the generated-content walk on a change of any walk input, a superset of (i) (`interpolate.rs:228`); the relation rebuild stays keyed on (i); input to U21 | §4 derived-copy paragraph |
| A3-m2, A3-m4, A5-3 | not edited: A3-m2 FP (receiver accepted at R1 F20); A3-m4 and A5-3 are the PM's | — |
| A2-4, A3-m4 (driver follow-up) | A2-4 answered by `dependency-order.md` v45 (PM adopted): one invariant — a stage runs in every frame in which a value it reads changed; memo :558 states it for the N12-1 chain and the walk key. A3-m4 decided by PM 1764: the CSSOM §7.2 step 3.2 branch does not wait for BX-3 (memo §7 `#11-get-computed-style-pseudo-element` row). | memo :558; §7 row of `#11-get-computed-style-pseudo-element` |

### §8.1 Settled (record only)

Ruling file for OQ-1 … OQ-4: `rulings/2026-12-03-render-constructs-umbrella-oq.md` r1 (kept at r1 after the second
opinion). Rev 1's text of the four questions is at `4632868a`, §8. OQ-5 was asked in rev 2 (its text, readings and
precedents are at `b032e4f3`, §8.2) and ruled by PM 1561.

| OQ | Decision | Number | Rung | Where it lands here |
|---|---|---|---|---|
| OQ-1 owner of generated content's position | Reading (ii): pseudo position is a box rule. P2's projection covers elements and text; BX-3 supplies before / after. No order between P2 slice C and BX-3. L1 writes the erratum to P2's umbrella (six places); this memo does not. User gate: none. | **PM 1409** | 1 (spec): CSS Pseudo 4 §4.1 | §4 "Generated content"; §5 BX-3; §5.1 row "P2 slice C ↔ BX-3"; C-slot-gen, C-host-gen |
| OQ-2 home of `BoxRelation` and its operations | Reading (b), **user decision** — the user's words: 「OQ-2 は b です」. A new rendering-owned crate above `elidex-ecs`, depended on directly by style / layout / render / a11y. BX-2's memo states three conditions: writer authority (storage type private; the five DOM crates do not depend on the new crate; writers are not re-exported), invalidate before read, reclamation by rendering. The fragment store and the projection do not move. | **PM 1410** | 2 (principles; the lenses split, so it went to the user) | §4 table and "Home of the box relation"; §5 BX-2; C-authority, C-teardown |
| OQ-3 when the public mapping is decided | The answer type (event target; DOM boundary or "no boundary") by L3 before BX-2's memo. The per-reader rules (caret, selection, Range on generated text) by L3 in BX-3's memo. | **PM 1406** | 2 (principles) | §4 "The public mapping"; §5 BX-2 Depends, BX-3 Owner; §5.1; C-hit |
| OQ-4 assignment and order | BX-3 owner Layout, BX-4 owner L1, in parallel. | **PM 1406** | — (assignment) | §5 Owner column; §5.2; §6 owner note |
| OQ-5 owner of `#11-layout-box-retained-after-display-none` (PM 1510) | A third option, neither reading (a) (a separate slot) nor (b) (BX-2 owns it). The PM's words (translated from the PM's message): "Pass it first as a prerequisite. Put the rule now in the single home that BX-2 will own (memo §5.1's edge), and Layout lands it alone. BX-2 only inherits it. This way One issue, one way and 'zero silently-wrong slots in production' choose the same option. Condition: the fix that lands must not create a rule that BX-2 replaces (with cell C-none). The architect's structural review checks this condition too." The architect's criterion for the condition is the requirement on the slot's per-PR plan (§5.1). If the inheritable form turns out impossible before BX-2, it returns to the PM; that is reading (b)'s side. | **PM 1561** | 2 (principles): One issue, one way and the paydown rule select the same option | §5 BX-2, BX-3 (c); §5.1 row of the slot; §5.3 (c); C-none |

One correction the ruling file records (2026-12-03): BX-4 passes the reproductions of
`#11-anonymous-table-fixup-source-preservation`; the slot closes with BX-5. §5 and §7 already said so.

### §9.1 Scout answers to rev 1's questions (2026-12-03, `ffd3c0c7`; static unless marked)

| # | Question (rev 1) | Answer | State |
|---|---|---|---|
| 1 | Crates that style, layout, render, hit test and a11y can all depend on | From the scout's per-crate lists the intersection is `elidex-ecs` and `elidex-plugin` (`elidex-style` depends on neither `elidex-form` nor `elidex-text`; the scout's own summary line adds those two and contradicts its lists). The architect read the nine manifests and found the same two. Hit test is `elidex-layout/src/hit_test.rs`. Features and dev-dependencies not read. | answered; consumed by PM 1410 |
| 2 | Every production world query enumerating by `TagType`, `TextContent`, `NodeKind` or bare `Entity`, with its component set | **Unfinished.** 59 production hits of a query-shaped expression (102 raw, 43 in test items) across 16 crates, but the component set of each hit was not classified, so the 59 are not BX-1's population. | **to be recut for BX-1's memo**; no classification is asserted here |
| 3 | What the hit test returns on pseudo text and on an anonymous table box, and how the shell makes an event target of it | `hit_test_subtree` returns the deepest entity whose border box contains the point (`hit_test.rs:171-173`). Rev 2.1 called the `get_parent` read there harmless ("only decides a stacking-context flag"); that was wrong (R1 F2): `get_parent(entity).is_none()` (`hit_test.rs:192` at `78c34407`) is the "is root" predicate, and a box-only entity would satisfy it, so it is a member of BX-2's parent-direction population (§5.3, C-root). The shell passes `hit.entity` unchanged to every consumer of the hit, not only to the event (§5.3). That the entity is the pseudo Text / the wrapper element is inferred from both having `ComputedStyle` and a layout box; not executed. | answered in part; BX-0 executes; input to L3's answer type |
| 4 | Whether the accessibility builder walks DOM or composed children, and whether it names generated text | Composed children, in the tree and in name computation; generated text is emitted as `TextRun` and is in the name (§5.3). | answered (read); input to BX-2's reader list; what happens after BX-3 / BX-4 is decided by ACCNAME 1.2 (name) and CSS Content 3 §1.1 (tree); only BX-3 changes a reader (R1 F4; R2 F2, F3) |
| 5 | Production callers of the five child-enumeration helpers in rendering crates | 39 (§5.3), control: a known test hit is classified as test. Matches L1's 16 flat-helper sites. | answered for the question as asked, which was too narrow (R1 F1, F2): the population is every child- or parent-direction read (§5.3). BX-0 runs that census; BX-2's memo re-runs it |
| 6 | Whether a style pass over `::before` advances the version the event loop compares, and what the next tick does | The pass advances it (`pseudo.rs` → `rev_version`). `content/mod.rs` reads the version again after `re_render` and stores it as `last_render_dom_version` (`:366-371`, read for rev 2), so the advance is absorbed inside the same render and the next tick's comparison (`event_loop.rs:441-448`) is false. No redraw loop is expected. | inferred, not executed; BX-0 executes (C-version) |
