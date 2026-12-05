# render-constructs umbrella plan-memo — the record (revision history, plan-review maps)

The record part of `docs/plans/2026-12-render-constructs-out-of-dom-tree.md` (the umbrella plan-memo for `#11-render-constructs-in-dom-tree`), moved **verbatim** from its rev 2.3 (`11ef2a61`) by a touch-time split (CLAUDE.md *1000-line debt = touch-time split*). The live design stays in that memo. Section numbers are the memo's: an unqualified § number below names the memo's section, except §8.3, which is in this file.

## Revision history (the memo's preamble: rev 2, rev 2.1, rev 2.2)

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

### §8.3 Plan-review R1 (2026-12-06, on `267d4c93`), R2 (on `5d831175`) and what followed — where each item landed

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
