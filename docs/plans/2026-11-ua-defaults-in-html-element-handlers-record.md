# F-4 umbrella plan-memo — the record (status history, §8, superseded §9.6 items, changelog)

The record part of `docs/plans/2026-11-ua-defaults-in-html-element-handlers.md` (the F-4 umbrella plan-memo for `#11-ua-defaults-in-html-element-handlers`), moved **verbatim** from its rev 5 (`22a57d65`) by a touch-time split (CLAUDE.md *1000-line debt = touch-time split*). The live design stays in that memo. Section and item numbers are the memo's: an unqualified § number below names the memo's section, except §8 – §8.5, §9.6 items (14), (17) and (19) – (21), and the changelog, which are in this file. **Rev 5.3 moved two operative tables back to the memo**, byte-identical: OQ-1's table of each deleted facet's home (the memo's §8.0) and §8.6's lead paragraph and table (the memo's §8.6); a pointer stands where each was.

## Status history (the memo's preamble: rev 4.1 and rev 4)

**Status (rev 4.1; kept as the record, superseded where rev 5's status says).** Rev 4.1 folds **PM 1211**
(2026-11-28): the PM's rulings on what rev 4 sent up (§8.4; §9.6
(14) – (18)). It is not a review round; round 4 runs on this revision.

- **OQ-4 was ruled (b)** (PM 1211): F4-2 as two nested PRs, F4-2a and F4-2b, with the members' pins flipping at F4-2b.
  **Superseded by PM 1224**: the members are the seam memo's, F4-2b is deleted, and the F4-2 node is F4-2a alone (rev
  5's status; §4.6).
- §9.6 (14) and (18) are accepted. (15) is confirmed on PM 1167 item 3's condition, applied to each of the three
  slices (§5.1). Rev 4's (l), (e) and (d) are accepted provisionally, and round 4 reviews them as design changes.
- **§9.6 (16) is the user's to rule**: one sentence for design doc 07 §7.6. **F4-1d waits for it. Nothing else in
  this memo does.**
- **OQ-5 (§8.5)** was open at rev 4.1. It asked what F4-2b does with a member whose value an equivalence already
  decides; with F4-2b deleted it has no subject (PM 1236; §8.5).

**Status (rev 4; kept as the record — form B below is superseded by PM 1224, rev 5's status).** Rev 4 folds
plan-review round 3 (run on rev 3, `5d8fd717`: CRIT 0 / IMP 14 / MIN 33 raw, about
twelve IMPs after dedupe) and **PM 1174** (2026-11-27). Round 3 fired the terminator PM 1168 had set for this
memo's review loop; the PM re-examined the slicing and ruled **form B** for the seam between `IBP-ua-display` and
F-4. Earlier rulings stay folded except where PM 1174 reverses them; §8 – §8.3 record every ruling.

- **PM 1174 (1), form B** — `IBP-ua-display` keeps the whole population of IBP's Appendix G, so that population
  has **one deriver**. IBP's edge E12 stays as ratified. The repair of the population's *compat* members is F-4's,
  and F-4 is a program with its own umbrella and slot, so by IBP §0.6 item 12 (decided by the user, 2026-09-28) it
  is **not ordered ahead of IBP's lane**: the umbrella PR that fires a compat cell pins it as its own deferral,
  with **F4-2 as the flip event**, and F4-2 lands those rows in F-4's form with IBP's derivation as its input
  (§4.6). Since PM 1211 the PR of the F4-2 node that lands them, and flips those pins, is **F4-2b**. **PM 1168 Q1
  (b) is reversed, and rev 3's edge E12b is withdrawn** together with the approval PM 1173
  (10) gave it. IBP is not amended.
- **Kept**: PM 1164 (A); PM 1167 (the compat sheet's freeze, `canvas` and k9, F4-3a's condition, `li[value]`, the
  form-control slot, §4.5's enumeration, T-HINT4's host); PM 1168 Q2 – Q5 (the annotation of the list-counter
  memo's user-ruling record, `dir` on SVG / MathML, the widened slot text, `center`'s centering as a hint).
- **PM 1173 (11), PM 1174 (2), PM 1176, PM 1195 (A5)** — `center`'s conversion is F4-3b's (Δ9); the crate doc's
  deferred items have their receivers or need none (§5.3, §9.6 (12)); the ledger records are held until this
  memo's approval PR lands (§9.3). PM 1173's text was not an input to this revision: it is cited as PM 1174, PM
  1176 and R3 Ax5's report cite it.

## §8. Open questions for the PM — OQ-1 – OQ-3 ruled (PM 1162); OQ-3 amended to B′ by PM 1862; OQ-4 (§8.4) and OQ-5 (§8.5) superseded for the compat members by PM 1224; rev 1's options kept as the record

- **OQ-1 — the trait's other dead facets.** `create_element` / `ElementData`, `parse_behavior` / `ParseBehavior`,
  `accessibility_role` / `AccessibilityRole` and the plugin's `Attributes` alias have no reader (B15). F4-1 connects
  the registry, so from then on they are the dead half of a live trait.
  (a) *F4-1 deletes them*, and design doc 07 §7.2 is edited to the trait that exists; the parser or the
  accessibility tree re-adds a facet when it moves onto the seam.
  (b) *They stay declared*, each with a slot naming who connects it.
  (c) *F-4 grows to connect them*: the parser's void / raw-text knowledge and the accessibility role table move
  onto the handlers in this program.
  Lens. *設計優先* ("dead code は接続するか削除"): (a) or (c); rejects (b). *Plugin-first*: (c) — tag-specific
  behaviour held in hard-coded tables belongs on the trait; accepts (b) as the declared extension points of design
  doc 07 §7.2; against (a), which removes them. *Ideal over pragmatic*: (c). *One issue, one way*: (c) at the end
  state; indifferent between (a) and (b) meanwhile. *Edge-dense work* and the mandate (PM 1153 names "UA rules and
  hints"): not (c) inside this program without an approved growth — (c) adds the parser and the accessibility tree
  as axes. *ECS-native first*, *Supported-surface testing*: indifferent. **The principles split between (a) and
  (c)**; (b) is selected by none alone. Blocks F4-1's trait shape only. Fact still needed for (c): §9.7 SQ-2.
  **Ruled (PM 1162): (a), delete in F4-1.** The PM's lens: 設計優先 rejects (b); 後方互換性は維持しない picks (a);
  Edge-dense rejects (c), which would widen F-4 by three unrelated subsystems; Plugin-first picks the connection, by
  the concern's own program (c'), not by F-4; One issue, one way picks (a) where a live mechanism already exists;
  Ideal over pragmatic picks (c') over (c). Before deleting, each concern's home today (at `fda881fb`; F4-1's plan
  re-greps at its base), classified as a canonical mechanism elsewhere or as an ad hoc registry / hard-coded branch,
  which would be a Plugin-first defect independent of F-4. This answers SQ-2 (§9.7):

  *(The table that stood here — Facet / Concern / Where it lives today / Class / Slot, three rows — is in the memo, its
  §8.0, since rev 5.3: F4-1a re-greps it, so it is an operative input and not record. Moved byte-identical.)*
- **OQ-2 — existing mappings whose status is current but which are compat-gated today.** Two families (§1.3's last
  two rows): `width` / `height` on the six embedded-content elements, and the `dir` attribute. D-5 says their layer
  is core.
  (i) *Classify and apply at the move*: F4-3 installs them in the core registry. Δ4: c11 and c13 turn right in
  `BrowserCore` / `App` and at `resolve_styles`. For `dir` that corrects the value in core modes while it is still
  a hint rather than a UA rule (the position is `#11-dir-attribute-ua-rule-in-core`'s). It also brings forward the
  first record's item (d): E0 §3.1 (`:147`–`:153`), the parser test comments
  (`crates/dom/elidex-html-parser/src/convert.rs:461`, `:467`), design docs `15` §15.3 and `29` §29.5 become F4-3's
  to amend, not `IBP-layout`'s.
  (ii) *Move as they are*: F4-3 installs them with the compat contribution, each carrying its receiver
  (`IBP-layout` for the dimension family — list-counter memo rev 3.7 (`f619a19b`) §1.9, §9 item (d) and its
  `IBP-layout` input line; `#11-dir-attribute-ua-rule-in-core` for `dir`). Until those land, D-5's function has a
  two-member exception list.
  Lens. *Rung 1 (DR-4)*: neither turns a right cell wrong; (i) removes two nonconformances sooner. *Whole-engine
  core / compat consistency*: (i). *One issue, one way*: (i) — under (ii) "is this mapping where its status says?"
  is asked per mapping until the receivers land. *Ideal over pragmatic*: (i). *Edge-dense work*: (ii) — IBP §0.6
  item 7's cell test evaluates markup "under elidex's **current** cascade" (IBP `:886`–`:887`), so changing the
  core-mode cascade for `iframe[width]` changes the exposures IBP's sub-PRs derive, in a program whose `IBP-layout`
  plan has not derived those cells; and D-12 of this memo keeps the move outcome-preserving beyond Δ1 – Δ3 only
  under (ii). *Supported-surface testing*: (i) owes core-mode cells for the dimension family now; (ii) owes none.
  *ECS-native first*, *Plugin-first*: indifferent. **The design principles select (i); the slicing discipline and
  the other program's unreviewed cells select (ii).** Blocks F4-3 only.
  **Ruled (PM 1162): (i'), core on migration, with F4-3's per-PR plan deriving the cells `IBP-layout` would have
  derived.** The PM's lens: the user's rule (PM 1152) and whole-engine consistency pick (i); One issue, one way picks
  (i), because (ii) is an exception list; Supported-surface testing / Edge-dense accept (i) only with derived cells,
  which gives (i'). F4-3 moves the families to core (§5.1, Δ4). Its plan derives their expected cells from
  `IBP-layout`'s dimension-hint input and the input of `#11-dir-attribute-ua-rule-in-core` (§5.3). Those two records
  now point to F4-3 for this part (§9.5, §9.9). **Scope correction (R1 Ax4, verified with `webref body html
  attributes-for-embedded-content-and-images`, HTML §15.4.3).** The dimension family is not rev 1's six: `canvas`
  is not in it.
  The spec maps `width` / `height` to the dimension properties on `embed`, `iframe`, `object`, `video`, `img` (via
  its dimension attribute source) and `input[type=image]`, and "The width and height attributes map to the
  aspect-ratio property on canvas elements". **Ruled (PM 1163 P1): (a).** `canvas` maps `width` / `height` to
  `aspect-ratio`, through the one aspect-ratio receiver, in core (§9.8 PF-4); its present dimension hint
  (`presentational.rs:111`–`:114`) is a defect against the spec and is removed in F4-3b (Δ6, under k9). (i') reads
  "five embedded elements and `img`'s dimension attribute source": `embed`, `iframe`, `object`, `video`, `input` in
  the Image Button state, and `img`. `input`'s mapping does not exist at this base and F4-3b adds it (c11i).
- **OQ-3 — the order against `IBP-classify`** (§7). Not a split of principles this memo can settle: both orders
  are written with what each keeps and overturns in IBP's ratified text, and the PM sequences (PM 1153). Blocks
  F4-1's start (F4-0 is independent of it).
  **Ruled (PM 1162): B, `IBP-classify` first.** The PM's lens: Ideal over pragmatic accepts B (waiting is no
  constraint); the ratified-surface rule counts against A, which would reopen IBP's ratified text; Edge-dense rejects
  A; One issue, one way is neutral. F4-0 proceeds now. F4-1 starts after `IBP-classify` lands (k7). F15's Home change
  is recorded under B (§7.3). Re-evaluation: if `IBP-classify` has no landing estimate by 2026-12-16, the PM reopens
  OQ-3 (E3 / E31 status: §7.5).
  **Amended (PM 1862, 2026-12-19; rev 5.5): B′.** The re-evaluation condition was met and is spent. `IBP-classify` is
  divided into nested PRs under IBP's own node rule, and F4-1 waits for the first of them only: the one that connects
  the seam and lands F7, with a production reader, and reads neither E3's nor E31's data. The ruling above is kept as
  the record; the rule in force is the memo's k7 (§5.2), and §7.6 records the amendment.

### §8.1 PM 1163's rulings on R1's PM-bound items (the record)

| Item | Question | Ruling | The PM's lens, in brief | Folded in |
|---|---|---|---|---|
| P1 | `canvas`'s `width` / `height`: (a) drop the dimension hint, `aspect-ratio` only; (b) keep it as compat; (c) keep it as core | **(a)** | Rung 1 picks (a). The core-requirement rule rejects (c). (b) needs a measured compat need, and none is recorded. One issue, one way: one aspect-ratio receiver for `img`, `video`, `input` (Image Button) and `canvas` | §1.3, Δ6, k9, §9.8 PF-4 |
| P2 | the `dir` model, and the amendment of the list-counter memo's "second exception" text | F-4's model, fixed under two constraints (§15's own `dir`-subject rules keep matching; `ul`'s units reach `dir`), with an amendment record; stop if a `dir` cell outcome changes | One issue, one way and Plugin-first pick one classification with no exception list (rev 5: since PM 1292 / PM 1330, user decisions, one closed set stands beside it, for the four's `display` and §15.3.5 `isolate`; D-5, D-6 (a)). Rung 1: §15 names `dir`, `listing`, `plaintext`, `xmp` and `abbr[title]` / `acronym[title]` in its own rules, and the matcher matches by tag string. The PM approves, because the amended text is plan text and the user's rulings fixed only the outcome | D-6, §4.2, §4.4, §9.6 (2) |
| P3 | the `Deprecated` layer: (a) keep it, with its own criterion, outside `layer_of(status)`; (b) drop it from design docs 01 / 07 | **(a)** | (b) edits the ratified design SSoT. (a) is a different fact (elidex's removal schedule), acceptable if stated as its own input. It must have a reachable input, or it is dead | D-5, §4.3 |
| P4 | the hint origin: (a) in F-4 (F4-3), with cells; (b) a new slot; (c) leave it in the `revert` facet | **(a)** | Rung 1: fix it. One issue, one way: fix it where F-4 moves the hint path. TODO 先送り禁止 rejects (b) and (c). Edge-dense: F4-3's plan maps the origin axis | D-9, §1.4, Δ5, F4-3a, §9.9 |
| P5 | `thead` / `tbody` / `tfoot[bgcolor]`: §15.3.8 maps it and §16 does not name it | **compat**; *current* is "a conforming attribute or element per the element's definition" and needs positive evidence; §16 is supporting evidence | The user's rule (PM 1152), whole-engine consistency and the fail-safe direction all pick compat. Rung 1: §15 still requires the mapping, so it is implemented, in compat | D-5, §1.3 |
| P6 | the order of F4-1 / F4-2 against `IBP-ua-display` / CV-details under B | the constraint is added (no compat rule into the old sheet after F4-0 without F-4's form); the sequencing goes to the PM | One issue, one way (no second form in the window); Supported-surface testing (no regression) | D-16, k8, §7.3, §9.6 (4) |

### §8.2 PM 1164 (A), PM 1167 and PM 1168 (the record)

| Decision | Item | Ruling | The PM's lens, in brief | Folded in |
|---|---|---|---|---|
| PM 1164 (A) | PF-1, PF-2 | registered: `#11-created-element-components-on-handler` and `#11-a11y-default-role-on-handler`, owner L3, re-eval 2026-12-31 | Plugin-first; TODO 先送り禁止; ownership follows the architecture-doc grouping | §9.8 |
| PM 1164 (A) | `parse_behavior` | no slot | its concern is canonical in the parser's closed dispatch; the serializer gaps are `#11-html-fragment-serializer-conformance`'s | §8 OQ-1, §9.8 PF-3 |
| PM 1164 (A) | `tt` | the reading is agreed; the overturn of #408's exception is recorded under PM 1163 / PM 1164 | no rung-1 reason for the exception exists; §15.2's reach is kept structurally | §4.2 |
| PM 1164 (A) | `dir` cells; E3 / E31 | U1 / U3 / U6 move to LC-3 and W-DIR is accepted; no landing estimate, so the 2026-12-16 reopen condition stands | — | §9.6 (2), §7.5 |
| PM 1167 item 1 | P6 sequencing | the compat sheet's rule set is frozen from F4-0 onward; compat rules other programs need land after F4-2 in F-4's form; core `UA_CSS` additions are not frozen; a slice blocked only by the freeze reports to the PM | One issue, one way; Supported-surface testing; Ideal over pragmatic (core work is not held) | D-16, k8, §7.3 |
| PM 1167 item 2 | `canvas` + k9 | accepted; if removing the hint would turn a right production cell wrong, F4-3b's `canvas` part waits for bitmap-sized `canvas`, sequenced against IBP F14 | Rung 1; Supported-surface testing | k9 |
| PM 1167 item 3 | F4-3a ahead of `IBP-classify` | yes, if it touches neither the handler connection nor the unit model; otherwise it stays behind | Rung 1 (a defect observable today); Ideal over pragmatic; Order B kept | §5.1, W0a |
| PM 1167 item 4 | `li[value]` | *current*, so core | PM 1163's status criterion; the parent condition is a conformance condition on the document | §1.3 |
| PM 1167 item 5 | `:disabled` at the entries | a slot: `#11-form-control-state-at-every-cascade-entry`, owner L3, re-eval 2026-12-31 | TODO 先送り禁止; One issue, one way (one state writer reachable from every entry) | B18, §1.7 |
| PM 1167 item 6 | P2's first constraint | accepted, on the enumeration: every §15 rule that names `dir` paired with an identical `ul` rule; a `dir`-only rule stops the work | Rung 1; PM 1152's carve; One issue, one way | §4.5, D-6 |
| PM 1167 item 7 | T-HINT4's host | accepted (`<div align=center>`) | `table` is not a valid shadow host | §6.2 |
| PM 1168 Q1 | `IBP-ua-display`'s compat repairs against the freeze and E12 | (b): they move into F4-2; an IBP amendment record; stop if A93's repair cannot be split. **Reversed by PM 1174** (§8.3); form B in turn superseded for the compat members by PM 1224 | One issue, one way; Edge-dense; a ratified surface is a design change | rev 3 only (its §4.6, k13). What form B kept of it — one mechanism for compat reach (Δ1), and Δ8's landing in F4-2 — is superseded by PM 1224: Δ8 is retired, and Δ1 is conditional |
| PM 1168 Q2 | the list-counter memo's `:1924` | the PM approves amending the wording; the user's words stay; an annotation quotes the outcome the user saw. **Rev 5**: the annotation is the one PM 1317 (f)2 ruled (reading A, a named exception for `dir`'s `display`), extended for the three by PM 1330 (§4.4; the seam memo's §9.4 (12), (14)) | user-record integrity | §4.4 |
| PM 1168 Q3 | `dir` on SVG / MathML | look each spec up; a mapping found is a Δ3 exception in that namespace's form, none found a named delta | Rung 1; the fail-safe direction | D-8, Δ7, k11, §3.2 |
| PM 1168 Q4 | the `DISABLED` attribute-change gap | the PM widens the slot's text; F-4 cites it | One issue, one way; TODO 先送り禁止 | B18 |
| PM 1168 Q5 | `center`'s centering | a spec defect, fixed as a hint unit (compat); the ruling names F4-2 | Rung 1; status §16.2 → compat | §1.3, Δ9, k12; the slice is F4-3b (PM 1173 (11)) |
| PM 1168 | a terminator for this memo's plan-review loop | if round 3's IMP count is not below 12, or round 3 is structural again, the PM re-examines the slicing before any rev 4. **It fired** (PM 1174) | — | §8.3 |

### §8.3 PM 1173, PM 1174, PM 1176 and PM 1195 (the record)

PM 1173's text was not an input to this revision; its items are cited as PM 1174, PM 1176 and R3 Ax5's report
cite them.

| Decision | Item | Ruling | The PM's lens, in brief | Folded in |
|---|---|---|---|---|
| PM 1173 (10) | rev 3's edge E12b | approved as "ordering only". **Withdrawn by PM 1174**: it changed the effect of a user decision (IBP item 12), not only an order | — | — |
| PM 1173 (11) | the slice of `center`'s conversion to a hint | F4-3b | — | Δ9, k12, §9.6 (11) |
| PM 1173 (12) | the six deferred items of the compat crate's doc comment | records for each (the records file's Part A) | — | §5.3 (F4-3b), §9.6 (12) |
| PM 1174 (1) | round 3 against PM 1168's terminator: about twelve unique IMPs, and Ax5 structural at the seam between `IBP-ua-display` and F-4. Paths: (A) keep Q1 (b) and ask the user to amend item 12; (B) the item-12 form; (C) carve F4-0 and F4-1 into their own plan | **(B).** `IBP-ua-display` keeps its whole Appendix G population (one deriver); PR-1a pins the compat cells as its own deferral, with F4-2 as the flip event; F4-2 lands those rows in F-4's form, taking IBP's derivation as input. PM 1168 Q1 (b) is reversed; E12 stays as ratified. Rev 4 folds B and fixes the remaining IMPs, then a full round 4 | The user's decision (item 12) picks B and rejects A unless the user wants to change it; One issue, one way: IBP owns the population and F-4 the mechanism; Edge-dense: B removes the unordered window, and C does not remove the root; Ideal over pragmatic: B | §4.6, §2 (K, I24 – I27), §5, §9 |
| PM 1174 (1) | the list-counter memo's `:1955` | annotated, not rewritten, the same as `:1924` | user-record integrity | §4.4 |
| PM 1174 (1) | a new terminator | if round 4 has eight IMPs or more, or is structural again, the PM brings the program's shape to the user | — | — |
| PM 1174 (2) | owners of the two defects found beside `blink` | by content: `HTMLUnknownElement` to L3, `text-decoration-line: blink` to L1. The `-webkit-` line gets no slot (it is already dropped) | — | §5.3 (F4-3b), §9.6 (12) |
| PM 1176 | the records file made against rev 3 | (b): the records the memo asks for are held until the approval PR for rev 4 lands, then regenerated against rev 4, with that merge commit as provenance; the defects in the compat crate's doc are registered separately, after the PM's premise check (due 2026-11-28) | a ratified surface: records of an unapproved plan do not land early; One issue, one way: one record set at approval; TODO 先送り禁止 for the defects | §9.3, §9.6 (13) |
| PM 1195 (A5) | the `-webkit-text-size-adjust` / `-webkit-font-smoothing` line | no slot. F4-3b carries the corrected ground of `DROP_PROPERTIES`' rustdoc as an input | — | B28, §3.2, §5.3 (F4-3b) |

**PM 1211 (2026-11-28; folded in rev 4.1).** Its rulings on rev 4 (`8cfc69e6`):

| Item | Ruling | The PM's lens, in brief | Folded in |
|---|---|---|---|
| OQ-4 (**superseded for the compat members by PM 1224**) | **(b).** The compat members go to a nested F4-2b, which waits for `IBP-ua-display`'s approved plan-memo. F4-2a (the legacy sheet's move with Δ1) does not wait. Pins flip at F4-2b. F4-2b is still F-4's F4-2, so PM 1174's "F4-2 lands those rows" holds. LC-3's gate stays F-4 with no new wait (PM 1153). The dependency goes on F4-2b's row, and the PM is told who writes that memo and when, so that it can order it | one deriver: (a) or (b); the terminality test: (b); PM 1153: (b) or (c); PM 1174's wording: also (b). Only (b) is rejected by no line | §4.6, §5.1 – §5.3, k17, §8.4 |
| rev 4's (l), (e), (d) | accepted provisionally; round 4 reviews them as design changes. (l): the memo states that it reverses rev 3's "lands with its first member, in F4-3b" and names the rev 3 text. (d): the new slices are subject to the edge-dense rule like any per-PR slice under the approved umbrella | — | D-3; §5.1 |
| §9.6 (14) | accepted: at most 3, against item 13's cap | — | §9.6 (14) |
| §9.6 (15) | confirmed, with PM 1167 item 3's condition: F4-3p-dir, F4-3p-ecs and F4-3p-dim may go before `IBP-classify` only if none touches `HtmlElementHandler`'s wiring or the per-element unit model; one that needs to stays after `IBP-classify` under Order B | — | §5.1's table; k7 |
| §9.6 (16) | **not ruled by the PM.** A sentence in design doc 07 §7.6 that narrows §7.7 edits an SSoT that CLAUDE.md's core / compat / deprecated principle names, so the user decides. F4-1d waits; the rest of round 4 does not | — | §4.3, §5.1, §5.3, k16, §9.6 (16) |
| §9.6 (18) | PF-7 accepted as proposed; LC-3 stays the sole creator of the equivalence table. PF-7 is registered with rev 4's record set when the approval PR lands (PM 1176), not now. **Superseded on registration by PM 1340 (2)**: the slot is registered (ledger `:2039`, 2026-12-01) | — | §9.6 (18), §9.8 |

### §8.4 Superseded for the compat members by PM 1224 — OQ-4 (new in rev 4): what F4-2 takes as "IBP's derivation" — **(b), PM 1211**; the options kept as the record

**Superseded for the compat members by PM 1224** (rev 5). The question, its options and PM 1211's ruling are kept
below as the record, as rev 4.1 wrote them. F4-2 takes nothing as "IBP's derivation" any more: the members are landed
by S-1 from the list the seam memo's §4.1 reads, and F4-2a moves the sheet it finds.

PM 1174: `IBP-ua-display` is the one deriver of Appendix G's population, and "F4-2 lands those rows in F-4's
form, taking IBP's derivation as input". IBP has two things that could be meant. One is Appendix G as it stands,
which IBP itself calls "Rev 10's worked partition (Appendix G) is input only, re-derived there" and whose seeds
are "candidates, not decisions" (IBP `:945`, `:940`). The other is the derivation proper: `IBP-ua-display`'s
plan-memo, by §0.6 item 7's cell test at its base. That plan-memo does not exist (`git ls-tree --name-only
origin/main docs/plans/ | /usr/bin/grep -c 'ua-display'` → 0; control: the same with `ibp-sandbox` → 4).
`IBP-ua-display` and F4-2 are unordered: both follow `IBP-classify` (IBP's E7; k7, k4), and form B forbids an edge
that puts F-4 ahead (I24). So F4-2's plan may be written first, and the ruling does not say what it takes then.

- **(a)** F4-2's plan waits for `IBP-ua-display`'s approved plan-memo: a docs artefact, as IBP's E26 and E30 are.
  It is a new data-flow edge into F-4. Through k4 and k6, F4-3b and LC-3 then wait for that plan-memo too.
- **(b)** The compat members leave F4-2 for a nested PR of their own (F4-2b), which waits for the plan-memo.
  F4-2a, the legacy sheet's move with Δ1, does not wait. The flip event of the pins is then F4-2b.
- **(c)** F4-2 takes Appendix G's compat rows as IBP has them at F4-2's base, runs no cell test, and lands them.
  Each is a rule HTML §15 gives an obsolete element, right to have under the compat registry whether or not a
  cell fires. A compat member `IBP-ua-display`'s plan derives later, beyond those rows, is a unit that sub-PR
  adds in F-4's form after F4-2 (PM 1167 item 1), or a pin.

Lens, one line per principle of CLAUDE.md:

- *至上命題 / rung 1*: every row is HTML §15 text; no path changes what is right. (c) lands spec rules soonest.
  No path cites another engine.
- *The user's decision (IBP item 12)*: all three keep it. (a) and (b) add an edge the other way, an IBP docs
  artefact ahead of an F-4 PR, which item 12 does not forbid.
- *One issue, one way* (one deriver): (a) and (b). (c) runs no second cell test, but it treats as decided a list
  IBP calls candidates; if `IBP-ua-display`'s plan places a row otherwise, F4-2 has already landed against it.
- *Edge-dense work*, by this memo's own terminality test (§5.1): the members can be cut from the legacy sheet's
  move without a fault, so (b) is the cut the test asks for; (a) keeps one PR with two inputs that are ready at
  different times.
- *Ideal over pragmatic*: waiting is no constraint (the PM's lens for Order B), so (a) is acceptable; it does not
  prefer (b) or (c) on speed.
- *TODO 先送り禁止*: all three name a lander.
- *Supported-surface testing*: (a) and (b) land c23 with the deriver's witnesses; (c) lands it from the rules
  alone.
- *Plugin-first*, *Whole-engine core / compat consistency*: the same compat units in every path; neutral.
- *ECS-native first*, *ScriptSession*, *Concurrency*, *Security by structure*: not touched; neutral.
- Outside the principles, *PM 1153* (F-4 runs first; LC-3's gate is F-4): (a) lengthens LC-3's wait by another
  program's plan-memo; (b) and (c) do not.

**Where it splits.** The one-deriver reading picks (a) or (b). The terminality test picks (b). PM 1153 picks (b)
or (c). The ruling's own words, "F4-2 lands those rows", fit (a) or (c). So rev 4 did not choose.

**Ruled (PM 1211, 2026-11-28): (b).** The compat members are F4-2b's, and F4-2b waits for `IBP-ua-display`'s
approved plan-memo; F4-2a does not wait; the pins flip at F4-2b; F4-2b is still F-4's F4-2, so PM 1174's wording
holds; LC-3's gate is unchanged. On the last line of rev 4's split, the PM reads "F4-2 lands those rows" as fitting
(b) too. The fold is §4.6, §5.1 (the rows, and the table of the two halves), k17, §5.3 and §9.4.

**The dependency, as found** (for the PM, which orders that memo's writing).

- *Who writes it.* IBP gives the sub-PR its "**own plan-memo + review**" (IBP `:1371`, the sub-PR table), and its
  population is what "its own plan-memo derives by item 7's rule" (`:830`–`:831`). IBP is the Layout lane's program, so
  the memo is that lane's to write. **No record names an author.** The ledger
  (`project_open-defer-slots.md`) names `IBP-ua-display` on four lines: two conditional slots it would register
  (`:1222`, `:1232`), a not-registered note (`:704`) and this program's own slot (`:1967`). None of them is a
  row for that plan-memo (`/usr/bin/grep -n -i 'ua-display'` on the ledger → those four lines).
- *Whether it exists.* No: `git ls-tree --name-only origin/main docs/plans/ | /usr/bin/grep -c 'ua-display'` → 0
  (control: the same with `ibp-sandbox` → 4). Among `docs/plans`, `git grep -l 'IBP-ua-display'` gives five
  memos, each a program that names the sub-PR (the line-box umbrella, IBP, the `content-visibility` umbrella, the
  list-counter memo, this one).
- *When it is due.* **No record gives a date.** What IBP fixes is the sub-PR's code predecessors: `IBP-classify`
  (E7, `:1400`) and `IBP-css-machinery` (E18, `:1409`). `IBP-classify` is behind E3 (`:1396`) and E31 (`:1422`),
  and neither of those has a landing estimate (§7.5). The derivation is by §0.6 item 7's cell test, whose base is
  the exposing PR's (`:393`), and its plan reads what `IBP-classify` supplies (F16; `:1243`). In the passages this
  memo read for it — the sub-PR table (`:1360`–`:1371`), the node paragraph (`:1373`–`:1386`), the edge list
  (`:1392`–`:1422`) and the sub-PR's own paragraph (`:1585`–`:1592`) — no sentence makes the *writing* of a
  sub-PR's plan-memo wait for its code predecessors. Whether this one is written before `IBP-classify` lands,
  and re-derived at its base, or after, is not on record; the PM orders it.
- *What waits on it.* F4-2b only. Not F4-2a, not F4-3, not LC-3 (k17).

### §8.5 Superseded for the compat members by PM 1224 (no subject) — OQ-5 (new in rev 4.1): a member whose value an equivalence already decides at F4-2b's base

**Superseded for the compat members by PM 1224, and without a subject** (rev 5; PM 1236: "PM 1211 OQ-4 (b) and PM 1218
OQ-5 lose subject"). F4-2b is deleted, and none of the four is a compat member, so no member's value is decided by an
equivalence at a base of F4-2b's. What an equivalence does with the four's core `display` units is D-5's yield rule
(§9.2, §9.8). The text below is the record, as rev 4.1 wrote it.

In rev 4, F4-2 preceded LC-3 (k4, k6), so each of the four `display: block` members decided a value at its
landing (D-6). Under OQ-4 (b), F4-2b waits for `IBP-ua-display`'s plan-memo and LC-3 does not wait for F4-2b (PM
1153; PM 1211). So LC-3 may land first. It declares `dir → ul` in the core registry, and from then on `dir`
computes `block` in every mode, from `ul`'s unit (W-DIR; §9.6 (2)). The same holds of `listing`, `plaintext` and
`xmp` if PF-7's receiver lands before F4-2b.

Two things follow whatever is ruled, and are written into this revision. The cell turns right at the earlier of
the two landings, so a pin an umbrella PR recorded on it is flipped by that earlier PR (§9.2 gives LC-3 the
line). And c23's cell for that member is right before F4-2b lands. What is not settled is **what F4-2b does with
such a member**.

- **(a)** F4-2b lands every member `IBP-ua-display`'s plan-memo lists, whether or not an equivalence already
  decides its value at F4-2b's base. If that memo was derived after LC-3, the cell test finds no `dir` cell and
  `dir` is not on its list, so the end state still depends on the deriver's base.
- **(b)** F4-2b lands the listed members whose unit decides a computed value at its base. The others get no own
  unit. This is D-6's own sentence: "once *x → y* is declared, an own unit that repeats *y*'s declaration decides
  no computed value and has no cell".
- **(c)** The four `display: block` units land on D-6 (a)'s ground, that an equivalent element's own §15 rules
  are compat units, whatever the plan-memo lists. The end state is then the same in every order (rev 4's: the
  units "stay after the equivalences land"). But for those four F-4 names members itself, from HTML §15's text
  and not from a cell test.

Lens, one line per principle of CLAUDE.md:

- *至上命題 / rung 1*: HTML §15.3.3 and §15.3.7 name the element in the rule, and §16.3.3's "must" gives `block`
  through the equivalence. (a) and (c) keep both; (b) may keep only the second. No computed value differs in any
  path, and no path cites another engine.
- *One issue, one way*: (c), one end state in every order, which is the form I26 has for the global
  contribution. Against (a) and (b), whose end state depends on the order of two unordered PRs.
- *One deriver* (I24; PM 1174): (a) and (b). (c) has F-4 name four members, though by spec text and D-6 (a), not
  by a second cell test.
- *Supported-surface testing*: (b), a unit with no computed-value cell is not landed. (a) and (c) need a cell at
  the level of candidates, which is T-EQ's clause that `dir`'s own unit applies to the `dir` and not to the `ul`.
- *Whole-engine core / compat consistency*: (a) and (c) keep an obsolete element's own rule in compat beside the
  core equivalence, as D-6 (a) has it; (b) leaves compat without it in one order.
- *Ideal over pragmatic*: against choosing (b) for being less work; otherwise neutral.
- *Edge-dense work*, *TODO 先送り禁止*: every path names its lander and adds no edge; neutral.
- *Plugin-first*, *ECS-native first*, *ScriptSession*, *Concurrency*, *Security by structure*: not touched.
- Outside the principles, *PM 1153*: no path adds a wait to LC-3.

**Where it splits.** The order-independent end state picks (c). The one-deriver reading picks (a) or (b).
Supported-surface testing picks (b), unless T-EQ's candidate clause counts as the cell. Rev 4's sentence that the
units "stay after the equivalences land" fits (a) and (c). So this memo does not choose. Until it is ruled, the
memo is written to what all three share: F4-2b lands every listed member whose unit decides a value at its base.
It blocks F4-2b's plan, for the members an equivalence has reached, and nothing else.

### §8.6 What rev 5 carries from the two sibling memos, by row — in the memo since rev 5.3

*(This section's lead paragraph and its table are in the memo, its §8.6, since rev 5.3: §10 checks the rows as a
completion condition, so the map is an operative input and not record. Moved byte-identical; the heading there drops
"(the record)".)*

## §9.6 — the superseded items (the memo's §9.6; numbers kept)

**§9.6 (14)** (the memo's *New in rev 4.*):

14. *(Superseded for the compat members by PM 1224: no compat pin exists, so no count is raised.)* **The own-deferral
    counts of the umbrella PRs under form B** (rev 4's §4.6). PM 1174 rules that a compat pin is its
    exposer's own deferral. With A156's counts that brings PR-1d, and PR-1c if it fires one, to at most 3, the cap
    IBP item 13 sets (decided by the user). Nothing passes the cap on the figures this memo can see, and the
    figures are the deriver's. Reported because the cap is a user decision, and because a later pin on PR-1d
    would have no room. **Accepted (PM 1211)**: at most 3, against item 13's cap.

**§9.6 (17)** (the memo's *New in rev 4.*):

17. *(Superseded for the compat members by PM 1224.)* **OQ-4** (§8.4): what F4-2 takes as "IBP's derivation" when
    `IBP-ua-display`'s plan-memo does not exist yet.
    **Ruled (PM 1211): (b)** — F4-2a and F4-2b (§5.1).

**New in rev 4.1.**

19. *(Superseded for the compat members by PM 1224; kept as the record.)* **What OQ-4 (b) implies and PM 1211 does not
    spell out.** Each is derived, no principle splits on it, and it
    is reported so that the PM and round 4 can check it against §5.1's table of the two halves. (i) A pin on
    `center` inside a shadow tree flips at F4-2a, since Δ1 is what turns that cell right; "pins flip at F4-2b"
    is read as the unit members' pins (§4.6). (ii) F4-2a and F4-2b are unordered: no cell and no code
    predecessor orders them (k17). (iii) Of PM 1167 item 1's "after F4-2", CV-details' compat rule reads as
    after F4-2a and `IBP-ua-display`'s as after F4-2b (D-16). (iv) LC-3's gate stays F4-3b, and the program's own
    end is F4-3b and F4-2b (§5.1, §10). (v) `dir`'s pin is flipped by LC-3 if LC-3 lands before F4-2b, which is
    one more input line to LC-3's plan (§9.2).
20. *(Superseded: no subject, PM 1224 / PM 1236.)* **OQ-5** (§8.5): what F4-2b does with a member whose value an
    equivalence already decides at its base. It
    exists only because (b) lets LC-3 land before F4-2b.
21. *(Superseded: F4-2b is deleted, PM 1224.)* **`IBP-ua-display`'s plan-memo** was a predecessor of F4-2b at rev 4.1.
    No record names its author or a date (§8.4).
    The PM orders it.

## Changelog

- **Rev 1 (2026-11-27)** — first draft, from PM 1153's mandate and the list-counter memo rev 3.7 (`f619a19b`)'s
  seven input lines; PM 1152 and PM 1158 taken as inputs. Not yet plan-reviewed.
- **Rev 1.1 (2026-11-27)** — folds PM 1162. Each ruling is recorded as "Ruled (PM 1162)", with rev 1's options kept.
  OQ-1 (a): the facets are deleted in F4-1 (D-14, §5.1, §5.3, I17, §10), after §8's table of each concern's home,
  which replaces SQ-2. §9.8 adds the Plugin-first slot texts PF-1 (creation's `iframe` branch, L3 proposed) and
  PF-2 (a11y roles, owner left to the PM). PF-3 points the serializer-list spec defects to the existing
  `#11-html-fragment-serializer-conformance`. OQ-2 (i'): `width` / `height` on `img`, `video`, `embed`, `object` and
  `iframe`, and the `dir` attribute, move to core in F4-3 (§1.3, §3, §4.3, §5.1, c11 / c13, Δ4, §5.3, §6.2 T-ENTRY,
  §10). §9.9 re-points the `IBP-layout` dimension-hint input and `#11-dir-attribute-ua-rule-in-core` to F4-3. After
  the coordinator relayed R1's Ax4 finding (HTML §15.4.3, verified with webref), `canvas` is held as open, pending
  the PM (c11c), and the aspect-ratio mappings are not decided. OQ-3 B: §7 records the ruling, F15's Home change,
  the registry decisions as `IBP-classify` input lines, the 2026-12-16 re-evaluation and the E3 / E31 status (§7.5:
  no landing estimate for either). k7 is added and F4-1 is gated on `IBP-classify`'s landing (§5.1, D-13, I12,
  §9.4). §9.6 (1): PN-4 corrected to #408's three stated reasons, quoted with sources. §4.2 gives each a rung (all
  pragmatic as reasons for core placement) and records the overturn. §9.6 (2): the units and cells named (U1, U3,
  U6 move to LC-3; no §6 cell changes its first green; W-DIR proposed; none turns wrong). §9.5: the stale "not yet
  registered" corrected (registered by PM 1148, as was F-9's slot). §0 gets a status line.
- **Rev 2 (2026-11-27)** — folds R1 (31e1c36a; CRIT 0 / IMP ~18 / MIN ~15 after dedupe) and PM 1163. Structural.
  - *PM 1163.* P1 (R1 Ax4 IMP-2): `canvas` → `aspect-ratio` only, core; its dimension hint is a named defect,
    removed in F4-3b (§1.3, c11c / c11u, Δ6, k9); the dimension family is `embed`, `iframe`, `object`, `video`,
    `input` (Image Button, a new unit, c11i) and `img` from its dimension attribute source. P2: D-6 rewritten (an
    equivalent element keeps its own §15 rules as compat units; the target's units reach it by the registry's
    equivalence, which is an input to UA-origin matching); §4.4 is the amendment record for the list-counter memo's
    D-6 (`:232`–`:235`) and §9 line (`:1955`); §9.6 (2) checks every `dir` cell — none changes. P3 (R1 Ax5 IMP-3):
    `Deprecated` has its own criterion and input, the deprecation record; population empty (D-5). P4: hints get
    their own origin in F4-3a (D-9, §1.4, I20, c18 / c19, Δ5, T-HINT4 – T-HINT6); the hint-origin part of
    `#11-css-wide-revert-keyword`'s facet moves here (§9.5, §9.9). P5 (R1 Ax4 IMP-3): *current* needs positive
    evidence, and *non-conforming* is the default class (D-5); §1.3 re-derived with an evidence column — no layer
    changes; `thead` / `tbody` / `tfoot[bgcolor]` stated compat. P6: D-16 / k8 and the pinned legacy rule set;
    sequencing to the PM (§9.6 (4)). §8.1 records the six rulings.
  - *R1, structural.* The layer has one source: registries reject a unit whose status disagrees with its
    contribution (D-5, I21, T-REJ; Ax2 IMP-4). The census names each state's production writer, runs it at every
    entry, and records `:visited` as unreachable with a forced-state cell (§5.2, I22, c20 / c21, B18; Ax2 IMP-1 /
    IMP-2). A mapping declares its dependencies, attributes and named facts, and receives only their values; the
    element view is gone; the facts' queries live in `elidex-ecs` (D-4, §1.1, I10 / I11, T-FACT; Ax1 IMP-2, Ax2
    IMP-3 / MIN-3). The three existing named forms move to `elidex-plugin`, the E0 §5 item 5 row is corrected, and
    §1.8 maps the new types to existing APIs (Ax1 IMP-1 / MIN-1). The "five forms" contradiction is removed: three
    move, two have PF-4 as receiver (Ax3 IMP-1, Ax5 IMP-4). The `presentational.rs:7`–`:10` TODOs get F4-3b
    obligations, and the hints with no mapping get PF-5 (Ax3 IMP-2 / MIN-3). The probe ratchet closes the census's
    blind window for hints (Ax3 IMP-3). `IBP-classify`'s input lines are spelled out, with I18 and I19 (Ax3 IMP-4
    / IMP-5, Ax5 IMP-1). F4-1 is divided into F4-1a / b / c and F4-3 into F4-3a / b, with no dead window (Ax3
    IMP-6 / MIN-2). The lookup takes the host kind of a UA shadow tree as an explicit input (D-8, D-11; Ax2 IMP-5).
  - *R1, smaller.* `*|*` and I8 (Ax4 MIN-1); D-8's shadow reach stated as a reading, with CSS Shadow 1 §3.2.1
    (Ax4 MIN-2); the dimension quote completed (Ax4 MIN-3); the color-well hint is not an element mapping (Ax4
    MIN-4); docstring citations required (Ax4 MIN-5); the second policy reader, `pipeline.rs:412` (Ax2 MIN-1); a
    rung for each order-key step (Ax2 MIN-2); I14 enforced by the census's three checks (Ax3 MIN-1); the
    display-fidelity slot is not registered (Ax5 MIN-2); the list-counter memo and E26 Erratum 2 are on main (Ax5
    MIN-3); the L3 slot gets a record if Δ3 lands (Ax5 MIN-4); `IBP-ua-display`'s seed lapses only after F4-2 (Ax5
    IMP-1 (b)). R1 Ax5 MIN-1 (the `dir` slot is registered) was already corrected in rev 1.1 (§9.5).
  - *Sent to the PM* (§9.6 (4) – (9)): the window's sequencing; `canvas`'s size under k9; where F4-3a sits;
    `li[value]`'s conditional listing; the state reconcilers at the entries; the reading of P2's first constraint.
- **Rev 3 (2026-11-27)** — folds R2 (7f7745c1; ~0/12/34), PM 1164 (A), PM 1167 and PM 1168. Structural. Re-anchored
  to main `c1c71c31` (merged).
  - *Slices.* `tt`'s compat handler, the compat install and both status checks land in F4-1b with the core
    sheet's move, so no window has `tt` without a home or with a false status; Δ2 moves to W1; the core sheet's
    subject set is pinned so that no obsolete rule enters it (R2 Ax3 IMP-1). F4-2 is the legacy sheet's move and
    IBP Appendix G's compat rows (PM 1168 Q1; Δ8, k13). The pseudo-element route, the equivalence table and the
    global contribution each land with their first user (Ax3 MIN-6). §5.1 argues each nested PR's terminality by
    one test (Ax3 IMP-5). F4-3a's gate is PM 1167 item 3's condition, with window W0a (Ax3 MIN-7).
  - *The delta set.* Δ1 – Δ8 plus the mapping deltas F4-3b's plan names (D-12, I15, §5.3, §10; Ax3 IMP-2). Δ7:
    `dir` on SVG and MathML, with the two lookups recorded (PM 1168 Q3; Ax2 IMP-4); k11 lands it in F4-3b.
  - *The census.* Sources are derived from the cascade's UA-origin inputs, with a site check (Ax3 IMP-4). A state
    table gives each state's writer and precondition; the forced `:visited` cell is taken at the matcher, where
    no writer erases it (Ax2 IMP-1); `:disabled`'s writers are listed by mutation kind, its cells are for a
    static DOM, and the gaps are `#11-form-control-state-at-every-cascade-entry`'s (Ax2 IMP-2; Ax3 MIN-3; PM
    1167 item 5, PM 1168 Q4). The probe ratchet uses a value set, a crate-wide vocabulary and a recall control
    (Ax3 IMP-3).
  - *The model.* UA shadow sheet units are owned by scope, with their own checks (D-11, I23; Ax2 IMP-3). The
    lookup has two tree inputs (Ax2 MIN-5). The order key puts the global contribution first (Ax2 MIN-1). The
    spec level is a contribution's value read by the two builds, and the trait method goes (Ax2 MIN-3); design doc
    07 is edited where each part lands (Ax5 MIN-5). F4-3a moves every reader of the origin key (Ax2 MIN-2).
  - *Layering.* Only the dimension form moves to `elidex-plugin`; the ignoring-zero and pixel-length forms stay
    compat (Ax1 IMP-1). The §3.2.6.4 family's home is `elidex-form-core`, with SQ-5 answered (Ax1 IMP-2, Ax2
    MIN-4), a three-valued first-strong function (Ax1 MIN-4) and no recursion or cap (Ax3 MIN-8). Integer rules
    land in `elidex-plugin` with their first core user; one decider (Ax1 MIN-1, MIN-2). The registry's line (Ax1
    MIN-3). Module and file-size obligations (Ax5 MIN-4).
  - *Records.* §4.4 covers every sibling of the list-counter memo's `dir` text on three surfaces, and annotates
    its user-ruling record (Ax5 IMP-1; PM 1168 Q2). §4.5 is PM 1167 item 6's enumeration: fourteen rules, no
    `dir`-only rule (Ax4 MIN-2). §4.6 is the IBP amendment record (Ax5 IMP-2; PM 1168 Q1), and §7.3's "overturns
    nothing in IBP" is corrected. PF-1 / PF-2 are registered and the `tt` overturn cites PM 1163 / PM 1164 (Ax5
    MIN-1). PF-5's form and list (Ax3 MIN-1, Ax4 MIN-5); PF-6 for the print entry (Ax3 MIN-4); the `dir` slot's
    trigger (Ax3 MIN-2); the crate doc's deferred items (Ax3 MIN-5); the color-well receiver (Ax3 MIN-9); the F-9
    slot's text (Ax5 MIN-3); E0 §5 item 3's row (Ax5 MIN-2); the `IBP-classify` pointer (Ax5 MIN-6).
  - *Spec.* D-6 (b) is marked a reading, with the rules that name only the target (Ax4 MIN-1); §4.2's selector
    list (Ax4 MIN-3); T-HINT4's attribution (Ax4 MIN-4; PM 1167 item 7); the Image Button condition (Ax4 MIN-6);
    the `align` hints' section and `caption[align]` (Ax4 MIN-7); `center`'s centering is a hint, a named defect
    (Ax4 MIN-8; PM 1168 Q5); why "author-level" is §6.5's hint origin (Ax4 MIN-9); the skip list's `dir` state
    (Ax4 MIN-10); T-SPEC's population (Ax4 MIN-11). `li[value]` is *current* (PM 1167 item 4). I19's attribution
    (Ax3's side note).
  - *Not changed, with the citation.* R2 Ax4's FP candidate (the UA shadow sheet's origin): E26 memo `:929`, "a
    UA-origin shadow sheet applied to a UA root". R2 Ax5's four FPs stand as that report classed them.
  - *Sent to the PM, not yet ruled* (§9.6 (10) – (13)): the fourth compat row of Appendix G (`:1946`) under PM
    1168 Q1; the slice of `center`'s conversion, which this memo places in F4-3b where PM 1168 Q5 names F4-2;
    six deferred items with no receiver in a doc comment this program rewrites; PF-4 – PF-6 and three ledger
    edits.
- **Rev 4 (2026-11-28)** — folds R3 (5d8fd717; raw 0/14/33, about twelve unique IMPs), PM 1174 (the terminator
  fired; form B), PM 1173 (11), PM 1174 (2), PM 1176 and PM 1195 (A5). Structural at the seam with IBP.
  Re-anchored to main `fda881fb` (merged; no cited file moved, §0.1).
  - *Form B (PM 1174).* PM 1168 Q1 (b) is reversed and E12b withdrawn. §4.6 is rewritten: IBP is not amended;
    `IBP-ua-display` derives the whole Appendix G population; its compat members are A102 divergences, pinned by
    their exposers under IBP §0.6 items 7, 12 and 13, with F4-2 as the flip event; F4-2 lands them from IBP's
    derivation. Swept on three surfaces. *Statements*: the header, §0.2, D-6, D-16, §1.1, §1.3, §1.5, §3 (two new
    rows, §15.3.1 and §15.5.13), §4.4 (iii), §7.3. *Obligations*: §5.1's F4-2 row, §5.3's F4-2 entry, §9.4's
    `IBP-ua-display` input lines, §10. *Consequences*: k13 withdrawn, c23 / c24, Δ8, §9.3's pointers, §9.6 (2),
    (4) and (10), §9.9, the line-box umbrella's pin record (its target named; none exists today), and the
    own-deferral counts. §2 gains axis K with I24 – I27 and its pairwise intersections. This resolves R3 Ax5
    IMP-1 (g), IMP-3 (i) and the seam (l: Ax2 IMP-3 = Ax3 IMP-3 = Ax5 IMP-4).
  - *One home for the global contribution* (l). F4-1b creates the HTML global contribution, with its lookup step,
    T-ORD3 and a pinned population (D-3, I26); rev 3's "lands with its first member, in F4-3b" left a rule with
    no home in one order.
  - *R3's other IMPs.* (a) Ax2 IMP-1 with Ax4 MIN-3: Δ10 and k14, cells c13b / c13i, T-BDO, B25; MathML's
    `unicode-bidi` named in Δ7 (c15mu). (b) Ax2 IMP-2: D-5's evidence is the defining specification of the
    element's namespace. (c) Ax2 IMP-4: the census derives a witness with its tree position and at-rule
    condition and asserts the match (I28, T-WIT); F4-1b's equality proof covers every UA-origin source. (d) Ax3
    IMP-1: the terminality test applied in both directions — F4-3p-dir, F4-3p-ecs, F4-3p-dim out of F4-3b, and
    F4-1d out of F4-2; the rule's base case restated without "whatever the number of axes". (e) Ax3 IMP-2: in
    k9's wait branch the `canvas` hint is a compat overlay, non-conforming by D-5 as a default no specification
    states. (f) Ax3 IMP-4: the probe's ancestor-tag dimension, its cost formula and the one allowed reduction.
    (h) Ax5 IMP-2: the umbrella record, restated for form B (B29, §4.6). (j) Ax5 IMP-5: LC-3 is the equivalence
    table's one creator; the other four equivalences get PF-7. (k) Ax5 IMP-6: `:1955` is annotated, not
    rewritten.
  - *R3's MINs* (33 raw; all fixed, none classed FP). Ax1: MIN-1 (§3's forms row), MIN-2 (the form-core crate
    doc), MIN-3 (the two-valued first-strong function is deleted), MIN-4 (the compat crate's dependencies; B32),
    MIN-5 (the `ol[type]` keyword table, §1.8), MIN-6 (MathML's contribution has a home; B30), MIN-7 (the
    "lower the component" candidate, and `:dir()`'s cost); its note on UAX #9 P2 (§1.1). Ax2: MIN-1 (I8: key
    against reach), MIN-2 (c15mu), MIN-3 (the assigned-nodes source), MIN-4 (I11 and T-FACT have every `dir=auto`
    input), MIN-5 (what carries a status; what a contribution is), MIN-6 (loops and a work stack, not "no
    recursion"), MIN-7 (= Ax1 MIN-1). Ax3: MIN-1 (the E0 §5 item 3 row lists every delta; Δ9 is a program delta;
    Δ8's kind against its members), MIN-2 (D-16's second half: its reason, and a feature pin), MIN-3 (the crate
    doc's items, with `legacy_dom.rs`; PM 1174 (2), PM 1195 (A5)), MIN-4 (the test cuts where it can; the one
    two-step kept, with its reason), MIN-5 (PF-5's why-deferred), MIN-6 (F4-3a's own window). Ax4: MIN-1 (SVG 2
    §6.6), MIN-2 (= Ax1 MIN-1), MIN-3 (with (a)), MIN-4 (§1.8's integer row), MIN-5 (§3's §16.1 row), MIN-6 (DOM
    §4.9). Ax5: MIN-1 (= Ax3 MIN-1), MIN-2 (moot: E12b is withdrawn), MIN-3 (§4.4 has `:715`), MIN-4 (the §7.6
    sentence goes to the PM; E0 §1a re-read), MIN-5 (the ledger note is already applied), MIN-6 (F4-3a's gate
    without "after F4-2"), MIN-7 (`elidex-form-core/src/lib.rs` in the near-1000 list).
  - *PM 1195 (A5).* `DROP_PROPERTIES`' ground is restated (B28), `text-size-adjust` and the absence of a
    `font-smoothing` specification are looked up (§3.2), and F4-3b carries the corrected ground. No slot.
  - *Not changed, with the citation.* R3 Ax3's FP (PR-1a waiting longer) is moot: nothing of IBP's waits for F-4
    now. R3 Ax4's FP (D-9's author-level reading): PM 1163 P4. R3 Ax5's five FPs stand as that report classed
    them, except the first (the `:1946` row under PM 1173 (10)), which form B makes moot.
  - *Open, and sent to the PM* (§8.4; §9.6 (14) – (18)): OQ-4; the own-deferral counts; the gate of the three
    F4-3 prerequisites; the §7.6 sentence; PF-7.
- **Rev 4.1 (2026-11-28)** — folds PM 1211, the PM's rulings on rev 4 (`8cfc69e6`). Not a review round.
  - *OQ-4 ruled (b).* F4-2 is F4-2a (the legacy sheet's move with Δ1; no new wait) and F4-2b (the compat
    members, Δ8; it waits for `IBP-ua-display`'s approved plan-memo; the flip event of the members' pins). F4-2b
    is still F-4's F4-2, so PM 1174's wording holds; LC-3's gate is unchanged. §5.1 has the rows and the one
    table that says which half each earlier "F4-2" names. Swept on three surfaces. *Statements*: the header,
    D-6, D-13, D-14, D-16, §1.1, §1.3, §2 (axis K, I2, I3, I6, I24, I25, I27), §3 (four rows), §4.3, §4.4, §4.6,
    §7.3. *Obligations*: §5.1's rows and terminality bullets, §5.3's two entries, §6.2 (T-SH1, T-MODE1, T-EQ,
    T-CLS), §9.4's input lines, §10. *Consequences*: the window table (W2 is after F4-2a; F4-2b has no column),
    c23 / c24, Δ8, k2, k4, k8, k12, the new k17, §9.2 (LC-3's line for `dir`'s pin), §9.3, §9.6 (2) – (4) and
    (11), §9.7 SQ-4, §9.8 PF-7, §9.9. Text that records an earlier ruling or revision keeps "F4-2".
  - *The dependency.* §8.4 records what IBP and the ledger say of `IBP-ua-display`'s plan-memo: the sub-PR's own,
    the Layout lane's; not written; no author and no date on record.
  - *(l).* D-3 states that it reverses rev 3, and quotes rev 3's text with its lines at `5d8fd717`.
  - *(d).* §5.1 states that F4-3p-dir, F4-3p-ecs, F4-3p-dim, F4-1d, F4-2a and F4-2b are per-PR slices under the
    edge-dense rule, terminal only after their own plan-review.
  - *(15).* PM 1167 item 3's condition per slice: F4-3p-dim ahead on this base's facts; a deciding question
    for F4-3p-dir (the `input` type-state test) and for F4-3p-ecs (kind tests, and `img`'s image-request state).
    Rev 4's "the three meet that condition" is withdrawn for those two.
  - *(14), (18)* accepted. PF-7 is registered at approval, with rev 4's record set (PM 1176).
  - *(16).* The user's to rule. F4-1d waits (§5.1, §5.3, k16); nothing else does.
  - *Open, and sent to the PM* (§8.5; §9.6 (19) – (21)): OQ-5; the readings (b) implies; the ordering of
    `IBP-ua-display`'s plan-memo.
- **Rev 5 (2026-12-02)** — carries the requirements of two sibling plans; not a review round, and R4's own findings,
  PM 1225 and PM 1226 are not folded (§9.6 (25)). Rev 4.1 is `b70053aa`. §8.6 maps each row to its sites.
  - *The seam leaves this memo* (PM 1224, a user decision; the seam memo's §8.1). §4.6 is replaced by a pointer; its
    rev 3 / rev 4 / rev 4.1 text is the record at `b70053aa`. **F4-2b, Δ8 and k17 are deleted**, and the F4-2 node is
    F4-2a alone, which moves the rules of eight subjects. Axis K, I25 and the paragraph "K against the other axes" are
    withdrawn; I24 cites the seam memo's invariants; I26 and I27 are rows of H. OQ-4 (§8.4) and OQ-5 (§8.5), and §9.6
    (14), (17) and (19) – (21), are headed superseded and kept as the record. Δ1 is conditional (§1.5, D-12, c5), and
    every sentence that fixed the form of `IBP-ua-display`'s shadow-tree repair is removed (§4.6 lists them). D-12
    lists one conditional delta. New: k18 (S-1 and S-dir precede F4-0); the census's eight shadow-tree witnesses; the
    lifetimes of the sibling PRs' cells in F4-1b's and F4-2a's obligations; the re-point line for S-1's two PF-5
    comments (§9.3); PF-5's `marquee` members.
  - *The four are core for `display`* (PM 1292, PM 1310, PM 1330, user decisions; the S-dir memo's RD-1 – RD-7). **D-5
    has one named, closed exception, the §16.3.3 core set**, and this memo chooses it as RD-1's form (lens in D-5;
    §9.6 (22)). D-6 (a) names the exception; "Which own units land" no longer has F4-2b land four compat `display`
    units, and "F4-2b's units stay" is withdrawn for the yield rule. D-16's second half has two named exceptions (the
    four; `IBP-ua-display`'s placement decision, PM 1243). New: I30, I31, c25, T-REJ's set cells, the property pin of
    the five recorded non-current subjects (§9.6 (23)). §1.3, §3, §4.2, §9.2, §9.6 (2) and §10 are restated to match;
    c23 and c24 are the five members' cells.
  - *The list-counter amendment is withdrawn for `display`* (RD-6): §4.4's lead, (ii) – (iv) and the rows marked rev
    5; F-12 is followed for the four pairs (§9.4 line 5). The annotation of `:1924` is the one PM 1317 (f)2 ruled,
    extended by PM 1330 (RD-7); `:1955`'s goes to the PM (§9.6 (24)).
  - *PM 1360* (RD-7a): D-6 (a)'s exception is `display` and HTML §15.3.5's `isolate`, the latter written by
    `#11-dir-attribute-ua-rule-in-core`. *PM 1357*: the ISO-8859-8 list's receiver. *PM 1353*: the semantics half of
    §16.3.3 (§3, §9.5, §9.8).
  - *PF-7 is registered* (PM 1340 (2)): §9.8's heading, intro and PF-7, rewritten for its base (RD-5); "not before" is
    superseded at §8.3's row, §9.6 (18) and PF-7.
  - *Spec lookups re-run for rev 5* (2026-12-02): `webref heading html` 15.2, 15.3.1, 15.3.3, 15.3.4, 15.3.5, 15.3.7,
    15.3.9, 15.5.13, 16.2, 16.3.3 and `webref heading css-cascade-5 6.2` give the titles §3 has; `webref body html
    other-elements,-attributes-and-apis` has the five "must treat" sentences; `webref body html bidi-rendering` has
    the four in the `unicode-bidi: isolate` list. No row is added to §3's map and none removed: M = 31, K = 5.
- **Rev 5.1 (2026-12-02)** — completes PM 1224 item 3 and applies PM 1362 (3); the record part was split off first
  (`02322e47`, PM 1362 (4)). Base unchanged (`fda881fb`); the facts it adds were re-read at `f648708f`.
  - *Round 4's independent IMPs.* R4 Ax3 IMP-6: the terminality test gets a second half (a cut's pieces must differ in
    gate, predecessors or axis), and with it **F4-3p-ecs is cut into F4-3p-tbl and F4-3p-src**; F4-3p-dir, F4-1a and
    F4-3p-dim stay whole with the cut each rejects stated (§5.1, D-13, k15, §5.3, §9.6 (27)). R4 Ax2 IMP-1: a UA shadow
    tree has a production writer for the census (CV-details' instantiation); at F4-0's base a UA shadow sheet rule
    fails the census, and T-WIT's positive UA-shadow case moves to the first UA shadow sheet's PR (§5.2 item 3, I28,
    T-WIT, §9.4, §9.6 (29)). R4 Ax2 IMP-2: the assigned nodes are P2's to give (`#11-shadow-slot-assignment-flat-tree`;
    `docs/plans/2026-10-shadow-slot-assignment.md`, #827); the two base defects are named and not pinned (§1.1,
    T-FACT). R4 Ax2 IMP-3: **D-1 gets a third kind, the forced value**, for HTML §15.4.1's `audio` force; F4-1e (NEW)
    creates it (D-1, D-5, §1.1, §1.2, I33, T-FORCE, k19, §3, §7.3, §9.4 line 7, §10, §9.6 (28)). R4 Ax1 IMP-1: B21
    has five number parsers, with `parse_unsigned_long` and its `vm/host` reader, and a recall command (B21, §1.8).
    R4 Ax4 IMP-1: folded as PM 1225 rules (below).
  - *Round 4's MINs not moot by rev 5.* Ax1: `FormControlState.kind` mapped (§1.1, §1.8, §5.1's gate question); the
    `elidex-style → elidex-form-core` edge given to F4-3b; the namespace key is one type with `elidex_ecs::Namespace`
    (§1.8, §9.4 line 5). Ax2: T-FACT cells for child lists, reparenting and the `img` source; D-5's "the one case" →
    three; `@media (scripting)` has no input at the base; the subject test's reading of `:not()` and `:is()` (D-2,
    with Ax4 MIN-3); k14 form (i)'s second writer. Ax3: I32 (G × J); two probe blind spots. Ax4: the Compat probe for
    `-webkit-font-smoothing`; the "small device" issue quoted; MathML Core §2.1.3 and HTML §15.4.1 rows (M = 33);
    "(§3.2)" in §1.1; the `dir` mapping's trimming; §1.5's §15.5.5 origin attributed to E26 D7. Ax5: PM 1173 (13) in
    §9.6 (13). Moot by rev 5: Ax3 MIN-3 (F4-2b), Ax4 MIN-4 (PF-5's `marquee` members), Ax5 MIN-2 – MIN-4 (no pins),
    Ax5 MIN-1's §8.3 parts (in this file, not edited); moot by PM 1226: Ax3 MIN-4.
  - *Round 4's seam findings* (C1a, C1b, C2, Ax5 IMP-2, Ax3 IMP-4): answered in the seam memo's §7; the status line
    points there, and §4.6 already pointed to the seam memo's §4.4 and §4.5.
  - *PM 1225*: B28, §3.2 (Compatibility Standard §3.4.2 quoted), §3's breadth note, §5.3's F4-3b bullet (the rustdoc
    cites `#11-css-text-size-adjust-unsupported` and Compat §3.4.2, and does not call the drop spec-correct), §9.6 (12).
  - *PM 1226 (user)*: recorded in §9.6 (16) with the option text the user saw; F4-1d's wait is removed from D-5, §4.3,
    §5.1, k16, §5.3 and §10.
  - *PM 1362*: (1) recorded at §4.4 and §9.6 (24); (3) every ledger cite is slot ID first, each row re-read
    2026-12-02, drifted lines restated (§0.1, §9.5, §9.8, §9.6 (26)).
  - *Status*: the "not folded" bullet and §9.6 (25) no longer say anything is pending.
- **Rev 5.2 (2026-12-03)** — folds **PM 1377 (USER DECISION, 2026-12-02), option (a)**, and nothing else. Base
  unchanged (`fda881fb`).
  - *PM 1377 (user)*: HTML §15.4.1's `audio` force is D-1's forced value on F-4's handler, and the force part of IBP's
    ratified F15 Home (`:1186`) moves to F-4 at F4-1e's landing; the content of the force is unchanged. §9.6 (28) is
    re-grounded as the user's decision, with the option text the user saw and the reason the PM took it to the user
    (PM 1224 (2)); "Reported, not asked" is removed there. The move is cited to PM 1377 instead of this memo at D-1,
    §7.3 (2), §9.4 (its first bullet and line 7) and §10.
  - *The annotation of IBP `:1186`*: owed at F4-1e's landing, written by the PM / pmo in IBP's idiom, outside this
    memo's approval record set (§9.3). IBP is not edited.
  - *Inputs and status*: PM 1377 added to §0.2 and to §10's list of folded rulings; header and status line at rev 5.2.
- **Rev 5.3 (2026-12-03)** — folds plan-review round 5 (on `86906d7a`; raw 0 CRIT / 6 IMP / 18 MIN over five axes,
  five unique IMPs, no structural finding, so PM 1174's terminator did not fire). No ruling is overturned and none is
  asked for. **Base: unchanged (`fda881fb`, re-read at `f648708f`), with a drift record at origin/main `99032917`**
  (§0.3a). The reason is in the memo's status line: a `file:line` is re-grepped by each slice at its own base, so
  re-anchoring it makes nothing true at a landing, while a state claim that routes work is acted on from the memo
  without a re-grep, so each of those was re-measured at `99032917` and restated. 23 of the 71 paths rev 5.2 cited changed
  between `fda881fb` and `99032917`; §0.3a Dr-9 lists them and says what was not re-measured.
  - *Cluster C1 — the integer parsers* (Ax1 IMP-1 = Ax5 IMP-1; Ax1 MIN-2). #847 (`c332ce1a`) landed
    `elidex_plugin::html_integer` and re-pointed four of B21's five copies. §0.3a Dr-1 (the measurement, the readers
    with the delegating functions, the two inline `vm/host` getters and their existing slot); B21's pointer; §1.8's
    integer row rewritten (reused, exists; fit with LC-3's `start` / `value` checked against the module's text);
    §5.1's F4-3b bullet; §5.3's F4-3b known inputs (`parse_attr_f32`, the one copy left); §9.2 (e); §9.8 PF-4; §10.
  - *Cluster C2 — the forced value's condition* (Ax2 IMP-1, IMP-2; Ax3 IMP-1; Ax2 MIN-1, MIN-3; Ax3 MIN-1; Ax4
    MIN-1, MIN-2; Ax1 MIN-1). **`ElementFact` has one creator, F4-3b, and F4-1e follows F4-3b** (D-1 with the lens
    over three orders; k19 rewritten; §5.1's row, its terminality bullets and its "no dead window" paragraph, which
    now lists three members; D-4; D-13; §1.1's sketch; §9.4 line 7; §9.6 (30)). **The forced value is the computed
    value (CSS Cascade 5 §4.4), written after `adjust_display`** (D-1 with the lens; §1.2; I33; §1.8's two new rows;
    §3's new row; T-REJ's new cell; §9.6 (31)). The condition's definition is cited (HTML §4.8.11.13). **I34** (the
    condition's inputs are in the dependency set; I10 and I11 reworded) and **I35** (I22's and I32's rule for a
    condition input; the F9-stamp case) are new; T-FORCE has production-writer cells and a dynamic cell, T-DEP reads
    forced values; §5.2's Sources line; §5.3's F4-1e bullet rewritten; §0.6 gains the idiom row; §10.
  - *Cluster C3 — receivers that moved* (Ax5 IMP-2; Ax5 MIN-1 – MIN-5). The generated-content defect's receiver is
    `#11-render-constructs-in-dom-tree` (PM 1383, PM 1385), and P2's slice B is on main (#850), so rev 5.1's two P2
    defects are gone (§0.3a Dr-2, Dr-3; §1.1, two bullets; T-FACT; §5.3 F4-3p-dir and F4-3p-tbl; §9.5). One line
    each for `#11-enginemode-full-session-threading` (§9.5; §5.3 F4-1b) and the tree-model census rows (§5.3; §9.5).
    The three legacy-colour slots are closed (§0.3a Dr-4; §1.8; §3.1; §9.5). The list-counter memo's annotations
    landed with #839, and its lines after `:1961` are restated for main (§0.1; §0.3a Dr-5; §4.4; §9.3). Counts and
    sizes at `99032917` (§0.3a Dr-6; §5.2; §5.3).
  - *Cluster C4 — completeness* (Ax3 MIN-2 – MIN-5; Ax2 MIN-2; Ax4 MIN-3). §10 is the one completion condition and
    the slot closes on it, not at F4-3b (§5.1, §10). `#11-img-responsive-source-selection` is cited, and `img`'s
    dimension attribute source is stated as recorded state whose writer chooses its representation (§1.1's row and
    "The homes"; T-FACT; §9.5). The IBP `:1186` annotation's trigger is an obligation of F4-1e's landing report
    (§5.3). §3's "cited without a row" list is completed, and §2.3.4.4 gets a row (M = 35). **Two operative tables
    moved from this file back to the memo, byte-identical** (the memo's §8.0 and §8.6): the five lines of OQ-1's
    table, and §8.6's lead paragraph and table; only §8.6's heading changed, losing "(the record)". Pointers stand
    where they were, and this file's lead paragraph says so.
  - *Finding → where it is folded.* Ax1 IMP-1 → C1. Ax1 MIN-1 → §1.8 (the forced-value step row), D-1. Ax1 MIN-2 →
    §0.3a Dr-1, §9.5, §9.6 (33). Ax2 IMP-1 → D-1, k19, §5.1. Ax2 IMP-2 → I35, §5.3 F4-1e, T-FORCE, §5.2 Sources. Ax2
    MIN-1 → I10, I11, I34, T-DEP. Ax2 MIN-2 → §1.1's `img` row. Ax2 MIN-3 → §0.6. Ax3 IMP-1 → I34, I35, T-FORCE.
    Ax3 MIN-1 → §5.1 "No dead window". Ax3 MIN-2 → §5.1, §10. Ax3 MIN-3 → §1.1, §9.5. Ax3 MIN-4 → §5.3 F4-1e. Ax3
    MIN-5 → §8.0, §8.6. Ax4 MIN-1 → D-1, §3, §5.3 F4-1e. Ax4 MIN-2 → D-1, §1.2, I33, §3. Ax4 MIN-3 → §3 (Breadth; the
    §2.3.4.4 row). Ax5 IMP-1 → C1. Ax5 IMP-2 → §1.1, T-FACT, §9.5. Ax5 MIN-1 → §0.1, §4.4, §9.3. Ax5 MIN-2 → §9.5,
    §5.3 F4-1b. Ax5 MIN-3 → §5.3 (F4-3p-dir, F4-3p-tbl), §9.5. Ax5 MIN-4 → §0.3a Dr-2, Dr-6, Dr-9, §5.2. Ax5 MIN-5 →
    §0.3a Dr-4, §1.8, §3.1, §9.5. **False positives, not folded**: Ax5 FP-1 (PF-4 – PF-6 are unregistered by design,
    PM 1176); Ax5 FP-2 (ledger line drift; the slot ID is the reference, PM 1362 (3) — §0.1 now says the lines
    drifted again by 2026-12-03).
  - *For the PM* (§9.6 (30), (33)): an append to `#11-form-numeric-attr-html-integer-parsing`; `element_subject`'s tag
    list, a classification off the seam with no ledger row; a receiver F4-1e's census may need for an entry without
    F9's stamp; the pointer lines of §9.5; the edge F4-3b → F4-1e for `dependency-order.md`; PF-4's proposed text.
  - *Inputs and status*: header and status line at rev 5.3; §9.6 (30) – (33).
- **Rev 5.4 (2026-12-06)** — folds the focused re-check of rev 5.3 (Step 4.5 on `ce8c8a0b`: CRIT 0 / IMP 1 / MIN 5,
  not structural; 22 of R5's 24 findings resolved, the two partial ones both F5-N1) and **PM 1416 item 3**, and
  nothing else. No ruling is overturned and none is asked for; the fifteen rulings the re-check left alone, C2 (F4-3b
  the one creator of `ElementFact`, F4-1e after it, k19), the computed-value stage after `adjust_display` and the base
  (`fda881fb` / `f648708f`, drift at `99032917`) are unchanged.
  - *F5-N1 [IMP]* (no receiver, in the order `IBP-ua-display` after F4-1e, for the cells where a force exists):
    §9.4 line 7 now says that PR owns T-FORCE's **Where a force exists** cells (the dynamic `controls` toggle through
    the production writer, and I35's per-entry cells); I34's, I35's and T-FORCE's Touch add "or `IBP-ua-display`'s
    PR, if it lands after F4-1e".
  - *F5-N2 [MIN]* (`when: ElementFact` could not state a predicate or a polarity): §1.1's sketch has
    `when: (ElementFact, predicate over its resolved value)`, the polarity inside the predicate; D-1's
    *Supported-surface testing* lens line says it assumes that form.
  - *F5-N3 [MIN]* (the unit check was a deny-list and failed open): an allow-list, a closed set of admitted
    properties, `display` alone at F4-1e; a later lander adds its property and states the write order. D-1's *Ideal*
    line, §5.3 F4-1e, T-REJ (a property outside the set, a test `font-size`, is rejected) and §9.6 (31), whose
    "fail-safe direction" now describes the allow-list.
  - *F5-N4 [MIN]*: §0.3a's "nowhere else in this memo" now follows §0.1's rule (a `file:line` marked "at
    `99032917`" is that commit's too).
  - *F5-N5 [MIN]*: D-1's count is four lines (`box_model/mod.rs:321`, `resolve/mod.rs:188`, `:189`, `:208` at
    `99032917`; test code excluded, `box_model/tests.rs:397` and `resolve/mod.rs:591` in `mod tests` from `:461`),
    re-run for this revision.
  - *F5-N6 [MIN]*: §3's CSS Cascade 5 §4.4 row marks its second quote "(§4.4 Note, non-normative)" and the first
    "(normative)"; D-1 quotes the normative sentence first and the Note as the Note (`webref body css-cascade-5
    computed`).
  - *PM 1416 item 3*: I35 (and §5.3 F4-1e, §9.4 line 7, §9.6 (33)) names the existing
    `#11-sandbox-flag-set-sources` as the receiver of the census of entries with no F9 stamp (Window document roots
    created without one), as a facet of that slot, not a new slot. §9.6 (33)'s candidate line records the ruling.
  - *Inputs and status*: header and a rev 5.4 status paragraph.
- **Rev 5.4.1 (2026-12-06)** — folds the focused re-check of rev 5.4 (Step 4.5 on `cc2d8644`: CRIT 0 / IMP 0 / MIN 3,
  not structural; the seven items it checked, F5-N1 – F5-N6 and PM 1416 item 3, all resolved), and nothing else. No
  ruling is overturned and none is asked for.
  - *N7 [MIN]* ("no (second) predicate" collided with F5-N2's predicate; the sketch's input type was undefined):
    §1.1's facts table, §5.3 F4-1e and §9.4 line 7 now say "no second exposing query" (F16's query is not created a
    second time); §1.1's sketch has `when: (ElementFact, fn(&HintInput) -> bool)`, the `HintInput` being the output
    of the one fill path for that member.
  - *N8 [MIN]* (PM 1416 item 3 missing from the ratified inputs): §0.2 has a row for it (the existing slot
    `#11-sandbox-flag-set-sources`, a facet, no new slot; the pmo checks whether the slot's body already holds the
    per-entry census).
  - *N9 [MIN]* (rev 5.3's "or the plan stops" was lost): §5.3 F4-1e states that a value unreachable for a cause
    outside the facet's scope, e.g. a DOM with no document root at all, stops the plan and goes to the PM. PM 1416's
    ruling is not reopened.
  - *Inputs and status*: header and a rev 5.4.1 status paragraph.
- **Rev 5.5 (2026-12-19)** — records **PM 1862 (2026-12-19)**, which adopts the architect's ruling r2 of 2026-12-05
  (option B′; user gate none) and amends PM 1162's OQ-3 = B, and nothing else. Not a review round. Written on branch
  `layout-f4-k7-amend` at origin/main `30ef1bfa` (rev 5.4.1 landed with #953, `eb32ceb3`); the coordinate frame is not
  moved, and the IBP lines the new text cites were re-read at `30ef1bfa` (`:174`–`:176`, `:1174`, `:1176`, `:1177`,
  `:1186`, `:1187`, `:1200`, `:1365`, `:1373`–`:1385`, `:1396`, `:1400`, `:1422`; none had moved).
  - *The rule, in one place*: §5.2's **k7** is rewritten. It defines "`IBP-classify`'s first nested PR" and "the later
    nested PRs" once, without choosing their names or cut; states what k7 supplies (one trait, registry and lookup
    reachable from production); lists the first nested PR's acceptance conditions (PM 1862 item 3, seven items); and
    fixes F4-1a's base as that PR's landing, a plan draft not counting.
  - *LC-3's chain*: **k6** follows it through F4-3b and states that LC-3 – LC-6 wait for the first nested PR and for
    neither E3 nor E31. It names three plan-level questions that could add an edge to a later nested PR (F4-3p-src's
    (ii); question (i) of F4-3p-tbl / F4-3p-src where the route is F4's identity facet; the Image Button mapping's
    clause after the type state) and sends a yes to the PM before code. **k19**: F16's query is a later nested PR's;
    F4-1e reads it only where a force exists, and adds no wait of its own.
  - *§7*: the title and a lead paragraph; §7.3 and §7.5 marked (B kept as the record; (4) superseded; the
    re-evaluation condition spent); **§7.6 (new)** records B′ as the current ruling, with what it keeps and replaces.
  - *Sentences re-pointed to k7*: the preamble's "What this memo decides" and scope item (6); §0.2 (a row for PM
    1862); D-8, D-13; §1.1's sketch; I12, I18, I19; §5.1 (F4-1a's and F4-1b's rows, F4-3a's row, F4-1a's bullet, the
    gate paragraph with a reading rule for "ahead of / behind `IBP-classify`", both undecided rows of its table, and
    the "stays behind" paragraph, which now separates the first nested PR from a later one); §5.3 (F4-1a, F4-1b,
    F4-3b's known inputs); T-CLS; §9.1 row 7; §9.3's pointer; §9.4 (the `IBP-classify` input lines go to the first
    nested PR's plan; line 8; IBP's and E26's lines); §9.6 (6), (15) and a new (34); §9.7 SQ-3 and SQ-8; §10 (one new
    line, and the folded-rulings line).
  - *Left as written*: every earlier status paragraph, every passage quoted from a ruling (PM 1167 item 3's and PM
    1211's "ahead of / behind `IBP-classify`"), §7.1 – §7.5's record, D-1's lens line that names "the strain on PM
    1153 that PM 1162 accepted" (rev 5.3's reasoning, whose conclusion holds), and every phrase that names
    `IBP-classify` as the owner of a fact (its queries, its facets, F16) and not as a predecessor.
  - *Not edited*: IBP, the list-counter memo, the E26 memo. This file's §8 OQ-3 entry gains one paragraph.
  - *Inputs and status*: header and a rev 5.5 status paragraph.
- **Rev 5.5.1** (2026-12-19): the architect's structural review of rev 5.5 (PASS; PM 1877), its notes 1 – 3.
  - *Note 1*: k6 (a) and (b) are answered no, with their grounds. The review stated (a)'s condition as "the value is
    derived by a query", which §1.1's row (rev 5.3: recorded state that a query reads) contradicts. The architect
    corrected it (2026-12-19): F4-3p-src waits for no writer, and the writer's lander re-points the query. Naming which
    program writes the record was also tried and dropped: *update the image data* calls *update the source set*, so one
    implementation may hold both writers.
  - *Note 2*: k6 (c) and F4-3b's known inputs (§5.3) say "a request state not in F4-3b's base" and name
    `#11-input-image-state`.
  - *Note 3*: §7.6, `dependency-order.md` is the architect's.
  - *Followed through*: §5.1's F4-3p-tbl / F4-3p-src row, k7's pointer to k6, §9.6 (34), rev 5.5's status bullet.
- **Rev 5.5.2** (2026-12-19): the plan-review of the sections rev 5.5 / 5.5.1 changed, five axes on `b948f7cf`: CRIT 0,
  IMP 6, MIN 20. PM 1890 ruled on A3-1, A3-2 and A5-1, and kept F4-3p-tbl / F4-3p-src as two PRs on Axis 2's evidence.
  - *T-CLS could pass with nothing to compare* (A3-1): T-CLS, I18, §9.4 line 7. The type state, which the first nested
    PR lands, is a facet with a witness at every base, so the cell adds no wait.
  - *The writer's duty* (A3-2, A1-2): k6 (a), §1.1, §9.5; the slot's text goes to the PM.
  - *The split's reason* (A5-1; Axis 2 question 4): the test's reading of "on different axes", §5.1, §9.6 (27).
  - *I19's choices* (A2-1, A3-5): I19, I12, I18, k7 item 4, §9.4 line 8.
  - *Spec* (A4-1 to A4-6): k6 (a) names the defect against HTML and limits its input list to the value; k6 (c) names
    the base URL read and §15.4.2; "step 13" is step 14 today; §1.1's quotation.
  - *Gate questions* (A5-2, A2-2, A2-3, A1-3): F4-3p-tbl and F4-3p-src are ahead on this base's facts; F4-3p-dir's
    candidate component does not tell an Image Button from a Text field.
  - *k7* (A3-3, A3-4, A3-6, A2-4, A1-1): the later nested PRs' definition, what cannot be declined, item 7, the check of
    the landed code, what "unordered" covers and F8's contact, the query's crate (§1.8).
  - *Conditions and pointers* (A5-3 to A5-6, A3-7): §9.6 (34), §5.1, §7.5, §9.4, §9.5.
- **Rev 5.5.3** (2026-12-19): the delta check of rev 5.5.2 (`74aa4634`): 19 of the 26 closed, 7 partly; IMP 1 (N1), MIN 11
  (N2 – N12). PM 1909. No slice, edge or decision changes.
  - *T-CLS compared a query with itself* (N1; A3-1): T-CLS and I18 read each registry value through the lookup.
  - *`FormControlState.kind` is not the type state* (N2; A1-3): §1.1, §1.8, I32, §5.1's table.
  - *The check of the first nested PR at the program's end* (N3): §10.
  - *The split and its gate* (N4, N5, N6; A5-1, A5-2): §5.1, §9.6 (27) and (15).
  - *Who waits for what* (N7, N8, N12; A5-5, A3-4): §9.6 (34)(c), §5.3 F4-1b and §9.4 (D-6 falls to LC-3), k7.
  - *Records of others* (N9, N11; A3-7): §9.6 (34)'s list, §9.5. N10 is in the slot text, which is the PM's to register.
