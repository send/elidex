# `#11-ua-defaults-in-html-element-handlers` (F-4) — every HTML element's UA rules and presentational hints on the `HtmlElementHandler` seam (umbrella plan-memo)

This memo is the **umbrella** for slot `#11-ua-defaults-in-html-element-handlers` (owner Layout; a slot since PM 1146,
a prerequisite program to the list-counter program's LC-3 since **PM 1153**, 2026-11-27, the user's ruling of that
program's OQ-2: 「これは Z ですね」). The work is edge-dense (cascade origin and order × spec-status classification ×
engine modes × shadow trees × the plugin seam × three other programs' ratified text), so by CLAUDE.md *Edge-dense
work* it is a multi-PR program: this memo fixes the end state, the slices and their order, and each slice then gets
its own plan-memo and `/elidex-plan-review` before code. Rev 5.5.3, 2026-12-19 (rev 5.5.2 `74aa4634`, rev 5.5.1 `b948f7cf`, rev 5.5 `d27ff582`, rev 5.4.1 is on main since #953, `eb32ceb3`; rev 5.4 is `cc2d8644`, rev 5.3 `ce8c8a0b`, rev 5.2 `86906d7a`, rev 5.1
`3df66f29`, rev 5 `22a57d65`, rev 4.1 `b70053aa`, rev 4 `8cfc69e6`).
Branch
`layout-ua-defaults-handlers-plan`, worktree `wt-f4-plan`, base `fda881fb` (origin/main, merged into the branch
for rev 4, and not moved by rev 5, rev 5.1, rev 5.2, rev 5.3, rev 5.4 or rev 5.4.1; rev 3 was written at `c1c71c31`, revs 1 – 2 at
`301eae83`). Rev 5.3 adds a drift record measured at origin/main `99032917` (§0.3a). Rev 5.5 is written on branch
`layout-f4-k7-amend` at origin/main `30ef1bfa`; it does not move the coordinate frame, and it re-reads at `30ef1bfa`
only the IBP lines its new text cites. **Docs only.**

**Status (rev 5.5.3).** Rev 5.5.3 applies the delta check of rev 5.5.2 (on `74aa4634`: of the 26 findings 19 closed
and 7 partly closed; new: IMP 1, MIN 11; PM 1909), and nothing else. T-CLS compares what the lookup returns from each of
the two registry values, not the production query with itself. §1.1 and §1.8 no longer say that
`FormControlState.kind` gives the type state, as §5.1 already said. No slice, edge or decision changes; the record file
lists each item. Rev 5.5.2's status follows.

**Status (rev 5.5.2).** Rev 5.5.2 applies the plan-review of rev 5.5 / 5.5.1's sections (five axes on `b948f7cf`:
CRIT 0, IMP 6, MIN 20; the rulings on them are PM 1890's), and nothing else. T-CLS cannot pass with nothing to compare
and a later facet's PR carries its own cell (I18). I19 is stated with the choices it has, none of them a permanent
limit on extensions. k6 names the defect F4-3p-src's value has against HTML, and the cost of an Image Button request
state. F4-3p-tbl and F4-3p-src stay two PRs, on their axes (§5.1's test now says how it reads them); their gate
question is answered (ahead, on this base's facts). No slice and no wait in front of LC-3 is added. The record file
lists each item. Rev 5.5.1's status follows.

**Status (rev 5.5.1).** Rev 5.5.1 applies the notes of the architect's structural review of rev 5.5 (PASS on
`d27ff582`, 2026-12-19; PM 1877), and nothing else. k6 answers its questions (a) and (b) with their grounds and keeps
the report to the PM as a backstop; its (c) names `#11-input-image-state` as the receiver; §7.6 names the owner of
`dependency-order.md`. No edge and no slice changes. Rev 5.5's status follows.

**Status (rev 5.5).** Rev 5.5 records one PM ruling, **PM 1862 (2026-12-19)**, and nothing else. PM 1862 adopts the
architect's ruling r2 of 2026-12-05 (option B′; its user gate is none) and **amends PM 1162's OQ-3 = B**, the order
of this program against `IBP-classify`. No other ruling is reopened, and no decision of §0.5 changes. What changes:

- **k7 is rewritten, and is the one place the order is stated** (§5.2). `IBP-classify` is divided into nested PRs
  under IBP's own node rule (IBP `:1373`–`:1385`). Its **first nested PR** connects the `HtmlElementHandler` seam —
  the registry, the key, the home of the built-ins — and lands F7, with a production reader, and reads neither E3's
  nor E31's data. **F4-1 waits for that PR's landing and for nothing else of the node.** k7 states what it supplies
  (one trait, registry and lookup reachable from production), the conditions that PR's plan shows (PM 1862 item 3,
  each of them), and F4-1a's base (the landing; a plan draft does not pass k7). The names and the cut of the nested
  PRs are the `IBP-classify` plan-memo's, not this memo's.
- **LC-3 – LC-6 no longer wait for E3 or E31** (k6, which follows the chain through F4-3b). F4-1e is behind F4-3b and
  reads F16's query, a later nested PR's, only where a force exists (k19). k6 takes up three questions that could have added an
  edge from a slice in front of LC-3 (as corrected in rev 5.5.1: two are answered no, the third has a receiver).
- **§7 keeps B as the record (PM 1162) and gives B′ as the current ruling** (§7.6, new). §7.5's re-evaluation
  condition is spent: PM 1862 is its outcome.
- **§9.4's `IBP-classify` input lines go to the first nested PR's plan**, which states for each the form it admits
  or the reshape it leaves to F4-1b.
- Every other sentence that stated the old order points to k7 (§5.1's gates and its table of the prerequisites,
  §5.3, D-8, D-13, I12, I18, I19, T-CLS, §9.1, §9.6 (6), (15) and (34), §9.7, §10). A passage quoted from an earlier
  ruling, and each earlier status paragraph below, is left as written.

IBP, the list-counter memo and the E26 memo are not edited. Rev 5.4.1's status follows, unchanged.

**Status (rev 5.4.1).** Rev 5.4.1 folds the three MINs of the focused re-check of rev 5.4 (N7 – N9), and nothing
else. No ruling is overturned and none is asked for. The forced value's predicate reads the `HintInput` the one fill
path gives for its member (§1.1's sketch), and "no second predicate" is now "no second exposing query" (§1.1's
facts table, §5.3, §9.4 line 7; N7). §0.2 lists PM 1416 item 3 (N8). §5.3 F4-1e stops the plan, to the PM, on a
cause of unreachability outside the facet's scope (N9). Rev 5.4's status follows, unchanged.

**Status (rev 5.4).** Rev 5.4 folds the focused re-check of rev 5.3 (Step 4.5: no CRIT, one IMP, five MINs, no
structural finding; F5-N1 – F5-N6) and one PM ruling (PM 1416 item 3), and nothing else. No ruling is overturned.
`IBP-ua-display`'s PR, if it lands after F4-1e, owns T-FORCE's cells where a force exists (§9.4 line 7; I34, I35,
T-FORCE; F5-N1). A forced value's condition is a fact with a predicate over its resolved value (§1.1's sketch, D-1;
F5-N2). The unit check on a forced value's property is an allow-list, `display` only at F4-1e (D-1, §5.3, T-REJ,
§9.6 (31); F5-N3). I35 names `#11-sandbox-flag-set-sources` as the receiver of the census of entries with no F9
stamp, as a facet of that slot (PM 1416 item 3). The rest is wording (§0.3a, D-1's count, §3's Cascade row). The
record file's rev 5.4 entry lists each finding with where it is folded. Rev 5.3's status follows, unchanged.

**Status (rev 5.3).** Rev 5.3 folds plan-review round 5 (on `86906d7a`: no CRIT, five unique IMPs, eighteen MINs, no
structural finding) and nothing else. No ruling is overturned and none is asked for. What changes:

- **The forced value's condition has one creator in every order** (D-1; R5 Ax2 IMP-1). `ElementFact`, the closed set
  the condition is a member of, is created by F4-3b and by nothing else; **F4-1e now follows F4-3b** (k19; rev 5.2 had
  it after F4-1b only, so either slice could have been the set's first lander). A member of the set lands with its
  first declarer. D-1 gives the lens; §9.6 (30) reports it.
- **The forced value is the property's computed value, written after `adjust_display`** (D-1, I33; R5 Ax4 MIN-2, Ax1
  MIN-1): CSS Cascade 5 §4.4, the stage HTML §15.4.1's "force … to compute to" names. §9.6 (31).
- **Its condition's inputs are style inputs with writers** (R5 Ax2 IMP-2, Ax3 IMP-1): new rows I34 (the dependency
  set) and I35 (an input some entries do not write), and T-FORCE gains production-writer cells and a dynamic cell.
- **Receivers and facts that moved on main since the frame are restated** (§0.3a; R5 Ax1 IMP-1 / Ax5 IMP-1, Ax5
  IMP-2). The HTML integer rules have one implementation on main since #847, so LC-3 and PF-4's lander call it and
  land none (§1.8, §9.2 (e), §9.8 PF-4). The generated-content defect's receiver is
  `#11-render-constructs-in-dom-tree`, not P2 (§1.1, §9.5). The three legacy-colour slots are closed. The list-counter
  memo's two annotations landed with #839.
- **The base decision: the coordinate frame stays `fda881fb` (re-read at `f648708f`), and the state it no longer
  describes is recorded at `99032917` in §0.3a.** The reason, by what a slice acts on. A `file:line` is a pointer: it
  goes stale with every commit on main (55 since the frame, touching 23 of the 71 paths rev 5.2 cited; verified
  2026-12-03, §0.1), every slice
  re-greps B1 – B32 at its own base before it uses one (§5.3), and a re-anchor to `99032917` would be stale again at
  the next landing while costing a re-read of every cited line. A **state claim that routes work** — who lands a
  rule, which slot receives a defect, whether a record is still owed — is acted on straight from this memo, by other
  programs and by the PM's records, with no re-grep in between; so the claims of that kind that round 5 found
  stale, and the state facts among B1 – B32, were re-measured at `99032917` and are stated as of that commit. §0.3a
  lists what changed, what was re-run and held, and the cited files whose lines moved and are not restated; its last
  row says what was not re-measured. One cost of keeping the frame, stated: this branch's tree is the frame's, so a
  path or symbol that exists only on main is marked "(NEW: on main …)" where §0.3a first names it.
- **Two operative tables are back in this memo** (§8.0, §8.6; R5 Ax3 MIN-5), moved byte-identical from the record
  file: F4-1a and §10 use them as inputs.
- The rest of round 5's MINs; the record file's rev 5.3 changelog entry lists every finding with where it is folded.
  Rev 5.2's status follows, unchanged.

**Status (rev 5.2).** Rev 5.2 folds one ruling and nothing else: **PM 1377 (USER DECISION, 2026-12-02), option
(a)**. HTML §15.4.1's `audio` force goes on F-4's handler as D-1's third kind, the forced value, and the force part
of IBP's ratified F15 Home (IBP `:1186`) moves to F-4 at F4-1e's landing. The content of the force is unchanged;
only its home moves. Rev 5.1 had reported this in §9.6 (28) as not asked; the PM took it to the user because it
changes IBP's ratified record (PM 1224 (2)). §9.6 (28) records it with the option text the user saw; D-1, §7.3 (2),
§9.4, §9.3 (the annotation of IBP `:1186`, owed at F4-1e's landing) and §10 cite it. Rev 5.1's status follows,
unchanged.

**Status (rev 5.1).** Rev 5.1 completes PM 1224 item 3 and applies PM 1362 (3). It folds round 4's findings that are
independent of the seam (the six IMPs, and every MIN rev 5 did not make moot), **PM 1225** (F4-3b's `DROP_PROPERTIES`
rustdoc cites `#11-css-text-size-adjust-unsupported` and Compatibility Standard §3.4.2, and does not call the drop
spec-correct; §5.3) and **PM 1226 (user)** (the user's answer on §9.6 (16): F4-1d no longer waits on it; §4.3, §5.1,
§5.3, §9.6 (16)). Ledger rows are cited slot ID first (§0.1; PM 1362 (3)). Round 4's five seam findings (C1a, C1b,
C2, R4 Ax5 IMP-2, R4 Ax3 IMP-4) are answered in the seam memo's §7 and are not re-solved here. Two folds change §5's
slice set, and §9.6 (27), (28) report them: **F4-3p-ecs is two PRs**, F4-3p-tbl and F4-3p-src (R4 Ax3 IMP-6), and
**F4-1e** (NEW) lands D-1's third kind, the **forced value** (R4 Ax2 IMP-3). The facts rev 5.1 adds were read at
`fda881fb` and re-read at `f648708f` (the base the two sibling memos measure, §0.1); where a line differs, both are
given. Rev 5's status follows,
unchanged except for its last bullet.

**Status (rev 5).** Rev 5 carries what two sibling plans require of this memo, and nothing else. It is not a review
round. The two plans: **the seam memo**, `docs/plans/2026-11-compat-member-handoff-seam.md` (rev 4.3, `fc8cb3a3`),
which since **PM 1224** (USER DECISION, 2026-11-28) owns how the compat members of `IBP-ua-display`'s population land;
and **the S-dir memo**, `docs/plans/2026-12-s-dir-core-display-rule.md` (rev 3.5, `49a7d293`), which owns the core
`display: block` rules of `dir`, `listing`, `plaintext` and `xmp` (USER DECISIONS PM 1292, PM 1310, PM 1330). Their
requirements on this revision are the S-dir memo's §7, rows RD-1 – RD-7 and RD-7a, and the seam memo's §8.1, with its
row RD-8 (PM 1320 (2): no merged copy). This memo cites each by memo and row and restates none; §8.6 lists where each
is carried (in this memo again since rev 5.3; rev 5 – rev 5.2 had it in the record file).

- **The seam has left this memo (PM 1224).** Form B (PM 1174) and OQ-4 (b) (PM 1211) are superseded for the compat
  members: **S-1** lands the five members' `display` rules in the legacy sheet before F4-0, no pin and no flip event
  exists on a member's document-tree cell, **F4-2b and Δ8 are deleted**, k17 is withdrawn, and OQ-5 has lost its
  subject. The F4-2 node has one PR again; it keeps the name **F4-2a**, so that the rulings and the sibling memos that
  name it still point at it. §4.6 is a pointer to the seam memo. Δ1 stays in F4-2a, stated conditionally.
- **`dir`, `listing`, `plaintext` and `xmp` ("the four") are not compat members.** Their `display: block` is a core
  rule, landed by **S-dir** before F4-0, on HTML §16.3.3's "must". Rev 4.1 had those four rules as compat units F4-2b
  lands; every such statement is superseded. D-5 has **one named, closed exception**, the §16.3.3 core set (D-6 (a)),
  which is the form F4-1b holds the four rules in (RD-1); D-16's second half has the matching exception (RD-2); F4-0
  has two new predecessors, **S-1 → F4-0** and **S-dir → F4-0** (RD-3).
- **D-6 (a)'s exception is `display` and HTML §15.3.5's `unicode-bidi: isolate`** (PM 1360, applying PM 1330). The
  `isolate` is written by `#11-dir-attribute-ua-rule-in-core` and not by this program (RD-7a).
- **PF-7 is a registered slot** (`#11-html-obsolete-element-rendering-equivalences`, PM 1340 (2)); "registered … not
  before" is superseded (§9.8).
- **Folded in rev 5.1**: round 4's findings that are independent of the seam, PM 1225 and PM 1226 (user), which rev 5
  left to its next revision (§9.6 (25)).

**Status history (rev 4.1, rev 4).** Moved verbatim to the record file, `docs/plans/2026-11-ua-defaults-in-html-element-handlers-record.md`.

**What rev 4 changes in the structure.** (1) The seam: §4.6 is no longer an amendment of IBP; it states how IBP's
own rules apply with F-4 as "another program", and what F4-2 takes from IBP. Edge E12b and constraint k13 are
gone, and §2 has an axis for the seam (K). (2) The global contribution has one home and one creator, F4-1b (D-3).
(3) F4-3b is cut by its own terminality test: three prerequisites (F4-3p-dir, F4-3p-ecs, F4-3p-dim) land the facts
and the dimension form ahead of it, and the deprecation record is its own PR, F4-1d (§5.1). (4) The delta set is
Δ1 – Δ10 plus the mapping deltas the F4-3 plans name (D-12): Δ9 is `center`'s centering, Δ10 the `unicode-bidi`
half of the `dir` mapping. (5) The census derives each rule's witness with its tree position and at-rule
condition and asserts that the witness matches (§5.2). The record file's §8.4 had one open question, OQ-4, **ruled (b) in rev 4.1** (PM
1211). §9.6 lists what rev 4 sent to the PM, with each ruling.

**What this memo decides** (§0.5): the one form UA defaults take (§1), the per-feature status classification and how
a layer follows from it (§1.3, §4), how cascade origin, specificity and order are kept and tested, and the origin
hints enter at (§1.4, §2, §6), what a hint mapping may read and which crate owns each read (§1.1, §1.8), the reach
into shadow trees (§1.5), the placement of `details`' UA shadow sheet (§1.6), the slices and their order with the
window table that grounds it (§5), the further amendment of E0 this program causes (§4.3), and where the program
meets IBP's lane, which since PM 1224 is the seam memo's to state (§4.6 points to it). The order against
`IBP-classify` is the PM's ruling (B, PM 1162, amended to B′ by PM 1862 in rev 5.5; §7, with the rule in §5.2's
k7), recorded here, not decided by this memo. **What it does not
decide**: any slice of the list-counter program (§9 states only what LC-3 and LC-5 get from this form),
`IBP-classify`'s registry shape (§7.3: this memo's registry decisions are input lines to the plan of its first
nested PR, k7), and the names and the cut of `IBP-classify`'s nested PRs (that node's plan-memo's; k7).

**The PM's six scope items** are answered in: (1) the move and its form — §0.5 D-1 – D-4, D-14, §1.1 – §1.2, §5;
(2) per-attribute status — D-5, §1.3; (3) origin, order, specificity and shadow reach — D-8, D-9, §1.4 – §1.5, §2,
§6; (4) E0's gate and #408 — §4; (5) CV-details' UA shadow sheet and F-17 — D-11, §1.6; (6) the order against
`IBP-classify` — §7 (ruled B, PM 1162; amended to B′, PM 1862, rev 5.5: §7.6 and k7).

**One other plan is amended by a record in this memo**, and that record is in a plan-review's scope as a cross-plan
change: the list-counter memo (§4.4; PM 1163 P2, PM 1168 Q2, PM 1174; withdrawn for `display` in rev 5, PM 1310 / PM
1330). **IBP is not amended**, and this memo no longer reads IBP's rules for the compat members: that reading is the
seam memo's (PM 1224), and §4.6 is a pointer.

**Approval scope**: a plan-review of this memo ratifies §0.5's decisions, §2's invariants, §5's slice set / order /
constraints and §9's records. §1's mechanism sketches (type and function names, signatures, crate-internal layout),
§6's cell expectations and the per-slice obligations are **input to each slice's plan-review**, which re-derives them
and may change them. A name marked (NEW) is a proposal for the slice that introduces it.

---

## §0. Frame, inputs, premises, decisions

### §0.1 Coordinate frame

- Every `file:line` reference is at main `fda881fb` (`git rev-parse --short origin/main` → `fda881fb`, merged into
  this branch for rev 4), except references into other plans, which name their own commit. Each slice's plan
  re-greps at its own base. Revs 1 – 2 were anchored at `301eae83` and rev 3 at `c1c71c31`. **Rev 4's re-anchor**:
  `git diff --name-only c1c71c31 fda881fb` names nine files — five code files (`src/lib.rs` of
  `elidex-layout-flex`, `-grid`, `-multicol` and `-table`, and `elidex-layout-block/src/block/mod.rs`) and four
  plan files of the paged-layout programs. This memo cites none of the nine: the 62 paths it
  cites (`/usr/bin/grep -o -E '(crates|docs|\.claude)/[A-Za-z0-9_./-]+\.(rs|md|toml|py|sh)'` over rev 3, sorted
  unique) and that list have no common line (`comm -12` → empty; control: the same `comm` against the cited list
  itself → 62). So no cited line moved, and the base in every reference is restated as `fda881fb`. The three
  measured counts that sum over all crates were re-run and did not change: B9 (53), B13 (95), B20 (9 of 53).
  **Rev 5.3 does not re-anchor** (the status line gives the reason). The same `comm` at origin/main `99032917` (`git
  rev-parse --short origin/main` after `git fetch`, 2026-12-03; 55 commits after `fda881fb`, 40 after `f648708f`)
  names 23 of the 71 paths rev 5.2 cited (verified 2026-12-03 with the `grep -o -E` and `comm -12` above, over
  `86906d7a`'s text; control: the cited list against itself → 71). The paths rev 5.3 adds are cited at `99032917`. §0.3a lists them, and
  restates at `99032917` the state claims that route work and that round 5 or this revision's re-run found changed;
  its last row says what was not re-measured. A `file:line` outside §0.3a, or not marked with `99032917`, is still
  the frame's.
- "The list-counter memo" is `docs/plans/2026-11-list-counter-ua-rule-and-hints.md` at rev 3.7. It is **on main**
  since #793 (`703737ef`) and in this tree; the text at `703737ef` is the text of commit `f619a19b`, and it had not
  changed at the frame (`git diff --quiet 703737ef fda881fb -- docs/plans/2026-11-list-counter-ua-rule-and-hints.md`).
  It is cited as **"list-counter memo rev 3.7 (`f619a19b`)"** with § ids, and with `:line` numbers where a line is
  named. **It has changed on main since** (rev 5.3; R5 Ax5 MIN-1): #839 (`ffd3c0c7`) added the two annotations of
  its user-ruling record, 27 lines after `:1961` (`git diff -U0 fda881fb 99032917 --` the file → one hunk, `@@
  -1961,0 +1962,27 @@`). Every `:line` here is still `f619a19b`'s; on main a line after `:1961` is that number plus
  27 (§4.4 names the ones this memo cites).
- "E0" is `docs/plans/2026-06-e0-shell-style-compat-mode.md`; "A0" is
  `docs/plans/2026-06-web-api-compat-split-design.md`; "IBP" is `docs/plans/2026-09-inline-box-predicate.md`; "the
  E26 memo" is `docs/plans/2026-10-content-visibility.md`. Its Erratum 2 is on main with #793 (`703737ef`; the same
  text as `c9e3eef2`); Erratum 1 and D7 are also at `fda881fb`.
- Spec text is quoted from `.claude/tools/webref body <spec> <anchor>` with its `# source:` URL (§3.2); every § number
  is from `webref heading` / `webref coverage-map` (§3).
- Ground order for every decision (CLAUDE.md 至上命題): (1) spec → (2) where the spec is silent, elidex's principles →
  (3) only then measurement, as evidence. No decision here reaches rung (3) for its outcome; §5.2's census is a
  measurement of elidex's own output, used to prove that a move changes nothing. The memo cites no other engine.
- "A cell turns wrong" means: an observable that holds its spec value before a slice lands and does not hold it
  after. A cell that changes from one wrong value to another is not a hazard. A cell that the ruled carve (§0.2)
  places outside core is **carved**, not wrong; a change of the carve's extent is stated as such (Δ2, §5.2).
- "UA default" below means either kind of unit HTML §15.2 names: a rule of the user-agent level style sheet, or a
  presentational hint; and, from rev 5.1, the third kind HTML §15 states outside those two positions, a value the
  user agent forces "irrespective of CSS rules" (D-1's **forced value**; HTML §15.4.1).
- "**Unreachable**" (of a unit, in the census) means: no production code path at the base can put an element into
  the state the unit's selector needs. It is recorded with the command that shows it, not as "does not apply"
  (§5.2).
- R1's findings are cited as "R1 Ax*n* IMP-*m* / MIN-*m*" (axis and number in the round-1 reports on `31e1c36a`),
  R2's as "R2 Ax*n* IMP-*m* / MIN-*m*" (the round-2 reports on `7f7745c1`), and R3's as "R3 Ax*n* IMP-*m* /
  MIN-*m*" (the round-3 reports on `5d8fd717`), and R4's as "R4 Ax*n* IMP-*m* / MIN-*m*" (the round-4 reports on
  `b70053aa`).
- "**A pin**" and "**a flip event**" are IBP's terms (its §0.6 item 7; cell 17c's idiom): the exposing PR asserts
  elidex's value in a test, names the conformant value, and names the flip event, the other program's PR that makes
  the cell right. On the seam with IBP's lane this memo uses both words in that sense only, as the seam memo's §0.1
  defines them (PM 1278). **A census record is not a pin**: F4-0 records the value its base gives, exposes nothing and
  is no PR's deferral. This memo's own word for the census ("pinned rule set", "pinned feature set", "a test that pins
  a population") is kept and means a recorded set.
- **The two sibling memos** (rev 5). "The seam memo" is `docs/plans/2026-11-compat-member-handoff-seam.md` at rev 4.3
  (`git -C <its worktree> show fc8cb3a3:<path>`; branch `layout-compat-handoff-seam-plan`); "the S-dir memo" is
  `docs/plans/2026-12-s-dir-core-display-rule.md` at rev 3.5 (`49a7d293`; branch `layout-s-dir-plan`). Neither is on
  `main`. Both measure code at `origin/main` `f648708f` and cite this memo by the line numbers of rev 4.1
  (`b70053aa`); a line number in an RD row is that copy's, not this revision's. "**The four**" are `dir`, `listing`,
  `plaintext` and `xmp`; "**the three**" are the last three; "**the five members**" are `basefont`, `noembed`,
  `noframes`, `param` and `marquee` (the seam memo's M1 – M4 and M9). "**S-1**" and "**S-dir**" are those memos' PRs.
  **Ledger rows are cited by slot ID first** (PM 1362 (3)), with the row's line in `project_open-defer-slots.md` as an
  auxiliary pointer. Every cited row was re-read on 2026-12-02 for rev 5.1 and its line restated; the ledger grows
  while this memo is open (it gained rows during that reading), so the slot ID is the reference and a line may drift.
  It has drifted again by 2026-12-03 (five to eight lines for the rows after `:1960`; R5 Ax5 FP-2): the lines given
  with "read 2026-12-02" are that day's, and the rows rev 5.3 cites for the first time carry the line read on
  2026-12-03, marked so.
- "**Static DOM**" (of a census cell) means: the DOM as the parser and the creation-time writers leave it, with no
  later attribute change. A cell that is right for a static DOM says nothing about a state that a later mutation
  should have changed (B18).

### §0.2 Inputs inherited (ratified; stated, not re-argued)

- **OQ-1 of the list-counter program — PM 1152 (user, 2026-11-27).** The user's words:
  「既存の私の意見は一旦無視していいです。あなたに求めたいのは今現在 valid な仕様を考えることと、それ以外は compat に落とす振り分けです」. *Reading*: **DR-4** in its rung-1
  force — every engine mode is held to HTML §15, less a compat carve recorded as a nonconformance (list-counter memo
  rev 3.7 (`f619a19b`) §1.2, §8 OQ-1 (a)). *Option*: **B** — a UA default's layer follows the status of the markup
  feature it maps: a current-standard feature is core in every engine mode; a feature HTML §16 lists as obsolete is
  compat (ibid. §1.5 P-1b, §1.6, §8 OQ-1 (b)). E0 is amended per that memo's §9 record (§4.3 below lists which
  passages, and what this program adds).
- **PM 1158 (2026-11-27; the user left the call to the PM).** HTML §16.1's *obsolete but conforming* features go to
  compat beside §16.2's *non-conforming* ones (ibid. §8 OQ-1 (c)).
- **OQ-2 of the list-counter program — PM 1153 (user, 2026-11-27): Z.** F-4 runs first, as its own program; every
  HTML element's UA rules and presentational hints move onto `HtmlElementHandler`; then LC-3 lands the list hints in
  the form F-4 lands (ibid. §8 OQ-2). This memo's mandate.
- **The seven input lines** of ibid. §9 (the F-4 entry). §9.1 below answers each.
- **D-6 of the list-counter program** (ibid. §0.4): HTML §15.3.7's rule `ol, ul, menu { counter-reset: list-item }`
  is core in every mode, and `dir` has it with them by HTML §16.3.3's "must"; the rule's text, layer and modes do
  not change with the form. F-4 lands no list rule; it lands the form LC-3 writes that rule in.
- **E26 D7** (the E26 memo, §0.4 D7; user-ratified with that memo): `HtmlElementHandler` *declares* a UA shadow
  template — the tree's shape and its UA shadow sheet — as data, and builds nothing. §1.6 places that sheet in this
  program's form; it does not re-decide D7.
- **PM 1162 (2026-11-27)**, the rulings on rev 1's open questions and §9.6. Each is recorded where it applies, with
  rev 1's options kept as the record: OQ-1 (a) and OQ-2 (i') in the record file's §8, OQ-3 B in §7 and the record file's §8, §9.6 (1) and (2) in §4.2 and
  §9.6. **OQ-3 = B is amended by PM 1862** (the next bullet; rev 5.5).
- **PM 1862 (2026-12-19)**, amending PM 1162's OQ-3 = B to **B′**: `IBP-classify` is divided into nested PRs under
  IBP's node rule, and F4-1 waits for the first of them only. It adopts the architect's ruling r2 of 2026-12-05
  (`rulings/2026-12-05-lc3-order-oq3.md` in the PM's records; user gate none: it changes no user decision and no
  ratified sentence of IBP). Recorded in §5.2's k7 and k6 and in §7.6 (rev 5.5).
- **PM 1163 (2026-11-27)**, the rulings on R1's items P1 – P6. Each is recorded where it applies ("PM 1163 P*n*");
  the record file's §8.1 lists the six with the PM's lens.
- **PM 1164 (A), PM 1167 and PM 1168 (2026-11-27)**, the rulings on rev 1.1's records, on rev 2's §9.6 (4) – (9)
  and on R2's five PM-bound items. Each is recorded where it applies; the record file's §8.2 lists them. PM 1168 Q1 is reversed by
  PM 1174.
- **IBP §0.6 item 12 — decided by the user, 2026-09-28, option (A)** (IBP `:1029`–`:1047`). A102's separator is
  read as "the size of the repair: a whole program with its own umbrella and slot, whichever lane owns it", and
  its ratio is "a program-scale repair is never ordered ahead of this lane". With it, item 7's pinned-divergence
  clause (`:861`–`:871`): "When the repairer is another program (item 12, the A102 amendment), the exposer records
  the pinned divergence (cell 17c's idiom: elidex's value asserted, the conformant value named, the flip event
  named …)", and such a pin "is … the exposing PR's own deferral" (item 13, decided by the user the same day).
  F-4 is such a program: it has this umbrella and the slot `#11-ua-defaults-in-html-element-handlers`. Rev 4.1's §4.6
  applied the three items under form B. Since PM 1224 how they apply to the compat members is the seam memo's (its
  §0.3, §4.4); this memo re-decides none of them.
- **PM 1174 (2026-11-27)**, the terminator call on round 3 and form B (the record file's §8.3; superseded for the compat members by PM
  1224); with it **PM 1173 (11)**,
  **PM 1174 (2)**, **PM 1176** and **PM 1195 (A5)** (the record file's §8.3).
- **PM 1224 (USER DECISION, 2026-11-28)** — the program's shape, option (1): one small plan owns the hand-off of the
  compat elements, and F-4 and IBP only refer to it. That plan is the seam memo. With it, as the seam memo's §0.4
  records them: PM 1236, PM 1237 (shape O: S-1 lands the members before the census, with no pin), PM 1241, PM 1243
  (OQ-S2 (a): this memo's text cannot close the placement options IBP `:1986`–`:1988` gives `IBP-ua-display`; this
  memo is unapproved), PM 1278, PM 1283 and PM 1320.
- **PM 1292, PM 1310 and PM 1330 (USER DECISIONS, 2026-11-29 and 2026-12-01)** — the `display: block` of `dir` (PM
  1292), and of `listing`, `plaintext` and `xmp` (PM 1330), is core, on HTML §16.3.3's "must"; the rules land before
  F4-0 (PM 1310, superseding PM 1295), by a PR of their own, S-dir (PM 1317, route (ii)). The option texts the user
  saw are quoted in the seam memo's §0.3 and the S-dir memo's §0.3, and nowhere here. With them: PM 1317 ((f)2: the
  annotation of the list-counter memo's `:1924`, reading A; (f)3(a), (f)3(b)), **PM 1340** (S-dir declares `display`
  only; PF-7's slot is registered), **PM 1353** (the semantics half of §16.3.3 is a facet of
  `#11-a11y-default-role-on-handler`), **PM 1357** (the receivers of HTML §15.3.5's two `unicode-bidi` rules) and **PM
  1360** (the four's §15.3.5 `isolate` is core; D-6 (a) widened).
- **PM 1225, PM 1226 (user) and PM 1362 (rev 5.1).** PM 1225 (2026-11-28) re-ruled PM 1195's A5: Compatibility
  Standard §3.4.2 makes `-webkit-text-size-adjust` a legacy name alias, the slot
  `#11-css-text-size-adjust-unsupported` (Owner L1) is registered, and F4-3b's rustdoc cites it without calling the
  drop spec-correct (§5.3). PM 1226 (user) (2026-11-28) is the user's approval of the sentence for design doc 07 §7.6
  (§9.6 (16), where the option text is quoted). PM 1362 (2026-12-02): (1) the list-counter memo's `:1955` is annotated
  by reading B (§4.4, §9.6 (24)); (2) rev 5.1 folds PM 1224 item 3's rest, then a full round 5; (3) ledger cites are
  slot ID first (§0.1); (4) the record part moved to the record file first, as a pure move (`02322e47`).
- **PM 1377 (USER DECISION, 2026-12-02; rev 5.2)** — option (a): HTML §15.4.1's `audio` force is D-1's forced value
  on F-4's handler, and the force part of IBP's ratified F15 Home (`:1186`) moves to F-4 at F4-1e's landing; the
  content of the force is unchanged, only its home moves. The option text the user saw is quoted in §9.6 (28), and
  nowhere else.
- **PM 1383 and PM 1385 (2026-12-03; rev 5.3)** — `#11-render-constructs-in-dom-tree` is registered (PM 1383) as the
  program that takes render-phase constructs out of the DOM tree relation, generated content and the table fixup
  among them, and the two direct writers of `PseudoElementMarker` have it as their receiver (PM 1385). This memo
  cites the slot where rev 5.1 named P2 for generated content (§1.1, §9.5) and decides nothing of that program.
- **PM 1416 item 3 (2026-12-03; rev 5.4)** — the receiver of the census of entries with no F9 stamp (the entries
  that create a Window document root without one) is the existing slot `#11-sandbox-flag-set-sources` (program
  `IBP-sandbox`); the census is added to that slot as a facet, and no new slot is created. I35 names the slot. The
  pmo, before writing the facet, checks whether the slot's body already holds the per-entry census, and writes
  nothing if it does (rev 5.4.1; N8).

### §0.3 Facts measured at `fda881fb`

| # | Fact | Command / location |
|---|---|---|
| B1 | The seam: `HtmlElementHandler` (`crates/core/elidex-plugin/src/traits.rs:222`) has `spec_level` (`:227`), `default_style` (`:232`), `create_element` (`:237`), `parse_behavior` (`:240`), `accessibility_role` (`:245`). Its only uses are inside `elidex-plugin` | `git grep -n -E 'create_html_element_registry\|HtmlElementHandler\|default_style\(' -- crates` → hits under `crates/core/elidex-plugin/` only (`README.md:5`, `src/lib.rs:81`, `src/handlers/mod.rs:6`, `src/handlers/html.rs`, `src/traits.rs`) |
| B2 | Built-ins: six handlers (`div`, `a`, `img`, `script`, `button`, `iframe`), registered at `crates/core/elidex-plugin/src/handlers/html.rs:190`–`:195`; two carry a `default_style` (`a`: blue + underline; `iframe`: inline-block 300×150 with a 2px inset border) that disagrees with `UA_CSS` (`a:link` `#0000ee`, no `iframe` rule) and is read by nothing | `git grep -n 'registry.register_static' -- crates/core/elidex-plugin/src/handlers/html.rs` → the six lines |
| B3 | The plugin `CssRule` (`traits.rs:177`) is a string pair (`selector: String`, `declarations: Vec<(String, String)>`); `elidex-plugin` has no dependency on any elidex crate, so it cannot name `elidex_css::Selector`, `elidex_css::Declaration` (`crates/css/elidex-css/src/declaration.rs:50`) or `EcsDom` | `sed -n '/^\[dependencies\]/,/^\[/p' crates/core/elidex-plugin/Cargo.toml` lists no `elidex-*` line; `elidex-ecs` lists `elidex-plugin`; `elidex-css` lists `elidex-plugin`, `elidex-ecs`; `elidex-style` lists `elidex-css`, `elidex-ecs`, `elidex-plugin`; `elidex-dom-compat` lists `elidex-css`, `elidex-ecs`, `elidex-plugin`, `elidex-bidi` |
| B4 | `HtmlSpecLevel` (`crates/core/elidex-plugin/src/spec_level.rs:10`) has `Html5`, `Legacy`, `Deprecated`; it is read once, by the trait's default (`traits.rs:227`–`:228`) | `git grep -n 'HtmlSpecLevel' -- crates` → `lib.rs:76` (re-export), `spec_level.rs:10`, `traits.rs:10`, `:227`, `:228`, `:444` |
| B5 | The core UA sheet: `UA_CSS` (`crates/css/elidex-style/src/ua.rs:14`–`:193`), parsed once by `ua_stylesheet` (`:197`) as `Origin::UserAgent`. Two production reads: the sheet list of every document resolve (`crates/css/elidex-style/src/lib.rs:357`) and the shadow-tree list `[ua, shadow_sheet]` (`crates/css/elidex-style/src/walk.rs:409`–`:414`) | `git grep -n -E 'ua_stylesheet\(' -- crates` less `legacy_ua_stylesheet`: `lib.rs:357`, `walk.rs:409`, the definition, and seven test lines in `ua.rs` |
| B6 | Every selector in `UA_CSS` has a type selector as its subject compound; none has a combinator, a pseudo-element or an at-rule; compounds use `:link`, `:visited`, `:disabled`, `:not([type=…])` and `[dir='ltr']`-style attribute tests | by reading `ua.rs:15`–`:192` in full |
| B7 | The legacy UA sheet: `LEGACY_UA_CSS` (`crates/dom/elidex-dom-compat/src/legacy_ua.rs:28`–`:32`), three rules (`strike`, `big`, `center`), `Origin::UserAgent`; passed as an extra UA sheet by the shell's compat arm (`crates/shell/elidex-shell/src/lib.rs:127`–`:131`) and the print path (`crates/shell/elidex-shell/src/pipeline.rs:416`); **not** in the shadow-tree list (B5), so a `strike` inside a shadow tree gets no rule in any mode | `git grep -n -E 'legacy_ua_stylesheet\(' -- crates` |
| B8 | The hint generator: `get_presentational_hints` (`crates/dom/elidex-dom-compat/src/presentational.rs:47`), a `match` on the tag string. Its arms: the `dir` attribute on every element (`:61`, `push_dir_attr` `:426`, reading descendant text for `auto`); `width` / `height` (`:98`–`:115`); `bgcolor` / `background` (`:118`–`:133`); `align` (`:136`–`:160`); `table` `border` / `cellspacing` (`:163`–`:175`); `img` `border` (`:167`–`:169`); `font` (`:177`–`:179`); `valign` (`:182`–`:184`); `cellpadding`, read from the ancestor `table` (`:187`–`:189`, `:673`). It reads `TagType` and `Attributes` and no `Namespace` (B24). Several arms act only on keyword values (`push_align_attr` `:479`, `push_valign_attr` `:498`, `push_table_align_attr` `:520`) | by reading `presentational.rs:44`–`:194` in full |
| B9 | The hint seam in the cascade: `collect_and_cascade`'s `extra_declarations` (`crates/css/elidex-style/src/cascade/mod.rs:218`–`:239`) — `Origin::Author`, `Specificity::default()`, `stylesheet_index` 0, `source_order` 0, `TreeContext::Element`, pushed before the sheets. Fed by `hint_generator` at one call (`walk.rs:219`), reached from the flat-tree walk (`walk.rs:321`) and from `preliminary_root` (`walk.rs:252`) | `git grep -c -E 'hint_generator\|no_hints\|get_presentational_hints' -- crates` summed → 53 lines |
| B10 | UA-origin order today: `importance_layer` 0 for normal UA declarations (`cascade/mod.rs:93`–`:101`), then context, specificity, `stylesheet_index` (core sheet 0, legacy sheet 1: `lib.rs:356`–`:361`), `source_order` (`cascade/mod.rs:65`–`:85`). The matcher takes the highest specificity among a rule's matching selectors (`cascade/mod.rs:324`–`:330`) and walks every rule of every sheet for every element (`:310`–`:318`) | by reading |
| B11 | Selector matching reads no namespace: a type selector matches the tag string of an element in any namespace | `git grep -n -i 'namespace' -- crates/css/elidex-css/src/selector` → 0 lines; control: `git grep -n -i 'namespace' -- crates/css/elidex-style/src/walk.rs` → `:96` |
| B12 | E0's gate: `presentational_compat` of `StyleCompatPolicy` (`spec_level.rs:228`), read at **two** sites (`/usr/bin/grep -n 'presentational_compat()' crates/shell/elidex-shell/src/lib.rs crates/shell/elidex-shell/src/pipeline.rs` → `lib.rs:126`, `pipeline.rs:412`). The first is `resolve_with_mode` (`crates/shell/elidex-shell/src/lib.rs:118`–`:156`): the compat arm passes `[legacy_ua]` + `get_presentational_hints`, the core arm `[]` + the shell's `no_hints` (`:162`). The second is the print path's `build_paged_pipeline` (`crates/shell/elidex-shell/src/pipeline.rs:401`, the read at `:412`; `#[allow(dead_code)]` at `:400`: "Exposed for future print/PDF integration"), which makes the same choice for `prepare_print_style` (rev 1 said "read once"; R1 Ax2 MIN-1). **It has no production caller**: `git grep -n 'build_paged_pipeline' -- crates` → the definition and four lines of `crates/shell/elidex-shell/src/pipeline/page_unit_tests.rs`. So the print entry is reached by tests only (§9.8 PF-6). `PipelineResult.engine_mode` can change between two `re_render` calls on one DOM (`crates/shell/elidex-shell/src/tests.rs:925`–`:946`) | by reading |
| B13 | Cascade entries: 95 lines match the three entry names | `git grep -c -E '(resolve_styles(_with_compat)?\|prepare_print_style)\(' -- crates` summed → 95. At `301eae83` it was 92, which the list-counter memo rev 3.7 (`f619a19b`) §5.3 LC-3 classifies (4 production calls, 1 tool, 3 benches, 1 fixture, 75 test lines, 3 definitions, 1 delegation, 4 doc lines); the three added lines are test lines (`crates/css/elidex-style/src/tests/flex_grammar.rs` +1, `crates/layout/elidex-layout/src/layout/tests/grid_alignment/boundaries.rs` +2; #794) |
| B14 | No UA shadow tree exists yet | `git grep -c -w 'UserAgentShadowRoot' -- crates` → no line; control: `git grep -c -w 'ShadowRoot' -- crates/css/elidex-style/src/walk.rs` → 2 |
| B15 | The facets `ParseBehavior`, `AccessibilityRole`, `ElementData` have no reader outside `elidex-plugin` | `git grep -n -E 'ParseBehavior\|AccessibilityRole\|ElementData' -- crates` less `crates/core/elidex-plugin/` → 0 lines; control: `git grep -c 'ParseBehavior' -- crates/core/elidex-plugin` → 16 lines over three files |
| B16 | Design SSoT of the trait: `docs/design/ja/07-plugin-system.md` §7.2 (`:28`–`:35`, `fn default_style(&self) -> &[CssRule]`) and §7.6 (`:181`–`:185`, `HtmlSpecLevel` "タグ単位の分類"); `docs/design/ja/15-rendering-pipeline.md:11` ("TagType … HtmlElementHandlerプラグインにディスパッチ") | `git grep -n -E 'HtmlElementHandler\|default_style\|HtmlSpecLevel' -- docs/design/ja docs/architecture` |
| B17 | The hint position is author origin in the outermost context: `hint_source` has `origin: Origin::Author`, `context: TreeContext::Element` (`cascade/mod.rs:231`–`:233`; PM 1163 and R1 cite the site as `:225`). `importance_layer` gives every non-UA normal declaration 1 (`:93`–`:101`); the comparator orders by `importance_layer`, then context, with the outer context winning for normal declarations (`:65`–`:85`; `TreeContext` is ordered `HostShadow`, `Slot`, `Element`, `:34`). A shadow tree's `::slotted()` and `:host` rules enter as `TreeContext::Slot` and `TreeContext::HostShadow` (`:258`, `:269`). So a hint on a shadow host beats that shadow tree's `:host` rule, and a hint on a slotted element beats `::slotted()`. `Origin` has two variants, `UserAgent` and `Author` (`crates/css/elidex-css/src/declaration.rs:40`–`:46`) | by reading; R1 Ax4 IMP-1 |
| B18 | Element states and who writes them (rewritten in rev 3; R2 Ax2 IMP-1, IMP-2). **Link state.** `set_link_state` (`crates/css/elidex-style/src/walk.rs:496`–`:507`) runs before the cascade at every entry (`:147`, `:263`). Its precondition is `is_link_element` (`:513`): an `a`, `area` or `link` with an `href` attribute. On such an element it inserts `LINK` (`:505`) and **removes `VISITED`** (`:506`); on any other element it writes nothing. `ElementState::VISITED` has no production writer: `git grep -n 'ElementState::VISITED' -- crates` → `walk.rs:506`, `matching.rs:352` (the pseudo-class name table) and two lines inside `#[cfg(test)]` of `crates/dom/elidex-dom-api/src/computed_style.rs` (`:297`, `:325`; the test module opens at `:62`). So a `VISITED` bit that a test sets on an `<a href>` is erased before the cascade, and one set on an `<a>` without `href` survives on an element `:visited` cannot match by spec. **`DISABLED`, by mutation kind.** Every writer is in `elidex-form` (`git grep -n 'ElementState::DISABLED' -- crates/dom/elidex-form`, less test lines → `init.rs:92`, `:157`, `fieldset.rs:66`). (1) *Bulk, after a parse*: `init_form_controls` (`init.rs:37`) writes per control (`:157`) and then propagates a disabled `fieldset` (`fieldset.rs:66`). Its production callers are the shell pipeline's four (`crates/shell/elidex-shell/src/pipeline.rs:576`, `:664`, `:754`, `:859`; rev 2 listed three). (2) *One element, at creation or insertion*: `create_form_control_state` (`init.rs:63`; the write for a disabled `fieldset` ancestor at `:92`), called by the reconciler on insert (`reconciler.rs:95`), by clone (`clone.rs:134`), by the inert-document path (`inert_document.rs:173`) and by the VM's `createElement` hook (`crates/script/elidex-js/src/vm/host/document_factories.rs:83`). (3) *An attribute change*: **no writer.** The reconciler's `"disabled"` arm (`reconciler.rs:255`) sets `fcs.disabled` and never `ElementState` (`/usr/bin/grep -c ElementState crates/dom/elidex-form/src/reconciler.rs` → 0; control: `/usr/bin/grep -c 'fcs\.' crates/dom/elidex-form/src/reconciler.rs` → 33). So `setAttribute('disabled')`, `removeAttribute('disabled')` and a `fieldset`'s `disabled` toggle leave `:disabled` stale. (4) *Entries*: `elidex-style` calls none of these (`/usr/bin/grep -rn 'init_form_controls\|create_form_control_state' crates/css/elidex-style` → 0 lines; control: `init_form_controls` over `crates/shell/elidex-shell/src/pipeline.rs` → 4), so `resolve_styles` and `prepare_print_style` see the `disabled` attribute and not the state unless their caller ran a writer. (3) and (4) are `#11-form-control-state-at-every-cascade-entry`'s (L3; PM 1167 item 5, widened by PM 1168 Q4; ledger `:1992`) | R1 Ax2 IMP-1, IMP-2; R2 Ax2 IMP-1, IMP-2 |
| B19 | Crate order around the cascade (`[dependencies]` of each `Cargo.toml`). `elidex-dom-api` lists `elidex-style`; `elidex-form` lists `elidex-dom-api`. So neither can be called from `elidex-style`. The DOM-side crates `elidex-style` reaches today are `elidex-ecs` (direct) and `elidex-custom-elements` (through `elidex-css`). **`elidex-form-core`** lists `elidex-plugin` and `elidex-ecs` only, and only `elidex-form` lists it, so `elidex-style` and `elidex-css` can depend on it without a cycle (rev 2 left it out; R2 Ax1 IMP-2). It defines `FormControlState` (`crates/dom/elidex-form-core/src/lib.rs:348`, `value` at `:352`), which `elidex-ecs` cannot name. `elidex-bidi` lists no `elidex-*` crate. No directionality algorithm exists outside the hint generator: `git grep -n -i -E 'directionality\|first_strong_direction' -- crates ':!crates/dom/elidex-dom-compat'` → `elidex-bidi/src/lib.rs:58`, `:63` and its tests, the re-export at `crates/text/elidex-text/src/lib.rs:7`, and a module doc line in `elidex-plugin`. The selector matcher has no `:dir()` arm (`/usr/bin/grep -rn -i ':dir\|"dir"' crates/css/elidex-css/src/selector` → 0 lines; control: `/usr/bin/grep -c '"disabled"' crates/css/elidex-css/src/selector/matching.rs` → 7). **Precedent for a home** (SQ-5): `elidex-ecs` hosts tree algorithms whose inputs are its own components (`assigned_nodes`, `crates/core/elidex-ecs/src/dom/shadow.rs:399`; `appropriate_template_contents_owner_document`, `dom/template_owner.rs:37`; `is_html_namespace`, `dom/classify.rs:135`); `elidex-form-core` hosts read-only derivations over the tree **and** form-control state (`is_fieldset_disabled`, `crates/dom/elidex-form-core/src/fieldset.rs:46`; `resolve_input_list`, `input.rs:752`) | by reading the manifests and the two crates' `pub fn` lists |
| B20 | elidex has no `aspect-ratio` property: `/usr/bin/grep -rn -i 'aspect-ratio\|aspect_ratio\|AspectRatio' crates --include='*.rs'`, less the media-query files (`crates/css/elidex-css/src/media*`), → 8 lines: two test-function names in `crates/layout/elidex-layout-block/src/block/tests/height_replaced.rs` (`:107`, `:124`; they test the natural ratio of an image), six lines about SVG's `preserveAspectRatio` (five in a VM test, one in the strict parser's attribute-name table), and — new with #794 — one doc-comment line about a replaced element's natural ratio (`crates/layout/elidex-layout-block/src/block/sizing.rs:95`), so 9 lines at this base. Control: the same command without the exclusion → 53 lines | R1 Ax3 IMP-1 |
| B21 | The shared conversions are private functions of `elidex-dom-compat`: `push_dimension_attr` (`presentational.rs:196`), `push_nonzero_dimension_attr` (`:214`), `parse_dimension_value` (`:240`), and the pixel-length parser `parse_attr_f32` (`:548`). They use `CssValue` and `LengthUnit`, which are `elidex-plugin` types (`:15`). **Who calls each** (by reading `:98`–`:115`, `:163`–`:189`, `:563`–`:700`): the dimension form is called for `table[height]` and `hr[width]` (both §16.2) and for the `width` / `height` of `img`, `canvas`, `video`, `embed`, `object`, `iframe` (current attributes); the ignoring-zero form only for `table[width]` and `td` / `th[width]`, `[height]`; the pixel-length parser only for `table[border]`, `[cellspacing]`, `[cellpadding]` and `img[border]`. Every caller of the last two is a §16.2 attribute (R2 Ax1 IMP-1). **HTML number parsers, five copies** (rev 5.1; R4 Ax1 IMP-1: rev 4.1 counted four, by reading): `parse_integer` (signed integers, HTML §2.3.4.1) and `parse_unsigned_long` (non-negative integers, HTML §2.3.4.2, which its module doc names at `:4`), both of `elidex-dom-api`'s `numeric_reflect` module (`crates/dom/elidex-dom-api/src/element/numeric_reflect.rs:88`, `:30`), above `elidex-plugin` in the crate order; `parse_positive_with_fallback` (`crates/dom/elidex-form-core/src/reflect.rs:48`); `parse_canvas_dim` (`crates/api/elidex-api-canvas/src/component.rs:166`), whose input is the pair PF-4's `canvas` mapping reads; and `parse_attr_f32` above (R2 Ax1 MIN-1). Two have readers in `vm/host`, both marshalling reads of an engine-independent parser: `parse_unsigned_long` for `<img>.width` / `.height` (`crates/script/elidex-js/src/vm/host/html_image_proto.rs:19`, `:456`), and `parse_positive_with_fallback`, through the `elidex_form` re-export, for `<textarea>`'s `rows` / `cols` (`html_textarea_proto.rs:64`, `:537`). These lines are the same at `fda881fb` and `f648708f`. "The table a row belongs to" has a second implementation, `ancestor_table` (`crates/dom/elidex-dom-api/src/element/table_mutation/mod.rs:621`, private), beside the generator's walk (`presentational.rs:673`). **Rev 5.3: at `99032917` the number-parser half of this row is superseded by §0.3a Dr-1** — #847 landed one implementation in `elidex-plugin` and re-pointed four of the five copies | R1 Ax1 IMP-1, MIN-1. The number parsers (rev 5.1): `git grep -n -i -E 'rules for parsing (non-negative )?integers\|fn parse_[a-z_]*(int\|long\|dim\|f32)' <base> -- crates ':!*tests*' ':!*_tests.rs'`, read by hand — a recall net, not a 0-hit test: at both bases it also lists CSS-value parsers and test names, which are not copies, and `parse_long_or_default` (`numeric_reflect.rs:139`), which delegates to `parse_integer`. Readers: `git grep -n -w -E 'parse_unsigned_long\|parse_positive_with_fallback\|parse_integer\|parse_canvas_dim' <base> -- crates/script` → the four `vm/host` lines above; R4 Ax1 IMP-1 |
| B22 | `canvas` and its size. The generator gives `canvas` dimension hints (`presentational.rs:111`–`:114`, the arm shared with `img`; PM 1163 cites it as `:109`). No file under `crates/layout` names `canvas` (`/usr/bin/grep -rn -i 'canvas' crates/layout --include='*.rs'` → 0 lines; control: `img` → 27). The bitmap's dimensions are resolved by `canvas_dimensions` (`crates/api/elidex-api-canvas/src/component.rs:29`), and a canvas gets an `ImageData` component only when its 2D context has been drawn to (`sync_dirty_canvases`, `:127`) | by reading; for Δ6 (§5.2) |
| B23 | UA-origin sheets are constructed at two sites | `git grep -n 'Origin::UserAgent' -- crates`, less test lines → `crates/css/elidex-style/src/ua.rs:199` and `crates/dom/elidex-dom-compat/src/legacy_ua.rs:38` (the two `parse_stylesheet` calls), and the two arms of `importance_layer` (`cascade/mod.rs:95`, `:96`) |
| B24 | The `dir` hint has no namespace test and also sets `unicode-bidi`: `push_dir_attr` is called for every element before the tag switch (`presentational.rs:61`) and pushes `direction` and `unicode-bidi: isolate` for `ltr`, `rtl` and `auto` (`:426`–`:451`). `Namespace` has `Svg` and `MathMl` (`crates/core/elidex-ecs/src/components.rs:67`, `:69`) | by reading; R2 Ax2 IMP-4; for Δ7 (§5.2) |
| B25 | `unicode-bidi` in the UA sheets. `UA_CSS` sets it on two subjects, `bdi { unicode-bidi: isolate; … }` (`ua.rs:104`) and `bdo { unicode-bidi: bidi-override; }` (`:105`), and has two attribute rules for `direction`, `bdo[dir='ltr']` and `bdo[dir='rtl']` (`:106`, `:107`). No sheet has a `[dir…]` rule without a type selector, and none has §15.3.5's block-element `isolate` list. HTML §15.3.5 gives all of these by UA rules: `[dir=ltr i], [dir=rtl i], [dir=auto i]` in the `unicode-bidi: isolate` list, `bdo, bdo[dir] { unicode-bidi: isolate-override; }`, and `input[dir=auto i]:is(…), textarea[dir=auto i], pre[dir=auto i] { unicode-bidi: plaintext; }` (§3.2). So today, wherever the hint applies, `<bdo dir=rtl>` computes `isolate`: the hint's declaration beats the UA rule (B17). Where no hint applies it computes `bidi-override` | `git grep -n 'unicode-bidi' -- crates/css/elidex-style/src/ua.rs crates/dom/elidex-dom-compat/src/legacy_ua.rs` → `ua.rs:104`, `:105` and two test lines (`:390`, `:395`); `git grep -n -F '[dir' --` the same two files → `ua.rs:106`, `:107`; R3 Ax2 IMP-1; for Δ10 (§5.2) |
| B26 | `first_strong_direction` (`crates/text/elidex-bidi/src/lib.rs:63`) has one production caller, the hint generator (`presentational.rs:435`, imported at `:12`). The other lines are its own tests (`lib.rs:427`–`:447`) and a re-export nothing uses (`crates/text/elidex-text/src/lib.rs:7`) | `git grep -n 'first_strong_direction' -- crates` → those nine lines; R3 Ax1 MIN-3 |
| B27 | The probe's vocabulary at this base: 301 distinct string literals in the six `.rs` files of `crates/dom/elidex-dom-compat/src/`, of which 158 have the shape of a tag or attribute name | `find crates/dom/elidex-dom-compat/src -name '*.rs' -exec cat {} + \| /usr/bin/grep -o '"[^"\\]*"' \| sort -u \| wc -l` → 301; the same piped to `/usr/bin/grep -c -E '^"[a-z][a-z0-9-]*"$'` → 158; R3 Ax3 IMP-4 |
| B28 | The prefix strip already drops the two `text-size-adjust` / `font-smoothing` families whole: `DROP_PROPERTIES` (`crates/dom/elidex-dom-compat/src/vendor_prefix.rs:19`–`:26`; its only reader is at `:192`) lists `-webkit-text-size-adjust`, `-moz-text-size-adjust`, `-ms-text-size-adjust`, `-webkit-font-smoothing`, `-moz-osx-font-smoothing` and `-webkit-tap-highlight-color`. Its rustdoc (`:14`–`:18`) gives the ground as "These properties have no standard equivalent — stripping just the prefix would leave a meaningless declaration", which is false for `text-size-adjust` (§3.2): CSS Mobile Text Size Adjustment 1 §3 defines the property, and Compatibility Standard §3.4.2 (Prefixed legacy name aliases) requires `-webkit-text-size-adjust` to be supported as its legacy name alias (rev 5.1; R4 Ax4 IMP-1). The drop of that name is a registered defect, `#11-css-text-size-adjust-unsupported` (Owner L1; PM 1225) | `git grep -n DROP_PROPERTIES -- crates` → `vendor_prefix.rs:19`, `:192`; `webref body compat css-prefixed-aliases`; PM 1195 (A5), re-ruled by PM 1225 |
| B29 | The line-box umbrella (`docs/plans/2026-08-line-box-decorated-inline-content.md`) has no record of F-4. Its amendment ledger ends at row A164 (`:863`); rows A152 – A164 (`:851`–`:863`) are the records IBP's approval PR added | `git grep -c -E 'ua-defaults-in-html-element-handlers\|F4-2' -- docs/plans/2026-08-line-box-decorated-inline-content.md` → no line; control: `git grep -c 'IBP-ua-display' --` the same file → 3. `/usr/bin/grep -n -E '^\| A1[0-9]{2} '` over it, last line → `:863` (A164); R3 Ax5 IMP-2 |
| B30 | `elidex-plugin` has no namespace type and no MathML or SVG concept | `git grep -n -i 'namespace' -- crates/core/elidex-plugin/src` → 0 lines; `git grep -n -i 'mathml\|svg' --` the same directory → 0 lines; control: `git grep -c -i 'html' -- crates/core/elidex-plugin/src/handlers/html.rs` → 17; R3 Ax1 MIN-6 |
| B31 | `elidex-form-core`'s crate doc states its dependencies and that it is a leaf: "Deps are `elidex-ecs` + `elidex-plugin` + `regex` + `url` + `tracing` only — a true leaf with no path to `elidex-dom-api` / `elidex-css` / `elidex-script-session`" (`crates/dom/elidex-form-core/src/lib.rs:14`–`:16`), which matches its manifest. `lib.rs` is 960 lines | by reading; `wc -l`; R3 Ax1 MIN-2, Ax5 MIN-7 |
| B32 | No CI or `mise` task checks for an unused dependency | `/usr/bin/grep -n -i 'machete\|udeps\|unused.dep\|unused_crate' mise.toml .github/workflows/ci.yml Cargo.toml deny.toml` → 0 lines; control: `/usr/bin/grep -c 'cargo deny\|cargo-deny' mise.toml .github/workflows/ci.yml` → 1 and 2; R3 Ax1 MIN-4 |

### §0.3a State that moved on main since the frame, measured at `99032917` (rev 5.3)

Every row was measured on 2026-12-03 with `git grep` / `git show` against `99032917`; a `file:line` in this table is
that commit's, as is a `file:line` elsewhere in this memo that is marked "at `99032917`"; every other `file:line` is
the frame's (§0.1's rule; rev 5.4, F5-N4: rev 5.3 said "nowhere else", which the marked lines of D-1, §1.1, §1.8 and
§9.6 (33) contradicted). A path or symbol that exists at `99032917` and not in this branch's
tree (the frame's) is marked "(NEW: on main …)" where it is first named, which is this memo's mark for a name the
tree does not hold and here means "newer than the frame", not "planned". A row is here because a decision, a receiver or an obligation of this
memo rests on the state it names (R5 Ax1 IMP-1, Ax5 IMP-1, IMP-2, MIN-1, MIN-4, MIN-5). The last two rows bound what
was looked at.

| # | The frame says | At `99032917` | What changes here |
|---|---|---|---|
| Dr-1 | B21: five copies of the HTML number parsers; none in `elidex-plugin` | **#847** (`c332ce1a`, "Fix form length reflection and share HTML integer parsing") landed `crates/core/elidex-plugin/src/html_integer.rs` (NEW: on main since #847), the module `elidex_plugin::html_integer` (NEW: on main since #847): `parse_html_integer(&str) -> Option<i128>` (HTML §2.3.4.1 Signed integers; `:6`; a magnitude past `i128` saturates), `parse_html_nonnegative_integer(&str) -> Option<u128>` (§2.3.4.2 Non-negative integers; `:26`) and `parse_html_u32` (`:32`; saturating). **Four of the five copies call it**: `parse_unsigned_long` (`crates/dom/elidex-dom-api/src/element/numeric_reflect.rs:7`, the call at `:8`) and `parse_integer` (`:34`, the call at `:35`, then a clamp to `i32` for the `long` IDL getters); `parse_positive_with_fallback`, through `parse_nonnegative_integer` (`crates/dom/elidex-form-core/src/reflect.rs:29`–`:30`); `parse_canvas_dim` (`crates/api/elidex-api-canvas/src/component.rs:164`, the call at `:166`). Command: `git grep -n -E 'html_integer\|parse_html_(integer\|nonnegative_integer\|u32)' 99032917 -- crates`, less the module itself → seven lines: those four calls, `reflect.rs:57` (`input_visible_size`), the `pub mod` line and one test name. **The fifth is not re-pointed**: `parse_attr_f32` (`crates/dom/elidex-dom-compat/src/presentational.rs:523`) is `value.trim().parse::<f32>()`, which is not HTML §2.3.4.2's rule (it rejects `"10px"` and accepts `"1.5"`), where HTML §15.2's pixel-length form parses "using the rules for parsing non-negative integers". **Readers in `vm/host`, with the delegating functions rev 5.1's grep left out** (R5 Ax1 MIN-2): `git grep -n -w -E 'parse_unsigned_long\|parse_positive_with_fallback\|parse_integer\|parse_canvas_dim\|parse_long_or_default\|parse_tab_index_value' 99032917 -- crates/script` → `html_image_proto.rs:456`; `html_input_proto.rs:777` and `html_textarea_proto.rs:509` (`parse_positive_with_fallback`); `html_li_proto.rs:89`, `html_olist_proto.rs:165`, `html_table_cell_proto.rs:140`, `html_table_col_proto.rs:110` (`parse_long_or_default`, which delegates to `parse_integer`); `html_element_proto.rs:892` (`parse_tab_index_value`). All are marshalling reads of an engine-independent function. **Two `vm/host` getters parse inline and are no copy of either rule**: `.and_then(\|s\| s.parse::<i32>().ok())` at `html_input_proto.rs:668` (`long_get_with_default`) and `html_select_proto.rs:349` (`size`) — a whole-string parse, so `" 5"` and `"5px"` give the default | §1.8's integer row, §5.1's F4-3b bullet, §9.2 (e), §9.8 PF-4: the rules **exist**, and their core users call them. No slice of this program and no receiver lands a rule or re-points a copy of one. `parse_attr_f32` is a known input of F4-3b's reading (§5.3). The two inline getters are IDL reflection, not UA-default mappings, and outside this program: their receiver is `#11-form-numeric-attr-html-integer-parsing` (ledger `:345`, read 2026-12-03; its #847 facet keeps `select`'s `size` open), which names `size` and not `html_input_proto.rs:668`'s getter (§9.6 (33)) |
| Dr-2 | §1.1, B19: `assigned_nodes` at `dom/shadow.rs:399`; `distribute_slots` (`elidex-style/src/slot.rs:21`) overwrites `SlotAssignment` on every walk; the query gives every `Text` child of the host to the default slot, generated content included | **P2's slice B landed** (#850, `4b2c3e7c`, "Publish direct shadow slot assignments at DOM mutation boundaries"). `EcsDom::assigned_nodes` is at `crates/core/elidex-ecs/src/dom/slot/mod.rs:157` (NEW: on main since #850) and reads the list published at mutation boundaries (`slot/mutation.rs`); `distribute_slots` is gone (`git grep -n distribute_slots 99032917 -- crates` → 0 lines; control: `matches_assigned_member` → `elidex-css/src/selector/mod.rs:62`, `elidex-style/src/cascade/mod.rs:409`), and `elidex-style`'s `slot` module is `#[cfg(test)]` (`lib.rs:22`–`:23`); a slottable excludes a generated entity (`is_slottable`, `slot/mod.rs:51`–`:56`, the `PseudoElementMarker` test at `:55`) | §1.1: step 2 reads P2's entry at every base a slice of this program can have; neither of rev 5.1's two named defects is left at P2 |
| Dr-3 | §1.1: a host's generated `::before` / `::after` entities are its children; recorded as a defect of P2's | The entities are still `Text` children of their originating element (`crates/css/elidex-style/src/pseudo.rs:69`–`:86`, the marker at `:71`; `generated_content.rs:446`), and the generator's `dir=auto` walk has no test for them: `git grep -c PseudoElementMarker 99032917 -- crates/dom/elidex-dom-compat` → no line (control: `crates/css/elidex-style/src/walk.rs` → 2). The walk removes an element's own stale generated entities before its cascade (`walk.rs:147`–`:150`), so what an ancestor with `dir=auto` reads is a descendant's, from the previous resolution (§1.1). The receiver is **`#11-render-constructs-in-dom-tree`** (ledger `:2008`, read 2026-12-03: registered 2026-12-03, PM 1383; "CSS generated content inserts marked Text children"; its Members name `#11-anonymous-table-fixup-source-preservation`), with the two direct writers of the marker under the same slot by PM 1385 | §1.1, §6.2 T-FACT, §9.5: the generated-content cell names that slot. This memo had no mention of it at rev 5.2 (`render-constructs` → 0 lines; control `document-base-url` → 3) |
| Dr-4 | §1.8, §3.1, §9.5: the legacy colour parser moves "with its three slots"; `presentational.rs` is 838 lines | The three slots are **closed**: `#11-dom-compat-legacy-color-code-points` (#801, `93ba0257`), `#11-dom-compat-legacy-color-named-colors` (#840, `a9c54a66`), `#11-dom-compat-legacy-color-whitespace-empty-order` (#843, `95bfe493`); ledger `:1955`–`:1957`, struck through. The file has no comment naming one (`git grep -c 'legacy-color' 99032917 -- crates` → no line; control at `fda881fb` → 6 in that file) and is 914 lines; the parser is at `:275`–`:394` | §1.8's row, §3.1, §9.5: the parser moves with no open slot of its own |
| Dr-5 | §4.4, §9.3: the list-counter memo's `:1924` extension and `:1955` annotation are owed | **Landed**: #839 (`ffd3c0c7`), 27 lines at `:1962`–`:1988` of that memo on main (§0.1) | §4.4 and §9.3: neither annotation is owed; the lines this memo cites after `:1961` are restated for main in §4.4 |
| Dr-6 | B13: 95 entry lines. B27: 301 literals, 158 names. B31: `elidex-form-core/src/lib.rs` 960 lines; `elidex-ecs/src/dom/mod.rs` 957 | 104 (the same command). 306 and 146 (B27's two commands over the six `.rs` files at `99032917`). 964 and 968 lines; `elidex-shell/src/pipeline.rs` is 976 at both | counts only; F4-0 measures at its base (§5.2). The three files stay under §5.3's "near 1000 lines" rule |
| Dr-7 | B14, §5.2 item 3: no UA shadow tree and no writer of one | Still none: `git grep -c -w UserAgentShadowRoot 99032917 -- crates` → no line, and `details` is not a valid shadow host name (`VALID_SHADOW_HOST_TAGS`, `dom/shadow.rs:69`). **New**: #850 landed the typed input of `details`' two slots, `SummarySlots` and `EcsDom::set_summary_slots` (NEW: on main since #850; `dom/slot/mutation.rs:7`, `:198`; HTML §15.5.5), which only tests call (`git grep -n set_summary_slots 99032917 -- crates`, less the two `slot/` files → six files, each a test file) | none for a decision: §5.2 item 3's "the writer does not exist" holds. CV-details' instantiation finds that input built |
| Dr-8 | — | **Re-run at `99032917`, state unchanged** (a line number may differ): B1 (no use of the seam outside `elidex-plugin`: 0 lines), B5 (`ua_stylesheet()` read at `elidex-style/src/lib.rs:358` and `walk.rs:409`), B7 (`legacy_ua_stylesheet()` at `elidex-shell/src/lib.rs:127`, `pipeline.rs:416`), B9 (53), B11 (0), B12 (`lib.rs:126`, `pipeline.rs:412`; `build_paged_pipeline` called by tests only), B15 (0), B18 (the reconciler has no `ElementState`: 0; `ElementState::VISITED` has no production writer), B20 (9), B23 (two construction sites), B26 (9 lines), I4's grep (0), §5.2's `"audio"` line (one, `walk.rs:106`) and its `scripting` grep over `crates/css` (0). `ua.rs`, `legacy_ua.rs`, `traits.rs`, `spec_level.rs` and `handlers/html.rs` are byte-identical to the frame (they are not in the list below), so B2 – B4, B6, B10's sheet half and B25 hold as written | — |
| Dr-9 | every other `file:line` | **Not restated.** The cited paths that changed between `fda881fb` and `99032917` (the same 23 between `f648708f` and `99032917`): `.claude/skills/elidex-plan-review/SKILL.md`; `crates/api/elidex-api-canvas/src/component.rs`; `crates/core/elidex-ecs/src/components.rs`, `dom/mod.rs`, `dom/shadow.rs`; `crates/css/elidex-css/src/selector/matching.rs`, `selector/mod.rs`; `crates/css/elidex-style/src/cascade/mod.rs`, `lib.rs`, `pseudo.rs`, `slot.rs`, `tests/shadow_compat.rs`, `walk.rs`; `crates/dom/elidex-dom-api/src/element/enumerated_reflect.rs`, `numeric_reflect.rs`, `table_mutation/mod.rs`; `crates/dom/elidex-dom-compat/src/presentational.rs`; `crates/dom/elidex-form-core/src/lib.rs`, `reflect.rs`; `crates/dom/elidex-form/src/reconciler.rs`; `crates/script/elidex-js/src/vm/host/document.rs`; `docs/plans/2026-10-shadow-slot-assignment.md`; `docs/plans/2026-11-list-counter-ua-rule-and-hints.md` | A line cited in one of these files is the frame's and may have moved; the slice that uses it re-greps (§5.3). What was checked in them is this table's rows; a state claim in one of them that no row names was **not** re-measured by rev 5.3 |

### §0.4 Premise notes

- **PN-1 (the slot draft).** The draft slot text (list-counter memo rev 3.7 (`f619a19b`) §7 F-4) says the split is
  "classified by `HtmlSpecLevel`". That is superseded by its own later note and by input line (1): `HtmlSpecLevel`
  is per tag and B classifies per mapped feature. §1.3 is the replacement.
- **PN-2 (IBP's and E26's anchor).** IBP `:1200` and E26 D7 cite the trait at `traits.rs:214`; at `fda881fb` it is
  `:222` (B1). A drifted line number, not a drifted fact.
- **PN-3 (the built-ins' `default_style`).** The two `default_style` values in `handlers/html.rs` are not a second
  UA sheet that the move must preserve: nothing reads them (B1, B2), and they disagree with the sheet that is read.
  They are deleted with `default_style` (D-14); the census (§5.2) is taken from the forms that are read.
- **PN-4 (#408's `tt` exception; corrected in rev 1.1).** Rev 1 cited only the reach ground. #408 states **three**
  reasons, at two sources. `crates/css/elidex-style/src/ua.rs:68`–`:72` (at `fda881fb`), verbatim: "<tt> is HTML
  §16.2-obsolete but stays in the CORE sheet (not the compat legacy sheet): its monospace rendering is harmless,
  shared with the conforming code/kbd/samp, and must reach shadow trees — where the compat legacy sheet is NOT
  applied (walk.rs builds the shadow list as [ua, shadow_sheet]). Moving it to the compat sheet regressed compat
  shadow <tt> rendering (Codex #408)." The PR's issue comment of 2026-06-25 ("Update — `<tt>` shadow regression
  fixed (bc20ed58)"; `gh api repos/send/elidex/issues/408/comments`) says the same: "the one §16.2-obsolete
  exception, kept in core because its monospace is harmless, shared with the conforming `code`/`kbd`/`samp`, and
  must reach shadow trees". The trigger was Codex's P2 inline comment on `ua.rs:68` ("Keep tt rendering reachable
  in compat shadow trees"). The rung of each reason is given in §4.2. In brief, none is a rung-1 reason for core
  placement. The reach ground is a property of the sheet list (B5, B7), not of `tt`: every legacy rule has the same
  defect, and `tt` was the one whose regression was reported. §1.5 removes the property, and §4.2 takes the
  consequence for `tt`.
- **PN-5 (the mandate's "per-element").** HTML §15's rule blocks are not per element: one selector list names
  elements of different status (`address, blockquote, center, …, listing, …, xmp { display: block; }`, §15.3.3;
  `code, kbd, samp, tt`, §15.3.4; `del, s, strike`, ibid.), and some rules have no element subject at all
  (`[hidden]`, §15.3.1; `[dir]`, §15.3.5). §1.1 says what "per element" means for both.

### §0.5 Decisions

Each line names the rung that decides it. Mechanism names are input (approval scope).

- **D-1 — one form, on the element kind.** A UA default is a unit of one of two kinds (and of a third outside the
  cascade, the forced value below; rev 5.1), the two cascade positions
  HTML §15.2 names: a **UA rule** (a rule of the user-agent level style sheet) or a **hint mapping** (a
  presentational hint). Both are declared, as data, by the element kind's `HtmlElementHandler`, in one value —
  `UaDefaults` (NEW) — that replaces `default_style`. The three forms of B5, B7 and B8 and the plugin's own
  `CssRule` form (B3) are deleted (D-14). *Rung 1*: HTML §15.2 (two cascade positions, no third). *Rung 2*:
  Plugin-first (HTML tag behaviour on the plugin trait, not in a sheet, a second sheet and a `match`); One issue, one
  way. **A third kind, outside the cascade** (rev 5.1; R4 Ax2 IMP-3: rev 4.1's "no third" was false of HTML §15 as a
  whole). §15 also states a value the user agent forces whatever the cascade gives. At this base there is one such
  sentence, HTML §15.4.1's: "When an audio element is not exposing a user interface, the user agent is expected to
  force its 'display' property to compute to 'none', irrespective of CSS rules." No declaration of any origin can
  override it, so it is neither of §15.2's positions. It is a **forced value** (NEW): a property and a value with a
  declared condition, held as data in the element kind's `UaDefaults` beside its rules and mappings, with a status
  like every unit (D-5). Style resolution applies it whatever the cascade gave (the stage is fixed below); its
  condition is
  a fact the handler declares and the cascade fills, as a hint's facts are (D-4) — for `audio`, *exposing a user
  interface* (IBP F16, `IBP-classify`'s; HTML §4.8.11.13 User interface, below). **One home and one creator in every
  order**, as D-3 has it for rules with no
  element subject: **F4-1e** (NEW, §5.1) creates the kind, with the step that reads it and a test that pins
  its population. No force exists at this base (§5.2, Sources), so that population is empty unless
  `IBP-ua-display`, whose F15 repair the `audio` force is (IBP `:1186`), has built it first, in the form its own plan
  picks; F4-1e then moves it, as one source (I14). If `IBP-ua-display` lands after F4-1e, it writes the force as a
  forced value on `audio`'s handler. This home is **PM 1377's (user; rev 5.2)**: the force part of IBP's F15 Home
  moves to F-4 at F4-1e's landing, and the content of the force is unchanged (§7.3 (2), §9.6 (28)). *Rung 1*:
  HTML §15.4.1 states the force. *Rung 2*: Plugin-first (a fact of the
  element kind on its handler, not a tag branch outside the seam); One issue, one way (one home for every UA default
  of a kind); 設計優先 (a reader and a pinned population, the deprecation record's idiom, D-5).
  **The condition is a member of D-4's closed set, and the set has one creator in every order** (rev 5.3; R5 Ax2
  IMP-1, Ax4 MIN-1). The spec's definition of the condition is HTML §4.8.11.13 User interface (`webref dfn html
  "expose a user interface to the user"` → §4.8.11.13 `#expose-a-user-interface-to-the-user`): "If the attribute is
  present, or if scripting is disabled for the media element, then the user agent should expose a user interface to
  the user", the attribute being `controls`. IBP F16 takes that "should" as elidex's policy and declines the "may"
  (IBP `:1187`); its query is `IBP-classify`'s, in `elidex-ecs`, and stays there. A forced value names its condition
  as a member of `ElementFact`, the one closed set of DOM-side facts a UA default may declare (D-4), and the cascade
  fills it by the one path that fills a hint's fact. Rev 5.2 gave that set two possible first landers: §5.1 had
  F4-3b create `ElementFact` "(NEW)", while F4-1e, which needs it, was ordered after F4-1b only (k19), so the earlier
  of the two would have created it, or F4-1e would have made a second condition type. **Decided: F4-3b is the one
  creator of the set and of the path that fills it, and F4-1e follows F4-3b** (k19). **A member lands with its first
  declarer**: the three of §1.1 in F4-3b, with the mappings that read them; *exposing a user interface* with the
  `audio` force — in F4-1e if it moves a force `IBP-ua-display` built first, in `IBP-ua-display`'s PR if that lands
  after F4-1e (§9.4 line 7). No slice adds a member nothing declares. The three orders that were open, by lens:
    - *(1) F4-1e after F4-3b* (taken). *(2) F4-3b after F4-1e*, with F4-1e the creator. *(3) no order, and a condition
      type of the forced value's own.*
    - *One issue, one way*: (1) and (2) each give one set and one creator; (3) gives two closed sets of one kind (a
      declared DOM-side fact the cascade resolves), and every later fact asks which set it joins. Rejects (3).
    - *設計優先, no dead window* (§5.1): at F4-1e's base no force exists unless `IBP-ua-display` built one (§5.2,
      Sources), so under (2) F4-1e creates either an empty set with a fill path no production declaration reaches, or
      the *exposing* member with no declarer. Under (1) the set arrives with three members, each read by a mapping in
      production. Picks (1).
    - *ECS-native first* (a dependency is data a later invalidation system can query): the dependency set of an
      element (I11) and its tests (T-DEP, T-FACT) land with F4-3b, and under (1) the condition's inputs join a set
      that exists (I34); under (2) F4-1e builds that notion for one condition and F4-3b rebuilds it for mappings.
      Picks (1).
    - *Supported-surface testing*: T-FORCE's dynamic cell needs a condition whose input a production writer changes;
      under (1) a member with such a writer exists at F4-1e's base even when no force does. Picks (1). This line
      assumes a condition of the form `(ElementFact, predicate over its resolved value)` (§1.1's sketch; rev 5.4,
      F5-N2): §1.1's three members are valued facts, not flags, so a test force on one of them, and `audio`'s
      *not exposing*, are expressible only with the predicate, which carries the polarity.
    - *Edge-dense work* and the order: (2) puts F4-1e in front of F4-3b and so in front of LC-3 (k6), adding to the
      strain on PM 1153 that PM 1162 accepted; (1) adds an edge behind F4-3b, and LC-3 still does not wait for F4-1e.
      Picks (1).
    - *Ideal over pragmatic*: the cost of (1) is that F4-1e is later, so a force `IBP-ua-display` builds first stays
      in that plan's own form for longer. No cell is wrong in that window (I33: one home in every order), and waiting
      is no constraint. Does not pick (2).
    - *Plugin-first*: indifferent; the force is handler data under all three.

    Every line picks (1) or is indifferent, so it is decided here and reported (§9.6 (30)). PM 1377's ruling is
    untouched: the home is the handler, and the move is at F4-1e's landing, whenever that is.
  **The stage is the computed value, and the order against the existing computed-value step is fixed** (rev 5.3; R5
  Ax4 MIN-2, Ax1 MIN-1). HTML §15.4.1 says "force its 'display' property to compute to 'none'": the value it names
  is the computed value (CSS Cascade 5 §4.4 Computed Values: "The computed value is the result of resolving the
  specified value as defined in the “Computed Value” line of the property definition table"; §4.4's Note adds "the
  value that is transferred from parent to child during inheritance"), not the cascaded value of §4.2. So a forced value **is** its property's computed value on that
  element while its condition holds: it is what the element's `ComputedStyle` holds, what a child's `inherit` takes,
  and what every later reader sees. Rev 5.2 said "after it has found the cascaded value", which named the wrong stage
  and left the order against `adjust_display` open. That function (`crates/css/elidex-style/src/resolve/mod.rs:182`,
  called at `:171`; the same at `f648708f` and `99032917`) already rewrites computed `display` after the cascade: CSS
  Display 3 §2.7 Automatic Box Type Transformations (blockification, "transformation of the computed value of
  display"), §2.8 The Root Element’s Principal Box, and Appendix B Effects of display: contents on Unusual Elements,
  the last from `element_subject`'s tag list (`walk.rs:93`), which has `audio`. **Decided: a forced value is written after
  every computed-value transformation of its property — for `display`, after `adjust_display` — and before the style
  is stored or read; the two steps are not merged.** By lens:
    - *Spec (rung 1)*: "irrespective of CSS rules". §2.7's transformations are CSS rules. A force written before them
      would let one change the forced value (a forced `inline` on a flex item would compute `block`). Picks after.
      For `none` the two orders give one result (§2.7: blockification "has no effect on display types that generate
      no box at all"), so no cell at this base tells them apart; the order is fixed for the kind.
    - *One issue, one way*: "the computed value of P on E is v" has one statement, the last write; a before-order
      would need, per forced value, an argument that every later transformation leaves it alone. Picks after.
    - *ECS-native first*: the computed value is one component, written once per resolution by the style system. The
      force is a step of that system before the component is stored, not a second system that patches it afterwards,
      so no reader sees an unforced value. Picks: inside resolution, last.
    - *Plugin-first* and *Layering*: `adjust_display` is CSS's rule for every element, in `elidex-style`; the force is
      data of one element kind, on its handler. Merging them would put a handler lookup inside the CSS step or a CSS
      rule on the handler. Picks: beside it, not merged. `element_subject`'s tag list is not a UA default and this
      program does not move it (§1.8; §9.6 (33)).
    - *Ideal over pragmatic*: a last-step write is right only for a property from which no other property's computed
      value is derived, which `display` is: under `crates/css/elidex-style/src/resolve` only `resolve_display` and
      `adjust_display` touch `style.display`, and no other property's step reads it (`git grep -n 'style\.display'
      99032917 --` that directory, less the lines in test code — `box_model/tests.rs` and `resolve/mod.rs`'s `mod
      tests`, from `:461` — → four lines, `box_model/mod.rs:321` and `resolve/mod.rs:188`, `:189`, `:208`, all in
      those two functions; rev 5.4, F5-N5: rev 5.3 said five; F4-1e's plan re-runs it at its base). The readers after the style is built, the pseudo pass and the child's effective parent
      (`walk.rs:183`, `:192`, `:334` at `99032917`), are the ones that must see the forced value. A forced value for
      a property others derive from
      (`font-size`, which `em` lengths read) must be written where its dependents read it. So the unit check is an
      **allow-list**: the kind admits a forced value only for a property in a closed set, which at F4-1e is
      `display` alone; the lander of a forced value for another property adds that property to the set and states,
      in its plan, where the value is written against the steps that read it (a T-REJ cell: a forced value for a
      property outside the set, a test `font-size`, is rejected). Rev 5.3 had a deny-list ("reject a property from
      which another's computed value is derived"), which needs the derivation relation as data; elidex has it only
      as code spread over the resolve phases (`adjust_display` writes `float` from `position`, a border colour
      reads `style.color`, `em` reads `font-size`), so a missing entry would have let one through. The allow-list
      fails closed, which is the fail-safe direction (rev 5.4, F5-N3).

    Every line picks the same order, so it is decided here and reported (§9.6 (31)).
- **D-2 — a UA rule belongs to its subject element; the spec's selector lists are split by subject.** Each rule
  unit's selector has, as its subject compound's type, the element whose handler declares it; a spec rule with a
  list of *n* subjects is *n* units. (A UA shadow sheet's rules are a different kind of unit, owned by scope, not
  by subject: D-11.) Rule text is CSS, parsed once by the existing parser as `Origin::UserAgent`. A unit's text
  may wrap its rules in a conditional group rule, and a selector may have combinators; the subject test reads the
  subject compound of each style rule inside. Neither occurs at this base (B6), and both are in `IBP-ua-display`'s
  population (`@media (scripting) { noscript { … } }`, HTML §15.3.1; the table `form` rule), so the form admits
  them whether that sub-PR lands before F4-1b or after (rev 4; R3 Ax5 IMP-4).
  *Rung 1*: specificity is per selector, not per list (Selectors 4 §15), so the split changes no specificity.
  **What the subject compound's type is** (rev 5.1; R4 Ax2 MIN-4, Ax4 MIN-3): a type selector at the compound's top
  level. A type selector inside a negation gives it none, so `[hidden]:not([hidden=until-found i]):not(embed)` has no
  type and is the global contribution's (D-3). A subject compound `:is(a, b, …)` whose arguments are type selectors
  (HTML §15.3.7's `:is(dir, menu, ol, ul) :is(dir, menu, ul)`) is split by argument, as a list is. That split keeps
  each unit's specificity only because "the specificity of an :is() … pseudo-class is replaced by the specificity of
  the most specific complex selector in its selector list argument" (Selectors 4 §15, `webref body selectors-4
  specificity-rules`) and every argument here is a bare type selector, of equal specificity. A subject `:is()` whose
  arguments differ in specificity, and a subject `:where()`, whose specificity is zero, are not split: the subject
  test rejects them (§1.2), and their lander states the form. Compounds other than the subject are not split.
  *Rung 2*: the unit of status is the subject, not the spec's block (PN-5) — a block cannot be classified, a
  subject can; and the registry key becomes the rule index, so the cascade reads an element's own rules instead of
  every rule (B10). "新しい型を足す前に既存の抽象": the text goes through the parser that exists; no selector type
  moves into `elidex-plugin` (B3).
- **D-3 — rules with no element subject are the global-attribute contribution, which has one home and one
  creator.** One `UaDefaults` value for "every HTML element" (HTML §3.2.6 Global attributes) is held by the
  registry beside the per-element entries (`global(Html)` in §1.1's sketch). It is **the one home of every UA
  default whose subject compound has no type selector** (D-2 says what counts as one): `[hidden]`, `[popover]`, `[dir]` and their like.
  **F4-1b creates it** (rev 4; R3 Ax2 IMP-3, Ax3 IMP-3, Ax5 IMP-4), with the lookup step that reads it (D-9 step
  1), T-ORD3, and a test that pins its population. At `fda881fb` the core sheet has no such rule (B6), so unless
  one enters `UA_CSS` before F4-1b the pinned population is empty. That is the idiom of the deprecation record
  (D-5): a registry member lands with its reader and a pinned population, empty or not.
  **This reverses rev 3** (said as a reversal in rev 4.1: PM 1211 accepts (l) provisionally, and round 4 reviews
  it as a design change). Rev 3's text, at `5d8fd717`: D-3, `:203`, "so the contribution lands with that member,
  in F4-3b, and not empty before it (§5.1)"; §5.1, `:1283`–`:1284`, "the global contribution lands with its first
  member (F4-3b), not empty in F4-1b"; §3's row for HTML §3.2.6, `:803`, "created with its first member
  (F4-3b)". Its ground was R2 Ax3 MIN-6's, that nothing lands without a user. That left a rule without a home.
  `IBP-ua-display`'s core repairs include subject-less rules
  (`[hidden]:not([hidden=until-found i]):not(embed)`, the `[popover]` rule; IBP Appendix G), and it is unordered
  against F4-1b. If it lands first, F4-1b must move `UA_CSS` whole (I14) and had nowhere to put them. If it lands
  second, a ratified sub-PR of another program would have had to build this program's registry member. With F4-1b
  as the creator, in the first order F4-1b moves those rules into the contribution as its first members, and in
  the second `IBP-ua-display` writes them as units of a contribution that exists. The user R2 asked for is in
  ratified text: IBP's E25 gives `IBP-ua-display` the `[hidden]` rule. F4-3b adds the hint kind to the same value
  and the `dir` mapping as its first hint member (D-4); it creates no HTML contribution. *Rung 1*: those rules'
  subject is every HTML element. *Rung 2*: One issue, one way (the same unit type; one home; one creator in every
  order); 設計優先 (a reader and a pinned population, not a type nothing reads).
- **D-4 — a hint mapping declares everything it reads, and is a pure function of that.** A mapping names its
  **dependencies**: content attributes of the element (its *keys*), and, where HTML §15 maps a fact about a related
  element, a **declared fact** from a closed set (`ElementFact` (NEW); §1.1 lists the three this base needs; F4-3b
  is the set's one creator, and a member lands with its first declarer: D-1, rev 5.3). It
  names its status (D-5) and a function from the **resolved values of exactly those dependencies** to declarations.
  The function has no other access to the world: its input is a plain value that the cascade fills from the
  declaration, not an interface it can query (§1.1; R1 Ax2 MIN-3). Each fact names the related-element inputs it
  reads, so a mapping's style-input dependency is data: its keys on the element, and its facts' inputs on the
  related elements (R1 Ax2 IMP-3). HTML §15.2 defines five mapping forms by name: *maps to the pixel length
  property*, *the dimension property*, *the dimension property (ignoring zero)*, *the aspect-ratio property* and
  *the aspect-ratio property (using dimension rules)*. **Three exist at this
  base** (pixel length, dimension, dimension ignoring zero), each with one implementation. **Where each lives
  follows its callers** (rev 3; R2 Ax1 IMP-1, which corrects rev 2's move of all three): the *dimension* form has
  core callers after F4-3b (the `width` / `height` family of §1.3), so it and the dimension-value parser move to
  `elidex-plugin` (§1.8), where compat mappings call them too. The *pixel length* and *ignoring zero* forms are
  called only for §16.2 attributes (B21), so they stay in `elidex-dom-compat`: moving them would put compat-only
  code in a core crate. **The two aspect-ratio forms have no implementation**, because elidex has no
  `aspect-ratio` property (B20). They land with that property, in this form, by the receiver §9.8 PF-4 names; F4-3
  ships no function for them (R1 Ax3 IMP-1). A hint mapping is a hint **on the element**. HTML §15.5.9's color-well
  hint is on the control's inner box ("a single block-level block container child box, which is expected to have a
  presentational hint setting the 'background-color' property to the element's value"), so it is not an element
  mapping and D-4 has no key type for it (R1 Ax4 MIN-4); it has no unit at this base. Its receiver is
  `#11-form-control-ua-rendering-fidelity` (the form-control widget rendering slot; ledger `:801`), as an input line the PM appends (§9.9; R2 Ax3 MIN-9). *Rung 1*: HTML §15.2's
  definitions. *Rung 2*: ECS-native first (a pure function of declared component data; the dependency is data, not a
  convention); One issue, one way (one implementation per named form).
  **A fourth member of the set is not a hint's** (rev 5.3; D-1): *exposing a user interface*, the condition of
  `audio`'s forced value. Its query is IBP F16's (`IBP-classify`; `elidex-ecs`), and its inputs are the element's
  `controls` attribute and whether scripting is disabled for the element (IBP F10, which reads the settings
  document's F9 stamp through F10r; IBP `:1179`–`:1181`). It lands with its first declarer (D-1), and its inputs are
  style inputs like a hint fact's (I34, I35).
- **D-5 — status is the one source of the layer.** Every UA rule unit, every hint mapping, every forced value (D-1;
  rev 5.1) and every handler carries
  an `HtmlFeatureStatus` (NEW). Its three values, and what each needs (PM 1163 P5):
    - ***current*** — **a conforming element or attribute per the defining specification of the element's
    namespace, mapped the way that specification states.** This needs positive evidence. For an HTML element:
    HTML §4 defines it (`webref element html <tag>` finds it). For an attribute of an HTML element: it is in that
    element's *Content attributes* list, or it is a global attribute (HTML §3.2.6). **For an element or attribute
    of another namespace: that namespace's own specification defines it** (rev 4; R3 Ax2 IMP-2: rev 3's evidence
    was HTML-only, under which MathML's `dir` would have been non-conforming against §1.3's own row). At this base
    the one case is MathML's `dir`: MathML Core §2.1.3 lists it among the MathML global attributes and §2.1.4
    gives its mapping (§3.2). The rule stays fail-safe: an attribute the namespace's specification does not define
    has no evidence (SVG's `dir`, §3.2). **For a unit, the default itself must be one a specification states.**
    A hint mapping from an attribute to a property on an element for which no specification states that default,
    as a hint or as a rule, has no positive evidence, whatever the status of the attribute it reads. At this base
    there are three such defaults (rev 5.1; R4 Ax2 MIN-2: rev 4.1 said "the one case"). `canvas`'s dimension hint
    (HTML §15.4.3 maps `canvas`'s `width` / `height` to `aspect-ratio` only), which matters only in k9's wait branch
    (§5.2); and two the generator gives MathML elements, a first-strong `direction` for `dir=auto` (c15ma) and
    `unicode-bidi: isolate` (c15mu), where MathML Core §2.1.4 maps `ltr` and `rtl` to `direction` only. All three are
    non-conforming, so compat. Δ7 removes the two MathML ones in every mode; `canvas`'s may survive as a compat overlay
    in k9's wait branch. The difference is grounded: no compat need is measured for the MathML pair (PM 1168 Q3),
    while removing `canvas`'s hint can turn a production cell wrong (c11u, k9).
- ***obsolete but conforming*** — HTML §16.1 names the feature.
  - ***non-conforming*** — **everything else.** A feature with no positive evidence lands here, whether or not HTML
    §16.2 names it. §16.2's entry is supporting evidence, recorded with the unit; it is not the criterion, so the
    predicate does not depend on §16.2's list being complete.

  The layer is not written per unit. One total function, `layer_of`, maps status to the layer: *current* → `Html5`
  (core, every engine mode); both other classes → `Legacy` (compat). That is option B (PM 1152) with PM 1158, in one
  place. **Placement is checked against status** (R1 Ax2 IMP-4): building the core registry rejects a unit whose
  `layer_of(status)` is not core, and the compat install rejects a unit whose `layer_of(status)` is core. A unit
  declared in the wrong crate therefore builds no registry (T-REJ, §6.2). **The check has one named, closed exception,
  the §16.3.3 core set** (rev 5; stated below, after the deprecation record). The crate a unit is declared in cannot
  disagree with its status, and `layer_of` has a deciding reader. **What carries a status, and what a
  contribution is** (rev 4; R3 Ax2 MIN-5: rev 3 left overlays and the global contribution without one). A status
  is carried by each unit (`UaRule`, `HintMapping`, the forced value), by each handler (its element's own) and by a UA shadow
  template (D-11). A **contribution** is one of four things: a handler's `UaDefaults`; an overlay on an entry; a
  global contribution; an overlay on a global contribution (none exists at this base). Every unit of one
  contribution has the same layer, and that layer is the contribution's level unless a deprecation record makes
  it `Deprecated`; a contribution whose units have two layers is rejected. A handler's own units have the layer
  of the handler's status, so a *current* element's handler holds *current* units only, and the units of its
  obsolete attributes are an overlay. The core build makes the global contributions and admits only `Html5`
  ones. The type is named `HtmlFeatureStatus` in this memo's sketches and is also what a MathML unit carries; its
  name is F4-1b's plan's. **`Deprecated` is a different fact, with its own
  input** (PM 1163 P3). The `Deprecated` value of `HtmlSpecLevel` is elidex's removal schedule, not a spec status:
  design doc 07 §7.6 (`:184`, 「削除予定（使用率 < 1%）」) and §7.7's lifecycle, under 01 §1.2's 「非推奨化を前提に設計」 (`:18`). Its
  criterion is §7.7's: measured web usage at or below 1% in elidex-crawler's survey (design doc 29). Its input is a
  **deprecation record** (NEW) declared on a compat handler or overlay, which names the survey measurement. **The
  spec level is a value of a contribution, not a method of the trait** (rev 3; R2 Ax2 MIN-3): for a handler's entry
  or an overlay it is `Deprecated` where a record is declared, and `layer_of` of the status otherwise. Its readers
  are the two checks above: the core build admits `Html5` only, and the compat install admits `Legacy` and, from
  F4-1d (the record's own PR, §5.1), `Deprecated`. The trait's `spec_level()` method, which nothing reads (B4), is
  deleted in F4-1b with the status's arrival (D-14); an overlay's record is carried by the overlay value. Only a
  contribution whose `layer_of(status)` is `Legacy` may carry a record (the install rejects it otherwise): a
  *current* feature is core whatever its usage (PM 1152). That is narrower than design doc 07 §7.7's usage-only
  criterion. F4-1d's edit of §7.6 says so, and that sentence is an edit of the design SSoT, so PM 1211 sent it to
  the user, who **approved it (PM 1226 (user); §4.3, §9.6 (16))**. F4-1d writes it; its final wording is F4-1d's plan's
  (R2 Ax5 MIN-5, R3 Ax5 MIN-4). A record
  does not change what is installed. A deprecated unit stays in the
  compat contribution until it is removed; what the record feeds beyond the check is §7.7's lifecycle (warnings,
  exclusion from new feature sets), none of which exists at this base and none of which F-4 builds. **No unit is
  `Deprecated` today.** No handler returns it (B4: the trait default is the only value). Of the elements that have a
  UA default at this base, design doc 07 §7.7 (`:259`–`:262`) keeps `font` (2.0%) and `center` (1.6%) `Legacy`;
  `blink` (0.2%) qualifies, but it has no UA default and no handler. So the input is reachable and its population is
  empty, and a registry test pins the empty list. **There is one exception to the placement check, and it is named and
  closed: the §16.3.3 core set** (rev 5; the S-dir memo's RD-1; PM 1292, PM 1310, PM 1330). Rev 4.1 said "There is no
  exception list" and had `dir`'s rendering follow from D-6 alone, which held while no rule named `dir` before LC-3.
  S-dir lands a `display: block` rule for each of the four in the core sheet before F4-0, so at F4-1b's base `UA_CSS`
  holds four rules whose subjects are non-conforming and which stay core. **The form** (the mechanism's names are
  F4-1b's plan's; what is fixed here is what it satisfies):
    - *What the set is.* A table declared once, with the core registry, in `elidex-plugin`. Each row is a subject, a
      property and its ground. **Its population is given by criterion and by list, and the two agree.** By criterion:
      the subject is the X of an HTML §16.3.3 sentence "must treat X elements in a manner equivalent to Y elements …
      for purposes of rendering", and the property is one that D-6 (a) names as coming to core by that equivalence. By
      list: `dir`, `listing`, `plaintext`, `xmp` × `display` (HTML §15.3.7, §15.3.3), and the same four × the
      `unicode-bidi: isolate` of HTML §15.3.5. `acronym` has no row: §15 gives it neither rule. `tt` has none: it has
      no §16.3.3 sentence (§4.2).
    - *What it admits.* A unit whose subject and declared property are a row is declared among the core built-ins, on
      an entry for X that holds such units and no other, and the core build admits it although `layer_of` of X's
      status is `Legacy`. The unit carries X's status, *non-conforming*, unchanged: **`layer_of` stays total, with one
      deciding reader**, and the set is read by the two checks and by nothing else. The compat install rejects a unit
      that declares a row's property for a row's subject (the compat side: the seam memo's RD-8 and IS6). Any other
      unit whose subject is one of the four is a compat unit, an overlay on that entry, as an obsolete attribute's
      units are on a current element's (D-6 (a)).
    - *What it must hold* (RD-1 (1) – (4)). Each of the four computes `block` in every engine mode and every tree at
      every base from F4-1b: D-8 gives the reach, and the S-dir memo's cells T-SD-a and T-SD-b pass unchanged. F4-1b
      does **not** move the four rules to compat; this is not Δ2's shape. No subject outside the list enters by the
      form, and an unlisted subject still falls to compat (the fail-safe direction).
    - *It yields.* A row is in the registry only while no equivalence carries the same declaration to X. The PR that
      declares X → Y removes, in that PR, X's rows whose declaration Y's entry then gives, with D-16's exception for
      them: LC-3 for `dir`, PF-7's receiver for the three (§9.2, §9.8; RD-5). No computed value changes at either. The
      PR that removes the last row deletes the set and the checks' branch for it, and the placement check is
      status-only again (後方互換性は維持しない). A test pins the rows the registry holds, at every base.
    - *Which rows exist at F4-1b's base.* The four `display` rows, from S-dir's tokens in `UA_CSS`. An `isolate` row
      exists only if `#11-dir-attribute-ua-rule-in-core` has landed that rule for the element by then; this program
      writes none (RD-7a; D-6 (a)).
    - *Why this form and not the other one the seam memo's record names* (its §9.6; RD-1), which is to land the
      equivalences at F4-1b. *Whole-engine core / compat consistency*: met by both, the rules are core either way.
      *One issue, one way*: the other form gives the equivalence table two possible creators, against this decision's
      own "LC-3 is the table's one creator, in every order" (D-6; PM 1211 on §9.6 (18)); the set is a second admission
      path beside status, but it is closed, it adds no decision for a later rule, and its receivers remove it. *Ideal
      over pragmatic*: the equivalences at F4-1b would carry `ul`'s margins and padding to `dir`, and `pre`'s
      `white-space`, family and margins to the three, in the slice that moves the core sheet — deltas no decision
      names (PM 1340 (1): `display` only, the rest by a registered receiver). *Edge-dense work*: F4-1b would gain the
      matcher's equivalence input, whose cells are LC-3's. *ECS-native first*, *Plugin-first*: indifferent, both forms
      are registry data. Every line picks the set or is indifferent, so it is decided here and reported (§9.6 (22)).
  `tt` is not in the set: it is classified by its status (§4.2). *Rung 1*: HTML §4's element definitions, §3.2.6,
  §16.1; for the set, HTML §16.3.3's "must". *Rung 2*:
  the carve criterion (the three-layer rule; ruled, PM 1152 / PM 1158 / PM 1163); the fail-safe direction (an
  unknown feature must fall to compat, not to core); One issue, one way — #408's criterion had status "plus
  exceptions", and each exception was a decision every later rule had to be checked against. The set is not such a
  list: its criterion is a spec sentence, its population is closed, and it ends.
- **D-6 — HTML §16.3.3's equivalences are a registry fact, declared once; an equivalent element keeps its own §15
  rules.** (Rewritten in rev 2: PM 1163 P2; R1 Ax4 IMP-4, Ax5 IMP-2.) For an element *x* that §16.3.3 makes
  equivalent to *y* "for purposes of rendering", two things are true, and the model keeps both:
  - **(a) §15 names *x* in its own rules.** Fourteen rules name `dir` (§4.5 lists them: seven of §15.3.7's
    standards-mode sheet and two of its quirks-mode block, the two selector lists of §15.3.5, and three of §15.3.9's
    quirks rules through its "elements with default margins" list). §15.3.3 names `listing`, `plaintext` and `xmp`
    in three rules, §15.3.5 in the same two lists and §15.3.9 in the same three; §15.3.4 has `acronym[title]`. Each,
    where it is declared, is a UA rule unit whose subject is *x*, on *x*'s handler like any other unit (D-2),
    matched by *x*'s tag string like any other unit, and carrying *x*'s status. *x* is non-conforming, so by D-5
    these are compat units — **with one named exception** (rev 5; the S-dir memo's RD-7 and RD-7a; PM 1330, a user
    decision, which ranks above this sentence; PM 1360). **Of the four's own §15 rules, those that come to core by
    HTML §16.3.3's equivalence are core: `display` and §15.3.5's `unicode-bidi: isolate`.** The exception's population
    is four subjects (`dir`, `listing`, `plaintext`, `xmp`) and those two properties, and it is the §16.3.3 core set
    of D-5. Its two properties have different writers. `display` is S-dir's core rule, held by F4-1b in D-5's form.
    The `isolate` is written by `#11-dir-attribute-ua-rule-in-core` (ledger `:1966`, read
    2026-12-02: "this slot is its sole receiver"), with the four in that rule's element list; not by S-dir (`display`
    only, PM 1340), not by PF-7 (`#11-html-obsolete-element-rendering-equivalences`, ledger `:2041`, which yields it
    to `#11-dir-attribute-ua-rule-in-core`), and not by any slice of this program.
    Every other unit this item counts stays a compat unit by D-5: §15.3.3's and §15.3.7's other rules, the ISO-8859-8
    `bidi-override` list (its receiver is `#11-html-iso-8859-8-bidi-override-compat`, ledger `:2042`, PM 1357) and
    §15.3.9's quirks rules. `acronym` has no rule in either property, so the exception has no row for it.
  - **(b) *y*'s units reach *x*.** The registry holds the equivalence *x → y*. It is a current requirement
    (§16.3.3's "must"), so it is declared with the core registry and holds in every engine mode. Its effect: for UA
    defaults, an *x* element is also a *y* element. Its candidates are the units of *y*'s entry (the handler's and
    the installed overlays', each in the layer it has), in addition to *x*'s own. And in a UA-origin selector, a
    type selector that names *y* matches an *x* element, in any compound, as one that names *x* does. The matcher
    compares tag strings, so this is an explicit input to **UA-origin** matching (the registry's equivalence table)
    and to nothing else. An author's `ul { … }` does not match a `dir` element: a type selector matches the
    element's own name (Selectors 4 §5.1), and §16.3.3 binds the user agent's treatment, not author selectors.
    Hint mappings need no matching step: *y*'s mappings are called for *x* through the entry.
    **This is the memo's reading of §16.3.3, not its text** (R2 Ax4 MIN-1). The sentence says "equivalent … for
    purposes of rendering" and names no selector and no mapping; that every UA rule and hint naming *y* applies to
    *x* is how this memo carries it out. The reading has consequences the spec's own rules do not state, because
    some rules name *y* and not *x*. They are, in full (`webref body html rendering`, searched for each *y* as a
    type selector): for `ul`, `ol, ul, menu { counter-reset: list-item }` and the four `ul[type=…]` hints
    (§15.3.7); for `pre`, the hint `pre[wrap] { white-space: pre-wrap }` (§15.3.3) and `pre[dir=auto i] {
    unicode-bidi: plaintext }` (§15.3.5); for `abbr`, none. So under the reading a `dir` resets `list-item` and
    takes `type`'s marker styles (both ratified for the list-counter program, PM 1152 / PM 1153), an `<xmp wrap>`
    wraps, and a `<listing dir=auto>` is `plaintext`. The last two are cells of whoever declares the `pre`
    equivalences (§9.4), stated there as this reading's.

  The equivalence is one-way: *y* gets nothing of *x*'s. *y*'s units come after the global contribution's and before
  *x*'s own in the order key (D-9). **Together**: in every mode a `dir` has every core unit `ul` has, and under the
  compat registry also `ul`'s overlays (`dir[type]`). That is the ruled outcome, `dir`'s rendering is core (PM 1152
  / PM 1153 / PM 1158), unchanged (PM 1163). *x*'s own units, compat and core alike, set nothing new today: every rule
  that names *x*
  names *y* in the same selector list or the same element set, so it gives both the same declarations (§4.5's
  enumeration for `dir`, PM 1167 item 6; for the other four, HTML §15.3.3, §15.3.4, §15.3.5 and §15.3.9 read in full
  with `webref body`, 2026-11-27). **The model depends on that fact, and says so**: the carve of *x*'s own compat
  units
  from the core modes loses nothing only while no §15 rule names *x* without *y*. If one appears, it is not
  classified by (a): it stops the slice that finds it and goes to the PM (PM 1167 item 6: a `dir`-only rule must not
  become compat-only). The `webref` drift brief on HTML §15.3.3 – §15.3.9 is how a later text change is found.
  **Which own units land, and where** (rev 3; the lander restated in rev 4, PM 1174). At `fda881fb` none of the five has a rule (`git grep -n
  -w -E 'dir\|listing\|plaintext\|xmp\|acronym' -- crates/css/elidex-style/src/ua.rs
  crates/dom/elidex-dom-compat/src/legacy_ua.rs` → two lines, both the `dir` *attribute* in `bdo[dir=…]`
  (`ua.rs:106`, `:107`); control `git grep -c -w 'strike' -- crates/dom/elidex-dom-compat/src/legacy_ua.rs` → 4).
  **Rev 5: the four `display: block` rules are S-dir's, and core** (PM 1292, PM 1310, PM 1330; the S-dir memo's §4.1).
  S-dir lands them as four tokens in `UA_CSS`'s `display: block` rule before F4-0; F4-1b moves them with the core
  sheet and holds them core in D-5's form; the census records them (D-16). Rev 4.1 had F4-2b land them on compat
  handlers, as compat members of `IBP-ua-display`'s population; that is withdrawn with F4-2b, and **none of the four
  is in any compat list of this memo** (the seam memo's RD-8). No other own unit of the four is landed by this program
  or by the list-counter program: once *x → y* is declared, an own unit that repeats *y*'s declaration decides no
  computed value and has no cell (Supported-surface testing), and repeating each rule per element is the per-rule
  membership this decision replaces. **So the four core `display` units do not stay after the equivalences land**: the
  PR that declares *x → y* removes *x*'s row, and `display` has one source after it (D-5; RD-5; rev 4.1's "F4-2b's
  units stay after the equivalences land" is withdrawn). **F-4 lands no equivalence**: the declaration, the table and the
  matcher's input land with their first user, LC-3, for `dir` (§9.2). **LC-3 is the table's one creator, in every
  order** (rev 4; R3 Ax5 IMP-5: rev 3's §9.4 let `IBP-ua-display` create it "by whichever … lands second", against
  this sentence and §10). The other four equivalences are declarations in that table, so they follow LC-3; they
  are in no program's population; their receiver is §9.8 PF-7, a registered slot (PM 1340 (2)). *Rung 1*: HTML
  §16.3.3's "must" is a
  requirement outside §15, so no carve reaches it; §15's own rules give (a). *Rung 2*: One issue, one way (one
  classification by status, with one closed set beside it that the equivalences remove; one statement of the
  equivalence, no per-rule membership).
- **D-7 — the layer is applied where the registry is built, not in the cascade.** The core registry holds the
  handlers of current elements with their core units, and is what every resolution uses unless the embedder chooses
  otherwise. The compat contribution — the handlers of obsolete elements, and **overlays** that add obsolete-feature
  units to a current element's entry — is declared in `elidex-dom-compat` and installed onto the core registry by
  that crate's one install function (NEW); the result is the compat registry. Both builds check each unit's status
  (D-5). The shell passes the compat registry when `presentational_compat()` is true and the core registry
  otherwise, at both of its readers of the policy (B12): the dispatcher `resolve_with_mode` (E0 §1c) and the print
  path's `build_paged_pipeline`. `elidex-style` receives a registry and reads no `EngineMode` and no
  `StyleCompatPolicy`. *Rung 2*: Whole-engine core / compat
  consistency (legacy code stays out of core crates, and an `App` build that does not link the compat crate has
  none of it); Plugin-first ("Hot path built-in は static dispatch、… policy は dynamic extension"); the A0 §3.2b
  pattern (a mode decides what is installed).
- **D-8 — lookup is by element identity; the tree enters through one declared input.** The key is the element's
  namespace and local name, read through the equivalence table (D-6). HTML §15's sheets open with `@namespace
  "http://www.w3.org/1999/xhtml"`, so their type selectors and implied universal selectors are HTML-only. The
  lookup does not ask which tree the element is in, so core units and (under the compat registry) compat units
  reach the document tree, author shadow trees and UA shadow trees alike. The shadow-tree list `[ua,
  shadow_sheet]` (B5) loses its first member; what else that list holds at F4-1b's base, if `IBP-ua-display`'s repair
  added to it, F4-1b keeps and F4-2a removes (the seam memo's IS8). **Two tree facts are inputs, and both are
  explicit** (R1 Ax2 IMP-5;
  R2 Ax2 MIN-5): (i) the host of the UA shadow tree the element is in, if any; and (ii) whether the element itself
  hosts a UA shadow tree. (i) selects the units of that host's kind's UA shadow sheet, and (ii) those of the
  element's own kind, each with the host its `:host` compounds need (D-11). They are separate because one element
  can be inside one kind's UA shadow tree and host another's. They are arguments of the lookup, not a list a walker
  assembles. *Rung 1*: HTML §15.2 says the rules are UA-level
  defaults "for all documents that contain HTML elements" and states no tree limit; the `@namespace` line gives the
  namespace half. **That a UA-level rule reaches elements inside shadow trees is this memo's reading**, not quoted
  text (R1 Ax4 MIN-2): CSS Shadow 1 §3.2.1 gives a selector the tree context of the tree it is matched against, and
  a UA rule belongs to no shadow tree's own style sheets, so it is matched in each tree as it is in the document —
  which is what elidex already does for the core sheet (B5). **The rung, named** (rev 5; the seam memo's §8.3 item 1,
  R1 U4): this is a reading of CSS Cascade 5 §6.2 ("Conforming user agents must apply a default style sheet (or behave
  as if they did)"), marked as a reading; CSS Shadow 1 §3.2.1's normative sentence fixes a selector's tree context by
  the match call and says nothing of where a UA sheet applies. The four's reach has a narrower ground of its own, HTML
  §16.3.3's "as Y", with `ul` and `pre` in every tree today (RD-1 (1)). *Rung 2*: ECS-native first — the answer is a
  function
  of the entity's `TagType` and `Namespace` and one declared relation, not of a list a walker assembled for the
  tree it happens to be in. **One §15 rule is outside this key** (R1 Ax4 MIN-1): §15.3.5's ISO-8859-8 block ends
  its selector list with `*|*`, which matches an element in any namespace. It has no unit at this base. It is a
  third subject class beside the per-element entries and the global (HTML-element) contribution of D-3; its lander
  adds an any-namespace contribution to the registry, and I8 is worded so that it does not forbid one. **When the
  namespace half lands is §5.2's Δ3**: B11 shows today's reach is namespace-blind, so restricting it changes
  outcomes for foreign elements; the census decides the slice. **A foreign namespace's own spec can state a
  mapping of its own, and that is a contribution keyed by that namespace** (rev 3; R2 Ax2 IMP-4; PM 1168 Q3).
  The `dir` attribute is the case at this base (B24). HTML: "Since the dir attribute is only defined for HTML
  elements, it cannot be present on elements from other namespaces" (§3.2.6.4). MathML Core §2.1.4 defines one for
  MathML elements: "The dir attribute, if present, must be an ASCII case-insensitive match to ltr or rtl. In that
  case, the user agent is expected to treat the attribute as a presentational hint setting the element's direction
  property to the corresponding value." SVG 2 defines none (§3.2 records both lookups). So the HTML global
  contribution's `dir` mapping is HTML-only; MathML elements get their own mapping (`ltr` and `rtl` only), a
  *current* feature and so core (D-5: the namespace's own specification is the evidence), in a MathML global
  contribution; SVG elements get none. That is Δ7 (§5.2). A global contribution is registered under its namespace
  key from the PR that creates it: HTML's in F4-1b (D-3), MathML's in F4-3b (k11). **The MathML contribution's
  home** (rev 4; R3 Ax1 MIN-6): one module of `elidex-plugin`, `handlers/mathml.rs` (NEW), which holds that one
  mapping; it is no handler and declares no MathML element. `elidex-plugin` has no namespace type today (B30) and
  `Namespace` is an `elidex-ecs` type (B24), which `elidex-plugin` cannot name (B3). The registry's key type is
  `IBP-classify`'s to shape, in its first nested PR (k7; "Order B" until rev 5.5; input line 5 of §9.4), under one constraint this memo adds to that line: the
  namespace half of the key must be nameable in `elidex-plugin`. **Key and reach are two things** (R3 Ax2 MIN-1).
  The key is data and exists from creation. Whether the one lookup site consults HTML's contribution for a
  foreign element is the reach: for the contribution's rule units it is the namespace-blind reach of B11, removed
  by Δ3 with the per-element entries'; for the `dir` mapping it is removed by Δ7, in F4-3b.
- **D-9 — cascade origin, specificity and order: UA rules are kept, and hints move to their own origin.** UA rule
  units enter the cascade as `Origin::UserAgent` declarations with their selector's specificity, exactly as a
  sheet's rules do. Their order key has four steps, each with its rung (R1 Ax2 MIN-2):
  1. *the global contribution before every entry* — the equivalence target's and the element's own alike. Rung 2:
     the statement about one element kind wins a tie against the statement about every element. Nothing observes
     it at this base (§1.4).
  2. *the equivalence target's entry before the element's own* (D-6). Rung 2, the same ground: the statement about
     *x* itself is the more specific fact, so it wins a tie. Nothing observes it at this base (D-6's subset). With
     step 1 first, a tie between a global unit and a unit of *y* resolves the same way on a *y* element and on an
     *x* element (rev 2 had the two steps in the other order, which reversed it on *x*; R2 Ax2 MIN-1).
  3. *within an entry, core before compat*: the handler's units, then installed overlays'. Rung 2 and outcome
     preservation: it is B10's order (core sheet 0, legacy sheet 1), and an overlay is installed onto an entry
     (D-7), so it is later.
  4. *declared order*, which follows the order of appearance in HTML §15's sheet wherever two units come from one
     of its sheets. Rung 1: CSS Cascade 5 §6.1, order of appearance.

  For every pair of rules that can match one element at `fda881fb`, that key gives the order of B10.
  **Hints enter the cascade at their own origin** (PM 1163 P4; R1 Ax4 IMP-1): the author presentational hint origin
  of CSS Cascade 5 §6.5, "treated as an independent origin" between the user origin and the author origin. §6.5
  lets the document language choose between that origin and the UA origin ("A document language may define
  whether such a presentational hint enters the cascade as UA-origin or author-origin; if so, the UA must behave
  accordingly"), and HTML §15.2 chooses: "author-level zero-specificity presentational hints". So HTML's
  "author-level" is §6.5's author presentational hint origin, not the author origin itself (R2 Ax4 MIN-9). Origin
  is compared before context (§6.1). So every author declaration wins over a hint, in whatever encapsulation
  context it is: an outer rule, a shadow tree's `:host` rule, a `::slotted()` rule, a style attribute. And a hint
  wins over every normal UA declaration. Today hints are author-origin declarations in the outermost context (B17),
  so a shadow tree's `:host` or `::slotted()` rule loses to a hint on the host or the slotted element. That is a
  defect against the spec, observable at `fda881fb`; F4-3 fixes it (Δ5, §5.2), where this program rebuilds the hint
  path. Hints are normal declarations only. Within the hint origin the order is the same key: the global
  contribution's mappings, the equivalence target's, then the entry's (core before compat), each in declared
  order. For `revert`,
  §6.5 counts the hint origin as part of the author origin; elidex has no `revert`, and that rollback stays
  `#11-css-wide-revert-keyword`'s (§9.5). *Rung 1*: HTML §15.2; CSS Cascade 5 §6.1, §6.5. *Test*: §5.2's census
  and §6.
- **D-10 — no cascade entry can be without the core units.** No entry takes a hint generator or an extra UA sheet;
  the only UA-default input an entry has is a registry, and every registry contains the core registry (the compat
  one is built by installing onto it, D-7). So input line (2) holds at every one of B13's entries by construction.
  *Rung 2*: Security-by-structure's shape applied to correctness — an invariant held by what can be constructed,
  not by each caller passing the right argument.
- **D-11 — a UA shadow tree's sheet is part of its host kind's `UaDefaults`.** E26 D7's template (shape and sheet)
  is the third member of the value D-1 defines: the sheet's rules are UA-origin units scoped to that kind's UA
  shadow tree. For `details`, HTML §15.5.5's shadow form (`:host summary`, the `:host([open])` pair of D7) is
  declared by the `details` handler; the document form (`details > summary:first-of-type`) is a rule unit of the
  `summary` handler. **A UA shadow sheet's rule is owned by scope, not by subject** (rev 3; R2 Ax2 IMP-3). Its
  subject is whatever element of the tree the rule styles (`:host summary` has subject `summary`; the second
  slot's rule has subject `slot`), so D-2's subject test does not apply to it and is not run on it. What is
  checked instead: the rule parses; it sits in the `shadow` member of a handler that declares a template; and its
  status is the template's, that is, the status of the host kind's shadow rendering (for `details`, HTML §15.5.5:
  *current*), checked against the contribution like any unit's (D-5). Its reach is bounded by the lookup, not by
  its selector: it is a candidate only for elements inside a UA shadow tree whose host is of kind *K* and for that
  host, through D-8's two tree inputs, with the host passed to the matcher. Without those inputs a `:host …` unit
  could never match (R1's dry-run, fifth scenario). *Rung
  1*: HTML §15.5.5 gives both forms. *Rung 2*: E26 D7 (ratified); One issue, one way.
- **D-12 — the move is outcome-preserving, and every delta is named.** Before any unit moves, a census pins the
  computed result of every existing UA default (§5.2, F4-0). **The program's delta set has two parts** (rev 3; R2
  Ax3 IMP-2: rev 2 said "exactly Δ1 – Δ6" and also told F4-3b to fix spec defects with named deltas). (1) The
  **program deltas** of §5.2, fixed by this memo: Δ1 – Δ7, Δ9 and Δ10. **Δ8 is retired in rev 5 and its number is not
  reused**: the members' `display` rules land in S-1, before the census (the seam memo's §8.1). Δ4 is OQ-2's, ruled
  (i'), PM 1162; Δ5 and Δ6 are PM
  1163's P4 and P1; Δ7 is PM 1168's Q3; Δ1 is stated conditionally, for the compat rules' shadow-tree cells still
  wrong at F4-2a's base
  (§1.5); Δ9 is PM 1168 Q5's, in the slice PM 1173 (11) confirmed; Δ10 is R3 Ax2 IMP-1's. Rev 3 left Δ9
  and Δ10 among the deltas a later plan would name, although both were known and one was ruled (R3 Ax3 MIN-1). **One
  conditional delta** (rev 5; the seam memo's §4.6 (iv), R2 Ax2): if `IBP-ua-display`'s shadow-tree repair takes
  `tt`'s form, a rule of an obsolete element in the core sheet, and lands before F4-0, the census records that feature
  as it records `tt`, and F4-1b moves the rule to compat in Δ2's shape. That move is a delta of this set under PM
  1243's exception (D-16), listed here so that it is not a change outside it; it has no number until it exists.
  (2) The **mapping deltas** that the plans of F4-3p-dir, F4-3p-ecs and F4-3b name: one per defect a plan finds
  when it reads a moved mapping, or a moved query, against its spec sentence and chooses to fix (§5.3). Each has
  that sentence, the cells before and after, and no right cell turning wrong, and is ratified by that plan's
  review; none exists until then. "The delta set" below means both parts. A census change in a slice that is in
  neither is a defect of that slice.
- **D-13 — four slices, in the order §5.2 derives** (F4-0 census → F4-1 the seam and the core rules → F4-2 the
  compat install and the legacy sheet's rules → F4-3 the hints). F4-1, F4-2 and F4-3 are **divided, by this memo**,
  into nested
  PRs (F4-1a / b / c / d / e; F4-2a, the F4-2 node's one PR since rev 5; F4-3a, the three prerequisites F4-3p-dir,
  F4-3p-ecs (two PRs since rev 5.1, F4-3p-tbl and F4-3p-src) and F4-3p-dim, and F4-3b; §5.1; R1 Ax3 IMP-6, R3 Ax3
  IMP-1, R4 Ax3 IMP-6, R4 Ax2 IMP-3). §5.1 gives the reason each nested PR is a terminal slice.
  Every PR has its own plan-memo and `/elidex-plan-review`. F4-1 starts after `IBP-classify`'s first nested PR has
  landed (§5.2 k7: OQ-3 ruled B by PM 1162, amended to B′ by PM 1862, rev 5.5; rev 5.4.1 had "after `IBP-classify`
  has landed"); F4-0 does not wait for it (its predecessors are S-1 and S-dir, §5.1), and F4-3a and the three
  F4-3 prerequisites may not have to (PM 1167 item 3; §5.1). One nested PR is out of its node's place in that order:
  **F4-1e lands after F4-3b** (k19; rev 5.3), and keeps its name.
- **D-14 — the old forms are deleted, in the slice that moves their content.** `UA_CSS`, `ua_stylesheet` and the
  trait's unread `spec_level()` method (F4-1b; D-5); the plugin `CssRule`, `default_style` and the two unread
  values (F4-1a); the dead facets
  `create_element` / `ElementData`, `parse_behavior` / `ParseBehavior`, `accessibility_role` / `AccessibilityRole`
  and the plugin's `Attributes` alias (F4-1a; OQ-1 ruled (a), PM 1162; the record file's §8); `LEGACY_UA_CSS` and
  `legacy_ua_stylesheet` (F4-2a); the `extra_ua_sheets` parameter (F4-2a); `get_presentational_hints`, the
  `hint_generator` parameter and both `no_hints` functions (F4-3b); the two-valued `first_strong_direction` and
  its `elidex-text` re-export, which lose their one production caller in F4-3p-dir (B26; R3 Ax1 MIN-3); and
  `elidex-dom-compat`'s dependencies that F4-3b leaves unused (§5.3). *Rung 2*: 後方互換性は維持しない; One issue, one
  way (the program does not end with a seam and a legacy path).
- **D-15 — the registry is not entity state.** It is a session-level resource chosen per resolution (B12: the mode
  can change between two resolutions of one DOM), CLAUDE.md's side-store exception (b); it is not held on entities
  and not keyed by entity. The parsed form of the rule text is a cache keyed by element kind, built once per
  registry. No per-entity store is added: "which handler" is a live lookup over `TagType` and `Namespace` (a marker
  component would be a second copy of them — IBP §1's Home grounds say the same of classification). Where this
  meets `IBP-classify`'s queries, which take no registry, is I19 (§2).
- **D-16 — from F4-0 onward the old compat sheet is frozen, and no obsolete rule enters the core sheet.** (PM 1163
  P6; PM 1167 item 1.) From F4-0's census onward the rule set of the old compat sheet (`LEGACY_UA_CSS`) is frozen.
  The old compat sheet does not reach shadow trees (B7), so a rule that exists only there repeats #408's
  regression. A compat rule that CV-details needs lands after F4-2a, in F-4's form. **For a compat member of
  `IBP-ua-display`'s population the form by base is the seam memo's §4.3** (rev 5): S-1's five land before the census;
  a late member is the one opening of the freeze, a text rule added with the census's recorded rule set extended in
  the same PR (PM 1167 item 1, narrowed for late members: the seam memo's §9.4 (1)). Core additions to `UA_CSS` are
  **not** frozen and follow their own slices. A slice that is blocked only by this freeze reports to the PM, which
  sequences it. **The freeze has a second half** (rev 3; R2 Ax3 IMP-1; restated in rev 4, R3 Ax3
  MIN-2): no rule of a *non-conforming* feature enters `UA_CSS`, the way `tt`'s did. Rev 3's reason, that such a
  rule would have no home, is stale now that F4-1b lands the compat install. The reason that stands: the rule
  would apply in the core modes until F4-1b, against the carve, and F4-1b would then move it to compat with a
  delta nobody named (a second Δ2). **The second half has two named exceptions** (rev 5). *(1) The four* (the S-dir
  memo's RD-2): the rules of the §16.3.3 core set (D-5) are in `UA_CSS` by a user decision, and the stated reason does
  not hold of them — the carve is "less `dir`'s" and, since PM 1330, less the three's `display` (§4.4), and F4-1b does
  not move them. S-dir lands its four tokens before F4-0, and no PR adds one inside the window. *(2)
  `IBP-ua-display`'s ratified placement decision* (OQ-S2, ruled (a), PM 1243; the seam memo's §4.6): no sentence of
  this memo names the form of its shadow-tree repair or rules one out, and a rule that decision puts in `UA_CSS` in
  the window is admitted by an update of the recorded feature set in the same PR. F4-0 enforces both halves. The
  legacy sheet's rule set is pinned. For
  `UA_CSS` the pin is of **every feature a selector names**, not of subject tags alone (rev 3's pin let
  `img[align]` or `iframe[frameborder]` through, since `img` and `iframe` are current): each type selector, each
  attribute a selector tests, and each subject compound with no type selector, each with its status evidence
  under D-5; and each rule's at-rule wrapper. A rule that names a feature outside the set fails the census until
  the feature is added with evidence of *current* status, or under one of the two exceptions (§5.2). So in the window,
  those apart, neither an obsolete element's
  rule nor an obsolete attribute's rule on a current element can enter the core sheet, and a subject-less rule
  enters only for a global attribute. *Rung 2*: One issue, one way (no second form grows in the window);
  Supported-surface testing (no regression).

### §0.6 OO idioms translated (ECS-native first)

| Shape in the code today | ECS-native shape this program lands |
|---|---|
| A global style sheet object that every element is matched against, rule by rule (`UA_CSS`; B10) | UA defaults are data of the element kind. The cascade system reads the units of the entity's kind — a lookup over two components (`TagType`, `Namespace`) — and the units of the global contribution; nothing is "matched against everything" |
| A second sheet object appended by the embedder for one mode, and a tree walker that forgets to append it (B7) | The layer is which contributions are installed in the registry the embedder passes; a walker has no list to assemble, so there is nothing to forget |
| A converter object with a class switch (`match tag { "table" => …, "td" \| "th" => … }`, B8) that the embedder injects as a callback | Hint mappings are data of the element kind: (dependencies, status, pure function of the declared dependencies' values). The cascade system calls the mappings of the entity's kind; there is no callback |
| A callee that is handed the world and walks it (the generator takes `&EcsDom` and reads ancestors and descendants, B8) | The mapping declares what it reads (attributes and named facts). The system resolves those by component reads and DOM-side queries, and hands the function their values. What a mapping depends on is data that a later invalidation system can query |
| "Is this legacy?" answered by where the code lives (which sheet, which crate) and by comments naming exceptions | Answered by a value on the unit (`HtmlFeatureStatus`) and one function from it to a layer; where the code lives is checked against that value when a registry is built (D-5) |
| A mode flag consulted while resolving ("if compat { … }") | No flag in the resolving system. The mode is consumed once, by the embedder, when it picks a registry |
| A post-cascade adjuster that branches on a tag list and overwrites a computed value — the shape `element_subject` → `adjust_display` has for CSS Display's unusual elements (`walk.rs:93`, `resolve/mod.rs:182`), and the shape an `audio` force would take if it were written there. No forced value is built at this base (rev 5.3; R5 Ax2 MIN-3) | A forced value is data of the element kind: (property, value, a declared condition from the closed set of facts, status). The style system reads the forced values of the entity's kind, resolves the declared condition by a DOM-side query over components, and writes the computed value. The condition's inputs are data an invalidation system can query (I34); no tag is tested outside the registry lookup |

---

## §1. The end state

### §1.1 Units and their home

```
HtmlElementHandler                      (crates/core/elidex-plugin; one per element kind)
  tag_name, status() -> HtmlFeatureStatus (NEW)
  ua_defaults() -> &UaDefaults (NEW)
        rules:   [UaRule (NEW)      { status, css: "<one or more rules whose subject is this element>" }]
        hints:   [HintMapping (NEW) { deps: [HintDep (NEW)], status, map: fn(&HintInput (NEW), &mut HintSink (NEW)) }]
                    HintDep = Attr(name) | Fact(ElementFact (NEW))             // D-4: everything the mapping reads
        forced:  [ForcedValue (NEW) { status, property, value,
                                      when: (ElementFact, fn(&HintInput) -> bool) }]
                                        // D-1's third kind; F4-1e (rev 5.1), after F4-3b, which creates ElementFact
                                        //   (rev 5.3); the computed value (D-1). `when` is a member and a predicate
                                        //   over the `HintInput` the one fill path gives for that
                                        //   member (deps = that member only; rev 5.4.1, N7); the polarity is in the predicate (`audio`'s:
                                        //   *not* exposing). A member is a valued fact, not a flag (rev 5.4, F5-N2)
        shadow:  Option<UaShadowTemplate (NEW; E26 D7's)>   // shape + UA shadow sheet; rules owned by scope (D-11)

HTML element registry (connected by IBP-classify's first nested PR, k7; F4-1 adds the UA-default parts below)
  entry(namespace, local name) -> the handler + installed overlays (UaDefaults values from the compat crate)
    global(namespace): UaDefaults         // HTML §3.2.6: units whose subject is every HTML element (created in F4-1b, D-3);
                                        //   MathML Core §2.1.4's dir mapping for MathML elements (F4-3b; D-8, Δ7)
  equivalences: x -> y                  // HTML §16.3.3 (D-6); core; lands with LC-3, not with F-4
  spec level of a contribution          // Deprecated where a deprecation record (NEW) is declared, else layer_of(status)
  build (core) / install (compat)       // each rejects a contribution of the other layer (D-5)
```

- **Core built-ins** live in `elidex-plugin`, one module per HTML §15 subsection under a `handlers/html/` (NEW)
  directory (the present `handlers/html.rs` is 278 lines and would pass 1000 with every element; it is authored as
  modules from F4-1 on, not split later). This is the crate IBP's ratified §1 names as Home of the element-kind
  classifications and E26 D7 names for the template; the three programs meet on one trait.
- **Compat** lives in `elidex-dom-compat`: handlers for obsolete elements (`tt` — §4.2, F4-1b; `strike`, `big`,
  `center` and the five members S-1 landed in the legacy sheet, F4-2a (§4.6); `font`, F4-3b), and
  overlays for the
  obsolete attributes of current elements (`table[bgcolor]`, `td[align]`, `img[border]`, …). A compat handler
  declares UA defaults; `IBP-classify`'s classification does not read it (I18). An overlay is a `UaDefaults` value
  registered against an existing entry; it is not a second handler, so the handler's other facets (`IBP-classify`'s
  classifications, §7) have one owner. The trait has no parse-behaviour or role facet: F4-1a deletes them (OQ-1
  (a), the record file's §8).
- **A mapping's input** (rewritten in rev 2; R1 Ax1 IMP-2, Ax2 IMP-3, MIN-3). A mapping function receives a
  `HintInput`: the values of the dependencies it declared, and nothing else. There is no view trait and no access
  to the DOM from `elidex-plugin` or `elidex-dom-compat` mappings. The cascade (`elidex-style`) fills the input: an
  `Attr` dependency is a read of the element's `Attributes`; a `Fact` dependency is one call of a DOM-side query.
  Because the function cannot read what it did not declare, I10 holds by structure and needs no "panicking view"
  test. The facts this base needs, each with the inputs it reads and the crate that owns its query:

  | `ElementFact` | Spec | Related-element inputs it reads | Query's home | Today |
  |---|---|---|---|---|
  | the named attribute of the cell's table | HTML §15.3.8: `cellpadding` maps to padding "of any td and th elements that have corresponding cells in the table corresponding to the table element" | the `table` the cell corresponds to (the tree between them), and that table's attribute | `elidex-ecs` (NEW query; one implementation with `ancestor_table`, B21). Lands in F4-3p-tbl (rev 5.1: the F4-3p-ecs node's first PR, §5.1) | `get_cellpadding_hints` walks up to four parents (`presentational.rs:673`) |
  | the element's auto directionality | HTML §3.2.6.4 (*auto directionality*, with *contained text auto directionality* and *text node directionality*) | the algorithm's own inputs: for an auto-directionality form-associated element, its **value** and the type state that makes it one (step 1; `FormControlState.kind` does not give that type state at this base, since it maps `image` to `TextInput`: §1.8, and §5.1's table for where it comes from; rev 5.5.3); for a `slot` in a shadow tree, its **assigned nodes** (step 2; DOM §4.2.2.1 Slots), from P2's single writer (below); otherwise descendant `Text` data in tree order, the child lists on the way, and each descendant's element kind and `dir` attribute state (the skip list); and, at a descendant `slot`, the directionality of its shadow root's host, which reads the `dir` state of that host and of its ancestors (the **host chain**) | **`elidex-form-core`** (NEW module; the reasons are below), on a three-valued first-strong function of `elidex-bidi`. Lands in F4-3p-dir (§5.1) | `push_dir_attr`'s walk in `elidex-dom-compat` (`presentational.rs:426`–`:475`), which reads descendant text only |
  | `img`'s dimension attribute source | HTML §4.8.3 ("An img element has a dimension attribute source, initially set to the element itself") | the element chosen as source, and its `width` / `height` | `elidex-ecs` (NEW query). **At this base it returns the `img` itself**, the spec's initial value: nothing runs *update the source set* (SQ-6), so no source was ever recorded. **The source is recorded state, not a derivation** (rev 5.3; R5 Ax2 MIN-2, Ax3 MIN-3): HTML §4.8.4.3.9 Updating the source set writes it ("Set img's dimension attribute source to img"; "If child has width or height attributes, set element's dimension attribute source to child"; `webref body html updating-the-source-set`), and which `source` child was taken depends on its `media` and `type`, which `TagType`, `Attributes` and the tree do not give. Its writer is the lander of `#11-img-responsive-source-selection` (the ledger's entry points to IBP `:1679`: "HTML's image source selection over `srcset` / `picture`"). That lander chooses the representation of the recorded source, as a type `elidex-ecs` can name (its own or `elidex-plugin`'s; rev 5.5.2), and from then the query reads that one representation and derives nothing itself. Until then the value differs from HTML's for an `img` whose `picture` has a selected `source` with `width` or `height`; that is a defect against the spec, the same slot's (k6 (a)). So this row fixes the query's crate and its value at this base, and not "a live read of the tree" as the fact's form. Lands in F4-3p-src (the F4-3p-ecs node's second PR, §5.1) | the generator reads the `img`'s own attributes |

  **The homes** (rev 3; R2 Ax1 IMP-2, Ax2 MIN-4; SQ-5 answered by B19). These are DOM algorithms, so they do not
  go in `elidex-style` (and `elidex-plugin` cannot name `EcsDom`, B3). `elidex-dom-api` and `elidex-form` sit above
  `elidex-style` in the crate order (B19), so the cascade cannot call them. Each query goes in the lowest crate
  that can name every component it reads:
  - *The cell's table* reads the tree, `TagType` and `Attributes`, and *`img`'s dimension attribute source* reads, at
    this base, the `img` itself (the row above says what it reads once a writer records a source); all are
    `elidex-ecs` types, so they are `elidex-ecs` queries, beside its other tree algorithms and IBP's ratified
    element queries. Each is its own module under `crates/core/elidex-ecs/src/dom/`; `dom/mod.rs` is 957 lines and
    gains only the `mod` lines (R2 Ax5 MIN-4).
  - *Auto directionality* reads a form control's value at step 1, and that is `FormControlState.value`, a
    component `elidex-ecs` cannot name (B19). So the whole §3.2.6.4 family — the directionality, auto
    directionality, contained text auto directionality, text node directionality — is **one module of
    `elidex-form-core`**, the lowest crate that names both `EcsDom` and `FormControlState`, and already the home of
    read-only derivations over the tree and form state (`is_fieldset_disabled`, `resolve_input_list`; B19).
    `elidex-style` gains a dependency on `elidex-form-core`, and `elidex-form-core` one on `elidex-bidi`; neither
    closes a cycle (B19). *Rung 1*: HTML §3.2.6.4 states one algorithm whose first step reads the control's value,
    and whose contained-text step calls back into the directionality of a host. *Rung 2*: One issue, one way (one
    implementation, not a tree half in `elidex-ecs` and a value half above it, joined by each caller); ECS-native
    first (a system lives where all the components it reads can be named); 設計優先 (no new crate, and no callback
    through which `elidex-ecs` would be handed the value). The candidates not taken: `elidex-ecs` (cannot read the
    value); `elidex-ecs` with the value passed in (the algorithm's recursion into a host's directionality would
    need the value source again, so it becomes a callback); a new crate (nothing an existing crate cannot hold);
    and **lowering the component**, that is, moving `FormControlState` or its `value` into `elidex-ecs` so that
    the query could live there (rev 4; R3 Ax1 MIN-7). That last one is not taken either: `FormControlState` is
    the form value model, with its whole inherent `impl` bound to its crate (its crate doc, `lib.rs:3`–`:5`), so
    moving it moves the form
    domain into the core ECS crate, and moving only `value` splits one component in two. A later `:dir()`
    selector reads the same module, and `elidex-css` can depend on `elidex-form-core` without a cycle (B19). The
    cost is named and not decided here: `elidex-css` would then depend on the form value model for one function,
    and whether that is acceptable, or the module should by then sit elsewhere, is the `:dir()` lander's question
    (`#11-dir-attribute-ua-rule-in-core`, §9.5). **`elidex-form-core` stops being the leaf its crate doc
    describes** (B31): F4-3p-dir revises that doc (it gains `elidex-bidi`), and adds the module as its own file,
    so that `lib.rs` (960 lines) gains only the `mod` line and the doc change (R3 Ax1 MIN-2, Ax5 MIN-7). At an
    entry where no writer has attached `FormControlState`, step 1 has no value to read; that is
    `#11-form-control-state-at-every-cascade-entry`'s defect (B18), not a second value source here.
    - *The first-strong function* is three-valued in HTML (*text node directionality* returns null when the text has
    no character of type L, AL or R), and `first_strong_direction` returns `Ltr` in that case
    (`crates/text/elidex-bidi/src/lib.rs:58`–`:76`), so it cannot be reused as it is (R2 Ax1 MIN-4). F4-3p-dir
    gives `elidex-bidi` one function that returns an option, **defined by HTML's sentence and not by UAX #9's
    paragraph rules**: HTML §3.2.6.4's *text node directionality* takes "the first code point in text's data whose
    bidirectional character type is L, AL, or R" (quoted in this memo's §3.2), with nothing skipped. R3 Ax1's note is that UAX #9's rule P2 skips the characters between
    an isolate initiator and its matching PDI, so that `"\u{2068}a\u{2069}\u{0628}"` is `ltr` by HTML's rule and
    `rtl` by P2; UAX #9 is not a `webref` source, so that half is the reviewer's, and F4-3p-dir's plan checks it
    against the UAX text. The function's docstring cites HTML §3.2.6.4 and names the difference it finds. The two-valued function then has no
    production caller (B26), and F4-3p-dir deletes it with its `elidex-text` re-export (D-14). If that plan
    finds a second caller at its base, the two-valued one becomes the new one with a default. One implementation.
  - *The assigned nodes are P2's to give* (rewritten in rev 5.1; R4 Ax2 IMP-2. Rev 4 said "the assigned nodes
    have one source", `EcsDom::assigned_nodes`, chosen so that the fact would not depend on the walk's phase; at
    the base that query depends on the walk in both modes). **Manual mode**: `assigned_nodes`
    (`crates/core/elidex-ecs/src/dom/shadow.rs:399`) returns the `SlotAssignment` component (`:407`–`:412`), and
    `distribute_slots` (`crates/css/elidex-style/src/slot.rs:21`, called by the walk at `walk.rs:346`) overwrites
    that component on every slot with the name-based distribution, with no mode test (`slot.rs:87`), so after the
    host's walk the `assign()` result is gone. **Named mode**: the query matches every `Text` child of the host to
    the default slot (`shadow.rs:442`), and the walk inserts the host's generated `::before` / `::after` entities as
    its children (`pseudo.rs:80`–`:86`, from `walk.rs:186`), so a `<slot dir=auto>` can read generated content, and
    only after the host's pseudo pass. These lines are the same at `fda881fb` and `f648708f`. Both were defects of
    `#11-shadow-slot-assignment-flat-tree` (P2; ledger `:693`), whose umbrella plan is
    `docs/plans/2026-10-shadow-slot-assignment.md` (on main since #827, `20bb10fc`): one ECS derivation of *find
    slottables*, with the legacy style writer removed and a definitive ECS entry exposed by its slice B. This memo
    restates none of P2's criteria. **What F-4 requires**: step 2 reads P2's definitive ECS entry for a slot's
    assigned nodes, and no other source. **That entry is on main** (rev 5.3; §0.3a Dr-2; R5 Ax5 IMP-2, MIN-4): P2's
    slice B landed with #850 (`4b2c3e7c`), so at every base F4-3p-dir can have, `EcsDom::assigned_nodes` reads the
    list published at mutation boundaries, no style pass overwrites it, and a generated entity is not a slottable.
    Neither case above is a defect at that base, and rev 5.1's sentence that F4-3p-dir records them with P2 as
    receiver is withdrawn. F4-3p-dir's plan derives the manual-mode and named-mode cells at its base, as right
    values (T-FACT).
  - *Generated content in the tree is not P2's, and not this program's* (rev 5.3; §0.3a Dr-3; R5 Ax5 IMP-2). What
    is left of the second case is on the other side of the algorithm: an element with `dir=auto`, one of whose
    descendants has a `::before` or `::after` with text. A generated entity is a `Text` child of its originating
    element in the DOM tree. The walk removes an element's own stale generated entities before that element's
    cascade (`walk.rs:147`–`:150` at `99032917`), but a descendant's, left by the previous resolution, are still in
    the tree when the ancestor's hint is generated. So from the second resolution on, *contained text auto
    directionality*, which walks descendants in tree order, reads generated text that no DOM descendant holds (read
    from the code, not run). That is a defect against HTML §3.2.6.4 at `99032917`, in the generator's walk today and
    in the module after F4-3p-dir unless the tree changes. **Its receiver is `#11-render-constructs-in-dom-tree`**
    (ledger `:2008`, read 2026-12-03; PM 1383; PM 1385 for the marker's two direct writers), whose exit is that no
    path creates, enumerates or moves a render-only entity as an ordinary DOM node. F4-3p-dir's cell for it records
    the base's value as that slot's defect and does not pin it as right. Whether the module skips a marked entity
    until that program lands is F4-3p-dir's plan's, read against that program's contract at its base; this memo
    fixes the receiver and not an interim filter. The same slot's other member, the table
    fixup that reparents author nodes under anonymous boxes, can change the parents the cell → table walk climbs
    after a layout: F4-3p-tbl's plan reads that at its base and records a cell taken after a layout pass, with the
    same receiver if it differs (not measured here: whether an anonymous box stops the walk). This program's two
    render-side constructs are inputs of that program and are named to it in §9.5: a UA shadow tree's template
    (D-11), and the pseudo-element route this memo does not build (I16).
  - *No native recursion and no silent cap* (R2 Ax3 MIN-8; restated in rev 4, R3 Ax2 MIN-6). The moved walk
    recurses on the native stack, with a depth cap of 100 (`presentational.rs:464`–`:475`). HTML's algorithm
    refers to itself in two places: *contained text auto directionality* returns "the directionality of that
    shadow root's host" at a descendant `slot`, and the directionality of an element with no `dir` state is its
    *parent directionality*, which at a shadow root is the host's. Rev 3 said "no recursion" beside that. What
    the module must be: the descendant walk is a loop in tree order; the upward chain (parent, or host at a
    shadow root) is a loop; and where one calls the other, the pending work is an explicit stack in the heap. So
    the depth of page content cannot exhaust the native stack, and no cap returns a default past some depth (the
    class `#11-ancestor-walk-depth-cap-default` names, PM 1144; ledger `:1963`).

  **The moved walk is not HTML's algorithm.** `push_dir_attr` concatenates every descendant's text to a
  depth of 100. HTML's *contained text auto directionality* skips a descendant when it, or an ancestor of it inside the
  element, is a `bdi`, `script`, `style` or `textarea` element or an element whose `dir` attribute is not in the
  Undefined state (so `dir=foo`, an invalid value, does not skip; R2 Ax4 MIN-10); it stops at the first text node
  that has a strong character; and the algorithm has steps for slots and for form controls' values. Those
  differences are defects against the spec. F4-3p-dir's plan lists them against `webref body html
  the-dir-attribute` and fixes each with a mapping delta (D-12), or, where a fix needs what that PR does not
  have, routes it to `#11-dir-attribute-ua-rule-in-core`, whose `dir=auto` question this is (§9.5). The module
  lands there with the generator's `dir=auto` arm re-pointed onto it, so the walk is never ported and then
  rewritten (§5.1). **The moved mapping's keyword match is not HTML's either** (rev 5.1; R4 Ax4 MIN-7):
  `push_dir_attr` matches `val.trim().to_ascii_lowercase()` (`presentational.rs:428` at `fda881fb`, `:438` at
  `f648708f`), so `dir=" rtl "` maps today. HTML §3.2.6.4's `dir` is an enumerated attribute whose "missing value
  default and invalid value default are both the Undefined state", and MathML Core §2.1.4 asks for "an ASCII
  case-insensitive match" (`webref body html the-dir-attribute`; `webref body mathml-core
  attributes-common-to-html-and-mathml-elements`): case folding is right, trimming is not. That difference is
  F4-3b's to read against the sentence, as a mapping delta or slot text (D-12 (2); §5.3).
- **What "per element" means** (PN-5): a rule is on the handler of its subject. `center`'s `display: block` is a
  unit of `center`'s (compat) handler; `div`'s is a unit of `div`'s. The repetition is of a declaration, not of a
  decision: each is a fact about its element, with its own status. Where two elements are equivalent *by spec*, D-6
  states it once.

### §1.2 How the cascade consumes it

For an element E the lookup takes these inputs: E's namespace and local name, the registry (with its equivalence
table), and the two tree facts of D-8 (the host of the UA shadow tree E is in, and whether E hosts one). The
cascade's UA-origin candidates are then, in D-9's order: the global contribution's rule units (for E's namespace),
those of the equivalence target's entry (if E's kind has one), those of E's own entry (the handler's, then installed
overlays', each in declared order), and the UA shadow sheet units those tree facts select (D-11). They are matched
by the existing selector matcher (`matches_in_context`, `crates/css/elidex-css/src/selector/mod.rs:49`), which gets
two inputs it lacks for UA rules today: the equivalence table (D-6 (b)), and the host for UA shadow sheet units
(today it passes a host only for author sheets, and drops `:host` / `::slotted()` selectors outside `ShadowCascade`:
`cascade/mod.rs:333`). Each match is pushed with `Origin::UserAgent` and the matched selector's specificity. The
sheet list (`ElementSheets`) then holds author sheets only. Hint candidates are the mappings of the global
contribution, the equivalence target's entry and E's entry, called in that order. For each, the cascade resolves the
mapping's declared dependencies into a `HintInput` (§1.1) and calls the function; the output is one block, pushed at
the hint origin (D-9). **Forced values** (D-1; rev 5.1) are not candidates: style resolution reads E's entry's
forced values (its handler's and installed overlays'), fills each one's declared condition like a hint's fact, and
where the condition holds writes the forced value as the property's **computed value** (CSS Cascade 5 §4.4),
whatever the cascade gave — after every computed-value transformation of that property (for `display`, after
`adjust_display`) and before the style is stored (I33; rev 5.3, which corrects rev 5.2's "after the cascaded value …
is found"). The pseudo-element path (`generate_pseudo_entity`,
`crates/css/elidex-style/src/pseudo.rs:28`) has no UA candidate at this base (B6: no UA rule has a pseudo-element).
The lander of the first one routes that path through the same lookup (I16); F-4 builds no route for a rule that does
not exist.

`elidex-style` builds, once per registry, the parsed form of every rule unit (a cache keyed by element kind, D-15).
A rule unit of the `rules` member whose subject compound does not name its handler's element, or any unit that
fails to parse, is rejected when that cache is built — in a test for the built-ins, and as an install error for a
runtime extension. A UA shadow sheet's units are not subject-tested (D-11). A contribution whose spec level
disagrees with the build it arrives in is rejected earlier, when the registry is built or installed (D-5).

### §1.3 Per-feature status (scope item 2)

Re-derived in rev 2 under D-5's definition (PM 1163 P5). "Evidence" is the positive evidence for *current*: the
element's definition (`webref element html <tag>`) and its *Content attributes* list (`webref body html
the-<tag>-element`), read 2026-11-27. Where there is none, the status is *non-conforming*, and the §16.2 column
says whether §16.2 also names the feature (supporting evidence only).

| Feature | Evidence for *current* | §16 | Status | Layer | Where it is declared |
|---|---|---|---|---|---|
| `li`, `ol`, `ul`, `menu` and their §15.3.7 rules | elements defined (§4.4.5 – §4.4.8) | — | current | core | their handlers' rule units |
| `ol[start]`, `ol[reversed]`, `ol[type]` | in `ol`'s list ("reversed", "start", "type") | — | current | core | hint mappings of `ol` (LC-3, LC-5) |
| `li[value]` | in `li`'s list ("If the element is not a child of an ul or menu element: value") | — | current (**PM 1167 item 4**: the attribute is in `li`'s content attributes, which is the positive evidence; the parent condition is a conformance condition on the document, not a status of the feature) | core | a hint mapping of `li` (LC-3) |
| `li[type]`, `ul[type]` | none (`li`: `value` only; `ul`: global attributes only) | §16.2: "type on li elements", "type on ul elements" | non-conforming | compat | overlays on `li` / `ul` (LC-5) |
| `dir` (the element) and §15's own `dir`-subject rules | none (no §4 definition) | §16.2 (entirely obsolete) | non-conforming | its own units: compat, **except `display` and §15.3.5's `isolate`, which are core by the §16.3.3 core set** (D-5, D-6 (a); rev 5). Its rendering: `ul`'s units, in `ul`'s layers, by the equivalence (D-6) | `display: block`: S-dir's core rule, then a core unit of the set from F4-1b until LC-3 declares `dir → ul` in the core registry and takes it over (§9.2). Its other own units, if one is declared: an overlay from the compat crate. `dir[type]` comes through the overlay on `ul`'s entry |
| `listing`, `plaintext`, `xmp`, `acronym` | none | §16.2 | non-conforming | as `dir`: own units compat, except, for `listing`, `plaintext` and `xmp`, `display` and §15.3.5's `isolate` (core, the same set; rev 5); `pre`'s / `abbr`'s units by the equivalence | no unit and no equivalence at `fda881fb`. The `display: block` of `listing`, `plaintext`, `xmp`: S-dir's core rules, then core units of the set from F4-1b until PF-7's receiver declares each `→ pre`. `acronym`: no unit. The four equivalences: §9.8 PF-7 |
| `tt` | none | §16.2; no §16.3.3 equivalence | non-conforming | compat | a compat handler (§4.2) |
| `strike`, `big`, `center`, `font` (and `font`'s `color`, `face`, `size`) | none | §16.2 | non-conforming | compat | compat handlers |
| `center`'s centering | none (`center` has no §4 definition) | §16.2 | non-conforming | compat. HTML §15.3.3 states it as a **presentational hint** ("as if they had their 'text-align' property set to 'center' in a presentational hint"), and only `display: block` as a rule. `LEGACY_UA_CSS` has both as one UA rule (B7), which is **a defect against the spec** (R2 Ax4 MIN-8; PM 1168 Q5): the rule moves as it is in F4-2a, and the centering becomes a hint mapping in F4-3b (Δ9; k12 gives the slice's reason; PM 1173 (11)) | `display: block` a rule unit, the centering a hint mapping, both of `center`'s compat handler |
| the five compat members of `IBP-ua-display`'s population (the seam memo's §4.1): `basefont`, `noembed`, `noframes`, `param` (`display: none`); `marquee` (`display: inline-block`). `dir`, `listing`, `plaintext` and `xmp` are not among them (PM 1292; PM 1330; the rows above) | none (`webref element html <tag>` finds none of them) | §16.2, each by name | non-conforming | compat | text rules of the legacy sheet from S-1, before F4-0; rule units of their compat handlers from F4-2a, which moves them with `strike`, `big` and `center` (eight subjects). The list and its criterion are the seam memo's (§4.6) |
| `img[border]` | none (not in `img`'s list) | §16.1 when its value is "0"; §16.2 otherwise ("border on img elements (except as noted in the previous section)") | non-conforming, at the granularity at which a unit exists: the mapping exists only for values greater than zero (§15.4.3), and the "0" value has no mapping to classify | compat | an overlay on `img` |
| `bgcolor` on `table`, `tr`, `td`, `th`, `body` | none (their lists hold no `bgcolor`) | §16.2, each by name | non-conforming | compat | overlays on their elements |
| `bgcolor` on `thead`, `tbody`, `tfoot` | none (their lists are "Global attributes" only) | **not named** by §16.1 or §16.2 (§16.2 has `bgcolor` on `body`, `table`, `td` and `th`, `tr`) | non-conforming: no positive evidence (PM 1163 P5). HTML §15.3.8 still maps it, so the mapping is implemented | compat | overlays on their elements |
| `background` on `body`, `table`, `thead`, `tbody`, `tfoot`, `tr`, `td`, `th`; `align` on `div`, `p`, `h1` – `h6`, `caption`, `table`, `thead`, `tbody`, `tfoot`, `tr`, `td`, `th`; `valign` on `thead`, `tbody`, `tfoot`, `tr`, `td`, `th`; `width` on `table`, `td`, `th`, `hr`; `height` on `table`, `td`, `th`; `border`, `cellpadding`, `cellspacing` on `table` | none | §16.2, each by name | non-conforming | compat | overlays on their elements |
| `width` / `height` → the dimension properties on `embed`, `iframe`, `object`, `video` | in each element's list | — | current | core — compat-gated today; **moved to core in F4-3** (OQ-2 ruled (i'), PM 1162; Δ4) | core hint mappings of their handlers |
| `width` / `height` → the dimension properties on `input` in the Image Button state "that either represents an image or that the user expects will eventually represent an image" (§15.4.3) | in `input`'s list | — | current | core. **No mapping exists at this base** (the generator has no `input` arm); F4-3 adds it with the family (PM 1163 P1: "five embedded elements"; Δ4). The condition after the type state is part of the mapping: F4-3b's plan says how elidex decides it, or names the difference a defect (R2 Ax4 MIN-6) | a core hint mapping of `input` |
| `width` / `height` of `img`'s dimension attribute source → the dimension properties on the `img` | in `img`'s list | — | current | core, **moved in F4-3** (Δ4), reading the source through the declared fact (§1.1) | a core hint mapping of `img` |
| `width` / `height` on `canvas` → `aspect-ratio` | in `canvas`'s list | — | current | core (PM 1163 P1 (a)). HTML §15.4.3: "The width and height attributes map to the aspect-ratio property on canvas elements"; `canvas` is not among the elements whose attributes map to the dimension properties. The mapping lands with the aspect-ratio receiver (§9.8 PF-4). **Today's dimension hint on `canvas` (`presentational.rs:111`–`:114`) is a defect against the spec, removed in F4-3** (Δ6) | a core hint mapping of `canvas`, by PF-4's lander |
| `canvas`'s `width` / `height` → the dimension properties (the hint that exists today) | **none**: the attributes are in `canvas`'s list, but no specification states this default (§15.4.3 gives `aspect-ratio` only) | — | non-conforming (D-5: a default no specification states) | none after F4-3b in k9's first case (Δ6). **In k9's wait branch: compat**, kept as a named defect against the spec until `canvas` is sized from its bitmap (k9; R3 Ax3 IMP-2) | in the wait branch only: an overlay on `canvas` in `elidex-dom-compat`, whose docstring names the defect, the measured need (F4-0's c11u) and the receiver of its removal |
| `width` / `height` → `aspect-ratio` (using dimension rules) on `img`, `video`, `input` in the Image Button state | in each element's list | — | current | core; no mapping at this base (B20). One receiver with `canvas`'s (§9.8 PF-4) | core hint mappings, by PF-4's lander |
| the `dir` attribute on HTML elements | a global attribute (§3.2.6) | — | current — and a UA rule by HTML §15.3.5, generated as a compat hint today | core by D-5 — compat-gated today; **moved to core in F4-3, still as a hint** (OQ-2 ruled (i'); Δ4). Its UA-rule position stays `#11-dir-attribute-ua-rule-in-core`'s (list-counter memo rev 3.7 (`f619a19b`) §7 F-2; registered, PM 1148). The generator's arm also sets `unicode-bidi: isolate`, which §15.3.5 gives by UA rules and, for `bdo`, overrides (B25): the moved mapping must not beat a UA rule's `unicode-bidi` (Δ10, k14) | a core hint mapping of the HTML global contribution |
| the `dir` attribute on MathML elements (`ltr`, `rtl`) | MathML Core §2.1.3 lists `dir` among the MathML global attributes; §2.1.4 gives the mapping (D-5: the namespace's own specification) | — | current | core. The generator gives it today in `BrowserCompat` only, also for `auto`, which MathML's `dir` does not have, and with a `unicode-bidi: isolate` MathML Core does not give (B24; Δ7) | a core hint mapping of the MathML global contribution, `direction` only (F4-3b; k11) |
| every subject of `UA_CSS` at `fda881fb` except `tt` (B5; S-dir adds `dir`, `listing`, `plaintext` and `xmp` before F4-0, which are the rows above and not this one), and the attribute tests in its selectors (`input[type=…]`, `bdo[dir=…]`) | each element is defined in §4 (the 77 other subject tags, each found by `webref element html <tag>`; `tt` is not found); `type` is in `input`'s list and `dir` is global | — | current | core | their handlers' rule units (F4-1) |

`HtmlFeatureStatus` records the class and nothing else; "value-dependent" status (`img[border]`) is stated at the
granularity at which a unit exists. A status that has no unit needs no entry: the classification is of UA
defaults, not a conformance checker's table.

**What the re-derivation changed against rev 1.1.** No unit's layer changes. Three things are now stated that were
not: (1) `thead` / `tbody` / `tfoot[bgcolor]` are non-conforming without a §16.2 entry — rev 1.1's row said every
obsolete table attribute was named by §16.2, which was false for these three; (2) *non-conforming* is the default
class, so a unit added later with no evidence is compat without anyone consulting §16.2; (3) `input`'s `width` /
`height` in the Image Button state is a current feature with no mapping, which F4-3 adds.

### §1.4 Origin, specificity and order (scope item 3)

- **UA rules stay UA-origin style rules with selector specificity.** A unit is CSS text parsed as
  `Origin::UserAgent`; its declarations take `importance_layer` 0 (normal) or 3 (important), as today (B10).
- **Hints are author-level, specificity 0, and in their own origin** (rev 2; PM 1163 P4). HTML §15.2 calls them
  "author-level zero-specificity presentational hints"; CSS Cascade 5 §6.5 places them in the author presentational
  hint origin, an independent origin between the user origin and the author origin. In elidex's comparator that is
  one more step of the origin-and-importance key (`importance_layer`, B17): UA normal, **hint**, author normal,
  author important, UA important. That key has a second reader besides the sort: the comparator reverses the context
  order "if `self.importance_layer >= 2`" (`cascade/mod.rs:72`), a threshold that today means "important". With one
  more step below it, author normal would become 2. F4-3a moves every reader of the key together, and writes that
  test as "is important", not as a threshold (R2 Ax2 MIN-2). Because that key is compared before context, the hint
  loses to an author declaration from any context, which is the correction (B17's defect; Δ5). Against rules in the
  outermost context nothing changes: an author rule of any specificity still wins, and a UA rule still loses. Layers
  and a user origin are absent and stay absent; `revert`'s treatment of the hint origin stays
  `#11-css-wide-revert-keyword`'s. The **hint-origin part** of that slot's facet (list-counter memo rev 3.7
  (`f619a19b`) §7 F-3) moves to this program, since its premise, "no reader can tell today", is false (B17); the
  facet keeps `revert`'s origin rollback (§9.5).
- **Order.** D-9's key. Two rules that could match one element are, at `fda881fb`, always two rules with that
  element as subject in the core sheet, or one in the core sheet and one in the legacy sheet (B6, B7) — the first
  pair keeps its sheet order as declared order within the handler, the second keeps core-before-compat. The global
  contribution does not exist at `fda881fb`, and no equivalence is declared, so steps 1 and 2 of the key decide
  nothing yet. They are fixed now so that no lander chooses an order: F4-1b pins step 1 where it creates the
  global contribution (T-ORD3, on test units if the contribution is empty at its base; D-3), and LC-3 pins step 2
  with the first equivalence (T-ORD4).
- **What is tested** is §5.2's census (the computed result of every unit, in both modes, in a document tree and in
  a shadow tree, at three entries) and §6's order cells.

### §1.5 Reach into shadow trees (scope item 3)

D-8: the lookup is by element identity, and its tree inputs are the two UA-shadow-tree facts. Three
consequences, each a row of §5.2:

1. Core units reach shadow trees as they do today (B5) — no change.
2. Compat units reach shadow trees under the compat registry. Today they do not (B7): `<strike>` in a shadow tree has
   no `line-through` in `BrowserCompat`. Δ1 turns right the compat rules' shadow-tree cells that are still wrong at
   F4-2a's base (rev 5; the seam memo's §4.6). `center`, and the five members, inside a shadow tree are
   `IBP-ua-display`'s bounded repair, whose placement is that plan's decision; if it lands first, those cells are
   right before F4-2a and Δ1 keeps them right.
3. `:host` rules and rules scoped to a UA shadow tree are units of the host kind's UA shadow sheet (D-11). They
   are reached through the lookup's tree inputs (D-8): the lookup adds that kind's UA shadow sheet units for the
   elements inside the tree and for the host, and passes the host to the matcher so that `:host` compounds can
   match. They are UA-origin (E26 memo `:929`: "a UA-origin shadow sheet applied to a UA root") and belong to
   that shadow tree's context: for an
   element inside the UA shadow tree, its own kind's units and the UA shadow sheet's units compare in one context,
   by specificity and then order (own kind first) — so `:host summary { display: list-item }` beats `summary {
   display: block }` on specificity, as E26 D7's reading of HTML §15.5.5 needs. (§15.5.5 places the default-summary
   styles in "a link or style element" in the shadow tree, or in "a mechanism that is not an element"; that they are
   UA-origin is E26 D7's reading, not §15.5.5's text: rev 5.1, R4 Ax4 MIN-8.) No such unit exists at `fda881fb` (B14); the mechanism
   that applies a UA-origin shadow sheet is CV-details' (E26 D7, "built by CV-details"), and this memo fixes where
   the sheet is declared, that its candidates come through the same lookup, and what input makes them reachable.
   **Named risk for CV-details** (not decided here): a `:host`-*subject* UA rule against the host's own-kind rule
   on one property — CSS Cascade 5 §6.1's context step would let the outer one win; D7's set has no such rule (its
   `:host` compounds are ancestors, not subjects).

### §1.6 `details`' UA shadow sheet and F-17 (scope item 5)

- **Placement.** The UA shadow sheet is `details`' handler's, inside its `UaDefaults` (D-11). The E26 memo's §11
  placeholder "`<the UA shadow sheet's file>`" is, in this form, the module of `details`' handler.
- **Who lands it.** CV-details, as E26 D7 and Erratum 2 have it: the `:host summary` rule with its counter pair
  (`display: list-item`, `counter-increment: list-item 0`) and the second slot's positive pair. F-4 lands no UA
  shadow sheet (B14: there is no tree to style). If CV-details lands after F-4 it writes the sheet in this form;
  if before, F4-1 moves it (§7.4).
- **F-17 (`#11-disclosure-counter-styles`).** Its declarations — `list-style: disclosure-closed inside` and the
  `[open]` rules, both forms — are added to two units that then exist: the document form is a rule unit of the
  `summary` handler (`details > summary:first-of-type`, `details[open] > summary:first-of-type`), the shadow form
  is in `details`' UA shadow sheet. Both are *current* features, so both are core. F-17 adds no form and needs no
  seam change; it stays the only lander of those declarations (PM 1148).
- **E26's §11 D7 check** ("a test parses the core UA sheet and the UA shadow sheet and finds their
  `content-visibility` rules …") names two sheets that will be units of handlers; the check is re-derived on this
  form by whichever of CV-details and F4-1 lands second (§9.4).

### §1.7 The cascade's entry points

Every cascade entry of B13 reduces to one resolve entry that takes a registry. `resolve_styles` (the entry the WPT
harness, the benches and most tests use) passes the core registry. The shell passes the compat registry or the core
one (D-7) at its two readers of the policy (B12): `resolve_with_mode`, and the print path's `build_paged_pipeline`,
which hands it to `prepare_print_style` (`crates/css/elidex-style/src/page.rs:207`) where that takes a hint
generator today. `build_paged_pipeline` is called by tests only (B12). Each slice edits it as it edits every caller
of a changed signature, and the census's "print entry" is that function; neither makes it production code. That it
has no production caller is §9.8 PF-6's. The print entry's `preliminary_root` step (`walk.rs:252`) uses the same
lookup as the walk. There is no entry-specific hint logic left to diverge.

The entries do **not** all see the same element states (B18): only the shell pipeline runs the bulk writer that
derives `ElementState::DISABLED`, and no writer follows a later change of the `disabled` attribute. Neither is a
UA-default matter and F-4 changes neither; the census runs the creation-time writers itself at every entry, on a
static DOM, so that it measures UA defaults and not this (§5.2). Both gaps are
`#11-form-control-state-at-every-cascade-entry`'s (L3; PM 1167 item 5, PM 1168 Q4).

### §1.8 New types against existing APIs (R1 Ax1 MIN-1)

Every slice's plan carries its own Layering check (§5.3). This table is the umbrella's: for each new thing, what
exists already, and whether it is reused, moved or replaced. A row that says "one implementation" forbids a second
copy.

| New in this form | Existing API | Decision |
|---|---|---|
| `UaRule`'s text → parsed rules | the CSS parser as `ua_stylesheet` calls it (`crates/css/elidex-style/src/ua.rs:197`) | reused; no selector or declaration type moves into `elidex-plugin` (B3) |
| UA-origin matching | `matches_in_context(entity, dom, host)` (`crates/css/elidex-css/src/selector/mod.rs:49`) | reused, with two inputs it does not have for UA rules today: the equivalence table (D-6) and the UA shadow tree's host (D-8) |
| the registry | `create_html_element_registry` (`crates/core/elidex-plugin/src/handlers/html.rs:188`; re-exported at `src/lib.rs:81`), connected by `IBP-classify` | extended (global contributions, equivalences, overlays, the two builds' checks); no second registry (I12) |
| `HtmlFeatureStatus`, `layer_of`, a contribution's spec level | `HtmlSpecLevel` (`spec_level.rs:10`); the trait's `spec_level()` (`traits.rs:227`, unread, B4) | `HtmlSpecLevel` stays the layer type; the status is added beside it; the spec level is computed per contribution and read by the two builds; the unread trait method is deleted (D-5, D-14) |
| the compat gate | `presentational_compat` of `StyleCompatPolicy` (`spec_level.rs:228`) | kept; its two readers pick a registry (B12, D-7) |
| `HintSink` | the generator returns `Vec<elidex_css::Declaration>` (`crates/css/elidex-css/src/declaration.rs:50`), built from `elidex_plugin::CssValue` (`presentational.rs:15`) | the sink takes property name and `CssValue`, both nameable in `elidex-plugin`; the cascade builds the `Declaration`. F4-3b's mechanism |
| the dimension form | `push_dimension_attr` (`presentational.rs:196`) and `parse_dimension_value` (`:240`; HTML §2.3.4.4 *Percentages and lengths*), private in `elidex-dom-compat` | **moved to `elidex-plugin`** (F4-3p-dim), one implementation, called there by the generator until F4-3b and afterwards by core mappings and by compat mappings in `elidex-dom-compat` (which already depends on `elidex-plugin`). This is an algorithm crossing compat → core (§4.3's E0 §5 item 5 row) |
| the dimension (ignoring zero) form and the pixel length form | `push_nonzero_dimension_attr` (`:214`; HTML §2.3.4.5 *Nonzero percentages and lengths*) and `parse_attr_f32` (`:548`), private | **stay in `elidex-dom-compat`**: every caller is a §16.2 attribute's mapping (B21). The ignoring-zero form calls the moved dimension-value parser. If a *current* mapping ever needs one of them, it moves then (R2 Ax1 IMP-1) |
| the HTML integer rules a core mapping needs: non-negative integers (§2.3.4.2; the plain *aspect-ratio* form only, which `canvas` uses — the form "using dimension rules" parses dimension values, §2.3.4.4, with the parser of the row above; R3 Ax4 MIN-4) and signed integers (§2.3.4.1; LC-3's `start` / `value`) | **at `99032917`: `elidex_plugin::html_integer`** (#847; §0.3a Dr-1) — `parse_html_integer` (§2.3.4.1), `parse_html_nonnegative_integer` (§2.3.4.2), `parse_html_u32`; four of B21's five copies already call it. At the frame: five copies and no such module (B21) | **reused: one implementation of each rule, and it exists** (rewritten in rev 5.3; R5 Ax1 IMP-1, Ax5 IMP-1). It is in `elidex-plugin`, the crate rev 5.2 fixed for it, where a core mapping lives and below which no elidex crate sits (B3). **No slice of this program and no receiver lands a rule or re-points a copy of one**: LC-3's `start` / `value` mappings call `parse_html_integer`, and PF-4's plain *aspect-ratio* form calls `parse_html_nonnegative_integer` (rev 5.2 had each rule "land with its first core user", LC-3 and PF-4's lander, which #847 has done). **Fit, checked against the module's text**: `parse_html_integer` returns `None` exactly where §2.3.4.1 returns an error, and otherwise the integer as an `i128`, saturated only past that range; §2.3.4.2's rule is the same parse refused below zero, which is how the module derives it. So HTML §15.2's "doesn't generate an error" is `Some`, and the mapping gets the unclamped integer. The narrowing to the mapping's own type (the counter's integer for `start` / `value`; a ratio's terms for `aspect-ratio`) is the mapping's lander's to state; the clamp to `i32` in `parse_integer` (`numeric_reflect.rs:34`) is the `long` IDL getter's and no mapping calls it. **The one copy left** is `parse_attr_f32`, the pixel-length form's parser, which is not the rule (Dr-1): it stays in `elidex-dom-compat` with its form (the row above), and F4-3b's reading of the pixel-length mappings against HTML §15.2 names the difference and makes the form call `parse_html_nonnegative_integer`, as a mapping delta, or gives it slot text (§5.3). The readers in `vm/host` keep their marshalling reads of the delegating functions; the two inline getters are IDL reflection outside this program (Dr-1). A lander that adds a parser re-runs B21's recall grep at its base. No F4-3 PR lands an integer parser: the only parser the node moves is the dimension-value one |
| the keyword table of `ol`'s `type` (`1`, `a`, `A`, `i`, `I`) | `OL_TYPE_VALUES` (`crates/dom/elidex-dom-api/src/element/enumerated_reflect.rs:155`), in a crate above `elidex-plugin` (`elidex-dom-api` lists `elidex-plugin` and `elidex-style`) | **one table, in `elidex-plugin`**, landed by LC-5, the first core user (`ol[type]` is a core mapping, §1.3, and a core mapping cannot name an `elidex-dom-api` item); LC-5 re-points the reflection at it. The reason is the one that fixed the integer rules' crate (the row above); unlike them, this table has not moved (`enumerated_reflect.rs:176` at `99032917`), so LC-5 still lands it (rev 5.3). Rev 3 left it as an open "crate question" in §9.2 after that question was decided (R3 Ax1 MIN-5) |
| the cell's table (`ElementFact`) | `ancestor_table` (`table_mutation/mod.rs:621`, private) and the generator's walk (`presentational.rs:673`) | one query in `elidex-ecs` (§1.1); F4-3p-tbl re-points both, or its plan states how the two differ (row → table against cell → table) |
| auto directionality (`ElementFact`) | `collect_descendant_text` (`presentational.rs:457`) and `first_strong_direction` of `elidex-bidi` (`lib.rs:63`), which is two-valued. For step 1's type state there is **no component that holds it at this base** (rev 5.5.3): the nearest, `FormControlState.kind: FormControlKind` (`crates/dom/elidex-form-core/src/lib.rs:350`), derived by `FormControlKind::from_tag_and_type_attr` (`:232`) and `from_type_str` (`:253`) in the module's own crate (rev 5.1; R4 Ax1 MIN-1), maps `image` to `TextInput` (`#11-input-type-keyword-state-mapping`), and HTML's list of these elements has no Image Button. Nor does `kind` alone identify an auto-directionality form-associated element: `<button>` and `<input type=submit\|reset\|button>` map to the same `SubmitButton` / `ResetButton` / `Button` variants (`:238`–`:243` against `:258`–`:260`), so a module that read it would need `TagType` too; and where no writer attached `FormControlState`, `kind` is absent with `value` (B18) | one module in `elidex-form-core` (§1.1), on a three-valued first-strong function in `elidex-bidi` that follows HTML's sentence; the two-valued one is deleted with its re-export (B26). F4-3p-dir |
| the namespace half of the registry key (D-8; B30; §9.4 `IBP-classify` input line 5) | `elidex_ecs::Namespace` (`crates/core/elidex-ecs/src/components.rs:62`; `Html`, `Svg`, `MathMl`), in a crate that depends on `elidex-plugin` | **one type, not two** (rev 5.1; R4 Ax1 MIN-3): either the enum moves down into `elidex-plugin` and `elidex-ecs` re-exports it, or the key names it some other way `IBP-classify`'s plan states; a second namespace type in `elidex-plugin` with a conversion at the lookup is the outcome this row rules out. Which of the two is `IBP-classify`'s decision (its input line 5), not this memo's |
| an `input`'s type state, as an ECS query (k7 item 2; rev 5.5.2) | the seven mappings of IBP's Appendix B, `KNOWN_INPUT_TYPES` in `vm/host` among them; `FormControlKind::from_type_str`, which has no Image Button state | **`IBP-classify`'s first nested PR: one mapping in `elidex-plugin`, read through one query in `elidex-ecs`**, the lowest crate all its readers can call (the selector matcher in `elidex-css` sits below `elidex-dom-api`). `vm/host` keeps marshalling only. This program adds no mapping |
| the legacy colour parser | `presentational.rs:262`–`:420` (`:275`–`:394` at `99032917`) | stays in `elidex-dom-compat` (only compat mappings use it). The three slots rev 5.2 said it keeps are closed (#801, #840, #843; §0.3a Dr-4), so it moves with no open slot of its own (rev 5.3; R5 Ax5 MIN-5) |
| element states in rule selectors | `ElementState` and its writers (B18) | read by the matcher as today; no store is added |
| the forced-value step (`ForcedValue`; D-1; F4-1e) | `adjust_display` (`crates/css/elidex-style/src/resolve/mod.rs:182`, called from `build_style_for_subject` at `:171`), which rewrites computed `display` after the cascade for CSS Display 3 §2.7, §2.8 and Appendix B; its `UnusualHtml` input comes from `element_subject`'s tag list (`walk.rs:93`–`:124`, `audio` at `:107`). The lines are the same at `f648708f` and `99032917` (`walk.rs`: `:92`, `:106`) | **beside it and after it; neither reused, merged nor moved** (rev 5.3; R5 Ax1 MIN-1; D-1 gives the lens). The forced-value step is the last write of its property's computed value, so for `display` it runs after `adjust_display` and before the style is stored. `adjust_display` stays what it is, CSS's rule for every element; a forced value is handler data and is not written into it. `element_subject`'s tag list is a classification by element kind held off the seam, but it is not a UA default (it serves CSS Display Appendix B) and this program does not move it (§9.6 (33)) |
| the forced value's condition, *exposing a user interface* (`ElementFact`) | IBP F16's query in `elidex-ecs` (NEW there, `IBP-classify`'s; IBP `:1187`), over the element's `controls` attribute and F10 | **reused; no second exposing query.** The member of the closed set names that query and its inputs (I34); the cascade calls it by the path that fills a hint's fact. Neither `elidex-plugin` nor the `audio` handler tests `controls` or scripting itself |

---

## §2. Coupled invariants

The axes: **A** cascade position (origin / specificity / order), **B** status → layer, **C** engine mode and
entry, **D** tree (document / author shadow / UA shadow), **E** element identity (namespace, equivalence), **F** the
seam's other users (IBP-classify's facets, E26's template), **G** style-input dependency (invalidation), **H** the
window between slices, **J** element state (who writes it, at which entry). Rev 4 added an axis **K**, the seam with
IBP's lane under form B. **K has left this memo with the seam (rev 5; PM 1224)**: who derives the population, who
builds a repair and that no pin exists are the seam memo's invariants, cited by one row below. Each pair that
intersects, with what holds at the intersection:

| ID | Pair | Invariant at the intersection | Lands / checked |
|---|---|---|---|
| I1 | A × the split of selector lists (D-2) | For every element, the set of (matched selector, specificity, declarations) UA-origin candidates, and their relative order where two set one property at one specificity, equals the pre-move set. A spec list `a, b { … }` split into two units gives each of `a` and `b` the specificity of its own selector — the value the matcher took before (B10) | F4-1b; census + the order cells of §6 |
| I2 | A × B | A unit's layer never changes its cascade position: a compat UA rule is a UA-origin rule, a compat hint is in the hint origin. Core-before-compat is an order key *within* an origin only | F4-1b, F4-2a, F4-3b |
| I3 | A × D | A UA-origin candidate reaches an element the same way in every tree (D-8); a hint already does (B9). The only tree-dependent UA candidates are a UA shadow sheet's, scoped to that tree and selected by the lookup's two tree inputs (D-8, D-11) | F4-1b (core units, and `tt`'s compat unit), F4-2a (the legacy sheet's rules, Δ1); CV-details (the first UA shadow sheet) |
| I4 | B × C | Which units a resolution sees is decided by the registry it was given, and by nothing else: no `EngineMode` or `StyleCompatPolicy` read in `elidex-style` (`git grep -n -E 'EngineMode\|StyleCompatPolicy' -- crates/css/elidex-style` → 0 lines at `fda881fb` and at the end state; control `git grep -c 'EngineMode' -- crates/shell/elidex-shell/src/lib.rs` → 7) | every slice |
| I5 | C × entries (D-10) | Every entry of B13 gets every core unit. No argument of any entry can remove one | F4-1b (rules), F4-3b (hints) |
| I6 | C × the mutable mode (B12) | The registry is chosen per resolution. Two resolutions of one DOM under different modes give each mode's result with no state carried on entities from the first (D-15); `engine_mode_gates_presentational_hints` (`tests.rs:925`) stays the cell | F4-1b (the readers pass a registry), F4-2a, F4-3b |
| I7 | B × E (equivalence) | An element *x* with a §16.3.3 equivalence to *y* has, in every mode, every unit *y* has in that mode — overlays included (`dir[type]` follows `ul[type]`) — and, where the compat contribution is installed, its own compat §15 units as well. *x*'s status decides only the layer of *x*'s own units, less the §16.3.3 core set's (I30); it never removes a unit of *y*'s. The equivalence is one-way, and it changes UA-origin matching only: an author selector naming *y* does not match *x* (D-6). It holds only while no §15 rule names *x* without *y* (§4.5); such a rule stops its finder (D-6) | LC-3 (first user), which lands the table, the lookup step and the matcher input (§5.1) |
| I8 | D × E (namespace) | **Key**: every per-element entry and every global contribution is registered under a namespace, from the PR that creates it. **Reach**: an element outside the HTML namespace gets no HTML unit, in any tree, once the delta that owns that unit kind has landed — Δ3 for the rule units of the per-element entries and of the HTML global contribution, Δ7 for the `dir` mapping. Until then the one lookup site carries the namespace-blind reach of B11 for that kind, and no second site tests a namespace for UA defaults. (Rev 3's row said both "once Δ3 lands" and "from its creation" of one thing; they are the reach and the key. R3 Ax2 MIN-1.) Two things are not forbidden by this row: a rule HTML §15 writes for every namespace (§15.3.5's `*\|*`, D-8), and a contribution another namespace's own specification defines (MathML's `dir` mapping, D-8), which is created in the PR that makes HTML's `dir` mapping HTML-only (k11) | F4-1b (the keys; HTML's global contribution); F4-1c or the slot named in Δ3 (the rule units' reach); F4-3b (the `dir` mapping's reach and MathML's contribution, Δ7) |
| I9 | B × D × `tt` | `tt` moves to the compat layer in the slice in which its compat unit reaches shadow trees, and not before (#408's regression: a compat `tt` that did not reach shadow trees); and in no window is `tt` without a home or with a false status | F4-1b (constraint k1) |
| I10 | A × G | A hint mapping reads exactly its declared dependencies: its key attributes, and its declared facts with the related-element inputs each fact names (§1.1). This holds by structure: the function's input contains nothing else (D-4). An attribute that is no mapping's key, no fact's input — a hint's fact or, from F4-1e, a forced value's condition (I34) — and no selector's test is not a UA-default style input of the element (rev 5.3; R5 Ax2 MIN-1) | F4-3b; F4-1e (the condition's inputs) |
| I11 | G × overlays | The dependency set of an element is the union, over the global contribution's, its handler's, its equivalence target's and its installed overlays' mappings, of their keys **and their facts' related-element inputs**: the `table`'s `cellpadding` for a cell; and for `dir=auto` every input §1.1's row names — descendant text, child lists and the skip list's element kinds and `dir` states; a form control's value and type state; a `slot`'s assigned nodes; the `dir` states of the host chain (R3 Ax2 MIN-4: rev 3 named descendant text only). Installing the compat contribution adds dependencies and removes none. From F4-1e the union also holds the inputs of the condition of each forced value in the element's entry (I34) | F4-3b (T-FACT has one cell per input); F4-1e |
| I12 | F × D-1 | One trait, three programs: this program's `UaDefaults`, IBP-classify's element-kind classifications (F4's identity part, F7), E26's template. Each adds to the one seam; none adds a second registry or a second lookup. (Where `IBP-classify` declares a classification, on the trait or on the closed set of built-ins behind it, is its plan-memo's; rev 5.5.2.) `IBP-classify`'s first nested PR connects the registry, with the one lookup production code reaches, and F4-1 extends it (k7: OQ-3 ruled B by PM 1162, amended to B′ by PM 1862, rev 5.5; §7). No reader gets a lookup of its own: not the first reader in that PR, and not the cascade in F4-1b (k7 item 4). **With I19**: a query that takes no registry still resolves its element through this same lookup, on the core value; a second, static route to the built-ins is the second lookup this row forbids (rev 5.5.2). The UA shadow sheet's units come through the same lookup, by its two tree inputs (D-8) | §7; F4-1b |
| I13 | F × D-11 | A UA shadow sheet's rules are declared by the host kind and by no sheet file; the E26 "no non-UA writer" check and the LC-2k `list-item` search (§9.2) read the handler modules | CV-details / F4-1, whichever is second |
| I14 | H × D-14 | Between F4-1 and F4-3 old and new forms coexist **by source, never by element**: a given source (core sheet, legacy sheet, hint generator) is wholly in one form in every window. The generator calling a query or a conversion that an F4-3 prerequisite moved is still one source in one form: its arms are its arms until F4-3b (§5.1). What another program may add to an old form in the window is bounded by checks of the census, not by a promise (R1 Ax3 MIN-1): a rule added to the core sheet gets a census witness that matches it (I28), and every feature its selector names must be in the pinned set of *current* features (D-16); a rule added to the legacy sheet fails the pinned rule set (D-16); an arm added to the generator is found by the probe ratchet; and a UA-origin source that is none of the three is found by the source census (§5.2). **A PR outside this program that turns a census-recorded shadow-tree cell right under `IBP-ua-display`'s placement decision updates the recorded value in the same PR; that change is not a delta of this program** (rev 5; the seam memo's §4.6 (iii)) | §5 |
| I15 | H × the census | Every census cell that is right in the window before a slice is right after it; a census cell that changes outside the delta set (D-12: Δ1 – Δ7, Δ9, Δ10, the conditional delta, and the mapping deltas the F4-3 plans name) fails the slice | every slice |
| I16 | A × pseudo-elements | A UA rule whose selector has a pseudo-element is a unit of its originating element's handler and reaches `generate_pseudo_entity` through the same lookup. None exists at `fda881fb` (B6), so F-4 builds no route for one (rev 2 built it in F4-1b, with no user; R2 Ax3 MIN-6). The lander of the first such rule (a `::marker` rule, or `q`'s `::before`) adds the route through the lookup, and no second list | the first such rule's lander |
| I17 | B × the dead facets | The facets B15 lists have no reader. F4-1a deletes them (OQ-1 ruled (a), PM 1162), so the connected trait has no dead half. Each concern keeps its present home (§8.0's table), and the Plugin-first defects among those homes are the PM's slots (§9.8) | F4-1a |
| I18 | F × C (classification × mode) | An element kind's classification (`IBP-classify`'s facets) does not vary with the engine mode. The compat install adds UA-default units only: it adds no classification facet to a kind the core registry holds, and a classification query never reads what the install added. So `tt`, `center` or `font` classifies the same under both registries (R1 Ax3 IMP-5) | an input line to the plan of `IBP-classify`'s first nested PR (§9.4; k7; rev 5.5), binding each later nested PR that adds a classification facet as well; T-CLS, in each slice that lands a compat handler, and in each PR that lands a classification facet after one (rev 5.5.2). **With I19**: while the queries read only the core value, the answer of a query holds by structure, and T-CLS checks the entries themselves, that the install left their classification alone (rev 5.5.3); if the queries took a registry, the compat one could reach them and only T-CLS would hold this row |
| I19 | D-15 × `IBP-classify`'s queries | `IBP-classify`'s queries live in `elidex-ecs` and take no registry, while the registry is a per-resolution resource (D-15). The two agree only for the static core built-ins, which `elidex-ecs` can reach in `elidex-plugin`. A handler registered at run time is then invisible to a registry-less query. The choices (restated in rev 5.5.2 with PM 1887's reading of `IBP-classify`'s plan-memo): the queries take a registry, which a reader with no resolution, such as focus, has no rule for choosing; the registry is stored in `EcsDom`, which D-15 rules out; the queries read the core value, the population of run-time handlers that declare a classification being zero at that node; or an extension element's classification becomes World data the same queries read, not built while that population is zero. None of them is a permanent limit on extensions: design doc 07 §7.1 and §7.7 let an element leave core and live on as a dynamic one, and the receiver of its classification is `#11-runtime-handler-element-classification`. The choice is `IBP-classify`'s decision, **taken by its first nested PR** (k7 item 4; PM 1862, rev 5.5): that PR's plan shapes the registry first, and this memo routes the question to it as an input line. PM 1162 ruled the order and PM 1862 which nested PR decides the question; neither ruled the question itself (R2 Ax3's side note). F-4 requires only that the UA-default lookup and the classification read one registry content for the built-ins | an input line to the plan of `IBP-classify`'s first nested PR (§9.4; k7); F4-1b re-checks at its base |
| I20 | A × D (origin × encapsulation context) | A hint is compared with an author declaration by origin, before context: an author declaration wins from any context (the outer scope, `:host`, `::slotted()`, the style attribute). A hint is compared with a UA declaration by origin too, and wins. Context orders only declarations of one origin (CSS Cascade 5 §6.1, §6.5; D-9) | F4-3a (T-HINT4, T-HINT5) |
| I21 | B × the declaring crate | A unit's layer has one source, its status. The crate that declares a unit is checked against the contribution's spec level when the core registry is built and when the compat contribution is installed; a mismatch builds no registry (D-5). A deprecation record is accepted only on a `Legacy` contribution | F4-1b (core build and install); F4-1d (the record); T-REJ |
| I22 | J × C (state × entry) | A rule unit whose selector tests an element state is census-tested on an element that meets the **precondition of that state's production writer**, with the writer run at every entry, on a static DOM. A state no production writer can leave set is recorded **unreachable**, with a forced-state cell taken where no writer runs (§5.2). No census cell records "does not apply" for a reason that is not a UA default's, and none claims a state a later mutation should have changed (B18) | F4-0 |
| I23 | D-11 × D-2 | A UA shadow sheet's unit is owned by its host kind's template, not by its subject. It is a candidate only inside that kind's UA shadow tree and for its host, and never through an element's own entry. The subject test of D-2 is run on `rules` units only | CV-details (the first such unit); F4-1b's T-REJ states the boundary |
| I24 | the seam with IBP's lane | **Stated in the seam memo, cited here by reference (rev 5; PM 1224).** Its IS3 (a member that has a rule at S-1's base is skipped), IS4 (no pin on a member's document-tree cell), IS5 and IS7, and **IS8**, which binds this program: a shadow-tree cell `IBP-ua-display`'s repair made right stays right across F4-1b and F4-2a, in whichever form the repair was built. Rev 4.1's I24 (one builder, F4-2b) and I25 (pins and their flip) are withdrawn with form B; the number I25 is not reused | the seam memo's §2; F4-1b and F4-2a (IS8) |
| I26 | H × D-3 (the window × the global contribution) | A core rule with no element subject has one home in every order of `IBP-ua-display` and F4-1b: text in `UA_CSS` until F4-1b, which moves it into the HTML global contribution it creates; a unit of that contribution after | F4-1b |
| I27 | H × D-16 (the window × the freeze) | A core rule `IBP-ua-display` adds to `UA_CSS` before F4-1b names only pinned *current* features and has a matching census witness, whatever combinator, at-rule or `i` flag it uses (I28). A compat rule it writes in the window takes the form the seam memo's §4.3 gives for its base, and the placement of a compat element's rule for a shadow tree is its own decision, which D-16's second exception admits (rev 5; rev 4.1 had "it writes no compat rule, in any form, before F4-2b") | F4-0 (the pins); the seam memo's §4.3, §4.6 |
| I28 | A × D × the census | **Every census witness matches its own rule.** The element the census derives for a rule satisfies the subject compound, the precondition of each state's writer, the **tree position** its combinators or its UA shadow scope require (ancestors, siblings, a host of the right kind) and its at-rule's condition; the census asserts the match, and a rule for which it can build no matching witness fails the census. It never records a non-match for a rule's own witness (R3 Ax2 IMP-4). **A UA shadow tree is built only by its production writer** (CV-details' instantiation), on a host created by a production path; where no such writer exists, as at `fda881fb`, a UA shadow sheet rule fails the census (rev 5.1; R4 Ax2 IMP-1) | F4-0; the UA-shadow case's positive cell with the first UA shadow sheet (CV-details, or F4-1b) |
| I29 | A × E (the `dir` mapping × `unicode-bidi` UA rules) | The `dir` mapping, in any namespace's contribution, sets no `unicode-bidi` that beats a UA rule's on the same element: `<bdo dir>` keeps the value of `bdo`'s rule in every mode, and an element with no UA rule of its own keeps `isolate` (Δ10, k14) | F4-3b (c13b, c13i) |
| I30 | B × E × H (status × the §16.3.3 sentences × the window) | **The `display` of each of `dir`, `listing`, `plaintext` and `xmp` is `block` in every engine mode and every tree at every base from S-dir's landing, and has one stated source at each**: the token in `UA_CSS` until F4-1b; a core unit of the §16.3.3 core set from F4-1b (D-5), which F4-1b does not move to compat; and, from the element's equivalence, *y*'s unit (LC-3 for `dir`, PF-7's receiver for the three). No slice turns one of these cells from right to wrong, and none is pinned by any PR. This is the S-dir memo's IS13 and ISD-4, held here for this program's slices | S-dir (its T-SD-a, T-SD-b), which pass unchanged through F4-1b and F4-2a; F4-0 (c25's record); F4-1b (the set, T-REJ); LC-3 and PF-7's receiver (the hand-overs, §9.2, §9.8) |
| I31 | B × the two builds (the set's two sides) | The §16.3.3 core set is closed and is read by the two checks only: the core build admits a unit of non-conforming status only if it is a row of the set, and the compat install rejects a unit that declares a row's property for a row's subject. So neither a fifth subject nor a compat `display` for one of the four can be registered (the compat side is the seam memo's IS6 and RD-8). `layer_of` is unchanged and total | F4-1b (T-REJ's set cells; the test that pins the rows); F4-2a (the four absence assertions, kept as a check on the compat registry) |
| I32 | G × J (a fact's input × the entries that write it) | A fact whose input is a state some entries do not write — a form control's value, in `FormControlState` (its type state is not there at this base: §1.8, rev 5.5.3), which only the shell pipeline's writers attach (B18 (4)) — is resolved at every entry from what that entry has, and at an entry with no writer the fact reads no value (step 1 does not apply), never a stale or a default one. Its cell at such an entry names `#11-form-control-state-at-every-cascade-entry` as the receiver; it is not recorded as right (rev 5.1; R4 Ax3 MIN-1: rev 4.1 handled the case in §5.3 only, and I22 covers rule selectors only) | F4-3p-dir (the module's cells); F4-3b (the mapping's, at `resolve_styles` and the print entry) |
| I33 | A × D-1's forced value | A forced value is its property's **computed value** (CSS Cascade 5 §4.4), whatever the cascade gave — every origin, an important author declaration included, a hint, an inherited value — while its declared condition holds, and changes nothing while it does not. It is written after every computed-value transformation of that property (for `display`, after `adjust_display`) and before the style is stored, so every reader of the computed value — a child's inheritance, a property derived from it, layout — reads the forced one (rev 5.3; R5 Ax4 MIN-2). It has one home in every order of `IBP-ua-display` and F4-1e: before F4-1e, the form `IBP-ua-display`'s plan picks, which F4-1e moves; after it, a forced value on its element's handler. It is not a cascade candidate, so I1's equality and D-9's order do not apply to it (rev 5.1; R4 Ax2 IMP-3) | F4-1e (T-FORCE; the pinned population) |
| I34 | G × D-1's forced value (the condition's inputs are style inputs) | The inputs of a forced value's condition are in the dependency set of the element whose entry holds it (I11), as data the member of the closed set names. For `audio`'s: the element's `controls` attribute, and whether scripting is disabled for the element (IBP F10 — the settings document's F9 stamp read through F10r, the worker marker, and the node clause). A change of one of them changes the element's computed value at the next resolution, in both directions. Rev 5.2's I10 read `controls` as "not a UA-default style input", so an invalidation system built on the declared sets would have left `<audio>` at `none` after `setAttribute('controls', '')`. Everything is re-resolved today, so no cell is wrong at this base; the row is what keeps that true (rev 5.3; R5 Ax2 MIN-1, Ax3 IMP-1) | F4-1e (T-FORCE's dynamic cell; T-DEP reads forced values too), or `IBP-ua-display`'s PR, if it lands after F4-1e (the `audio` member's inputs and T-FORCE's dynamic `controls` cell; §9.4 line 7; rev 5.4, F5-N1) |
| I35 | J × D-1's forced value (a condition input × the entries that write it) | I22's and I32's rule, for a condition's inputs. A cell for a value of the condition is taken through the **production writer of the input that gives it**, at each entry, and a value no production path can give at an entry is recorded **unreachable** there, with the command that shows it and a receiver; it is never recorded as right, and never produced by a test that sets the fact directly. The case at this base: F9's stamp is written only by the Window document-root creation entries, "the parse entries and pipeline builders" (IBP `:1179`), and a missing stamp reads through F10r as fully sandboxed (IBP `:1180`–`:1181`), so on a DOM built without one scripting is disabled, *exposing* holds, and the *not exposing* value — the one that forces — cannot be reached. Whether `resolve_styles` on a hand-built tree and the print entry are such entries is measured by F4-1e's census, not assumed here (rev 5.3; R5 Ax2 IMP-2, Ax3 IMP-1). The receiver of the census of entries with no F9 stamp (Window document roots created without one) is `#11-sandbox-flag-set-sources`, as a facet of that slot, not a new slot (rev 5.4; PM 1416 item 3) | F4-1e (its census cells, per entry; §5.3), or `IBP-ua-display`'s PR, if it lands after F4-1e (§9.4 line 7; rev 5.4, F5-N1) |

**Axis K's pairs** (rev 4's paragraph "K against the other axes") are withdrawn with the axis. What it said that still
holds is carried without K: a member's unit is an ordinary compat rule unit (I2); the equivalences are no part of the
seam (PF-7); I12, I18 and I19 are `IBP-classify`'s side of the trait; I26 and I27 are rows of H. What it said of
`center` inside a shadow tree ("repaired by Δ1 and by nothing of IBP's") is withdrawn: that cell is `IBP-ua-display`'s
bounded repair (the seam memo's §4.6).

---

## §3. Spec coverage map

Seeded with `.claude/tools/webref coverage-map html 2.1.8 html 15.1 html 15.2 html 15.3.3 html 15.3.4 html 15.3.5
html 15.3.7 html 15.3.8 html 15.3.10 html 15.4.3 html 15.5.5 html 16.1 html 16.2 html 16.3.3 html 3.2.6
css-cascade-5 6.1 css-cascade-5 6.2 css-cascade-5 6.5 selectors-4 15 css-shadow-1 3.2.2 css-shadow-1 3.2.3`, and in
rev 2 `html 3.2.6.4 html 4.8.3 html 15.5.9 css-shadow-1 3.2.1 css-shadow-1 3.2.4`, in rev 3 `html 15.3.9
mathml-core 2.1.4`, in rev 4 `html 15.3.1 html 15.5.13`, in rev 5.1 `mathml-core 2.1.3 html 15.4.1` (R4 Ax4
MIN-5; R4 Ax2 IMP-3), and in rev 5.3 `css-cascade-5 4.4 html 2.3.4.4` (R5 Ax4 MIN-2, MIN-3). The Touch column names
the slice; the sites are §1's.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.1.8 Conformance classes | "may be designated … as supporting the suggested default rendering"; "must, while so designated, implement the rules the Rendering section defines" | the designation reading | none — input (DR-4, PM 1152; §0.2) | ✓ (ruled) | no |
| WHATWG HTML §15.1 Introduction | "expected to render an element so that it conveys … the meaning"; *being rendered* | — | none — frame for §15's "expected" | ✗ | no |
| WHATWG HTML §15.2 The CSS user agent style sheet and presentational hints | UA-level rules vs "author-level zero-specificity presentational hints" | rule / hint — the two unit kinds (D-1) | the registry's rule units → UA origin (F4-1b); hint mappings → the hint origin (F4-3a, F4-3b) | ✓ | yes (hints) |
| WHATWG HTML §15.2 The CSS user agent style sheet and presentational hints | the five named mapping forms (pixel length; dimension; dimension ignoring zero; aspect-ratio; aspect-ratio using dimension rules) | one implementation per form (D-4) | of the three existing forms, the dimension form moves to `elidex-plugin` (F4-3p-dim) and the pixel-length and ignoring-zero forms stay in `elidex-dom-compat`, where F4-3b makes them callees of compat mappings (§1.8; rev 3's row still said all three move, R3 Ax1 MIN-1); the two aspect-ratio forms have no implementation and land with the `aspect-ratio` property (§9.8 PF-4) | ✗ (three of five; the other two have a named receiver) | yes |
| WHATWG HTML §15.3.1 Hidden elements | `area, base, basefont, datalist, head, link, meta, noembed, noframes, param, rp, script, style, template, title { display: none }`; `[hidden]:not([hidden=until-found i]):not(embed)`; `@media (scripting) { noscript { display: none !important } }` | per subject (D-2): `basefont`, `noembed`, `noframes`, `param` are non-conforming, so compat; a rule with no element subject is the global contribution's (D-3); a rule inside `@media` is a unit with its wrapper (D-2) | the four compat subjects' rules are landed by **S-1**, in the legacy sheet, before F4-0 (the seam memo's §5.1), and moved as units by F4-2a. The section's other missing rules are `IBP-ua-display`'s, core; F4-1b moves the ones `UA_CSS` holds at its base | ✗ (the compat subjects only) | no |
| WHATWG HTML §15.3.3 Flow content | the block rules; the hints: `pre[wrap]`, `center`'s centering, `div[align]` | per subject (D-2): conforming subjects core, `center` compat, its centering a hint (§1.3); `listing` / `plaintext` / `xmp` have no rule at `fda881fb`; their `display: block` is a **core** rule from S-dir, on HTML §16.3.3's "must" (PM 1330), their other own units are compat, and `pre`'s reach them by the equivalence (D-6, F-12) | rule units moved (F4-1b, F4-2a); the `display: block` rules of `listing`, `plaintext`, `xmp` are S-dir's core rules, which F4-1b moves and holds core by the §16.3.3 core set (D-5; the S-dir memo's RD-7); `div[align]` moved and `center`'s centering made a hint (F4-3b; Δ9) | ✗ (only the rules and hints `UA_CSS`, `LEGACY_UA_CSS` and the generator hold; the section's other rules are `IBP-ua-display`'s, and the hints with no mapping are §9.8 PF-5's) | yes (`align`) |
| WHATWG HTML §15.3.4 Phrasing content | the phrasing rules; `font` hints | per subject: `tt`, `strike`, `big` compat (§4.2); `font` mappings compat; `acronym[title]` has no rule at this base | rule units moved (F4-1b, F4-2a); `font` mappings moved (F4-3b) | ✗ (as above) | yes (`font`) |
| WHATWG HTML §15.3.5 Bidirectional text | `[dir]` rules; `bdi`, `bdo`; the `unicode-bidi: isolate` list (unconditional) and the ISO-8859-8 `bidi-override` list, both naming `dir`, `listing`, `plaintext`, `xmp` and `ul`, `pre`; the ISO-8859-8 list's `*\|*` | the `dir` attribute is generated as a compat hint today (B8); `*\|*` matches every namespace (D-8) | `bdi` / `bdo` units moved (F4-1b); the `dir`-attribute mapping moved to core, still as a hint (F4-3b; OQ-2 ruled (i')), without overriding `bdo`'s `unicode-bidi` (Δ10, k14; `bdo, bdo[dir] { unicode-bidi: isolate-override }`); the `isolate` list has no rule at this base and F-4 lands none: its receiver is `#11-dir-attribute-ua-rule-in-core` (ledger `:1966`, widened by PM 1357), and the four's names in it are core (D-6 (a); PM 1360); the ISO-8859-8 block has no unit and F-4 lands none: its receiver is `#11-html-iso-8859-8-bidi-override-compat` (ledger `:2042`), compat | ✗ | yes (`dir`) |
| WHATWG HTML §15.3.7 Lists | the list rules and hints; nine rules name `dir` (seven, and two in the quirks-mode block; §4.5) | the list-counter program's (D-6, D-7 of its memo); `dir`'s own rules are compat units, except its `display: block`, which is a core rule from S-dir (D-6 (a); PM 1292), and `ul`'s reach it (D-6 here) | none by F-4 beyond moving `ul, ol` margins / padding, `li`, `ol` (F4-1b) with `dir`'s `display: block`, S-dir's core rule, which F4-1b holds core by the §16.3.3 core set (D-5; the S-dir memo's RD-7); LC-3 / LC-5 write the rest in this form | ✗ | yes (LC's) |
| WHATWG HTML §15.3.8 Tables | table rules; `bgcolor`, `align`, `border`, `cellpadding`, `cellspacing`, `width`, `height`, `valign`, `background` hints; the `align` hints of `p` and `h1` – `h6`, and `caption[align=bottom i] { caption-side: bottom }`, which this section's hint sheet holds (R2 Ax4 MIN-7) | each hint's status by D-5 (§1.3): all non-conforming, `thead` / `tbody` / `tfoot[bgcolor]` without a §16.2 entry | rule units moved (F4-1b); mappings moved as overlays (F4-3b); `cellpadding` through the cell's-table fact (§1.1). The generator maps `caption[align]` to `text-align` (`presentational.rs:147`, in the `push_align_attr` arm), where the spec maps only `align=bottom`, to `caption-side`: a defect F4-3b's reading names (§5.3) | ✗ (the units that exist; the section's hints with no mapping are §9.8 PF-5's) | yes |
| WHATWG HTML §15.3.9 Margin collapsing quirks | the "elements with default margins" set (it has `dir`, `listing`, `plaintext`, `xmp` and `ul`, `pre`); four quirks-mode rules | quirks mode only | none — elidex has no quirks mode (IBP §0.4's ground); read for §4.5 | ✗ | no |
| WHATWG HTML §15.3.10 Form controls | form-control rules | per subject | rule units moved (F4-1b) | ✗ (defects of the moved rules are `#11-form-control-ua-rendering-fidelity`'s, moved verbatim) | no |
| WHATWG HTML §15.4.3 Attributes for embedded content and images | `width` / `height` map to the dimension properties on `embed`, `iframe`, `object`, `video`, `input` (Image Button, "that either represents an image or that the user expects will eventually represent an image") and, from its dimension attribute source, `img`; to `aspect-ratio` on `canvas`, and (using dimension rules) on `img`, `video`, `input` (Image Button); `img[border]`; `align` on `embed`, `iframe`, `img`, `input` (Image Button), `object`; `hspace` / `vspace` on `embed`, `img`, `object`, `input` (Image Button) | the dimension family core (OQ-2 ruled (i'); PM 1163 P1); `canvas` → `aspect-ratio` only; `border` > 0 non-conforming; `align` / `hspace` / `vspace` non-conforming (§16.2 names each) | the dimension mappings moved to core, `input`'s added, `canvas`'s dimension hint removed (F4-3b; Δ4, Δ6); the aspect-ratio mappings by §9.8 PF-4's lander; `align` / `hspace` / `vspace` have no mapping (§9.8 PF-5) | ✗ | yes |
| WHATWG HTML §15.5.5 The details and summary elements | document form and shadow form of the `summary` rule | two homes (D-11) | none by F-4; CV-details, the document form's lander and F-17 write in this form (§1.6) | ✗ | no |
| WHATWG HTML §16.1 Obsolete but conforming features | "Authors should not specify a border attribute on an img element. If the attribute is present, its value must be the string "0"" | status *obsolete but conforming* → compat (PM 1158) | `HtmlFeatureStatus` (NEW) and its layer function (F4-1b) | ✓ (§16.1 has no feature with a mapping unit: `border` on `img` is conforming only as "0", and that value has no mapping, §1.3. So the class is reachable and has no unit at this base; rev 3 called it "the one §16.1 feature with a §15 mapping", R3 Ax4 MIN-5) | yes |
| WHATWG HTML §16.2 Non-conforming features | the obsolete elements and attributes, by name | supporting evidence for status *non-conforming*; not the criterion (D-5, PM 1163 P5) | each unit's status (F4-1b – F4-3b) | ✗ (the features that have a UA default at this base; §1.3) | yes |
| WHATWG HTML §16.3.3 Other elements, attributes and APIs | "must treat *x* elements in a manner equivalent to *y* elements … for purposes of rendering" — `acronym`/`abbr`, `dir`/`ul`, `listing`/`pre`, `plaintext`/`pre`, `xmp`/`pre` | five equivalences | the registry's equivalence table and the UA-origin matcher's input (D-6); none declared by F-4. Until an element's equivalence is declared, the `display` rule §15 gives it is a core rule on the same "must": S-dir's, then a unit of the §16.3.3 core set (D-5; `acronym` has no such rule). The sentence's "in terms of semantics" half is not this program's: `#11-a11y-default-role-on-handler` (ledger `:1990`; PM 1353) | ✓ (five sentences; `webref body html other-elements,-attributes-and-apis`) | no |
| WHATWG HTML §3.2.6 Global attributes | attributes every HTML element may have | the global contribution (D-3); positive evidence for *current* (D-5) | the registry's HTML global `UaDefaults`, created in F4-1b with its reader and a pinned population (D-3); the `dir` mapping is its first hint member (F4-3b) | ✗ | yes |
| CSS CASCADE 5 §6.1 Cascade Sorting Order | origin and importance; context; specificity; order of appearance | UA normal / UA important; the hint origin; outer vs inner context | the comparator's origin step gains the hint origin (`cascade/mod.rs:93`; F4-3a); the order key of D-9 | ✓ (the steps elidex implements; layers and the user origin are absent and stay absent) | no |
| CSS CASCADE 5 §6.2 Cascading Origins | the user-agent origin | — | rule units enter as `Origin::UserAgent` | ✓ | no |
| CSS CASCADE 5 §6.5 Precedence of Non-CSS Presentational Hints | "a special-purpose author presentational hint origin between the regular user origin and the author origin"; "treated as an independent origin"; part of the author origin for `revert` | HTML defines author-level, zero specificity (§15.2) | hints leave author origin for their own (`cascade/mod.rs:231`; F4-3a; Δ5) | ✗ (the `revert` clause is `#11-css-wide-revert-keyword`'s) | yes |
| CSS Selectors L4 §15 Calculating a selector’s specificity | specificity of a selector; of a selector list's matching member | per selector | D-2's split; I1 | ✓ | no |
| CSS SHADOW 1 §3.2.2 Selecting Shadow Hosts from within a Shadow Tree | the host in shadow-tree context | a UA shadow sheet's `:host` compounds | none by F-4 (CV-details, E26 D7); D-11 fixes the declaring handler | ✗ | no |
| CSS SHADOW 1 §3.2.3 Selecting Into the Light: the :host, :host(), and :host-context() pseudo-classes | `:host`, `:host()` | a UA shadow sheet's `:host` compounds; an author `:host` rule against a hint on the host (I20) | none by F-4 for UA shadow sheets (CV-details); T-HINT4 (F4-3a) | ✗ | no |
| CSS SHADOW 1 §3.2.1 Matching Selectors Against Shadow Trees | a selector's tree context is the tree it is matched against; "Declarations inherit the tree context of the selector that was matched to apply them" | a UA rule is in no shadow tree's own sheets (D-8's reading) | the lookup, in every tree (F4-1b, F4-2a) | ✗ | no |
| CSS SHADOW 1 §3.2.4 Selecting Slot-Assigned Content: the ::slotted() pseudo-element | `::slotted()` | an author `::slotted()` rule against a hint on the slotted element (I20) | T-HINT5 (F4-3a) | ✗ | no |
| WHATWG HTML §3.2.6.4 The dir attribute | the directionality; *auto directionality*; *contained text auto directionality*; *text node directionality*; "it cannot be present on elements from other namespaces" | `dir=auto`; the namespace sentence (Δ7) | the auto-directionality fact, one module in `elidex-form-core` (F4-3p-dir; §1.1); the mapping that reads it (F4-3b) | ✗ (the moved walk is not the algorithm; its differences are named in F4-3p-dir's plan, §1.1) | yes |
| MathML Core §2.1.3 Global Attributes | "The following attributes are common to and may be specified on all MathML elements" — `dir` among them | positive evidence for *current* of MathML's `dir` (D-5; §1.3's MathML row) | none — input to D-5's status of the MathML contribution's `dir` mapping (F4-3b) | ✓ (the one list) | no |
| WHATWG HTML §15.4.1 Embedded content | "When an audio element is not exposing a user interface, the user agent is expected to force its 'display' property to compute to 'none', irrespective of CSS rules." | exposing / not exposing (IBP F16; defined by HTML §4.8.11.13 User interface, cited without a row below) | the forced-value kind (D-1), created by F4-1e with its step; the `audio` force itself is `IBP-ua-display`'s (IBP F15, `:1186`) | ✗ (one sentence of the section; the rest is IBP's) | no |
| CSS CASCADE 5 §4.4 Computed Values | "The computed value is the result of resolving the specified value as defined in the “Computed Value” line of the property definition table" (normative); "the value that is transferred from parent to child during inheritance" (§4.4 Note, non-normative; rev 5.4, F5-N6) | the stage HTML §15.4.1's "compute to" names; not §4.2's cascaded value | the forced-value step writes the computed value, after `adjust_display` (`resolve/mod.rs:171`; F4-1e; D-1, I33) | ✗ (the one stage a forced value is written at) | no |
| WHATWG HTML §2.3.4.4 Percentages and lengths | the *rules for parsing dimension values* | a length, a percentage, or an error | `parse_dimension_value`, moved to `elidex-plugin` with the dimension form (F4-3p-dim; §1.8). The move changes no accepted set (§3.1); the function's differences from the rules are read with the mappings that call it, in F4-3b (§5.3) | ✗ (moved as it is) | yes |
| MathML Core §2.1.4 Attributes common to HTML and MathML elements | "The dir attribute … the user agent is expected to treat the attribute as a presentational hint setting the element's direction property" | `ltr` / `rtl` (no `auto`) | the MathML global contribution's `dir` mapping, `direction` only (F4-3b; D-8, Δ7, k11) | ✓ (the one sentence) | yes |
| WHATWG HTML §15.5.13 The marquee element | `marquee { display: inline-block; … }` | `marquee` is non-conforming (§16.2), so compat | the `display` rule is landed by **S-1**, before F4-0, and moved as a unit by F4-2a; its rule declarations beyond `display` and its hints are §9.8 PF-5's, and its animation `#11-marquee-animated-rendering`'s | ✗ (`display` only) | no |
| WHATWG HTML §4.8.3 The img element | "An img element has a dimension attribute source, initially set to the element itself" | the `img` itself, or the source chosen for it | the dimension-attribute-source fact (the query: F4-3p-src; the mapping that reads it: F4-3b; §1.1, SQ-6) | ✗ | yes |
| WHATWG HTML §15.5.9 The input element as a color well | the hint is on "a single block-level block container child box" | not an element hint mapping (D-4) | none — F-4 has no unit for it | ✗ | no |

**Breadth**: K = 5 specs, M = 35 rows (33 at rev 5.1 and rev 5.2, 31 before) — a multi-PR program by rule (preflight's verdict for an umbrella of this
breadth is to split, which this memo does); each slice's plan carries its own map. Preflight verifies the HTML and
Selectors rows; its label table has no entry for the two CSS labels `webref coverage-map` emits ("CSS CASCADE 5",
"CSS SHADOW 1") or for MathML Core, so those ten rows (nine at rev 5.1, eight before) were verified by hand: `webref heading css-cascade-5 6` →
§6.1 Cascade Sorting Order, §6.2 Cascading Origins, §6.5 Precedence of Non-CSS Presentational Hints; `webref heading
css-cascade-5 4` → §4.2 Cascaded Values, §4.4 Computed Values (2026-12-03, for the row rev 5.3 adds); `webref heading
css-shadow-1 3` → §3.2.1, §3.2.2, §3.2.3, §3.2.4 with the titles above; `webref heading mathml-core 2.1` → §2.1.3
Global Attributes, §2.1.4 Attributes common to HTML and MathML elements (2026-11-27; re-run 2026-12-02 for the
§2.1.3 row rev 5.1 adds). SVG 2 is cited for an absence
(§3.2) and has no row: this program touches no site for it. CSS Sizing 4 §4.1 (the `aspect-ratio` property) is cited
by §9.8 PF-4 and is not in the map: this program touches no site for it (`webref heading css-sizing-4 4` → §4.1
Preferred Aspect Ratios: the aspect-ratio property). The Compatibility Standard §3.4.2 Prefixed legacy name aliases
is cited by §5.3 for a rustdoc's ground and has no row, for the same reason (`webref heading compat 3` → §3.4.2
`#css-prefixed-aliases`; rev 5.1, PM 1225). Three more are cited without a row, for the same reason, and
were looked up for rev 4 (2026-11-28): DOM §4.9 Interface Element, which defines *attach a shadow root* and
*create an element* (`webref dfn dom "attach a shadow root"` → §4.9 `#concept-attach-a-shadow-root`; `webref dfn
dom "create an element"` → §4.9 `#concept-create-element`; R3 Ax4 MIN-6); DOM §4.2.2.1 Slots, which defines a
slot's *assigned nodes* (`webref dfn dom "assigned nodes"` → §4.2.2.1 `#slot-assigned-nodes`); and CSS Mobile Text
Size Adjustment 1 §3 (`webref heading css-size-adjust-1 3` → §3 Size adjustment control: the text-size-adjust
property), cited by §5.3 for a rustdoc's ground. **The list was not complete** (rev 5.3; R5 Ax4 MIN-3, MIN-1). These
are also cited without a row, each because this program touches no site that implements it, and each looked up on
2026-12-03. `webref heading html 2.3.4` → §2.3.4.1 Signed integers and §2.3.4.2 Non-negative integers (their one
implementation exists and no slice edits it, §1.8) and §2.3.4.5 Nonzero percentages and lengths (the ignoring-zero
form, which stays where it is). `webref heading html 4.8.11.13` → §4.8.11.13 User interface, with `webref dfn html
"expose a user interface to the user"` → the same section: the definition of the forced value's condition, whose
query is `IBP-classify`'s (D-1). `webref dfn html "update the source set"` → §4.8.4.3.9 Updating the source set, the
writer of `img`'s dimension attribute source (§1.1). `webref heading html 4.12.5` → §4.12.5 The canvas element (the
natural dimensions k9 quotes). `webref heading html 13.3` → §13.3 Serializing HTML fragments (§9.8 PF-3). `webref
heading html 4.8.5` → §4.8.5 The iframe element (§9.8 PF-1). `webref heading css-display-3 2` → §2.7 Automatic Box
Type Transformations and §2.8 The Root Element’s Principal Box, and `webref heading css-display-3 B` → §B Effects of
display: contents on Unusual Elements: the step the forced value is ordered after, which this program does not edit
(D-1, §1.8).

### §3.1 User-input touch audit

Hint mappings convert author-controlled attribute values into declarations (§15.2's parsers: non-negative integers,
dimension values, legacy colours). F-4 **moves** the conversions: the same functions, called from mappings instead
of from a `match`, with the dimension form now in `elidex-plugin` and the other two forms where they were (§1.8). No
parser's accepted set changes by the move. Three things change which attributes are converted, each ruled: `input`'s
`width` / `height` in the Image Button state gain the dimension mapping that `embed` and its siblings have (Δ4; the
same form, no new parser); `canvas`'s `width` / `height` lose theirs (Δ6); and the `dir` mapping stops applying to
SVG elements and to `dir=auto` on MathML elements (Δ7). Two more change where a converted value lands, not which
value is converted: `center`'s centering becomes a hint (Δ9), and the `dir` mapping's `unicode-bidi` stops
beating `bdo`'s rule (Δ10). Each moved mapping is read against its spec sentence in the plan that moves it
(F4-3p-dir for the `dir=auto` walk, F4-3p-tbl and F4-3p-src for the two queries, F4-3b for the rest); a difference is named a
defect against the spec there, and is either fixed with a mapping delta (D-12) or given slot text in that plan
(§5.3). The three defects of the colour parser that rev 5.2 cited by slot
(`#11-dom-compat-legacy-color-whitespace-empty-order`, `#11-dom-compat-legacy-color-named-colors`,
`#11-dom-compat-legacy-color-code-points`, cited in `presentational.rs:278`–`:365` at the frame) are fixed and
their slots closed (#843, #840, #801; §0.3a Dr-4), so the parser stays where it is with no open slot of its own (rev
5.3). UA rule text is static. A
runtime extension's rule text is parsed by the same CSS parser as an author sheet's and is rejected whole if a
unit's subject is not its handler's element (§1.2).

### §3.2 Normative text quoted

- HTML §15.2 — "The CSS rules given in these subsections are, except where otherwise specified, expected to be used
  as part of the user-agent level style sheet defaults for all documents that contain HTML elements. Some rules are
  intended for the author-level zero-specificity presentational hints part of the CSS cascade; these are explicitly
  called out as presentational hints." (`# source:
  https://html.spec.whatwg.org/multipage/rendering.html#the-css-user-agent-style-sheet-and-presentational-hints`)
- HTML §15.2 — "When the text below says that an attribute attribute on an element element maps to the dimension
  property (ignoring zero) (or properties) properties, it means that if element has an attribute attribute set, and
  parsing that attribute's value using the rules for parsing nonzero dimension values doesn't generate an error,
  then the user agent is expected to use the parsed dimension as the value for a presentational hint for
  properties, with the value given as a pixel length if the dimension was a length, and with the value given as a
  percentage if the dimension was a percentage." (same source; the other four forms are defined beside it).
- HTML §15.2 — "When the text below says that a pair of attributes w and h on an element element map to the
  aspect-ratio property, it means that if element has both attributes w and h, and parsing those attributes' values
  using the rules for parsing non-negative integers doesn't generate an error for either, then the user agent is
  expected to use the parsed integers as a presentational hint for the 'aspect-ratio' property of the form auto w /
  h." (same source).
- HTML §15.4.3 — "The width and height attributes on an img element's dimension attribute source map to the
  dimension properties 'width' and 'height' on the img element respectively. They similarly map to the aspect-ratio
  property (using dimension rules) of the img element." ; "The width and height attributes on embed, iframe,
  object, and video elements, and input elements with a type attribute in the Image Button state and that either
  represents an image or that the user expects will eventually represent an image, map to the dimension properties
  'width' and 'height' on the element respectively." ; "The width and height attributes map to the aspect-ratio
  property (using dimension rules) on img and video elements, and input elements with a type attribute in the Image
  Button state." ; "The width and height attributes map to the aspect-ratio property on canvas elements."
  (`# source: https://html.spec.whatwg.org/multipage/rendering.html#attributes-for-embedded-content-and-images`)
- HTML §15.3.8 — "The table element's cellpadding attribute maps to the pixel length properties 'padding-top',
  'padding-right', 'padding-bottom', and 'padding-left' of any td and th elements that have corresponding cells in
  the table corresponding to the table element." ; "When a table, thead, tbody, tfoot, tr, td, or th element has a
  bgcolor attribute set, the new value is expected to be parsed using the rules for parsing a legacy color value,
  and if that does not return failure, the user agent is expected to treat the attribute as a presentational hint
  setting the element's 'background-color' property to the resulting color."
  (`# source: https://html.spec.whatwg.org/multipage/rendering.html#tables-2`)
- HTML §15.5.9 — "The element, when it generates a CSS box, is expected to use button layout, that has a single
  block-level block container child box, which is expected to have a presentational hint setting the
  'background-color' property to the element's value."
  (`# source: https://html.spec.whatwg.org/multipage/rendering.html#the-input-element-as-a-colour-well`)
- HTML §4.8.3 — "An img element has a dimension attribute source, initially set to the element itself."
  (`# source: https://html.spec.whatwg.org/multipage/embedded-content.html#the-img-element`)
- HTML §2.1.8 — "User agents that are designated as supporting the suggested default rendering must, while so
  designated, implement the rules the Rendering section defines as the behavior that user agents are expected to
  implement." (`# source: https://html.spec.whatwg.org/multipage/infrastructure.html#conformance-classes`)
- HTML §16.1 — "Authors should not specify a border attribute on an img element. If the attribute is present, its
  value must be the string "0". CSS should be used instead." (`# source:
  https://html.spec.whatwg.org/multipage/obsolete.html#obsolete-but-conforming-features`)
- HTML §16.2 — "Elements in the following list are entirely obsolete, and must not be used by authors" (the list
  has `dir`, `strike`, `big`, `center`, `tt`, `font`, `listing`, `plaintext`, `xmp`, `acronym`); "The following
  attributes are obsolete (though the elements are still part of the language), and must not be used by authors"
  (the list has "border on img elements (except as noted in the previous section)", "type on li elements", "type on
  ul elements", "bgcolor on table elements", "width on table elements", "align on div elements").
  (`# source: https://html.spec.whatwg.org/multipage/obsolete.html#non-conforming-features`)
- HTML §16.3.3 — "User agents must treat dir elements in a manner equivalent to ul elements in terms of semantics
  and for purposes of rendering." (and the same sentence for `acronym` / `abbr`, `listing` / `pre`, `plaintext` /
  `pre`, `xmp` / `pre`; `# source:
  https://html.spec.whatwg.org/multipage/obsolete.html#other-elements,-attributes-and-apis`)
- HTML §15.3.3 opens its sheet with `@namespace "http://www.w3.org/1999/xhtml";` and lists `center`, `listing`,
  `plaintext`, `xmp` beside `div` and `p` in one `display: block` rule (`# source:
  https://html.spec.whatwg.org/multipage/rendering.html#flow-content-3`).
- CSS Cascade 5 §6.5 — "All document language-based styling must be translated to corresponding CSS rules and
  enter the cascade as rules in either the UA-origin or a special-purpose author presentational hint origin between
  the regular user origin and the author origin. For the purpose of cascading this author presentational hint
  origin is treated as an independent origin; however for the purpose of the revert keyword (but not for the
  revert-layer keyword) it is considered part of the author origin." ; "A document language may define whether
  such a presentational hint enters the cascade as UA-origin or author-origin; if so, the UA must behave
  accordingly." (`# source: https://drafts.csswg.org/css-cascade-5/#preshint`)
- CSS Cascade 5 §6.1 — "When comparing two declarations that are sourced from different encapsulation contexts,
  then for normal rules the declaration from the outer context wins, and for important rules the declaration from
  the inner context wins." ; "Each declaration has the same specificity as the style rule it appears in." The
  section lists its criteria "in descending order of precedence": Origin and Importance, then Context, then
  Element-Attached Styles, Layers, Specificity, Order of Appearance.
  (`# source: https://drafts.csswg.org/css-cascade-5/#cascade-sort`)
- CSS Shadow 1 §3.2.1 — "When a selector is matched against a tree, its tree context is the root of the root
  elements passed to the algorithm. If the tree context is a shadow root, that selector is being matched in the
  context of a shadow tree." ; "Declarations inherit the tree context of the selector that was matched to apply
  them." (`# source: https://drafts.csswg.org/css-shadow-1/#selectors-data-model`)
- HTML §15.3.5 — the second sheet ("When the document's character encoding is ISO-8859-8, the following rules are
  additionally expected to apply") ends its first selector list with `[dir=ltr i], [dir=rtl i], [dir=auto i], *|*`.
  (`# source: https://html.spec.whatwg.org/multipage/rendering.html#bidi-rendering`)
- HTML §15.3.3 — "The center element, and the div element when it has an align attribute whose value is an ASCII
  case-insensitive match for either the string "center" or the string "middle", are expected to center text within
  themselves, as if they had their 'text-align' property set to 'center' in a presentational hint, and to align
  descendants to the center." (`# source: https://html.spec.whatwg.org/multipage/rendering.html#flow-content-3`)
- HTML §15.3.9 — "The elements with default margins are the following elements: blockquote, dir, dl, h1, h2, h3,
  h4, h5, h6, listing, menu, ol, p, plaintext, pre, ul, xmp."
  (`# source: https://html.spec.whatwg.org/multipage/rendering.html#margin-collapsing-quirks`)
- HTML §3.2.6.4 — "Since the dir attribute is only defined for HTML elements, it cannot be present on elements
  from other namespaces. Thus, elements from other namespaces always end up using the parent directionality." ;
  "To compute the text node directionality given a Text node text: 1. If text's data does not contain a code point
  whose bidirectional character type is L, AL, or R, then return null. 2. Let codePoint be the first code
  point in text's data whose bidirectional character type is L, AL, or R." ;
  step 2 of *auto directionality*: "If element is a slot element whose root is a shadow root and element's
  assigned nodes are not empty" ; in *contained text auto directionality*: "If descendant is a slot element whose
  root is a shadow root, then return the directionality of that shadow root's host." ; in *parent
  directionality*: "If parentNode is a shadow root, then return the directionality of parentNode's host."
  (`# source: https://html.spec.whatwg.org/multipage/dom.html#the-dir-attribute`)
- HTML §15.3.5 — the first sheet has `[dir]:dir(ltr), bdi:dir(ltr), input[type=tel i]:dir(ltr) { direction: ltr;
  }` and `[dir]:dir(rtl), bdi:dir(rtl) { direction: rtl; }`; ends its `unicode-bidi: isolate` list with `[dir=ltr
  i], [dir=rtl i], [dir=auto i]`; and has `bdo, bdo[dir] { unicode-bidi: isolate-override; }` and
  `input[dir=auto i]:is([type=search i], [type=tel i], [type=url i], [type=email i]), textarea[dir=auto i],
  pre[dir=auto i] { unicode-bidi: plaintext; }`. (`webref body html bidi-rendering`; `# source:
  https://html.spec.whatwg.org/multipage/rendering.html#bidi-rendering`)
- HTML §15.2 — "When the text below says that a pair of attributes w and h on an element element map to the
  aspect-ratio property (using dimension rules), it means that if element has both attributes w and h, and
  parsing those attributes' values using the rules for parsing dimension values doesn't generate an error or
  return a percentage for either, then the user agent is expected to use the parsed dimensions as a presentational
  hint for the 'aspect-ratio' property of the form auto w / h." (same source as the first §15.2 quote; for §1.8's
  integer row)
- HTML §15.3.1 — the sheet quoted in §3's row, in full: `area, base, basefont, datalist, head, link, meta, noembed,
  noframes, param, rp, script, style, template, title { display: none; }`, `[hidden]:not([hidden=until-found
  i]):not(embed) { display: none; }`, `[hidden=until-found i]:not(embed) { content-visibility: hidden; }`,
  `embed[hidden] { display: inline; height: 0; width: 0; }`, `input[type=hidden i] { display: none !important; }`,
  `@media (scripting) { noscript { display: none !important; } }`.
  (`# source: https://html.spec.whatwg.org/multipage/rendering.html#hidden-elements`)
- CSS Mobile Text Size Adjustment 1 §3 — `text-size-adjust` is `auto | none | <percentage [0,∞]>` (`webref css
  css-size-adjust-1 text-size-adjust`), and each value acts only on a small device: `auto`, "Renderers must use
  the default size adjustment when displaying on a small device."; `none`, "Renderers must not do size adjustment
  when displaying on a small device."; a percentage, "When displaying on a small device, renderers must not do
  size adjustment but instead the computed value of font-size must be multiplied by this percentage." (`webref
  body css-size-adjust-1 adjustment-control`; `https://drafts.csswg.org/css-size-adjust-1/#adjustment-control`).
  The same section carries an issue on its own premise: ""Small device" is not well defined. We should clearly
  specify when text size adjustment should apply. For example, in practice a large tablet is considered by vendors
  to be a small device." (rev 5.1; R4 Ax4 MIN-2). Since PM 1225 no ground in this memo rests on "small device".
- Compatibility Standard §3.4.2 Prefixed legacy name aliases (`webref heading compat 3` → §3.4.2
  `#css-prefixed-aliases`) — "The following -webkit- vendor prefixed properties must be supported as legacy name
  aliases of the corresponding unprefixed properties. If the user agent does not ship the unprefixed equivalent, the
  -webkit- prefixed property must be treated as an alias of the user agent’s own vendor prefixed property." Its
  table's one row: `-webkit-text-size-adjust` → `(-prefix-)text-size-adjust` (`webref body compat
  css-prefixed-aliases`; `https://compat.spec.whatwg.org/#css-prefixed-aliases`; rev 5.1, PM 1225).
  **`font-smoothing` has no specification**: `webref specs smooth` → no line, and `webref css css-fonts-4
  font-smooth` and `webref css css-fonts-5 font-smooth` → "not found"; controls in the same run: `webref specs
  size-adjust` → `css-size-adjust-1 CSS Mobile Text Size Adjustment Module Level 1`, and `webref css css-fonts-4
  font-kerning` → the property (PM 1195 (A5); B28). The Compatibility Standard, the one specification that defines
  `-webkit-` properties, does not define it either (rev 5.1; R4 Ax4 MIN-1): `webref css compat --
  -webkit-font-smoothing` → "not found"; control in the same run: `webref css compat -- -webkit-text-fill-color` →
  the property.
- MathML Core Appendix A (User Agent Stylesheet) sets no `unicode-bidi`: `webref body mathml-core
  user-agent-stylesheet` piped to `/usr/bin/grep -c 'unicode-bidi'` → 0; control on the same output, `-c
  'direction'` → 1 (`webref heading mathml-core A` → §A User Agent Stylesheet). So the `unicode-bidi: isolate` the
  generator gives `<math dir=rtl>` is a default no specification states (Δ7; R3 Ax2 MIN-2, Ax4 MIN-3).
- **`dir` outside HTML: the two lookups (PM 1168 Q3), with their commands and output.**
  - MathML Core. `webref dfn mathml-core dir` → `'dir' (type=element-attr, for=-) → §2.1.4 Attributes common to
    HTML and MathML elements #dfn-dir`. `webref body mathml-core global-attributes` → §2.1.3 lists `dir` among
    the attributes that "are common to and may be specified on all MathML elements". `webref body mathml-core
    attributes-common-to-html-and-mathml-elements` → "The dir attribute, if present, must be an ASCII
    case-insensitive match to ltr or rtl. In that case, the user agent is expected to treat the attribute as a
    presentational hint setting the element's direction property to the corresponding value. More precisely, an
    ASCII case-insensitive match to rtl is mapped to rtl while an ASCII case-insensitive match to ltr is mapped to
    ltr." (`# source: rendered ReSpec page as served (2026-10-01)`,
    `https://w3c.github.io/mathml-core/#attributes-common-to-html-and-mathml-elements`). **A mapping exists.**
  - SVG 2. `webref dfn SVG2 dir` → no exact hit (six substring hits: five terms containing "direction" and `xml:space`'s
    index entry; none is an attribute named `dir`). `webref
    body SVG2 RegularAttributes` (Appendix G.1, the attribute index, 1364 lines) piped to `/usr/bin/grep -c -w
    dir` → 0; control on the same output: `-w tabindex` → 1, `-w lang` → 1. `webref body SVG2 CommonAttributes`
    (§5.11) piped to `/usr/bin/grep -c -w dir` → 0; control `-w tabindex` → 3. `webref body SVG2
    PresentationAttributes` (§6.6 Presentation attributes, which is the heading `webref` returns for that anchor;
    rev 3 labelled it Appendix G.2, R3 Ax4 MIN-1) lists `direction` and `unicode-bidi` as presentation attributes,
    which are attributes of those names, not `dir`. **No mapping exists**: SVG 2 defines no `dir` attribute.

---

## §4. E0's gate and #408 on the new classification (scope item 4)

### §4.1 E0

E0's decision has three parts; each maps as follows.

| E0 (as amended by PM 1152) | In this form |
|---|---|
| One engine-wide `EngineMode`; `StyleCompatPolicy` derived from it in parallel to the Web-API policy (§1a; A0 §5's E0 row) | unchanged |
| One boolean, `presentational_compat()`, gating "the legacy UA sheet + the legacy hints" together (§1a `:59`–`:63`; §6 Q1) | unchanged in shape: one boolean gates **whether the compat contribution is installed** (D-7). What it covers is every unit D-5 classes `Legacy`: obsolete elements' handlers and obsolete-feature overlays, rules and hints alike. No mode splits them, so the boolean does not grow |
| The shell consults it at every resolve seam through one dispatcher, `resolve_with_mode` (§1c); `elidex-style` stays mode-agnostic (§2 Axis 1); the compat algorithm stays in `elidex-dom-compat` (§5 item 5) | the policy has two readers today, the dispatcher and the print path's `build_paged_pipeline` (B12); each picks a registry (D-7), and nothing else reads the policy. `elidex-style` is mode-agnostic in a stronger sense: it has no compat-shaped parameter at all (I4). The compat units stay in `elidex-dom-compat`; the dimension form, which core mappings now also use, moves to `elidex-plugin` (§1.8) |

### §4.2 #408

#408 split the UA rules by element conformance — conforming elements' rules in the core sheet, §16.2-obsolete
elements' in the compat sheet — with `tt` kept in core for reach, and (by the list-counter program's D-6) `dir` as a
second exception on HTML §16.3.3's ground. In this form:

- **The criterion becomes D-5's function**, and reaches what #408 could not: hints (option B), and obsolete
  *attributes* of conforming elements (a per-tag split cannot say `li` is current and `li[type]` is not).
- **`dir` is not an exception to the classification; its `display` rule is one to the placement check** (rev 2, PM
  1163 P2; restated in rev 5). `dir` is classified by its status like every element: it is non-conforming, so the
  rules §15 writes with `dir` as subject are compat units — less the two the §16.3.3 core set names, `display` and
  §15.3.5's `isolate`, which are core by a user decision on HTML §16.3.3's "must" (PM 1292; PM 1330; D-5, D-6 (a)).
  The rest of `dir`'s core rendering comes from the equivalence, which gives `dir` every unit `ul` has, in `ul`'s
  layers (D-6). The outcome the list-counter program ratified, `dir` renders as `ul` does in every mode, is unchanged;
  §4.4 is the amendment record for the text that called it an exception, withdrawn there for `display`. The same holds
  of `listing`, `plaintext` and `xmp` against `pre`. So the core layer holds, beside the rules of current features,
  the rows of that one closed set, and #408's "second exception" survives in that bounded form until the equivalences
  remove it.
- **#408's reasons for `tt`'s exception, and their rungs** (PM 1162 §9.6 (1): under the N→1 rule, why `tt` was the
  exception is stated before the exception is folded; quotes and sources in PN-4):

  | # | #408's reason (verbatim) | Rung | Why |
  |---|---|---|---|
  | R-a | "its monospace rendering is harmless" | pragmatic | A judgement of low cost, not a requirement. No spec text and no elidex principle makes "harmless" a criterion for layer. PM 1152's criterion is the feature's status |
  | R-b | "shared with the conforming code/kbd/samp" | pragmatic | A fact about the sheet's text: HTML §15.3.4 writes `tt` in one selector list, `code, kbd, samp, tt` (PN-5); elidex's sheet adds `pre` to that list (`ua.rs:73`), which is the sheet's own grouping (R2 Ax4 MIN-3). A selector list is not a unit of status. Splitting it changes no specificity (Selectors 4 §15; D-2). So the sharing gives no layer |
  | R-c | "must reach shadow trees — where the compat legacy sheet is NOT applied (walk.rs builds the shadow list as [ua, shadow_sheet])" | pragmatic, as a reason for **core placement** | The requirement it serves is rung 1: a UA rule applies to every element it matches, in any tree (HTML §15.2, "for all documents that contain HTML elements"). But that requirement asks for reach wherever the rule applies. It does not ask for the core layer. Core placement was a workaround for a sheet-list property (B5, B7). F-4 keeps the rung-1 requirement without the workaround: D-8 gives compat units the same reach, k1 moves `tt` only in the slice where that reach lands, and T-SH2 tests it |

  None of the three is a rung-1 reason for keeping `tt` in core, so PM 1162's condition is met. **PM 1164 agrees
  with this reading**: the third reason is a pragmatic reason for core placement, and the rung-1 requirement it
  served, §15.2's reach, is kept structurally (D-8, k1, T-SH2).
- **`tt`'s exception is withdrawn — the overturn of #408's exception is recorded under PM 1163 / PM 1164.** #408's
  three reasons are R-a – R-c above. R-c's requirement is kept by D-8 and k1, while R-a and R-b decide no layer.
  With the ground gone, `tt` is what HTML §16.2 says it is: `tt`'s handler is a compat handler, and its
  `font-family: monospace` is installed with the compat contribution. Lens (no principle selects keeping `tt` in
  core): *Whole-engine core / compat consistency* → compat (an entirely obsolete element; no "modern standard
  baseline" reason); *One issue, one way* → compat (`tt` has no §16.3.3 sentence, so the one closed set D-5 names has
  no row for it); *Ideal over pragmatic* → compat;
  *ECS-native first*, *Plugin-first* → indifferent; *Supported-surface testing* → needs the cells of §6 (`tt` in a
  shadow tree under the compat registry stays monospace; `tt` under the core registry is the initial family).
  **Effect** (Δ2, §5.2): in `BrowserCompat` — production — nothing changes, in any tree. In `BrowserCore` / `App`
  `tt` stops being monospace: the recorded carve of PM 1152 ("the rules of §16.2-obsolete elements (#408's compat
  sheet), less `dir`'s", list-counter memo `:1924`; §4.4 annotates the last clause, as amended in rev 5) now includes
  the one §16.2
  element #408 had left outside it. The criterion is the ruled one; the **extent** of the recorded nonconformance
  grows by `tt`, and that is recorded (§4.3, §9.6). **Ruled (PM 1162; the condition confirmed by PM 1164)**: the
  growth is inside PM 1152's carve, because `tt` is obsolete under HTML §16.2. This was conditional on #408's
  reasons not being rung 1, which the table above shows. **The slice** is F4-1b: `tt`'s rule leaves the core sheet
  when the core sheet is moved, and its compat handler and the install land in that same PR (§5.1, k1).

### §4.3 The E0 / A0 record: what is already amended, and what this program adds

**Already amended** (list-counter memo rev 3.7 (`f619a19b`) §9, "Amendment record", under PM 1152 / PM 1158 — not
repeated here): E0 §0 (`:26`–`:30`), §1a (`:43`–`:46`), §1c (`:79`–`:86`), the note on `registry` (`:93`–`:96`), §2
Axis 4 (`:117`–`:120`), §3's lead and rows (`:128`–`:132`, `:136`, `:137`), §5 item 4 (`:193`–`:194`); A0 §3.2b
(`docs/plans/2026-06-web-api-compat-split-design.md:516`). That record assigns to F-4 "any further E0 / A0 passage
that move changes". The line numbers were re-read at `fda881fb` and hold.

**Amendment record — `docs/plans/2026-06-e0-shell-style-compat-mode.md` (E0), further changes caused by F-4 (PM
1153).** *Decision*: the user's ruling of OQ-2, Z (PM 1153). *Idiom*: recorded, not edited — the plan file is not
touched; this paragraph and the PM decision are the record, and the landings ledger carries a pointer (the PM's /
pmo's to apply, as for the first record). Each passage, and what holds once the named slice has landed:

| E0 passage | Says | After F-4 | Slice |
|---|---|---|---|
| §1c, compat arm (`:79`–`:80`) | "today's exact call: `legacy_ua_stylesheet()` as an extra UA sheet + `&get_presentational_hints` + `Some(registry)`. **Byte-identical.**" | amends: the arm passes the compat registry (from F4-1b); both named functions are deleted (D-14) | F4-1b, F4-2a, F4-3b |
| §1c, core arm (`:81`–`:86`) | `resolve_styles_with_compat(dom, author, &[], &no_hints, …)`; "`no_hints` = a shell-local 1-line empty generator" | amends: the arm passes the core registry; `no_hints` is deleted. (Its "no hints" was already amended to "no compat hints" by the first record) | F4-3 |
| §2 Axis 1 (`:100`–`:107`) | "`elidex-style` stays mode-agnostic … the shell … *selects which existing elidex-style entry to call*"; "`legacy_ua_stylesheet`/`get_presentational_hints` remain in `elidex-dom-compat`"; "E0 moves **no algorithm**" | first clause **kept** and strengthened (I4). Second amends: the shell selects a registry for the one entry. Third amends in letter, kept in substance: the two functions cease to exist; the compat rules and conversions they held remain in `elidex-dom-compat`, as handlers and overlays | F4-1b, F4-2a, F4-3b |
| §3 rows, Touch column (`:136`, `:137`) | the gated sites are `legacy_ua_stylesheet()` and `get_presentational_hints` "(shell, unchanged)" | amends: the gated site is the compat install | F4-1b |
| §3.1 (`:147`–`:153`) | the gated conversion is "via `get_presentational_hints` (in `elidex-dom-compat`, **unchanged**)" | amends as to the function; the list of what is gated (`bgcolor`/`width`/`align`/…) is the first record's item (d), which is now **this program's** (OQ-2 ruled (i'), PM 1162): F4-3 amends it, because the conforming `width` / `height` hints leave the gated list | F4-3 |
| §5 item 3 (`:192`) | "`BrowserCompat` path = **byte-identical**" | a landing-time acceptance criterion of E0, not a standing invariant; recorded because this program changes `BrowserCompat` results. **Every delta that does** (rev 4; R3 Ax3 MIN-1, Ax5 MIN-1 — rev 3 named four): Δ1 (legacy rules reach shadow trees, for the cells still wrong at F4-2a's base); Δ3, if the census lets F4-1c land it (a foreign element stops getting HTML rules); Δ4's c11i (`input` in the Image Button state gains the dimension mapping, in every mode); Δ5 (an author `:host` or `::slotted()` rule beats a hint); Δ6 (`canvas` loses its dimension hint); Δ7 (`dir` on SVG and `dir=auto` on MathML give no hint, and MathML's `dir` no `unicode-bidi`); Δ10 (`<bdo dir>`'s `unicode-bidi`); and any mapping delta an F4-3 plan names (R2 Ax5 MIN-2). S-1's and S-dir's own changes on this path are not this program's deltas and have their own records (the seam memo's §9.2; the S-dir memo's §8.2). Two do not: Δ2 changes the core modes only, and Δ9 changes a cascade position and no value the census holds | F4-1c, F4-2a, F4-3a, F4-3p-dir, F4-3p-ecs, F4-3b |
| §5 item 5 (`:195`) | "Compat algorithm stays in `elidex-dom-compat`; crate boundaries / no impl moved" | **amends.** Units cross the boundary in both directions, and so does one algorithm. `tt`'s rule moves from the core sheet into `elidex-dom-compat` (§4.2; F4-1b). The conforming `width` / `height` mappings and the `dir`-attribute mapping move out of `elidex-dom-compat` into core handlers (OQ-2 (i'); F4-3b). **The one shared conversion those core mappings call moves with them, compat → core**: `push_dimension_attr` and `parse_dimension_value` leave `elidex-dom-compat` for `elidex-plugin` (F4-3p-dim), where compat mappings call them too (§1.8; R1 Ax1 IMP-1, narrowed by R2 Ax1 IMP-1). The `dir=auto` walk is replaced by the §3.2.6.4 module in `elidex-form-core` (F4-3p-dir; §1.1), and the cell's-table walk by a query in `elidex-ecs` (F4-3p-ecs). What stays in `elidex-dom-compat` is what only compat units use: the ignoring-zero and pixel-length forms, the legacy colour parser, the `font` and `align` conversions, and the compat units themselves. This is the first record's item (d) clause "stops holding for that conversion", now this program's | F4-1b, F4-3p-dim, F4-3p-dir, F4-3p-ecs, F4-3b |
| §1a (`:59`–`:63`), §6 Q1 (`:200`–`:203`) | one boolean; grow "if a future mode must split" the two halves; "`Deprecated`/`with_legacy_excluded` have no style analogue (no compile-time style ceiling exists)" (`:61`–`:62`) | **kept** (§4.1). The quoted clause was re-read for rev 4 (R3 Ax5 MIN-4) and still holds of `StyleCompatPolicy`, which gains no field: what F-4 adds is a `Deprecated` *level of a registry contribution*, set by a deprecation record (D-5). It is no policy field, and it gates nothing at this base | — |
| §2 Axis 3 (`:112`–`:116`), §5 item 6, §1b | the core arm is test-only; one mode authority on `PipelineResult` | **kept** | — |

*A0*: §3.2b (`:516`) "style layer derives: style-compat policy (UA sheet + presentational hints on/off)" — already
amended to "the legacy unit"; under F-4 the unit is "the compat contribution of the HTML element registry". No
further A0 passage changes: §5's E0 row (`:750`–`:755`) is about the derivation, which is kept.

*#408's statements of its criterion* (`crates/css/elidex-style/src/ua.rs:111`–`:116`, `:68`–`:72`;
`crates/dom/elidex-dom-compat/src/legacy_ua.rs:1`–`:11`; `crates/dom/elidex-dom-compat/src/lib.rs:10`–`:15`) are in
files this program deletes or rewrites; the criterion is then stated once, at `HtmlFeatureStatus`' layer function.
The list-counter memo's instruction to LC-3 ("where F-4 has already rewritten one of these passages, the rewrite is
F-4's record") resolves to: all four are F-4's. **The crate doc's "Phase 4 deferred items"**
(`crates/dom/elidex-dom-compat/src/lib.rs:24`–`:35`) are in a file this program rewrites, so each gets a
disposition and none is erased with the comment (R2 Ax3 MIN-5): §5.3's F4-3b entry lists them.

*Landed rustdoc and comments the first record gives to LC-3* (its item (c)): the `StyleCompatPolicy` rustdoc
(`crates/core/elidex-plugin/src/spec_level.rs:203`–`:204`, `:206`–`:209`, `:218`–`:219`, `:224`–`:226`), the shell
comments (`crates/shell/elidex-shell/src/lib.rs:138`–`:145`, `:160`–`:161`) and the `hint_generator` doc
(`crates/css/elidex-style/src/lib.rs:333`–`:335`). F4-2a / F4-3 rewrite all of them (the functions they describe
change or go), so by that record's own rule they are F-4's edits and LC-3 finds them done.

*Design SSoT* (edited, not recorded — design docs are living): `docs/design/ja/07-plugin-system.md` §7.2
(`:28`–`:35`, the trait) and §7.6 (`:181`–`:185`: `HtmlSpecLevel` stays the layer type and keeps its three values;
the per-feature status is added beside it, with the rule that `Html5` / `Legacy` follow from the status and
`Deprecated` from a deprecation record under §7.7's criterion — D-5). **The three layers of 01 §1.2 and 07 §7.6
are not changed** (PM 1163 P3). Rev 3 went further and said "the SSoT is not changed", which was too much (R3 Ax5
MIN-4): one sentence this program would add to §7.6 — a record needs a `Legacy` status — **narrows §7.7's
usage-only criterion**, because a *current* feature is core whatever its usage (PM 1152). That is a change of a
design-SSoT criterion, and PM 1163 P3's own lens routes an edit of the ratified design SSoT upward. So it was sent
to the PM (§9.6 (16)), and **PM 1211 sent it to the user**: 07 is an SSoT that CLAUDE.md's core / compat /
deprecated principle names. **The user approved it (PM 1226 (user), rev 5.1)**, so F4-1d no longer waits on it, and no
other slice ever did. The edit is made where each part
lands (R2 Ax5 MIN-5): the status and the rule for `Html5` / `Legacy` in F4-1b, with §7.2 losing `spec_level()`;
the deprecation record, and that sentence, in F4-1d. `docs/architecture/core.md:5` and the `css.md` /
`dom.md` descriptions of the UA sheets and the compat crate are edited in the slice that changes each.

### §4.4 Amendment record — the list-counter memo's `dir` text (PM 1163 P2; PM 1168 Q2); withdrawn for `display` in rev 5 (PM 1310, PM 1317)

**Amendment record — `docs/plans/2026-11-list-counter-ua-rule-and-hints.md` (the list-counter memo, rev 3.7, on
origin/main since `703737ef`), every passage that states how `dir` gets `ul`'s rendering.** *Decision*: **PM
1163** (2026-11-27), P2; and, for the two lines inside the user-ruling record (`:1915`–`:1961`), **PM 1168** Q2
(`:1924`) and **PM 1174** (`:1955`, "annotated, not rewritten, the same as `:1924`"). The PM approves it,
because the text amended is plan design text ratified through plan-review and PM 1146 / PM 1148, not the user's
text; the user's rulings (PM 1152 / PM 1153 / PM 1158) fixed the outcome, which this record keeps. *Idiom*:
recorded, not edited — the list-counter memo is not touched; this section and the PM decisions are the record, and
the ledger pointer is the PM's / pmo's to apply. Rev 2's record named two passages and five restatements; rev 3
covers every sibling, on three surfaces (R2 Ax5 IMP-1).

**Line numbers on main** (rev 5.3; §0.3a Dr-5; R5 Ax5 MIN-1). Every `:line` in this section is the list-counter
memo's at `f619a19b`. Since #839 (`ffd3c0c7`) that memo has 27 more lines after `:1961`, so on main the lines this
section cites beyond it are: the `IBP-ua-display` input lines `:1963` → `:1990`; the F-4 input line (4)
`:1987`–`:1988` → `:2014`–`:2015`; §10's `:2009` → `:2036`; the changelog lines `:2029`–`:2030`, `:2054`, `:2145` →
`:2056`–`:2057`, `:2081`, `:2172`. The user-ruling record now ends at `:1988` on main, not `:1961`. Lines up to
`:1961` are unchanged, `:1924` and `:1955` among them.

**Rev 5: the amendment is withdrawn for `display`, and kept for the rest** (the S-dir memo's RD-6; PM 1310, PM 1317
(f)3(a), (f)3(b)). For `dir`'s `display` (the list-counter memo's U1) that memo reads **as written**: `display` is
`IBP-ua-display`'s population, placed by F-12, and it is found built — by S-dir, in the core sheet, beside `ul`'s (the
S-dir memo's §8.2 is the record against `:948`–`:949`; nothing is applied to the list-counter memo). It is not "at
LC-3, by the equivalence", and `dir` is not wrong "until LC-3". The rows for U3, U4, U6, U7 and U9 – U12 and for the
equivalence itself **stay**: the equivalence form of the hand-over rests on them (the S-dir memo's §4.6.1). If a later
revision drops them, the hand-over falls back to that memo's selector-list form, and that revision says so. Each row
below that this changes is marked "rev 5".

**What changes, stated once.** Each line below reads with these four points.

- **(i) The expression.** `dir` is not written into `ul`'s rules or selector lists. The registry's equivalence `dir
  → ul` (D-6) carries `ul`'s units to `dir`, `counter-reset: list-item` among them, and each rule's selector stays
  the spec's (`ol, ul, menu` for the reset).
- **(ii) One closed exception, for `display`** (rev 5; rev 2 – rev 4.1 said "No exception"). `tt` is compat by its
  status (§4.2), and the rules §15 writes with `dir` as subject are compat units by `dir`'s status — except `display`
  (and §15.3.5's `isolate`), core by the §16.3.3 core set (D-5, D-6 (a)). The rest of `dir`'s core rendering comes
  from the equivalence, a separate fact.
- **(iii) The slices.** `dir`'s `display: block` is landed by **S-dir**, before F4-0, as a core rule (rev 5; PM 1310).
  Every other unit `ul` has reaches `dir` at the moment the equivalence is declared, in LC-3: its margins and padding
  as well as its reset (accepted, PM 1162; the cells, PM 1164; §9.6 (2)); for `display`, LC-3 takes over the source
  and changes no value (§9.2). LC-5 writes nothing for `dir`. `dir` has no compat `display` unit, at any base (rev 4.1
  had F4-2b land one).
- **(iv) The carve's wording.** In the core modes the carve of "the rules of §16.2-obsolete elements" includes `dir`'s
  own §15 rules other than the set's. It loses nothing: every one of them is a rule that names `ul` too (§4.5).
  `dir`'s `display` is not carved: it is "less `dir`'s" as the list-counter memo wrote it (rev 5).

**The outcome is unchanged**: `dir` has every rendering rule `ul` has, in the layers and the modes in which `ul`
has it, and `dir`'s rendering is core.

| Surface | Passage | Says | Reads as |
|---|---|---|---|
| Statement | D-6, `:232`–`:235` | "**`dir` resets with them, in the same sheet** (`ol, ul, menu, dir`) … For #408's status criterion that is a second exception beside `tt`, on a rung-1 ground (`tt`'s is reach)." | (i), (ii). The last sentence is withdrawn |
| Statement | §1.7's #408 row, `:533` | "a **second exception** … LC-3 … adds `dir` to them" | (ii), as rev 5 has it: `dir` is #408's second exception from S-dir's landing, for its `display` rule, with `listing`, `plaintext` and `xmp` beside it (the S-dir memo's §6; RD-6). LC-3 adds `dir` to no `ul` rule |
| Statement | §3's rows, `:706`, `:716` | "three selectors; `dir` joins them by §16.3.3"; "`dir` gets every rule `ul` has, in `ul`'s sheet … its `counter-reset` in LC-3 …, the other non-`display` units in LC-5; `display` is `IBP-ua-display`'s" | (i): three selectors, and `dir` by the equivalence. (iii): all of them in LC-3 **except `display`** (rev 5), which is `IBP-ua-display`'s as that memo says, and found built by S-dir |
| Statement | §3's HTML §16.2 row, `:715` | "obsolete attributes: `type on li elements`, `type on ul elements`; the `dir` element" — "classification input to P-1 (LC-5)" | (ii), (iii): the `dir` element is classified by D-5 here (non-conforming, so its own units are compat), and LC-5 classifies and writes nothing for it. The two `type` attributes stay LC-5's input (rev 3 missed this row; R3 Ax5 MIN-3) |
| Statement | the docstring rows, `:890`, `:893` | "HTML §16.3.3 for `dir` in the selector list"; "§16.3.3 for `dir`" | (i): §16.3.3 is cited on the equivalence's declaration, not on a selector list |
| Statement | §5's fact row, `:910` | "a UA rule in `UA_CSS` (`ol, ul, menu, dir`)" | (i) |
| Statement | §4.3's lead, `:937`–`:949` | "each `dir` rule lands beside the `ul` rule it mirrors … as a second exception beside `tt`"; "LC-3 lands `dir`'s `counter-reset` …; LC-5 the other non-`display` units; `display` is `IBP-ua-display`'s" | (i), (ii), (iii). Rev 5: "`display` is `IBP-ua-display`'s" reads as written (found built by S-dir; PM 1317 (f)3(a)), and "a second exception beside `tt`" stands for `display` |
| Statement | §4.3's unit rows U1, U3, U4, U6, U7, U9 – U11, `:953`, `:955`, `:956`, `:958`, `:959`, `:961`–`:963` | `dir`'s part of each: "`IBP-ua-display`'s", "LC-5", "`dir` in the same rule" | (iii): U3, U6 at LC-3 by the equivalence; **U1 as written** (rev 5: `IBP-ua-display`'s population, found built by S-dir; at LC-3 the equivalence takes over its source, not its value); U4, U9 – U11 follow `ul` at LC-5 with nothing written for `dir`; U7's rule is `ol, ul, menu` |
| Statement | the window rows, `:1155`, `:1158` | "The UA rule `ol, ul, menu, dir { counter-reset: list-item }`"; "`menu`'s and `dir`'s box rules sit on an inline box until `IBP-ua-display` gives them `display: block`" | (i). (iii), rev 5: for `dir`'s `display`, until S-dir, which precedes F4-0; `:1158` is true of that memo's base and is read as that |
| Statement | W-H5's row, `:131` | "(`dir` computes `display: inline`; no rule in either sheet)" | describes that memo's base; `dir` computes `block` from S-dir's landing (rev 5), before LC-3 and after it (§9.6 (2)) |
| Statement | F-12, `:1566`–`:1576` | "X's rules belong where Y's are" | by the equivalence, which is declared with the core registry; X's own §15 rules are compat units, **except `display` (and §15.3.5's `isolate`)** for the four X that have one (D-6 (a); rev 5). For `display`, F-12 is **followed** as written: each of the four rules is where its Y's is, in the core sheet, built by S-dir (the S-dir memo's §8.2). For the four other equivalences, §9.8 PF-7 |
| Obligation | §5.1's LC-3 row, `:986` | "The UA rule (`ol, ul, menu, dir`)" | LC-3 writes the rule on `ol`, `ul` and `menu`, and declares the equivalence; in that PR it removes `dir`'s `display` row of the §16.3.3 core set (rev 5; §9.2) |
| Obligation | §5.3 LC-3, `:1242`, `:1244`–`:1248` | "put `dir` in the UA rule (D-6)"; "LC-3 records `dir` as the second exception wherever its base states the criterion" | declare the equivalence. Rev 5: the exception is on record from S-dir (its comment at the rule), and F4-1b carries it into the set's declaration; LC-3 records it only where its base still states the criterion without `dir` (the S-dir memo's §4.6.1), and withdraws it for `display` when it removes the row |
| Obligation | §5.3 LC-5, `:1286`–`:1288` | "Each `dir` rule goes into the rule `ul` has, in `ul`'s sheet (§4.3: one selector list, no second copy of the rule text), `dir[type]` with `ul[type]`" | (iii): LC-5 writes nothing for `dir`; `ul`'s rules and `ul[type]`'s overlay reach it through the entry |
| Obligation | §6's W-H5 row, `:1387` | "stays: LC-3 (the rule covers `dir`)" | LC-3: the equivalence carries the rule to `dir` |
| Obligation | §10, `:2009` | "LC-3's UA rule (`ol, ul, menu, dir { counter-reset: list-item }`)" | the rule `ol, ul, menu { … }`, with the equivalence declared |
| Consequence | §1.2's DR-4 cell and #408 row, `:343`, `:348` | "Carved: … the rules of §16.2-obsolete elements (#408) less `dir`'s, which HTML §16.3.3 equates with `ul`"; "with `tt`'s reach exception and `dir` … outside the compat half" | (iv); and `tt` is inside the compat half (§4.2; PM 1163 / PM 1164) |
| Consequence | §9's user-ruling record, `:1924` | "(2) the rules of §16.2-obsolete elements (#408's compat sheet), less `dir`'s, which HTML §16.3.3 equates with `ul` (D-6)" | **annotated, not changed** — below |
| Consequence | §9's "kept as written" list, `:1955` | "#408's criterion, with `dir` as its second exception (D-6) and extended to hints by B" | **annotated, not changed** — below. (Rev 3 gave this row a "reads as" like the rows outside the record; R3 Ax5 IMP-6) |
| Consequence | §9's `IBP-ua-display` input lines, `:1963` | "HTML §16.3.3's five equivalences, `dir` among them (F-12)" | the sentence stays that plan's rung-1 input for where an X element's `display` rule is placed, with no limit added, and is recorded as **followed** for the four pairs that have a `display` rule (rev 5; the S-dir memo's §8.2, §8.3). Declaring the equivalences is not its work: `dir`'s is LC-3's, and the other four are §9.8 PF-7's |
| Consequence | §9's F-4 input line (4), `:1987`–`:1988` | "`dir`'s rules are in `ul`'s layer by HTML §16.3.3's "must" — #408's second exception … so a per-tag classification by status … cannot express it" | answered by D-6: the status classifies `dir`'s own units, and the equivalence expresses the rest |
| Consequence | F-9's slot text, `:1541`–`:1543` (and its ledger entry, `#11-ua-sheet-flow-relative-box-properties`, `:1968`) | "LC-5 adds `menu`'s and `dir`'s rules in the sheet's existing physical form and names them in the slot" | LC-5 adds `menu`'s; `dir` has `ul`'s, from LC-3. The ledger text is the PM's / pmo's to update (§9.5; R2 Ax5 MIN-3) |

The list-counter memo's changelog lines that mention the same text (`:2029`–`:2030`, `:2054`, `:2145`) are its
history and are not amended. Its D-6 invariant, "the rule's text, layer and modes do not change with the form"
(`:231`), holds for the rule as HTML §15.3.7 writes it, `ol, ul, menu { counter-reset: list-item }`. It does not
hold for the four-name selector list D-6 gave in the next sentence, which (i) replaces; rev 2 said the invariant
"holds as written" without that distinction.

**The annotation of `:1924` (PM 1168 Q2; amended under PM 1317 (f)2, and extended for the three by PM 1330).** That
line is inside the record of the user's ruling (PM 1152). The user's quoted words in that record (`:1917`) are kept as
they are. The clause "less `dir`'s" is the memo's wording, not the user's: what the user saw and ruled on was the
outcome, in the PM's summary of 2026-11-27 (as PM 1168 quotes it), 「dir は §16.3.3 が現行の仕様として「ul と同じに扱え」と求めているので、core
に残ります」. **Rev 4.1's annotation is withdrawn**: it had the wording "less `dir`'s" amended because this memo's model
carved all of `dir`'s own §15 rules. Under PM 1310 a core rule names `dir`, so the clause is true as written for
`display`.

**The annotation rev 5 carries** is reading A of PM 1317 (f)2 — a named exception for `dir`'s `display` — as extended
for `listing`, `plaintext` and `xmp` by PM 1330. Its text, the user's words beside it and the cell check are recorded
in the seam memo's §9.4 (12) (`dir`) and §9.4 (14) (the three), and are not restated here (the S-dir memo's RD-7).
What this memo states of it: D-6 keeps "an equivalent element's own §15 rules are compat units" for every other unit,
and names the four's `display` — and, by PM 1360, their §15.3.5 `isolate` — as the exception (D-6 (a)). For `dir` no
cell result the user saw changes, which is PM 1317 (f)2's condition for a PM-approved amendment. For the three the
results do change (their `display` is right in the core modes too), on the ground of PM 1330, a user decision; Layout
wrote that extension of the `:1924` annotation in its own memo PR (PM 1340 (4)), **which has landed: #839
(`ffd3c0c7`), at `:1963`–`:1984` of that memo on main** (rev 5.3; rev 5.2 had it as owed). The PM reports the
amendment to the user.

**The annotation of `:1955` (PM 1174).** That line is inside the same record (`:1915`–`:1961`; R3 Ax5 IMP-6), in
its "Kept as written" list: "#408's criterion, with `dir` as its second exception (D-6) and extended to hints by
B". It is treated as `:1924` is. The line is not rewritten and the user's quoted words (`:1917`) stay as they
are. The clause is the memo's wording: the user ruled the criterion — currently valid specification is core, the
rest is compat — and that it reaches hints (option B). The annotation, which the PM / pmo attaches to the record:
*the words "with `dir` as its second exception (D-6)" are amended under PM 1163 P2 and PM 1174. F-4 keeps #408's
criterion as one function of a feature's status, extended to hints by B, and it has no exception: `dir`'s core
rendering comes from the equivalence HTML §16.3.3 requires, which is a separate fact, and `tt`'s reach exception
is withdrawn (PM 1162, PM 1164; §4.2). The outcome the user ruled is unchanged.* One part of that annotation is
not wording: without `tt`'s exception the recorded carve (2) grows by `tt` in the core modes (Δ2). PM 1162 ruled
that growth inside PM 1152's carve, and PM 1164 confirmed its condition; the annotation cites both, so the record
does not read as if nothing moved. The PM reports this amendment to the user with `:1924`'s. **Rev 5**: the
annotation's words "it has no exception" and "`dir`'s core rendering comes from the equivalence" no longer hold for
`display`, for which `:1955`'s own wording, "with `dir` as its second exception (D-6)", is true as written since PM
1310. No ruling had drafted the amended annotation of `:1955` (PM 1317 (f)2 and PM 1340 (4) name `:1924`); rev 5
reported it to the PM (§9.6 (24)), and **PM 1362 (1)** ruled reading B: `:1955` is annotated with a named exception,
as `:1924` is, by one line in the `:1924` extension PR. **That line has landed with #839** (`:1986`–`:1988` on
main: "Read as the annotation above has it … The sentence stands as written"); this memo drafts it nowhere (rev 5.3).

**No cell outcome for `dir` changes** (PM 1163's condition; PM 1168's, under which a changed cell goes to the
user); §9.6 (2) checks each cell, and §4.5 shows why the carve of (iv) removes nothing. Rev 5: one cell's timing
changes and none's end value — `dir`'s `display` is right from S-dir's landing and not from LC-3's, by PM 1310, a user
decision (§9.6 (2)).

### §4.5 Every §15 rule that names `dir`, against `ul` (PM 1167 item 6)

PM 1167 accepts this memo's reading of P2's first constraint — §15's `dir`-subject rules are compat units — on
one condition: every such rule is paired with an identical `ul` rule, so that the core modes lose nothing through
the equivalence; a `dir`-only rule stops the work. The enumeration, over `webref body html rendering` (all of §15,
2026-11-27), is every line that has `dir` as a type selector or in an element list: `/usr/bin/grep -n -E '(^|[
,(])dir([ ,){]|$)'` over that output → 14 lines. Two are prose about the `dir` *attribute* (§15.3.5, "an input
element's dir attribute …"; §15.7.4); the other twelve are the selector lines of rules 1 – 11 below and §15.3.9's
element list, which three rules use. Control: the same pattern for `ul` → 13 lines (those twelve, and `ol, ul,
menu { counter-reset: list-item; }`).

| # | Section | Rule (the selector as the spec writes it) | Declarations | Is `ul` in the same rule? |
|---|---|---|---|---|
| 1 | §15.3.5 | `address, blockquote, …, th, dir, dd, dl, dt, menu, ol, ul, li, bdi, output, [dir=ltr i], [dir=rtl i], [dir=auto i]` | `unicode-bidi: isolate` | yes, the same selector list |
| 2 | §15.3.5 (ISO-8859-8 documents) | `address, blockquote, …, th, dir, dd, dl, dt, menu, ol, ul, li, [dir=ltr i], [dir=rtl i], [dir=auto i], *\|*` | `unicode-bidi: bidi-override` | yes, the same list |
| 3 | §15.3.7 | `dir, dd, dl, dt, menu, ol, ul` | `display: block` | yes |
| 4 | §15.3.7 | `dir, dl, menu, ol, ul` | `margin-block: 1em` | yes |
| 5 | §15.3.7 | `:is(dir, dl, menu, ol, ul) :is(dir, dl, menu, ol, ul)` | `margin-block: 0` | yes, in both compounds |
| 6 | §15.3.7 | `dir, menu, ol, ul` | `padding-inline-start: 40px` | yes |
| 7 | §15.3.7 | `dir, menu, ul` | `list-style-type: disc` | yes |
| 8 | §15.3.7 | `:is(dir, menu, ol, ul) :is(dir, menu, ul)` | `list-style-type: circle` | yes, in both compounds |
| 9 | §15.3.7 | `:is(dir, menu, ol, ul) :is(dir, menu, ol, ul) :is(dir, menu, ul)` | `list-style-type: square` | yes, in all three |
| 10 | §15.3.7 (quirks mode) | `li :is(dir, menu, ol, ul)` | `list-style-position: outside` | yes |
| 11 | §15.3.7 (quirks mode) | `:is(dir, menu, ol, ul) :is(dir, menu, ol, ul, li)` | `list-style-position: unset` | yes, in both compounds |
| 12 | §15.3.9 (quirks mode) | "any element with default margins that is the child of a body, td, or th element and has no substantial previous siblings" | `margin-block-start: 0` | yes: the "elements with default margins" list has `dir` and `ul` (§3.2) |
| 13 | §15.3.9 (quirks mode) | the same, "and is blank" | `margin-block-end: 0` | yes, the same list |
| 14 | §15.3.9 (quirks mode) | "any element with default margins that is the child of a td or th element, has no substantial following siblings, and is blank" | `margin-block-start: 0` | yes, the same list |

§15.3.9's fourth rule names `p` only. **Result: fourteen rules name `dir`, and each is one rule that names `ul`
with it — the same declarations, by construction. No `dir`-only rule exists**, so PM 1167's stop condition is not
met. In every position where a compound names `dir`, it names `ul` in the same `:is()` or list, so an ancestor
compound loses nothing either. The reverse is not symmetric and is what the equivalence is for: `ol, ul, menu {
counter-reset: list-item }` and the `ul[type=…]` hints name `ul` and not `dir` (D-6 (b)).

**Rev 5: two of the fourteen are core for `dir`, by the §16.3.3 core set** (D-5, D-6 (a)): rule 3, `display: block`
(S-dir's), and rule 1, §15.3.5's `unicode-bidi: isolate` (its writer is `#11-dir-attribute-ua-rule-in-core`). PM 1167
item 6's condition is unaffected: it guards the carve against a `dir`-only rule, and a rule placed in core for `dir`
loses nothing in any mode. The other twelve stay compat units of `dir`'s own (rule 2 with the ISO-8859-8 slot as its
receiver), and the pairing above is what makes their carve lose nothing.

### §4.6 The seam with IBP's lane — the seam memo's (PM 1224); form B is the record

**The seam is `docs/plans/2026-11-compat-member-handoff-seam.md`** (§0.1). PM 1224 (a user decision) gave the hand-off
of the compat elements to one small plan, to which this memo and IBP only refer. That memo owns: which elements are
compat members and how the list is read (its §4.1); who lands them — **S-1**, the five members' `display` rules in the
legacy sheet, with no predecessor and before F4-0 (its §4.2, §5.1); the form of a compat rule by the writer's base
(its §4.3); that no pin and no flip event exists on a member's document-tree cell (its §4.4); the writer of a late
member (its §4.5); that a compat element inside a shadow tree is `IBP-ua-display`'s bounded repair, placed by that
plan's own decision (its §4.6); and the input lines for `IBP-ua-display`'s plan (its §8.2). The core rules of `dir`,
`listing`, `plaintext` and `xmp`, and S-dir, are the S-dir memo's. This section restates none of it.

**What this memo keeps on the subject** (the seam memo's §8.1, last paragraph): the move of the legacy sheet's rules
onto compat handlers, now of eight subjects (F4-2a); Δ1, conditional (§1.5); the registry's reach in every tree (D-8);
`tt` (Δ2); and the freeze from F4-0 on (D-16), whose opening for a late member is the seam memo's §4.3, second row,
and whose exception for the four is the S-dir memo's RD-2.

**What this memo owes that seam, and where rev 5 carries it:**

- *The edges* S-1 → F4-0 and S-dir → F4-0: F4-0's row and the order (§5.1).
- *The census* records the legacy rules of eight subjects, each with a second witness inside an author shadow tree,
  and the four's `block` with a document-tree and a shadow-tree witness (§5.2).
- *The sibling PRs' cells.* F4-1b deletes S-1's sheet-level cell T-S1-b with `ua_stylesheet`, and S-dir's T-SD-c with
  `UA_CSS`; the placement check and the set's test take their place. F4-2a rewrites or deletes
  `legacy_ua_obsolete_only` with the constant and keeps its four absence assertions as a check on the compat registry.
  T-S1-a, T-S1-c, T-S1-d, T-SD-a and T-SD-b name no sheet and pass unchanged through both slices; each slice names
  that among its checks (§5.3).
- *IS8*: a shadow-tree cell that `IBP-ua-display`'s repair made right stays right across F4-1b and F4-2a, in whichever
  form the repair was built (D-8; I24).
- *No sentence of this memo names the form of that repair or rules one out* (the seam memo's §4.6 (i); PM 1243). Rev
  4.1's sentences that did are removed and not replaced: "the `walk.rs` hunk IBP's text allows for is not built", "one
  mechanism, Δ1", "compat reach is Δ1's", "Δ1 is the one builder of every such repair", "So it adds no sheet to the
  shadow list".
- *The two lists of the compat sheet's subjects in `ua.rs`* (`:111`–`:114`, `:249`, at `f648708f`), which S-1 cannot
  edit: F4-1b, which rewrites the file, completes or removes them (§5.3).
- *One line of this memo's approval record set*: the re-point of S-1's two comments that name PF-5 through this memo,
  to PF-5's registered slot ID (§9.3).

**The record.** Rev 3's amendment record of IBP (withdrawn, PM 1174) and the form B text of rev 4 and rev 4.1 — one
deriver, the members as A102 divergences pinned by their exposers, F4-2b as the flip event, the own-deferral counts,
form B's lens — are this section at `b70053aa` (`:1415`–`:1536`). They are superseded for the compat members by PM
1224 and are not restated. What survives of form B is in the seam memo, in IBP's own terms: `IBP-ua-display` is the
one deriver, and IBP is not amended.

---

## §5. Slices

### §5.1 The set

| Slice | What lands | Decisions | Deletes | Gate |
|---|---|---|---|---|
| **F4-0** | The census (tests only): the computed result of every existing UA default, pinned; each rule tested on a witness that matches it, with the tree position and the at-rule condition it needs; each state-dependent unit tested on an element that meets its writer's precondition, or recorded unreachable; the source census; the probe ratchet over the hint generator; the pinned rule set of the legacy sheet — **the rules of eight subjects** (`strike`, `big`, `center` and the five members S-1 landed), each also witnessed inside an author shadow tree — and the pinned feature set of the core sheet, which holds **`dir`, `listing`, `plaintext` and `xmp` as four recorded subjects that are not current**, with their `block` in the document tree and inside a shadow tree (§5.2, §6.1; D-16's exception) | D-12, D-16 | — | this memo's approval (it proceeds now, independent of `IBP-classify`: OQ-3 B, PM 1162); **S-1 landed and S-dir landed** (rev 5: the edges S-1 → F4-0, the seam memo's §4.2, and S-dir → F4-0, the S-dir memo's RD-3; two small PRs with no predecessor, unordered against each other) |
| **F4-1a** | The trait without its dead half: the facets with no reader are deleted (OQ-1 (a)) | D-14 | the plugin `CssRule`, `default_style` and its two values; the dead facets `create_element` / `ElementData`, `parse_behavior` / `ParseBehavior`, `accessibility_role` / `AccessibilityRole` and the plugin `Attributes` alias; the six sample handlers' sample bodies | F4-0; **`IBP-classify`'s first nested PR landed** (k7: OQ-3 ruled B by PM 1162, amended to B′ by PM 1862, rev 5.5; an approved plan of that PR is not its landing) |
| **F4-1b** | The registry as the cascade's source of UA rules. The UA-default shape for rules (`UaDefaults`, `UaRule`, `HtmlFeatureStatus`, `layer_of`, a contribution's spec level — all (NEW)), added to the element registry `IBP-classify`'s first nested PR connected (k7); **both builds with their checks**: the core build, and the compat install function (NEW) in `elidex-dom-compat`; core handlers for every *current* subject of `UA_CSS`, with its rules as their units; **the HTML global contribution**, with the lookup step that reads it and its pinned population (D-3), holding whatever rule with no element subject `UA_CSS` has at this PR's base; **`tt`'s compat handler, installed** (Δ2); **the §16.3.3 core set**, with the four `display` units it holds at this base, its two checks and the test that pins its rows (D-5; the four rules are not moved to compat); the lists of the compat sheet's subjects at `ua.rs:111`–`:114` and `:249`, completed or removed with the file's rewrite; the cascade reads UA-origin candidates from the registry, in every tree; the shell's two policy readers pass a registry. Types, built-ins, the reader, the install and the deletion land in **one PR** | D-1, D-2, D-3, D-5 (the status, both checks, the set), D-6 (a), D-7, D-8 (the tree half; the namespace keys), D-9 (rules), D-10 (rules), D-15, §4.2 | `UA_CSS`, `ua_stylesheet`; the trait's `spec_level()` method | F4-1a |
| **F4-1c** | The namespace key's reach (Δ3), if the census allows it | D-8 (the namespace half) | — | F4-1b |
| **F4-1d** | The deprecation record (NEW; population empty): its shape, the install's admission of `Deprecated`, the check that a record sits only on a `Legacy` contribution, and the test that pins the empty population | D-5 (`Deprecated`) | — | F4-1b. The user's ruling on the sentence for design doc 07 §7.6, which it waited for (PM 1211: not the PM's to rule), is given: approved (PM 1226 (user); §9.6 (16); rev 5.1) |
| **F4-1e** (rev 5.1; after F4-3b since rev 5.3) | D-1's forced value (NEW): the kind in `UaDefaults`, with its condition a member of the `ElementFact` set F4-3b created; the step that writes it as the computed value, after `adjust_display`; T-FORCE; and the test that pins its population — empty, unless `IBP-ua-display` built the `audio` force first, which F4-1e then moves, adding the *exposing a user interface* member with it | D-1 (the third kind; the stage and the order), D-5 | the earlier form of the `audio` force, if `IBP-ua-display` built one before F4-1e | **F4-3b** (k19; rev 5.3: rev 5.2 had F4-1b), and through it F4-1b. It keeps its name, which PM 1377 and the owed IBP annotation use, although it now lands after the F4-3 node |
| **F4-2a** | The legacy sheet's rules as units of compat handlers — eight subjects: `strike`, `big`, `center` and the five members S-1 landed — which then reach shadow trees by the registry (Δ1, for the cells still wrong at its base). The F4-2 node's one PR since rev 5 | D-8 (compat reach of the legacy rules) | `LEGACY_UA_CSS`, `legacy_ua_stylesheet`; the `extra_ua_sheets` parameter | F4-1b. It waits for nothing outside the program (PM 1211). |
| **F4-3a** | The hint origin (Δ5): hints leave author origin for the author presentational hint origin, compared before context | D-9 (hints) | — | F4-0. **It lands ahead of `IBP-classify` if its plan shows that it touches neither the `HtmlElementHandler` connection nor the per-element unit model** (PM 1167 item 3): it fixes the origin in the existing cascade path, which in code depends only on F4-0. If its plan finds it needs the handler, it stays behind `IBP-classify`'s first nested PR (k7; "behind `IBP-classify` under Order B" until rev 5.5); its gate is then the F-4 slice that lands what it needs, which its plan names (F4-1b at the earliest), and k10 holds either way. (Rev 3 added "and lands after F4-2", which PM 1167 item 3 does not say; R3 Ax5 MIN-6) |
| **F4-3p-dir** | The §3.2.6.4 module in `elidex-form-core` (NEW) and the three-valued first-strong function in `elidex-bidi` (NEW); the generator's `dir=auto` arm re-pointed onto the module; the moved walk's differences from HTML's algorithm, as mapping deltas its plan names | D-4 (the fact), D-14 | the generator's own walk (`collect_descendant_text` and its recursive helper); the two-valued `first_strong_direction` and its `elidex-text` re-export (B26) | F4-0, on PM 1167 item 3's condition (below; §9.6 (15)) |
| **F4-3p-tbl** (the F4-3p-ecs node's first PR; rev 5.1) | The cell's-table query in `elidex-ecs` (NEW); the generator's `cellpadding` walk and `ancestor_table` re-pointed onto it | D-4 (the fact) | the generator's four-parent walk; the private `ancestor_table`, if the two are one algorithm (§1.8) | F4-0, on PM 1167 item 3's condition; ahead of `IBP-classify` on this base's facts (the table below; rev 5.5.2) |
| **F4-3p-src** (the node's second PR; rev 5.1) | `img`'s dimension-attribute-source query in `elidex-ecs` (NEW); the generator's `img` arm re-pointed onto it | D-4 (the fact) | — | F4-0, on PM 1167 item 3's condition; ahead of `IBP-classify` on this base's facts (the table below; rev 5.5.2) |
| **F4-3p-dim** | The dimension form and the dimension-value parser in `elidex-plugin`; the generator and the ignoring-zero form call them there | D-4 (the form) | the private copies in `elidex-dom-compat` | as F4-3p-dir |
| **F4-3b** | Hint mappings: `HintMapping`, `HintDep`, `ElementFact` (of which it is the one creator, with the path that fills a declared fact: D-1, rev 5.3), `HintInput`, the hint sink (NEW); every arm of the generator as a mapping on its element (overlays for obsolete attributes of current elements, the `font` handler), reading the facts and the form the three prerequisites landed; the hint side of the HTML global contribution, with the `dir` mapping as its first hint member; the current-status family moved to **core** (OQ-2 ruled (i'), PM 1162, as restated by PM 1163 P1; Δ4): `width` / `height` on `embed`, `iframe`, `object`, `video` and (new) `input` in the Image Button state, on `img` from its dimension attribute source, and the `dir` attribute; `canvas`'s dimension hint removed (Δ6), or in k9's wait branch kept as a compat overlay; MathML's global contribution with its `dir` mapping, and HTML's `dir` mapping HTML-only (Δ7; k11); `center`'s centering as a hint (Δ9; k12); the `dir` mapping's `unicode-bidi` (Δ10; k14); the mapping deltas its plan names (D-12); the cascade calls mappings through the lookup; the crate edge `elidex-style → elidex-form-core` (§1.1; rev 5.1) | D-3 (the hint side), D-4, D-5, D-10 (hints), D-14 | `get_presentational_hints`; the `hint_generator` parameter; both `no_hints`; `elidex-dom-compat`'s dependencies it leaves unused | F4-3a, F4-2a, F4-3p-dir, F4-3p-ecs, F4-3p-dim |

**The division is this memo's decision, not each plan's option** (R1 Ax3 IMP-6). Rev 1 had F4-1 as one node that
"may" be divided. F4-1 is five PRs (F4-1e added in rev 5.1), F4-2 is one (F4-2a; rev 5) and F4-3 is six (F4-3p-ecs
cut in two in rev 5.1, below), each with its own plan-memo and
`/elidex-plan-review`. Below and above, "F4-1", "F4-2" and "F4-3" without a letter name the node, that is, all of
its nested PRs, and "the F4-3 plans" are the plans of F4-3a, the three prerequisites and F4-3b. "F4-3p-ecs" is
likewise the node of F4-3p-tbl and F4-3p-src (rev 5.1), so that PM 1211 (15) and the earlier text that name it still
point at both.

**F4-2 is one PR, F4-2a** (rev 5; PM 1224). Rev 4.1 divided the node in two under OQ-4 (b) (PM 1211) and had a table
here that said which half each earlier "F4-2" named. F4-2b is deleted with the seam, so every "F4-2" in a ruling or in
earlier text names **F4-2a** — D-14, k2, k4, k8 and k12, PM 1173 (11), and F4-3a's test sheet "until F4-2" — with two
exceptions that name nothing of this program any more: PM 1174's "F4-2 lands those rows" and "F4-2 as the flip event"
(superseded, PM 1224), and the part of PM 1167 item 1's "after F4-2" that concerned `IBP-ua-display`'s members
(narrowed by the seam memo's §4.3 and §9.4 (1), (7)). The letter is kept so that the rulings and the two sibling memos
that write "F4-2a" still point at the PR; "F4-2b" is retired and not reused. §4.3's record is owed with F4-2a's
landing, for Δ1.

**What this section's test gives, and what it does not** (rev 4.1; PM 1211 on (d)). F4-3p-dir, F4-3p-ecs,
F4-3p-dim and F4-1d, the slices rev 4 cut, are per-PR slices under this umbrella, and so are F4-2a and the slices
rev 5.1 cut, F4-3p-tbl, F4-3p-src and F4-1e.
CLAUDE.md *Edge-dense work* applies to each as to any other slice: each gets its own per-PR plan-memo and its own
`/elidex-plan-review` before code. **A slice is a terminal unit only after that review has passed** under the
approved umbrella, which is the base case the rule below states. The test in the next paragraph argues that a
slice is narrow. It does not make one terminal.

**Why each nested PR is a terminal slice** (rev 3, R2 Ax3 IMP-5; the test re-applied in rev 4, R3 Ax3 IMP-1,
MIN-4). The rule (`.claude/skills/elidex-plan-review/SKILL.md`, "When to invoke"): work that binds three or more
intersecting invariant axes is divided under an umbrella, and the recursion's base case is a narrowly scoped
per-PR slice that has passed its own plan-review under the approved umbrella; that such a slice touches the same
subsystem again is not a trigger to divide it again. That is all the base case says. It sets no number of axes
for one slice, in either direction, and rev 3's "it is terminal, whatever the number of axes it touches" claimed
more than the rule gives. "Narrowly scoped" is tested here by a question of this memo's own: **can the slice be
cut again without one of three faults** — a type or path on main that nothing reads (a dead window), one source in
two forms at once (I14), or a unit declared with a status it does not have — **and with pieces that a review or the
order would see apart**: pieces with different gates or predecessors, or on different axes of §2? ("On different axes" means that the
sets of axes the pieces touch differ. Sharing one axis does not make two pieces one review, because a review then
checks cells in one of them that the other does not have; rev 5.5.2, PM 2026-12-19.) A cut without a
fault whose pieces share their gate, their predecessors and their axis divides one kind of work by count, and
narrows nothing a review checks or the order uses; the test does not require it. This second half is new in rev 5.1
(R4 Ax3 IMP-6): rev 4.1 stated the faults only, said "where a cut without a fault exists, the slice is cut", and
then kept F4-3p-ecs, F4-3p-dir, F4-1a and F4-2b whole although each had such a cut. **The test is applied in both
directions.** Where a cut passes both halves, the slice is cut. Where none does, the slice is as narrow as this
program can make it, and its own plan-review still judges whether it can be reviewed as one PR (the last bullet).
Rev 3 used the test only to show that slices could not be cut. Applied the other way, it cuts these:

- **Out of F4-3b, three prerequisites** (R3 Ax3 IMP-1). The generator already reads the two tree facts, by walks
  of its own, and already calls the dimension form. So a fact query, or the form's move, has a reader on the day
  it lands: the generator, re-pointed onto it. The generator is still one source in one form (I14), and no unit
  exists yet to carry a status. What had held all three inside F4-3b was D-12's wording in rev 3, which let only
  "F4-3b's plan" name a mapping delta; D-12 now lets each F4-3 plan name its own.
- **Out of F4-2, the deprecation record** (F4-1d; R3 Ax3 MIN-4). The record reads nothing of the legacy sheet's
  move. And while it sat in F4-2, the install F4-1b lands admitted a `Deprecated` level that nothing could
  produce.
- **Not out of the legacy sheet's move, any more** (rev 5). Rev 4.1 cut the compat members out as F4-2b. They are in
  the legacy sheet from S-1, so they are part of that one source and move with it in F4-2a.
- **F4-3p-ecs into F4-3p-tbl and F4-3p-src** (rev 5.1; R4 Ax3 IMP-6). The two queries have different readers (the
  `cellpadding` walk with `ancestor_table`; the `img` arm), so either lands with its reader and no fault. And
  their axes differ (rev 5.5.2; until then the reason was gate question (ii), which k6 (a) has since answered). Both
  touch G. F4-3p-tbl also touches D and E: it makes one relation of two climbs that find different tables today
  (`get_cellpadding_hints` climbs up to four parents by tag string and stops at a shadow root; `ancestor_table` climbs
  through at most one table section and requires the HTML namespace), with the tree-model census rows and the cell
  after a table fixup that go with it (§5.3). F4-3p-src climbs nothing at this base.
- **Out of F4-1b, the forced value** (F4-1e; rev 5.1; R4 Ax2 IMP-3). It reads nothing of the core sheet's move, is
  not a cascade candidate (I33), and lands with its reader and a pinned population, as the deprecation record does.
  **It is not folded into F4-3b, which it now follows** (rev 5.3; k19): F4-3b is one source moved, the hint
  generator, and the forced value is a kind with one reader on axis A, with a gate of its own behind F4-3b; a review
  and the order see them apart, and F4-3b's move needs nothing of it.

What the test keeps whole, with the cut it rejects (rev 5.1; R4 Ax3 IMP-6):

- **F4-3p-dir.** Its cut would land the three-valued first-strong function first, with the generator's `dir=auto`
  arm (`presentational.rs:445` at `f648708f`) re-pointed onto it, and the module second, which deletes that arm's
  walk and call: the arm is then written in one PR and rewritten in the next, a two-step where a one-step without a
  fault exists (the rule below). Landing the function with no reader is a dead window.
- **F4-1a.** Its two deletion groups (the rule facet `default_style` and the plugin `CssRule`; the dead facets and
  the `Attributes` alias) share their gate (the landing of `IBP-classify`'s first nested PR, k7), their predecessors and their axis (F), and
  neither has a reader: a cut passes the first half and fails the second.
- **F4-3p-dim.** Its two functions move as one conversion with one gate (ahead, below) on one axis (G); the same.
- F4-2b, the fourth slice round 4 named, is deleted (rev 5).

One two-step the test does not remove: `center`'s rule moves as it is in F4-2a and is rewritten as a hint in F4-3b
(k12). Each one-step has a fault. Converting it in F4-2a turns c22 wrong unless F4-3a has landed, and the only
hint form at that point is the generator. Leaving `center` out of F4-2a's move leaves the legacy sheet in two
forms. So the rule is: a two-step is rejected where a one-step without a fault exists (the `dir=auto` walk, which
F4-3p-dir replaces where it is), and accepted where none does.

- **F4-1a** touches axis F only.
- **F4-1b is one source, the core sheet, moved into the form.** It touches A, B, C and D because a UA sheet has
  all four properties, not because four pieces of work were put together. Every smaller cut fails the test. The
  types and built-ins without the cascade's reader are a dead window. The reader without the deletion of `UA_CSS`
  puts the core sheet in two forms. The core sheet without `tt`'s compat home leaves three choices, each a fault:
  give `tt` a status it does not have, exempt it from the build's check, or drop its rule, which turns production
  c6 wrong (R2 Ax3 IMP-1) — and a compat home is the install function and the readers' choice of registry. (Rev 5: for
  the four's `display` units a named exemption from the check is the decided form, because a user decision places them
  in core, D-5; `tt` has no such decision, so the same exemption for it stays a fault.) The
  core sheet without the HTML global contribution leaves a rule with no element subject without a home, in the
  order where one has entered `UA_CSS` (I26). What rev 2 had in F4-1b that the core sheet does not need is taken
  out: the pseudo-element route (I16) and the equivalence table (LC-3). What remains is large by the count of
  rule units only; the move is mechanical and its equality test proves it (§5.3).
- **F4-1c** is one outcome delta on axis E.
- **F4-1d** is one fact, elidex's removal schedule, on axis B.
- **F4-1e** is one kind, the forced value, with its one reader, on axis A (I33); its condition's inputs put it on
  G and J as well (I34, I35; rev 5.3), as one condition and not as a second piece of work.
- **F4-2a** is one source, the legacy sheet, moved: eight subjects' rules of one kind.
- **F4-3a** is the cascade-origin axis PM 1163 P4 adds, on one comparator.
- **F4-3p-dir, F4-3p-tbl, F4-3p-src, F4-3p-dim** are each one query, one module or one conversion with its present
  reader re-pointed (F4-3p-dir's module with the first-strong function it is built on, above). Each is on axis G
  (what a hint reads), F4-3p-tbl on D and E as well (above), and none touches a cascade position, a status or the
  registry.
- **F4-3b is one source, the hint generator, moved into the form.** Its arms cannot move in halves (k5; I14).
  What can be cut is cut: the origin (F4-3a), the facts and the dimension form (the three prerequisites), the
  aspect-ratio forms (PF-4). No integer parser is this program's to land or to move: the one implementation exists
  (§1.8; rev 5.3, where rev 5.2 had "every integer parser" cut out to LC-3 and PF-4's lander). What remains with the move are the deltas that are
  properties of it, each ruled or forced by a cell: Δ4 (the family's layer follows its status the moment a
  mapping has one), Δ6, Δ7 (k11), Δ9 (k12) and Δ10 (k14). If F4-3b's plan-review finds that too much for one
  review, the PM re-slices before code; this memo does not pre-divide the mapping deltas, whose members do not
  exist yet.

**The gate of the three prerequisites** (confirmed on a condition: PM 1211, (15)). Each depends in code only on
F4-0. PM 1167 item 3's condition is applied **to each of their PRs separately** (four since rev 5.1: F4-3p-dir,
F4-3p-tbl, F4-3p-src, F4-3p-dim): a slice may land ahead of
`IBP-classify` only if it touches neither the `HtmlElementHandler` connection nor the per-element unit model. One
that needs to stays behind `IBP-classify` under Order B, and its gate is then the PR that lands what it needs,
which its plan names. Rev 4 said that none of the three touches either, from the list of crates they edit. That
list decides it for one of them. For each, which it is, or the question its per-PR plan answers first.

**"Ahead of" and "behind `IBP-classify`", read by k7 since rev 5.5** (PM 1862). PM 1167 item 3 and PM 1211 ruled the
condition when the node was one PR, and the condition is unchanged: this paragraph, F4-3a's row above, the table
below and §9.6 (6) and (15) keep the rulings' words. What "behind" names is the PR that supplies what the slice
needs, which its plan states. For the handler connection or the per-element unit model: `IBP-classify`'s first
nested PR, and then the F-4 slice that lands the unit (F4-1b at the earliest). For F7's `input@type` mapping: the
first nested PR. For F7's widget, devolvability and button-layout facets where the first nested PR leaves them, and for F4's identity facet, F6, F8, F16 or F10: the later nested PR that supplies it — and since every
slice named here precedes F4-3b, that answer would put LC-3 behind a later nested PR, so the plan reports it to the
PM before code (k6).

| Slice | Which it is | The deciding question for its per-PR plan |
|---|---|---|
| F4-3p-dim | **ahead**, on this base's facts. It moves two free functions, `push_dimension_attr` and `parse_dimension_value` (`presentational.rs:196`, `:240`), into a conversion module of `elidex-plugin` and re-points their callers. It adds nothing to the trait, the registry or a handler, and no unit type exists yet | its plan shows, at its base, that no item of the trait, the registry or `handlers/` names the moved module. If one must, it stays behind |
| F4-3p-dir | **not decided here** | Step 1 of HTML §3.2.6.4's *auto directionality* asks whether the element is an auto-directionality form-associated element, which depends on an `input`'s type state (§1.1). The generator's walk has no such test today (`presentational.rs:426`–`:475` reads descendant text only), so the module adds one. IBP gives "every production site that maps an `input@type` string to a kind or a predicate" to `IBP-classify`'s one mapping in `elidex-plugin`, on the seam it connects (F7, IBP `:1177`). **Does the module get the type state without adding such a site**, from a component that already holds it? (Rev
5.1, R4 Ax1 MIN-1: the nearest is `FormControlState.kind`, derived by `from_tag_and_type_attr` in the module's own crate,
read with `TagType` because `<button>` and `<input type=submit>` share a variant; §1.8. Whether reading it adds a
"site" in IBP F7's sense is the plan's question.) **On this base's facts `kind` does not hold it** (rev 5.5.2): `from_type_str` maps `image` to `TextInput`
(`#11-input-type-keyword-state-mapping`), and HTML's list of these elements has no Image Button, so a module that read
`kind` would give `<input type=image dir=auto>` a direction from its value. "Ahead" needs a component that tells the two apart. If there is one: ahead. If it must map the `type` string itself, or needs `IBP-classify`'s mapping: behind `IBP-classify`'s first nested PR, which lands that mapping (k7; rev 5.5) |
| F4-3p-tbl, F4-3p-src (the F4-3p-ecs node; each answers for itself since rev 5.1) | **ahead**, on this base's facts (rev 5.5.2). (i) Neither query tests an element's kind by a route `IBP-classify` moves onto the seam: F4 answers replacedness (k6 (b)), and F7 carries the `input@type` mapping and the widget, devolvability and button-layout facets (IBP `:1177`), none of which is the kind of a cell, a row, a section, a `table` or an `img`. (ii) `img`'s dimension attribute source does not read the image-request state (k6 (a)) | its plan shows, at its base, that its query reads only what §1.1's row names. If it needs more, k6's backstop |

A slice that stays behind **the first nested PR** takes an ordinary wait: it changes no cell and no other slice's gate: all four PRs still
precede F4-3b (k15), which is behind `IBP-classify`'s first nested PR in any case (k4, k7). A slice that would stay
behind a **later** nested PR is the other case (rev 5.5): it would move F4-3b's gate, and LC-3's with it, behind that
PR, and so behind E3 or E31 if one of them attaches to it (k7 item 7). So it is reported to the PM before code and is not taken as an ordinary wait (k6). They are unordered
against F4-3a and against one another, and all five precede F4-3b (k10, k15).

**No dead window, applied evenly** (R1 Ax3 MIN-2; R2 Ax3 MIN-6; R3 Ax3 IMP-3). Every PR lands a type together
with its reader, and nothing lands for a user that does not exist yet. So: the equivalence table and the
matcher's input for it land with LC-3, their first user, and never in F-4; the pseudo-element route lands with
the first UA rule that has a pseudo-element (I16); each fact query lands with the generator re-pointed onto it.
**Three** registry members land with a reader and a **pinned population that may be empty**, which is not a dead
window, because the reader runs at every resolution or every install and the pin is a test: the HTML global
contribution, with the lookup step that reads it (F4-1b; D-3); the deprecation record, with the install's
check that reads it (F4-1d); and the forced value, with the step that writes it (F4-1e; D-1). Rev 3 applied R2's
finding to the first of these and not to the second, and the first then had no home in one order; rev 5.1 added the
third and left this list at two (R5 Ax3 MIN-1). **What may be empty is a population, never the closed set a member
names its condition from**: `ElementFact` lands with three members that production mappings declare (F4-3b), and a
later member lands with its first declarer (D-1), so no arm of the path that fills a fact is unreachable in
production. LC-3 follows F4-3b (k6; §9.2).

**The program has no "last slice"; its completion condition is §10** (rev 5.3; R5 Ax3 MIN-2). Rev 5 said "the
program's own work is done when F4-3b has landed", which was never true of the order: F4-1c is unordered against
F4-3b (k11), F4-1d is ordered against F4-1b alone (k16), and F4-1e follows F4-3b (k19). F4-3b's landing is LC-3's
gate (k6) and the point at which §6.3's grep reaches 0, and nothing more. The slot
`#11-ua-defaults-in-html-element-handlers` closes when every line of §10 holds, F4-1c's (or its slot record),
F4-1d's and F4-1e's among them, and not at F4-3b's landing.

### §5.2 Why this order: the window table

**The census (F4-0).** Population, defined by the property under test — "every UA default elidex applies" — not by
a list of known cases:

- **Sources** (rev 3; R2 Ax3 IMP-4). The population of *sources* is itself derived: every sheet that enters the
  cascade at UA origin at any entry, in the document's list and in each shadow tree's list, and every hint
  source, and every forced value (D-1; rev 5.1). At this base that is the core sheet, the legacy sheet and the
  generator (B5, B7, B8, B23), and no forced value: `audio`'s force is not built (`git grep -n -i '"audio"' <base> --
  crates/css crates/layout crates/core/elidex-plugin crates/dom/elidex-dom-compat` → one line at both bases,
  `elidex-style/src/walk.rs:107`, a tag in `element_subject`'s list, which forces no value; control: the same command
  with `"video"` → non-zero). A forced value
  that exists at a census's base, in whatever form, gets a cell for each value of its condition, at each entry,
  taken through the production writer of the condition's input and recorded unreachable where an entry has none
  (I35; rev 5.3). The census
  takes the UA-origin sheets from the cascade's own inputs for its fixtures, so a source of a new kind — a UA
  shadow sheet CV-details lands before F4-1b (§7.4) — is in the population when it exists, and F4-1b moves it
  with cells. A check also pins the sites that construct a UA-origin sheet (B23: two); a third site fails it until
  the census names the source. F4-0's plan picks the mechanism of both; the requirement is that no UA-origin
  source can exist outside the census.
- **Rule units, each with a witness that matches** (rewritten in rev 4; R3 Ax2 IMP-4; I28). For every selector of
  every rule in every UA-origin source, the census derives one **witness**: an element, in a tree built for it,
  that the selector matches. The witness satisfies four things, each derived from the parsed rule and the state
  table, and none listed by hand:
  1. the subject compound (tag, required attributes);
  2. the precondition of the production writer of each state the selector tests (the next item);
  3. the **tree position**: for each combinator, the ancestor or sibling its other compounds require, built
     around the subject (`table > form` needs a `table` parent); and for a rule of a UA shadow sheet, an element
     inside a UA shadow tree whose host is of the declaring kind, with that host (`:host summary` needs a
     `summary` inside `details`' UA shadow tree; a `<summary>` in the document does not match it). **A tree position
     has a writer, as a state does** (rev 5.1; R4 Ax2 IMP-1). A combinator's ancestor or sibling is built with the
     DOM's ordinary insertion, which every entry has. A UA shadow tree is built only by its production writer —
     CV-details' instantiation, which instantiates the template "on every creation path" (E26 memo `:231`) — on a
     host created by a production path, never by hand: a hand-built tree would repeat `:visited`'s problem, a
     structure no production path builds (I22). **At `fda881fb` that writer does not exist**: there is no UA shadow
     root (B14), `attach_shadow` rejects `details` (`VALID_SHADOW_HOST_TAGS`,
     `crates/core/elidex-ecs/src/dom/shadow.rs:76`), the matcher's `Descendant` and `Child` arms stop at a shadow
     root (`crates/css/elidex-css/src/selector/matching.rs:35`–`:37`, `:49`–`:51`), and the cascade passes no host for
     a UA-origin sheet (`crates/css/elidex-style/src/cascade/mod.rs:312`–`:316`); these lines are the same at
     `f648708f`. So at F4-0's base a rule of a UA shadow sheet has no witness, and the derivation **fails the census**
     for it, as for a selector form it does not know. The positive case — a UA shadow sheet rule whose witness
     matches, and whose deletion changes the census — lands with the first UA shadow sheet, in the PR that lands
     that tree's writer and the matcher's `:host` non-subject compound for UA-origin sheets (E26 memo `:929`, "built
     by CV-details"): CV-details, or F4-1b if it moves a sheet CV-details landed first (§1.6, §9.4);
  4. the rule's **at-rule condition**: the witness of a rule inside `@media` is resolved with the condition true,
     and once more with it false, where the rule must not apply. **The condition's input must exist** (rev 5.1; R4
     Ax2 MIN-3): `MediaEnvironment` (`crates/css/elidex-css/src/media/types.rs:277`) has no scripting field at this
     base (`git grep -n -i scripting <base> -- crates/css` → 0 lines at `fda881fb` and `f648708f`; control: `git
     grep -c -w width <base> -- crates/css/elidex-css/src/media.rs` → 132), so a `@media (scripting)` rule cannot be
     resolved with its condition true, and fails the census. Whoever lands such a rule lands its input with it; at
     this base that is `IBP-ua-display`, whose population has `@media (scripting) { noscript { … } }`.

  **The census asserts, with the matcher, that each witness matches its rule**, before it records anything. A
  rule for which the derivation can build no matching witness, because it has a selector form or an at-rule the
  derivation does not know, **fails the census**. It is never recorded as a rule that does not match. Rev 3
  derived the element from the subject compound and the states alone. That is right for every rule at this base
  (B6: no combinator, no at-rule, no UA shadow sheet) and wrong for three rules other programs may land before
  F4-1b: CV-details' `:host summary`, and `IBP-ua-display`'s table `form` rule and `@media (scripting) { noscript
  }`. For each, rev 3's witness would not have matched, the cell would have recorded the rule's absence, and
  deleting the rule would have changed nothing.
- **States** (rewritten in rev 3; R1 Ax2 IMP-1, IMP-2; R2 Ax2 IMP-1, IMP-2; I22). A selector that tests an element
  state can only be tested on an element its state's writer accepts, and the selector does not say what that is.
  So the census has a **state table** as input, one row per state a UA selector tests, and a selector that tests
  a state with no row fails the census:

  | State | Production writer | The writer's precondition on the element | Where it runs | Census |
  |---|---|---|---|---|
  | `:link` | `set_link_state` (B18) | an `a`, `area` or `link` with `href` | every entry, before the cascade | the element gets `href`; a production cell at every entry |
  | `:visited` | none: `set_link_state` *removes* it under the same precondition (B18) | — | — | **unreachable**; see below |
  | `:disabled` | the creation-time writers of `elidex-form` (B18 (1), (2)) | an HTML form control with the `disabled` attribute, or inside a disabled `fieldset` and not in its first `legend` | the shell pipeline only (B18 (4)) | the element gets the attribute (and a second element the `fieldset` ancestor); the census runs the writer at **every** entry before resolving, so that the entries are compared on UA defaults; a production cell for a **static DOM** |

  A state no production writer can leave set is recorded **unreachable**, with the command that shows it. It gets
  two things in place of a production cell. A *forced-state cell*, taken **where no writer runs**: the test sets
  the state component on a census element that meets the selector's other requirements (an `<a href>`) and
  matches the unit's selector with the matcher directly (`matches_in_context`, below the walk), then pins the
  unit's declarations from the parsed rule. It does not resolve through an entry, because the walk's writer would
  erase the state first (B18). Deleting `a:visited` still fails the census. And a *pinned unreachable list*: the
  test asserts that, with every production writer run, no census element has the state after a walk; when a
  writer appears, that assertion fails, and the unit then gets a production cell. **The table does not claim more
  than it tests**: `:disabled` has no writer for a later attribute change (B18 (3)), so its cells say nothing
  about a control disabled or enabled after creation.
- **Hint arms.** For every arm of the hint generator (B8), the element with its key attribute at a valid value, at
  zero, at an unparsable value and absent, and at each keyword the arm accepts; and the related-element cases
  (`cellpadding` on the cell's `table`, including a cell of a table nested in a `table[cellpadding]`; `dir=auto`
  over descendant text). The generator is a `match`, so these cells are listed by reading, and the probe below
  checks the list.
- **The probe ratchet for hints** (R1 Ax3 IMP-3; rebuilt in rev 3, R2 Ax3 IMP-3; its dimensions and its cost
  fixed in rev 4, R3 Ax3 IMP-4). The listed cells cannot see a new generator arm, and under Order B the window
  before mappings have declared keys is long (shorter under B′, k7, and open until F4-3b all the same; rev 5.5). A
  probe of the generator's behaviour closes it.
  - *Vocabulary* V: every string literal in every source file under `crates/dom/elidex-dom-compat/src/`, found by
    walking the directory at test time (301 at this base, B27; 306 at `99032917`, where N is 146: §0.3a Dr-6). It
    is the crate's module scope, not one file, so
    a touch-time split of `presentational.rs` (838 lines; 914 at `99032917`) keeps its literals in V. *Names* N ⊂ V: the literals
    that can be a tag or an attribute name at all — lower-case ASCII letters, digits and hyphens (158 at this
    base). N is bounded by what the position can hold, not by how the source uses a literal.
  - *Dimensions.* A probe point is (subject tag *t*, position *p*, tag at that position *u*, attribute *a*, value
    *v*). *p* is the subject itself, or its ancestor at depth 1 – 4 (the generator's deepest walk, `:673`); at the
    subject, *u* = *t*. **The ancestor's tag is a dimension.** Rev 3 left it undefined, and the generator's one
    ancestor read fires only for a `td` or `th` under a `table` (`:673`–`:700`), so rev 3's recall control failed
    on this memo's own `cellpadding` cell. *t*, *u* and *a* range over N. *v* ranges over **all of V** and a
    fixed set F of numeric, percentage and colour forms: an arm that accepts only keywords compares against
    literals of the same source, so its keywords are in V (`push_align_attr`'s `center`, `push_valign_attr`'s
    `top`; a new `br[clear=left]` would be too). Rev 2 probed one value, to which such an arm gives no output.
  - *Probe.* At a point, the generator is called on the subject with *a* = *v* set on the element at *p*, and its
    output is compared with the attribute absent.
  - *Cost, and the only reductions allowed.* The full product is |N|² · |V ∪ F| points at the subject (about 8 ×
    10⁶ at this base) and |N|³ · 4 · |V ∪ F| at the ancestors (about 5 × 10⁹), which no test suite runs. One
    reduction is fixed here, **saturation over the attribute dimension**: the element at *p* carries every name
    of N as an attribute, all at *v*, in one call; only where the output differs from the bare tree are the
    names removed one at a time to find which ones the output depends on. That leaves |N| · |V ∪ F| calls at the
    subject (about 5 × 10⁴) and |N|² · 4 · |V ∪ F| at the ancestors (about 3 × 10⁷), plus the removals. **V is
    never trimmed** (that would undo rev 3's keyword fix), and N is never narrowed by how the source uses a
    literal (a `match` pattern, an argument of `attrs.get`), which would define the population by the code under
    test. F4-0's plan measures the probe's wall time in the test profile. If the saturated probe is too slow for
    the crate's suite, the plan stops and brings the measurement to the PM; it does not trim silently.
  - *Ratchet*: a point with a differing output must have a census cell for its (*t*, *p*, *u*, *a*).
  - *Recall control*: the points the probe finds must include every listed hint cell's (*t*, *p*, *u*, *a*). For
    `cellpadding` that is (`td`, an ancestor at each depth a `table` can be at, `table`, `cellpadding`), and the
    same for `th`. If the source moved, shrank or could not be read, V loses literals, the probe loses points,
    and this assertion fails. An unreadable directory is a failure, not a skip.
  - *Stated blind spots*: an arm whose tag, attribute or keyword is not a string literal in that crate's source
    (a name built at run time, or a constant of another crate); an arm that needs two attributes at two different
    values, or whose output the presence of another attribute suppresses (the saturated call sets every name to
    one value); and a read of something other than an attribute of the element or of those ancestors. Today that
    last one is only `dir=auto`'s descendant text, which has its listed cells; from F4-3p-dir it is the module's
    other inputs too (§1.1), which get theirs in that PR. Two more (rev 5.1; R4 Ax3 MIN-2): **the ancestors other
    than the one at *p*** are a fixed filler that F4-0's plan names — an element with a `TagType` that is not a
    `table`, since the generator's walk stops at a parent with no `TagType` and at the first `table`
    (`presentational.rs:673`–`:700`), so another filler would change what the probe sees; and **an arm that reads two
    ancestors** (a cell of a table nested in a `table[cellpadding]`) is outside a single-position probe. The second
    is covered by the listed nested-`cellpadding` cell (Hint arms, above).

  From F4-3b on, the population is derived from the mappings' declared dependencies, facts' related-element inputs
  included.
- **The two pinned sets** (D-16). The legacy sheet's parsed rules are pinned at F4-0: a rule added to `LEGACY_UA_CSS`
  fails the census, unless it is a late member's, added with the pinned set extended in the same PR (the seam memo's
  §4.3). **The set has the rules of eight subjects** (rev 5; the seam memo's RD-8): the five members S-1 landed —
  `basefont`, `noembed`, `noframes`, `param`, `marquee` — and `strike`, `big`, `center`. **Each of the eight has a
  second witness inside an author shadow tree**, built by `attach_shadow` on a permitted host (`div`), and the census
  records the value its base gives there: wrong, unless `IBP-ua-display`'s repair has landed, in which case right (the
  seam memo's §8.1, R1 U2). I28 alone gives a witness a tree position only where a combinator or a UA shadow scope
  needs one, so without this line neither Δ1 nor an earlier repair would be a change the census sees. Six of the eight
  are cells of `IBP-ua-display`'s population (the members' and `center`'s); `strike` and `big` are this program's c5
  alone. These are records of existing values and not pins (§0.1). For `UA_CSS` the pin is the set of **features its
  selectors name**, each with the evidence of its status (§1.3): the subject tags (77 *current* ones, each found by
  `webref element html <tag>`; `tt`, which is not, recorded as the one member F4-1b moves to compat; and **`dir`,
  `listing`, `plaintext` and `xmp`, which are not either, recorded as the four members F4-1b keeps in the core
  layer**, by the §16.3.3 core set — rev 5; the S-dir memo's RD-2; evidence: its SB5, PM 1292, PM 1310, PM 1330);
  every attribute a selector tests, with its element (`type` on `input`; `dir`, a global attribute, in `bdo[dir=…]`);
  every subject compound with no type selector (none at this base); and every at-rule wrapper (none at this base).
  **For the five recorded subjects that are not current, the pin also holds the properties their rules declare** (rev
  5; this memo's addition, §9.6 (23)): `font-family` for `tt`, `display` for each of the four. A feature pin alone
  would let a rule `dir { margin: … }` through once `dir` is a recorded subject, and D-16's exception is for the set's
  rows only; the one other property the set names, §15.3.5's `unicode-bidi: isolate`, is added to the pin by the PR of
  `#11-dir-attribute-ua-rule-in-core` that lands that rule, if it lands inside the window. The census records each of
  the four's `block` with a document-tree witness and a shadow-tree witness (c25). A rule that names a feature outside
  the set fails the census until the feature is added with evidence that it is *current*, or under D-16's second
  exception. So, the four's `display` apart, neither a rule of a non-conforming element nor a rule that tests an
  obsolete attribute of a current element (`img[align]`) can enter the core sheet in the window (R3 Ax3 MIN-2).
- **A negative population**: an unknown HTML tag; a foreign-namespace element whose local name is one a rule names
  (the Δ3 measurement); and a foreign-namespace element that carries each key attribute of a mapping that applies
  to every element — at this base `dir`, on an SVG and on a MathML element, at `ltr`, `rtl` and `auto` (Δ7; rev 2
  had no such element, R2 Ax2 IMP-4).
- Each of the above in the document tree and inside an author shadow tree. For hints, also on a shadow host with a
  `:host` rule and on a slotted element with a `::slotted()` rule setting the hinted property (Δ5's cells).
- Under `BrowserCompat` and `BrowserCore` through the shell's `re_render`, through `resolve_styles`, and through the
  print entry (`build_paged_pipeline`, which only tests call: B12).

Recorded per cell: the `ComputedStyle` fields that any UA default's declarations write (the property set is derived
from the units, not listed). The artifact is a committed snapshot. **Ratchet**: the test fails when a rule has no
witness that matches it, when a selector tests a state with no row, when a probe point has no cell, when either
pinned set differs, or when a UA-origin source is not in the census — so a program that adds a UA default between
F4-0 and F4-3b adds its cell in the same change. From F4-1b on the rule population is derived from the registry,
and from F4-3b on the hint population is. **Negative controls**, shown in F4-0's PR; each must fail the census:
deleting one rule of `UA_CSS`; deleting `a:visited` (the forced-state cell); deleting one arm of the generator;
adding an arm keyed on a numeric value; adding an arm keyed on a keyword only; adding one rule to `LEGACY_UA_CSS`;
adding to `UA_CSS` a rule whose subject is not in the pinned set; constructing a third UA-origin sheet;
pointing the probe at an empty directory (the recall control); and, new in rev 4: adding to `UA_CSS` a rule on a
pinned subject that tests an attribute outside the pinned set; adding to the generator an arm that reads an
attribute of an ancestor whose tag no listed cell uses; and, on a test sheet run through the same derivation,
deleting a rule that has a combinator and deleting a rule inside an at-rule (each must change the census, which
shows that its witness matched it). Twelve in all.

**Windows.** W0 = `fda881fb` with the census; W0a = after F4-3a, **where F4-3a lands ahead of F4-1** (PM 1167 item
3); W1 – W3 = after F4-1 (a – c), F4-2a, F4-3b. **Where F4-3a does not land ahead of F4-1** (its plan found that it
needs the handler), W0a is W0, and F4-3a lands in a window of its own between W1 and W3 (k10). In that window
every cell reads as the column to its left, except c18 and c19, which read as their W0a column (right, Δ5); c17
and c22 do not change in it. Rev 3 had no column for that boundary and put Δ5 in W3 (R3 Ax3 MIN-6). The other
nested PRs land in windows of their own, and what each changes in this table is: F4-1d and F4-1e, nothing (F4-1e
lands after W3, k19, and moves a forced value outcome-preserving if one exists); F4-3p-tbl, F4-3p-src and
F4-3p-dim change none unless their plans name a mapping delta; F4-3p-dir changes only the `dir=auto` cells its
plan names, in `BrowserCompat`, where alone the hint applies before F4-3b. "right" /
"wrong" are against the spec value; "carved" is the recorded carve (§0.1); "=" repeats the cell to its left.

| # | Cell | W0 | W0a | W1 | W2 | W3 |
|---|---|---|---|---|---|---|
| c1 | a core rule's result (document tree; every mode; every entry, with the state writers run) | right | = | right | right | right |
| c2 | a core rule's result inside an author shadow tree | right | = | right | right | right |
| c3 | `strike` / `big` / `center` rule, document tree, `BrowserCompat` (the five members' are c23) | right | = | right | right | right |
| c4 | the same, `BrowserCore` / `App` and the `resolve_styles` entry | carved | = | carved | carved | carved |
| c5 | a legacy-sheet rule **inside a shadow tree**, `BrowserCompat` — eight subjects: `strike`, `big`, `center` and the five members | wrong (B7), or right if `IBP-ua-display`'s repair has landed (six of the eight are its cells; the census records whichever its base gives) | = | as W0 | **right (Δ1**, for the cells still wrong at F4-2a's base) | right |
| c6 | `tt` monospace, `BrowserCompat`, document tree and shadow tree | right | = | right (k1: its compat unit is installed, and reaches every tree) | right | right |
| c7 | `tt` monospace, `BrowserCore` / `App` and the `resolve_styles` entry | right | = | **carved (Δ2)** | carved | carved |
| c8 | an obsolete-attribute hint (`table[bgcolor]`, `tbody[bgcolor]`, `td[align]`, `img[border]`, `font[color]`, …), `BrowserCompat`, any tree | right | = | right | right | right |
| c9 | the same, `BrowserCore` / `App` and `resolve_styles` | carved | = | carved | carved | carved |
| c10 | `width` / `height` on `img` / `video` / `embed` / `object` / `iframe`, `BrowserCompat` | right | = | right | right | right |
| c11 | the same, `BrowserCore` / `App` and `resolve_styles` | wrong (list-counter memo's N-6) | = | wrong | wrong | **right (Δ4)** (OQ-2 ruled (i'); F4-3b derives the cells, §5.3) |
| c11i | `width` / `height` on `input` in the Image Button state, every mode | wrong (no mapping exists) | = | wrong | wrong | **right (Δ4)** |
| c11c | `canvas`'s computed `width` / `height` from its attributes | `BrowserCompat`: wrong (a dimension hint the spec does not give, B22). Core modes: right (no hint) | = | same | same | **right in every mode (Δ6)**: no dimension hint. In k9's wait branch: as W2 — the hint is kept as a compat overlay, so `BrowserCompat` stays wrong (not a hazard) and the core modes stay right |
| c11u | `canvas`'s used size, with `width` / `height` attributes and no author size | `BrowserCompat`: the attributes' size (the right size, reached through the wrong hint). Core modes: what layout gives a `canvas` without the hint — F4-0 measures it | = | same | same | **must not turn wrong (k9)** |
| c11a | `aspect-ratio` from `width` / `height` on `canvas`, `img`, `video`, `input` (Image Button) | wrong in every mode (no property, B20) | = | wrong | wrong | wrong — right when §9.8 PF-4's receiver lands. Wrong before and after: not a hazard of this program |
| c12 | the `dir` attribute's `direction` on an HTML element, `BrowserCompat` | right value (as a hint, not a UA rule) | = | same | same | same |
| c13 | the same, `BrowserCore` / `App` and `resolve_styles` | wrong (N-7) | = | wrong | wrong | **right value (Δ4)**, still as a hint, not a UA rule. The UA-rule position stays `#11-dir-attribute-ua-rule-in-core`'s |
| c13i | the `unicode-bidi` the `dir` attribute gives an element with no UA rule for that property (`<span dir=rtl>`, `<span dir=RTL>`; spec: `isolate`, §15.3.5's `[dir=rtl i]`) | `BrowserCompat`: right, `isolate` (from the hint, which matches the value case-insensitively). Core modes: wrong, `normal` | = | same | same | **right in every mode (Δ4)**. **Must not turn wrong in `BrowserCompat`, the upper-case value included (k14)** |
| c13b | `<bdo dir=rtl>`'s `unicode-bidi` (spec: `isolate-override`, §15.3.5's `bdo, bdo[dir]`) | `BrowserCompat`: **wrong, `isolate`** — the hint beats `bdo`'s UA rule (B25, B17), so the override is lost. Core modes: `bidi-override`, the sheet's text (`ua.rs:105`): a wrong value, with the override in effect | = (in its own origin the hint still beats a UA rule) | same | same | **the value of `bdo`'s rule, in every mode (Δ10, k14)**: `bidi-override` while the sheet's text says so, and never `isolate`. That the text is not `isolate-override` is a defect of the rule's text, moved verbatim (§9.5) |
| c14 | list numbering from `start` / `reversed` / `value` (the bake; every mode) | as the list-counter memo's tables have it | = | unchanged | unchanged | unchanged |
| c15 | a foreign-namespace element whose local name an HTML rule names | gets the HTML rule (B11) — wrong by HTML §15's `@namespace` | = | **Δ3**: no HTML rule, if the census shows no cell right at W0 turning wrong; else unchanged | as W1 | as W1 |
| c15s | `<svg dir=rtl>` (and `ltr`, `auto`): `direction` from the attribute | `BrowserCompat`: wrong — a hint for an attribute SVG 2 does not define (B24, §3.2). Core modes: right (no hint) | = | same | same | **right in every mode (Δ7)**: no hint. **Must not turn wrong in the core modes (k11)** |
| c15m | `<math dir=rtl>` (and `ltr`): `direction` from the attribute | `BrowserCompat`: right (MathML Core §2.1.4). Core modes: wrong (no hints) | = | same | same | **right in every mode (Δ7)**, from MathML's own mapping. **Must not turn wrong in `BrowserCompat` (k11)** |
| c15mu | `<math dir=rtl>`'s `unicode-bidi` | `BrowserCompat`: wrong, `isolate` — MathML Core's mapping sets `direction` only and its UA sheet sets no `unicode-bidi` (§3.2). Core modes: right (no hint) | = | same | same | **right in every mode (Δ7)**: the MathML mapping sets `direction` only (rev 3's c15m recorded `direction` alone and left this change unnamed; R3 Ax2 MIN-2, Ax4 MIN-3) |
| c15ma | `<math dir=auto>` | `BrowserCompat`: wrong — a first-strong `direction`, where MathML's `dir` has only `ltr` and `rtl`. Core modes: right (no hint) | = | same | same | **right in every mode (Δ7)**: no hint — as c15s |
| c16 | two UA-origin rules setting one property on one element at one specificity (the order cells of §6.2) | winner by sheet order | = | same winner | same | same |
| c17 | an author rule of specificity 0 (`*`) in the outermost context against a hint; an inline style against a hint; a UA rule against a hint | author wins; inline wins; hint wins | same | same | same | same |
| c18 | a shadow tree's `:host` rule against a hint on the host (`<div align=center>` as a shadow host, `:host { text-align: left }`), `BrowserCompat` | **wrong**: `center`, the hint wins (B17) | **right (Δ5)**: `left` | as W0a | as W0a | right |
| c19 | a `::slotted()` rule against a hint on the slotted element (`<table bgcolor=red slot=s>`, `::slotted(table) { background-color: blue }`), `BrowserCompat` | **wrong**: red | **right (Δ5)**: blue | as W0a | as W0a | right |
| c20 | `a:visited`'s declarations | **unreachable** in every mode and entry (B18); the forced-state cell, taken at the matcher, holds them | = | unreachable | unreachable | unreachable |
| c21 | `input:disabled` and its siblings, on a **static DOM**, at each entry with the creation-time writer run | right | = | right | right | right |
| c22 | `<center slot=s>` slotted under `::slotted(center) { text-align: left }`, `BrowserCompat` | right: `left` (the centering is a UA rule, and any author rule beats it) | = | right | right | **right** (Δ9: the centering is a hint, and the hint origin loses to the author rule; k12) |
| c23 | the computed `display` of the five compat members, document tree, `BrowserCompat`: `basefont`, `noembed`, `noframes`, `param` (spec: `none`), `marquee` (`inline-block`) | **right**: S-1 landed their rules before the census (the seam memo's §5.1), which records them. No PR pins one of these cells | = | right | right (F4-2a moves the rules; T-S1-a, -c, -d pass unchanged) | right |
| c24 | the same, `BrowserCore` / `App` and `resolve_styles` | carved (PM 1152's carve (2)), before F4-2a and after it | = | same | same | same — not a hazard of this program |
| c25 | the computed `display` of `dir`, `listing`, `plaintext`, `xmp` — every engine mode, every entry, document tree and inside an author shadow tree (rev 5) | **right (`block`)**: S-dir's core rules, landed before the census, which records them with both witnesses | = | **right**: F4-1b holds the four units core by the §16.3.3 core set and does not move them to compat (I30; T-SD-a, T-SD-b pass unchanged) | right | right. After W3: right through LC-3 (`dir`) and PF-7's receiver (the three), which take over the source and change no value |

**The deltas.** Δ1 (c5; the cells still wrong at F4-2a's base) and Δ3 (c15) turn wrong cells right. Δ2 (c7) grows the
recorded carve by `tt` in
non-production modes, at W1 (§4.2; ruled inside PM 1152's carve, PM 1162 / PM 1164). Δ4 (c11, c11i, c13, c13i)
turns wrong cells right at W3 (OQ-2 ruled (i'), PM 1162; PM 1163 P1). Δ5 (c18, c19) turns wrong cells right at
W0a, or in F4-3a's own window (PM 1163 P4; PM 1167 item 3). Δ6 (c11c) turns a wrong cell right at W3 (PM 1163
P1), under k9. **Δ7** (c15s, c15m, c15mu, c15ma; PM 1168 Q3), at W3, is the namespace half applied to the `dir`
mapping: SVG elements and `dir=auto` on MathML stop getting a hint no spec gives them; MathML's `ltr` / `rtl`
mapping, which MathML Core §2.1.4 does give, becomes a core mapping of its own; and that mapping sets `direction`
only, so the `unicode-bidi: isolate` the generator added on MathML elements goes (c15mu). It is Δ3's rule for an
attribute-keyed unit, with one exception to "foreign elements get no HTML unit": the foreign namespace's spec
states the mapping itself. **Δ8 is retired** (rev 5): it was the compat members' `display` units at F4-2b (PM 1174);
S-1 lands those rules before the census, so they are no delta of this program, and c23 is right from W0. The number is
not reused. **Δ9** (c22; PM 1168 Q5, PM 1173 (11)), at W3: `center`'s centering leaves the UA origin for
the hint origin, where HTML §15.3.3 puts it. No computed value the census holds changes; the position does, and
c22 stays right because F4-3a has landed (k12). **Δ10** (c13b; R3 Ax2 IMP-1), at W3: the `dir` mapping no longer
beats a UA rule's `unicode-bidi`. In `BrowserCompat` `<bdo dir=rtl>` goes from `isolate`, with the override
lost, to the value of `bdo`'s rule; in the core modes it keeps that value, where the move of the mapping to core
(Δ4) would otherwise have taken it away. Rev 3's rule that a cell going from one wrong value to another is no
hazard would have let that loss through, so Δ10 is fixed here and not left to F4-3b's plan to find. The mapping
deltas of D-12 are named by the F4-3 plans. No cell that is right in a window is wrong in the next.

**Δ3's rule.** D-8's key includes the namespace at rung 1. Whether F4-1c applies the restriction is decided by the
census, not by preference: F4-0 records c15's cells. If none of them is right at W0 for a reason the restriction
removes (for instance a foreign element whose own language asks for the very declaration the HTML rule happens to
give it), F4-1c lands the restriction and the cells turn right; the PR also records, on
`#11-html-element-type-tests-without-namespace` (L3's slot, ledger `:1704`), that the
UA-default lookup is no longer one of its sites (R1 Ax5 MIN-4; the PM's / pmo's to apply). If some are, the
restriction lands with whatever supplies those elements' own defaults, the one lookup site carries the pointer to
that slot (list-counter memo rev 3.7 (`f619a19b`) §7 F-14) until then, and LC-3's W-NS cell is pinned by LC-3 on
that same site (§9.2). In both cases there is one site. c15m is the known case of the second kind, for an
attribute-keyed unit; there the supply is known (MathML Core §2.1.4), so Δ7 lands it in F4-3b without waiting
(k11).

**Constraints** (each a cell that another order would turn wrong, or a code predecessor):

- **k1** — `tt`'s rule leaves the core sheet in the PR that lands its compat handler, the install and the lookup
  that reaches every tree (F4-1b). Otherwise c6 turns wrong: in a shadow tree if the compat unit did not reach it
  (#408's regression), or everywhere if `tt` had no home (R2 Ax3 IMP-1).
- **k2** — the legacy sheet is deleted in the slice that lands its rules as compat units (c3). F4-2a.
- **k3** — the census precedes the first move (D-12).
- **k4** — the registry's UA-default shape and the install (F4-1b) precede the legacy rules' move onto compat
  handlers (F4-2a), which precedes the mappings on those handlers and the overlays carrying hints (F4-3b): code
  predecessors.
- **k5** — the generator is deleted in the slice that lands the last mapping (c8; I14: a source is wholly in one
  form).
- **k6** — F4-3b precedes LC-3 (the list-counter program's gate, PM 1153); F4-1 alone does not unblock it, because
  LC-3's hints need mappings (F4-3b) and its `dir[type]` overlay needs the install (F4-1b). Through k7, LC-3 – LC-6
  therefore also wait for `IBP-classify`'s first nested PR, **and for nothing else of that node: not for E3 and not
  for E31** (rev 5.5; PM 1862. Until rev 5.4.1: "for `IBP-classify`, and through it for E3 / E31").
  **The chain, followed through** (rev 5.5). LC-3 ← F4-3b ← {F4-3a, F4-2a, F4-3p-dir, F4-3p-tbl, F4-3p-src,
  F4-3p-dim} (k4, k10, k15); F4-2a ← F4-1b ← F4-1a ← {F4-0, the first nested PR} (k4, k7); F4-0 ← {S-1, S-dir}
  (k18). F4-1e is behind F4-3b (k19) and is not in the chain. What F4-3b itself consumes of IBP's is the registry
  and its lookup, and the `input` type state its Image Button mapping tests, which is F7's mapping: both are the
  first nested PR's. F4-3b's `canvas` part can wait for IBP F14, and LC-3 does not wait with it (k9). So on every
  edge this memo decides, no slice in front of LC-3 consumes a fact of a later nested PR.
  **Three questions that could have added such an edge** (rev 5.5.1; the architect's review of rev 5.5, adopted by
  PM 1877). Two are answered here, and no per-PR plan reopens them:
  - (a) **Does `img`'s dimension attribute source read the image request state (F6's, on which E31 sits)? No.** Only
    *update the source set* writes it (HTML §4.8.4.3.9, steps 4.1 and 5.12). What decides its value is the `img`, the parent
    `picture`, the attributes of its `source` children, the environment and the supported MIME types. No state of an
    image request is among them, and parsing `srcset` resolves no URL, so E31's data is not read either. (The
    algorithm as a whole reads more: `sizes=auto` reads layout and the image's natural size. That reaches the source
    size and never this value; the writer's lander has both.)
    **F4-3p-src waits for no writer of this value.** Until one exists its query returns the `img` itself, the spec's
    initial value. That is right for an `img` with no `picture` parent or no selected `source` that has `width` or
    `height`. For the others it is **a defect against HTML** (§4.8.4.3.1 and *update the image data* step 2 run source
    selection whenever the element or its relevant attributes change): `<picture><source srcset=a width=100 height=50>
    <img src=b width=10 height=10></picture>` gives 10 × 10 where HTML gives 100 × 50. The generator has the same
    defect at this base, so no right cell turns wrong. The receiver is `#11-img-responsive-source-selection`, and
    F4-3p-src's and F4-3b's plans pin no such cell as right. Whoever lands the writer, whichever program that is and
    however it divides its work, re-points the query to its record in the same PR and records the source in a type
    `elidex-ecs` can name (§1.1's row); the slot's text carries both duties (PM 1890).
  - (b) **Do F4-3p-tbl or F4-3p-src need F4's identity facet? No.** F4 answers whether an element is replaced (IBP
    `:1174`). The relation from a cell to its table asks only for the kinds of table parts, and the dimension
    attribute source is a recorded state that asks for no kind (§1.1). Neither asks for replacedness, and neither kind
    is F7's, so no wait for the first nested PR follows either (§5.1's table).
  - (c) **The Image Button mapping's clause after the type state**, "that either represents an image or that the user
    expects will eventually represent an image" (§1.3), stays F4-3b's decision: HTML does not define its second
    half. The nearest rule is §15.4.2 Images, which renders the same element by "has reason to believe that the image
    will become available" and "does not expect this to change"; F4-3b's plan answers both sections by one
    predicate, or says why they differ. If that plan needs a request state that is not in F4-3b's base, the supplier
    is not a nested PR of `IBP-classify` (F6 is `img`'s request, IBP `:1176` and `:1365`; none of them supplies an
    `input`'s). The receiver is `#11-input-image-state`. **That choice has a known cost**: the Image Button state
    obtains its image from `src` encoding-parsed "relative to the element's node document" (HTML §4.10.5.1.19), so
    whoever supplies the request state reads the document base URL, and LC-3 could wait for E31's data again. Whether
    to wait is the PM's; that the URL is read is HTML's.

  **Backstop**: a plan in front of LC-3 that finds, against the above, that it needs a fact that neither its base
  nor `IBP-classify`'s first nested PR supplies does not take the wait silently. It names the supplier and the fact and reports to the PM before code, because the edge could
  put LC-3 back behind E3 or E31, which PM 1862 removed.
- **k7** (rewritten in rev 5.5: **PM 1862**, 2026-12-19, amending PM 1162's OQ-3 = B to B′; §7.6) — **`IBP-classify`'s
  first nested PR precedes F4-1.** This is a program order, not a cell, and it is the one place this memo states the
  order against `IBP-classify`: every other sentence points here.
  - **The two terms, defined once.** `IBP-classify` is a node of IBP, and its plan-memo divides it into nested PRs
    under IBP's own node rule (IBP `:1373`–`:1385`; PM 1862 item 1). **`IBP-classify`'s first nested PR** is the one
    that connects the `HtmlElementHandler` seam — the registry of handlers, the lookup key, the home of the
    built-ins — and lands F7, with a production reader, and that reads neither E3's nor E31's data. **The later
    nested PRs** are the rest of the node: F7's widget, devolvability and button-layout facets where the first one leaves
    them (item 3), F4 (its identity facet and the composed query), F6, F8, F16 and the consumption of F10, to which E3 and E31 attach. The names and the exact cut are the `IBP-classify` plan-memo's,
    checked by its plan-review; this memo chooses neither and uses only these two terms. IBP's sentences that the
    node connects the seam (IBP `:1365`, `:1200`) are kept as written: the node connects it, in its first nested PR.
  - **What k7 supplies to F4-1**: one trait, one registry and one lookup that production code reaches (I12), which
    F4-1 extends. Nothing else of the node is a predecessor of F4-1 — not F4's facets, F6, F8, F16 or F10 — and so
    neither E3 nor E31 is.
  - **What the first nested PR's plan shows** (PM 1862 item 3; its acceptance conditions, each of them). If that
    plan cannot show one, the question returns to the PM, whose next ruling is then on Order A (§7.2), which amends
    IBP's clause and so has a user gate.
    1. **No E3 or E31 data.** It reads neither. It builds no substitute route for an image's URL, and it does not
       treat a Window-only migration as E31 supplied: either would touch the user's decision (2′) (IBP `:1422`)
       and the order the ruling names as R43-B, the base-URL program before the `IBP-classify` PR that consumes it.
    2. **A production decision uses the result of the handler lookup**: focus → one query in `elidex-ecs` (§1.8) → HTML's
       `input` handler → the canonical mapping (the reader the ruling names is DOM focus's hidden-`input` predicate).
       Re-pointing the call to a free function does not connect the registry. The branches that exist there today —
       a non-element, an element of the same local name in a foreign namespace, ASCII case — are cells of the
       migration.
    3. **F7 is the decision that every production `input@type` mapping becomes one** (IBP `:1177`; its Appendix B
       is where the re-measurement starts). Moving focus's two sites alone does not discharge it. Of the widget,
       devolvability and button-layout facets, each one the first nested PR does not consume is left, by name, to a
       later nested PR.
    4. **The trait, the registry and the lookup are one** (I12). A static lookup for focus alone, with the cascade
       left to build another later, is not admitted. I19 (§2, with its choices) is
       decided by the first nested PR.
    5. **For each input line of this memo's connection contract** (D-3, D-5, D-6, D-7, D-8, D-15 and I18; §9.4),
       its plan states either the form it admits, or that it declines the line, with the reshape and the
       verification cells that then fall to F4-1b (§5.3), or to LC-3 for D-6, whose table LC-3 lands. I18 is not
       declinable: it binds the whole node, and no reshape in F4-1b restores it. I19 is decided, not declined (rev
       5.5.2).
    6. **It adds no F4 consumer and no F5 writer** (IBP's I1, `:1379`–`:1381`). F4's identity facet is not placed
       while nothing reads it.
    7. **E3 attaches to the PR that first uses F10, and E31 to the PR whose image-URL resolution and loader use the
       common base URL** (IBP `:1382`–`:1384`; IBP and the ruling call it "F6's step 13", and in today's *update the
       image data* it is step 14, with the failure in step 15). E4 and E7 release nothing downstream before their fact
       is supplied. The node's plan-memo shows this in its list of edges. If a later nested PR is divided further, the
       plan that divides it shows it again, and its plan-review checks it (rev 5.5.2).
  - **F4-1a's base is the landing of the first nested PR.** A finished plan draft of it, or an approved one, does
    not count as passing k7. F4-1a's first step checks items 1 – 4 and 6 on the landed code (§5.3; rev 5.5.2).
  - **A slice of this program that consumes a fact a later nested PR supplies waits for that PR**, by the same
    rule: an edge binds to the supplier of its fact. k7 replaces "`IBP-classify`" by "the first nested PR" only for
    the connection, the lookup and F7's `input@type` mapping; an F7 facet left to a later nested PR (item 3) binds to
    that PR (rev 5.5.3). F4-1e's reading of F16's query is k19's. No slice in front of LC-3 has such
    an edge on what this memo decides, and k6 takes up the three
    questions that could have added one.
  - **F4-1 and the later nested PRs are unordered.** They do not all add to the seam (rev 5.5.2): F4's identity and
    F7's facets are classifications on it (I12; §7.4), F6 is a component, F16 an ECS query, and F8 an input the cascade
    writes. No production read of either side lacks its writer in either order, and whichever lands second is written
    on the other's landed form. **One contact**: F8's writer sits in the cascade that F4-1b and F4-3a rewrite, and css-ui-4
    §7.2.1 tests author-origin declarations, the origin F4-3a moves hints out of. Whichever of F8 and F4-3a lands second
    shows the cell of a hint on a widget's disabling property (none exists at this base).
  - F4-0 is not gated by k7, and F4-3a is not if it meets PM 1167 item 3's condition (§5.1); the same condition is
    applied to each of the F4-3 prerequisites separately (PM 1211; §5.1's table, with what "behind" names there).
  - Until rev 5.4.1 this constraint read "`IBP-classify` precedes F4-1 (OQ-3 ruled B, PM 1162)". B is kept as the
    record (§7.3), and B′ is the current ruling (§7.6).
- **k8** — from F4-0 until F4-2a deletes it, the legacy sheet's rule set is frozen, and no rule of a non-conforming
  element enters the core sheet (D-16; PM 1163 P6; PM 1167 item 1). This binds other programs in the window,
  `IBP-ua-display` and CV-details among them (§7.3); the two pinned sets enforce it, with D-16's named exceptions and
  the seam memo's opening for a late member. A slice blocked only by the
  freeze reports to the PM.
- **k9** — `canvas`'s dimension hint is removed in F4-3b (PM 1163 P1), and c11u must not turn wrong (PM 1167 item
  2). The core modes have no hint today, so F4-0's c11u cells there are the measurement of "`canvas` without the
  hint". If they show the bitmap's size (HTML §4.12.5: "The natural dimensions of the canvas element when it
  represents embedded content are equal to the dimensions of the element's bitmap"), the removal changes only
  c11c. If they do not — B22 suggests layout knows no `canvas` size before the first draw; the natural size of
  replaced elements is IBP's F14, `IBP-layout`'s — then removing the hint would turn the right `BrowserCompat` size
  wrong, and **F4-3b's `canvas` part waits until `canvas` sizing comes from its bitmap's natural dimensions; the
  PM then sequences that against IBP F14** (PM 1167 item 2). F4-3b's other parts do not wait. **The hint's home
  in that wait branch** (rev 4; R3 Ax3 IMP-2: rev 3 gave it none, although F4-3b deletes the generator). It is a
  **compat overlay on `canvas`**, declared in `elidex-dom-compat` with status *non-conforming*: no specification
  states this default, so by D-5 it has no positive evidence, whatever `canvas`'s attributes are. The other
  homes each have a fault. Core placement would turn c11c wrong in the core modes, where it is right today.
  Keeping the generator for one arm breaks I14 and D-14. Holding all of F4-3b puts LC-3 behind IBP F14, where
  PM 1167 holds only the `canvas` part. PM 1163 P1 set option (b), "keep it as compat", aside because no measured
  compat need was recorded; in this branch F4-0's c11u cell is that measurement. The overlay's docstring names
  the defect against HTML §15.4.3, the measurement, and the receiver of its removal (Δ6), which is the record the
  PM makes when it sequences that removal against IBP F14. F4-3b's plan knows which branch holds, since F4-0
  precedes it, and in the wait branch it carries that receiver's id or stops (CLAUDE.md *TODO 先送り禁止*).
- **k10** — F4-3a precedes F4-3b: the hint origin is fixed before the mappings move onto it, so F4-3b's cells
  (those `IBP-layout` would have derived among them, §5.3) are derived once, against the final cascade.
- **k11** — F4-3b makes HTML's `dir` mapping a member of the HTML global contribution (which F4-1b created, under
  its namespace key) and **creates MathML's global contribution with its own `dir` mapping in the same PR**,
  whether or not F4-1c has landed the namespace reach for rule units. Two cells force it. If the mapping moved to
  core with the generator's namespace-blind reach, c15s and c15ma would turn wrong in the core modes, where they
  are right today because no hint applies there. And if the HTML mapping became HTML-only without MathML's own,
  c15m would turn wrong in `BrowserCompat`.
- **k12** — `center`'s centering becomes a hint no earlier than the hint origin is fixed, and where a hint unit
  can be declared: **F4-3b** (Δ9). Before F4-3a a hint on a slotted element beats `::slotted()` (B17), so the
  conversion would turn c22 wrong; and before F4-3b the only hint form is the generator, which no slice extends.
  PM 1168 Q5 named F4-2 for it; rev 3 sent the slice back, and **PM 1173 (11) confirmed F4-3b**. F4-2a moves the
  rule as it is and names the defect.
- **k13** — *withdrawn in rev 4.* Rev 3's k13 was "F4-2 precedes PR-1a of IBP's umbrella (E12b)". Under form B no
  F-4 slice precedes an IBP sub-PR or an umbrella PR (rev 4's I24 and §4.6; PM 1174; it still holds, by the seam
  memo since PM 1224). The number is not reused.
- **k14** — the `dir` mapping moved to core must not beat a UA rule's `unicode-bidi` (Δ10; I29). Two cells bind
  it. c13b: `<bdo dir=rtl>` must compute the value of `bdo`'s rule in every mode; if the generator's
  `unicode-bidi: isolate` moved to core with `direction`, the core modes would lose the override they have
  today. c13i: an element with no UA rule for the property must keep `isolate` in `BrowserCompat`, for a value
  in any letter case, so the fix cannot be to drop the declaration. How F4-3b meets both is its plan's. Two
  forms are known to. (i) The mapping keeps `unicode-bidi: isolate`, and `bdo`'s handler has a mapping of its
  own, keyed on `dir`, that sets `bdo`'s value; within the hint origin the entry's mapping comes after the global
  contribution's (D-9), so it wins. This keeps the whole family at the hint position, where
  `#11-dir-attribute-ua-rule-in-core` finds it. Its cost (rev 5.1; R4 Ax2 MIN-5): `bdo`'s `unicode-bidi` then has
  two writers, the UA rule and a hint that restates its value, kept equal by T-BDO and not by structure, so the
  rule text's known defect (`bidi-override` where HTML §15.3.5 has `isolate-override`, §9.5) needs two edits. The
  mechanism holds: hint output is one block, and inside a block `declaration_wins` goes by position
  (`cascade/mod.rs:166`–`:177`). (ii) The `unicode-bidi` half becomes UA rule units: §15.3.5's
  three `[dir=…]` selectors in the HTML global contribution, and `bdo[dir]` on `bdo`'s handler. That is the
  spec's own position, but it takes part of that slot's work into F4-3b, and to keep c13i right for `dir=RTL` it
  needs the attribute selector's `i` flag, which is `IBP-css-machinery`'s (IBP's E18); a plan that picks (ii)
  states that edge. The rules HTML gives `pre`, `textarea` and `input` under `dir=auto` (`unicode-bidi:
  plaintext`) do not exist at this base (B25); whoever lands one meets this constraint on its element.
- **k15** — F4-3p-dir, F4-3p-tbl, F4-3p-src and F4-3p-dim precede F4-3b: the mappings read the facts and call the
  form they land (code predecessors). The four are unordered against F4-3a and against one another (rev 5.1: four
  PRs, F4-3p-ecs cut in two).
- **k16** — F4-1d follows F4-1b (the install it extends) and is ordered against nothing else. The user's ruling on
  design doc 07 §7.6's sentence, which it waited for (PM 1211), is given (PM 1226 (user); §9.6 (16); rev 5.1).
- **k17** — *withdrawn in rev 5.* Rev 4.1's k17 ordered F4-2b after F4-1b and after `IBP-ua-display`'s approved
  plan-memo, and against nothing else. F4-2b is deleted (PM 1224), so no slice of this program waits for a docs
  artefact of IBP's. The number is not reused.
- **k18** (rev 5) — **S-1 and S-dir precede F4-0.** If the census ran first, it would record the five members'
  `inline` and the four's `inline` as the base's values, the five rules would then enter a frozen sheet, and the four
  tokens would enter `UA_CSS` against D-16's second half with no recorded subject to admit them. The two PRs have no
  predecessor and are unordered against each other (the seam memo's §4.2; the S-dir memo's §4.2). LC-3's gate is
  unchanged (k6): both edges are in front of F4-0 and add no wait behind it.
- **k19** (rev 5.1; rewritten in rev 5.3, R5 Ax2 IMP-1) — **F4-1e follows F4-3b**: the forced value's condition is
  a member of `ElementFact`, and that set and the path that fills a declared fact have one creator, F4-3b (D-1).
  Rev 5.2 ordered F4-1e after F4-1b only, which left the set two possible first landers. Through F4-3b it follows
  F4-1b (the `UaDefaults` value and the lookup it extends) and `IBP-classify`'s first nested PR (k7). **F16's query,
  which the `audio` condition reads, is a later nested PR's** (rev 5.5; rev 5.4.1 had "and `IBP-classify` (k7), whose
  F16 query its condition reads", written when the node was one PR). F4-1e adds no wait of its own for it. It names
  that query only where it moves an `audio` force that `IBP-ua-display` built (§5.3), and `IBP-ua-display` follows
  the nested PR that supplies F16 (IBP's E7, `:1400`, bound to the supplier by `:1382`–`:1384`), so the query has
  landed at such a base; with an empty population F4-1e declares no member that names it. Where it does read F16 it
  is behind E3 through F16's input F10 (IBP `:1187`), which is behind LC-3's gate and not in front of it.
  This is a code predecessor and no cell: no cell turns wrong in either order, and what the other order breaks
  is "one creator in every order". Against `IBP-ua-display` it is unordered: either order has one home for the
  `audio` force (D-1; I33). LC-3 does not wait for it (k19 adds nothing to k6): the edge is behind F4-3b, not in front of
  it.

### §5.3 Obligations per slice (requirements; mechanism is each plan's)

- **Every slice**: its plan re-greps B1 – B32 at its base, reading §0.3a for what had already moved by `99032917`;
  runs the census before and after; states its deltas
  against the delta set (D-12); carries the ECS-native and Layering check sections, the latter against §1.8's
  table; names the other programs' UA defaults landed since `fda881fb` (the ratchet makes them visible) and moves
  them with their source. **Docstrings** (R1 Ax4 MIN-5): every new type and function that implements spec text
  carries a rustdoc citation of the section it implements, with the number and title checked by `webref` in that
  plan, and states the step's condition of application where it has one (CLAUDE.md *Spec citation*). Where
  elidex's behaviour differs from the cited text, the docstring names the difference as a defect against the spec.
  **A file near 1000 lines is not grown**: `crates/shell/elidex-shell/src/pipeline.rs` is 976 lines,
  `crates/core/elidex-ecs/src/dom/mod.rs` 957 and `crates/dom/elidex-form-core/src/lib.rs` 960 (B31; rev 3 left
  the third out, R3 Ax5 MIN-7; at `99032917` they are 976, 968 and 964, §0.3a Dr-6); a slice that must add to one splits it first, as a standalone prerequisite, or
  adds a module beside it (R2 Ax5 MIN-4).
- **F4-0**: a new test module — `crates/shell/elidex-shell/src/tests.rs` is 1081 lines and is not edited (a slice
  that must edit it splits it first, as a standalone prerequisite, on its engine-mode seam at `:925`); the snapshot's
  format and location; the source census and its site check, forced values among the sources (D-1); the witness
  derivation, with the tree position and the at-rule condition, and its match assertion (I28), failing at this base
  for a UA shadow sheet rule (no writer) and for a `@media (scripting)` rule (no input) (T-WIT; §5.2 items 3, 4; rev
  5.1); the state table, the writers run at each entry, and the
  unreachable list with its matcher-level forced-state cell (§5.2); the probe ratchet with V, N, the saturated
  form, its recall control and its measured wall time in the test profile; the two pinned sets, the core sheet's
  as a feature set with each feature's evidence; the twelve negative controls; c15's measurement, the foreign
  `dir` cells (c15mu among them), the W0 values of c13b and c13i, and the proposed outcome of Δ3's rule; c11u's
  measurement (k9).
- **F4-1a**: its base is the landing of `IBP-classify`'s first nested PR (k7; rev 5.5 — a plan draft of that PR,
  finished or approved, is not a base). **Its first step checks k7's items 1 – 4 and 6 on the landed code** (rev 5.5.2):
  focus's hidden-`input` predicate reaches the registry's lookup, IBP Appendix B's command finds one production
  `input@type` mapping, and no F4 consumer, F5 writer or base-URL read came with it. A miss returns to the PM before
  F4-1a's code. The three dead facets and the `Attributes` alias are
  deleted (OQ-1 (a)), after a re-grep at its base of each concern's home in §8.0's table, so that the table
  holds at the deletion. `default_style` and the plugin `CssRule` go with them (nothing reads them, B1 – B3). Design
  doc 07 §7.2.
- **F4-1b**: it extends the registry `IBP-classify`'s first nested PR connected (k7; rev 5.5) with D-5's checks, D-7,
  D-8 and D-15 as far as that PR's plan took them as input lines (§9.4). For each of these that plan declined, or
  shaped otherwise, F4-1b's plan states the reshape and its verification cells; D-6's fall to LC-3, not here (k7 item 5). It reads through the one lookup
  that PR landed and adds no second one (I12; k7 item 4). It re-asks SQ-3 and I19 against the landed classification
  readers. `handlers/html/` (NEW)
  as modules by §15 subsection; **the HTML global contribution**, its lookup step, T-ORD3 and the test that pins
  its population — empty, unless `UA_CSS` holds a rule with no element subject at its base, in which case those
  rules are its members (D-3; I26); a rule inside an at-rule or with a combinator, if `UA_CSS` holds one at its
  base, moved as a unit with its wrapper (D-2); the equality proof for I1 — the parsed units, flattened to one
  selector per rule in D-9's order, against **every UA-origin source in the census's population at its base**,
  flattened the same way: the parsed `UA_CSS`, and a UA shadow sheet if one has landed, compared within its scope
  (D-11). Rev 3 compared against `UA_CSS` alone (R3 Ax2 IMP-4). The proof is a test in the PR, deleted with
  `UA_CSS` in the same PR; the census is what stays. **The §16.3.3 core set** (rev 5; D-5): its declaration, the four
  `display` units moved from S-dir's tokens, the test that pins its rows, and T-REJ's set cells; S-dir's T-SD-a and
  T-SD-b and S-1's T-S1-a, -c, -d pass unchanged, and S-dir's T-SD-c and S-1's T-S1-b, which name `UA_CSS` /
  `ua_stylesheet`, are deleted with their subject (the set's test and the placement check take their place); what the
  shadow-tree list holds beyond the core sheet at its base, if `IBP-ua-display`'s repair added to it, is kept (the
  seam memo's IS8); the lists at `ua.rs:111`–`:114` and `:249` are completed or removed; and, if the census recorded a
  rule of an obsolete element that a repair in `tt`'s form put in the core sheet before F4-0, that rule moves to
  compat as `tt`'s does (D-12's conditional delta). Both builds' checks with their T-REJ cells; the install
  function's contract (idempotent; adds, never removes — I11; rejects an overlay for a tag with no core entry
  unless it is a compat handler; rejects a contribution whose spec level is `Html5`, and one whose units have two
  layers); `tt`'s compat handler with c6, c7 and T-SH2 as tests; which registry each of B13's production calls
  passes, with `build_paged_pipeline` edited as a caller (B12) — the iframe and navigation builders, which fix
  `BrowserCompat` today, among them: they get the compat registry, as they get the compat arm today, and choosing
  by mode there stays
  `#11-enginemode-full-session-threading`'s (§9.5; rev 5.3); T-CLS for `tt`; the migration of `ua.rs`'s tests
  (`:237`–`:435`) onto registry assertions; the lookup cost measured with the existing bench
  (`crates/css/elidex-style/benches/style_resolve.rs`) before and after, as a regression guard; design doc 07
  §7.2 and §7.6's status part (§4.3); the shell comments and `StyleCompatPolicy` rustdoc of §4.3 that describe the
  arm it changes. It states how the lookup takes its two tree inputs (D-8) so that CV-details' units are
  reachable, without building a UA shadow tree, and how the namespace half of the key is named in `elidex-plugin`
  (D-8; B30), as one type with `elidex_ecs::Namespace` (§1.8). If a UA shadow sheet has landed before it (§7.4), it
  moves that source too, under D-11's ownership
  by scope. It lands no equivalence table and no pseudo-element route (§5.1).
- **F4-1c**: Δ3's rule applied to F4-0's c15 cells; the record on L3's slot (§5.2). It does not touch the `dir`
  mapping, which is the generator's until F4-3b (k11).
- **F4-1d**: the deprecation record's shape; the install's admission of `Deprecated` and its check that a record
  sits only on a `Legacy` contribution; the test that pins the empty population; T-REJ's record cell. Design doc
  07 §7.6's record part, and the sentence that narrows §7.7. **The user approved that sentence** (PM 1226 (user);
  §4.3; §9.6 (16); rev 5.1): the narrowing itself, that §7.7's usage criterion applies to HTML only within the
  `Legacy` scope. Its final wording is settled by F4-1d's plan and its plan-review; if that wording changes the
  meaning (its scope, or which layers it covers), it goes back to the PM before code.
- **F4-1e** (NEW in rev 5.1; D-1's forced value; R4 Ax2 IMP-3; rewritten in rev 5.3, R5 Ax2 IMP-1, IMP-2, Ax3 IMP-1,
  MIN-4, Ax4 MIN-1, MIN-2, Ax1 MIN-1): its base is F4-3b's landing (k19). The forced-value kind in `UaDefaults`, with
  its status (D-5) and its condition **as a member of the `ElementFact` set that exists at its base**, filled by the
  path that fills a hint's fact; it creates no fact set, no second condition type and no second fill path. The step
  that writes a forced value as the property's computed value (CSS Cascade 5 §4.4), at every entry (D-10), whatever
  the cascade gave — an important author declaration, a hint, an inherited value — **after `adjust_display` and
  before the style is stored** (D-1; I33); its plan shows at its base that nothing after that write reads the
  unforced value, a child's inheritance included, and its Layering check is made against §1.8's two forced-value
  rows. The kind admits a property only where that holds, by an allow-list: a closed set of admitted properties,
  `display` alone at F4-1e, and the unit check rejects a forced value for any property outside it; a later lander
  adds its property to the set and states the write order in its plan (D-1; a T-REJ cell; rev 5.4, F5-N3). The docstrings
  cite HTML §15.4.1, CSS Cascade 5 §4.4 and, for the condition, HTML §4.8.11.13 User interface with IBP F16's
  policy. T-FORCE, and the test that pins the population. That population is empty, unless `IBP-ua-display` built
  the `audio` force before F4-1e's base, in which case F4-1e moves it as one source (I14), adds the *exposing a user
  interface* member to the set with it — the member names IBP F16's query and that query's inputs, and adds no
  second exposing query — and the census records no change. **The condition's inputs** (I34, I35). The inputs of every forced
  value's condition join the dependency set of I11, and T-DEP reads forced values as it reads candidates. T-FORCE has
  a dynamic cell: an input is changed by its production writer after a first resolution, and the next resolution
  gives the other value. Where a force exists, the census takes a cell for each value of its condition at each entry
  **through the production writer of the input that gives that value** — for `audio`, `controls` through the parser
  and `setAttribute`, and the scripting state through the entry's own document-root creation — and records a value
  an entry cannot reach as unreachable, with the command and a receiver: for a DOM with no F9 stamp (a Window
  document root created without one), `#11-sandbox-flag-set-sources`, as a facet of that slot (F9's writer set,
  `IBP-sandbox`'s; IBP `:1179`), not a new slot (PM 1416 item 3; I35). A value unreachable for a cause outside that facet's scope (the entries that
  create a Window document root without a stamp) — for example a DOM with no document root at all — has no receiver
  here: the plan stops and the case goes to the PM before code (TODO 先送り禁止); this does not reopen PM 1416's
  ruling (rev 5.4.1; N9). It builds no force for any element: the `audio` force is `IBP-ua-display`'s repair
  (D-1). **Its landing report names the record it triggers**: the annotation of IBP `:1186`, owed by the PM / pmo at
  this slice's landing and not before (§9.3; PM 1377), so that the trigger is an obligation of the slice and not
  prose in §9.3 alone.
- **F4-2a**: the legacy sheet's rules as compat units — eight subjects at this memo's base for it: `strike`, `big`,
  `center`, and `basefont`, `noembed`, `noframes`, `param`, `marquee` from S-1, plus any late member the sheet holds
  by then (the seam memo's §4.5) — with c5 and T-SH1 as tests, `center`'s rule moved as it is and its centering named
  a defect against HTML §15.3.3 in the unit's docstring (k12); `crates/css/elidex-style/src/tests/shadow_compat.rs`'s
  extra-sheet tests rewritten against a test overlay; T-CLS for `center` and for one of the five members' handlers;
  what `elidex-navigation` uses of `elidex-dom-compat` (§9.7 SQ-4). **Its checks on the sibling PRs' cells** (rev 5;
  the seam memo's §5.1, lifetimes): T-S1-a, -c and -d pass unchanged, and the move is right only if they do;
  `legacy_ua_obsolete_only` is rewritten or deleted with the constant, and **its four absence assertions carry over as
  a check on the compat registry** — no compat unit declares `display` for `dir`, `listing`, `plaintext` or `xmp`
  (I31; the seam memo's RD-8, IS6). That check does not forbid the four's other own §15 units, which are compat units
  by D-6 (a). Where `IBP-ua-display`'s repair was a reach, F4-2a replaces it by the registry's, whole, and the cells
  it made right stay right (IS8); T-SH1 may already pass at its base. It records no pin and flips none, and it reads
  nothing of IBP's derivation.
- **F4-3a**: first, the check PM 1167 item 3 asks for: whether the change touches the `HtmlElementHandler`
  connection or the unit model. If its test cells need a UA rule to compare a hint with (T-HINT3, T-HINT6) and it
  lands ahead of F4-1b, they use a test UA sheet through the `extra_ua_sheets` parameter that exists until F4-2a.
  Then the origin axis, mapped (PM 1163 P4): where the hint origin sits in the comparator's origin step (B17),
  for normal declarations only; **every reader of that key moved together**, the context-reversal test written as
  "is important" (§1.4); every pair (hint × UA normal, UA important, author normal in each of the three contexts,
  author important, the style attribute) as a cell, with T-HINT1 – T-HINT6; the census cells of c17 – c19, and
  c13b's (unchanged: a hint in its own origin still beats a UA rule), before and after; the record that the
  hint-origin part of `#11-css-wide-revert-keyword`'s facet is discharged here (§9.9).
- **F4-3p-dir**: first, PM 1167 item 3's check (§5.1). The §3.2.6.4 module as its own file in `elidex-form-core`,
  with that crate's doc revised: it gains `elidex-bidi` and is no longer the leaf the doc describes (B31). The
  three-valued first-strong function by HTML's sentence, with its docstring (§1.1); the two-valued function and
  its re-export deleted, if they have no other caller at its base (B26). The assigned-nodes source, P2's entry
  (§1.1; on main since #850). Loops and an explicit work stack, no native recursion and no cap (§1.1). **Every
  climb names its relation** (rev 5.3; R5 Ax5 MIN-3): the module's upward steps are the tree parent for *parent
  directionality* inside a tree and the host at a shadow root, and the tree-model program
  (`docs/plans/2026-11-tree-model-shadow-root-is-a-root-umbrella.md`, on main; slot `#11-shadow-root-is-a-tree-root`)
  has every climb take `tree_parent` or `shadow_including_parent` by name and deletes `EcsDom::get_parent`. The plan
  reads that program's state at its base, writes each climb in the form that base has, and in the same PR updates
  the rows of `docs/plans/2026-11-tree-model-census.md` it moves or removes (`collect_text_recursive` is in that
  census's tree-children set; the module's host chain is a new climb). **`elidex-dom-compat` gains a
  dependency on `elidex-form-core`** for the re-pointed `dir=auto` arm, until F4-3b removes the generator; no
  cycle (`elidex-form-core` lists `elidex-plugin` and `elidex-ecs` only, B19). **The walk's differences from the
  algorithm, each a mapping delta** with its sentence in `webref body html the-dir-attribute` and its cells
  before and after in `BrowserCompat`, the one mode the hint applies in until F4-3b: the skip list; stopping at
  the first text node that has a strong character; the form-control value step; the two `slot` steps; the host
  chain; and what a null result gives. A difference it cannot fix is routed to
  `#11-dir-attribute-ua-rule-in-core` (§9.5). A cell for each input the module reads. Where an entry has attached
  no `FormControlState`, step 1 has no value; that is `#11-form-control-state-at-every-cascade-entry`'s (B18), and
  the cell says so.
- **F4-3p-tbl** and **F4-3p-src** (the F4-3p-ecs node, two PRs since rev 5.1): each first runs PM 1167 item 3's
  check for itself (§5.1). Each query as its own module under `crates/core/elidex-ecs/src/dom/`, with `dom/mod.rs`
  gaining only the `mod` line. **F4-3p-tbl** moves a climb the tree-model census holds (its row R-10:
  `get_cellpadding_hints`, "the cell-to-table walk breaks at the first parent with no `TagType`, which a shadow root
  is"; `ancestor_table` is in the same census): the new query names its relation as that program's base requires, and
  the PR updates those census rows as it moves them to `elidex-ecs` (rev 5.3; R5 Ax5 MIN-3). It also records one
  cell taken after a layout pass, since the table fixup can reparent a cell (§1.1;
  `#11-render-constructs-in-dom-tree`). The cell's-table query is read
  against HTML §15.3.8's "the table corresponding to the table element"; the generator's four-parent walk and
  `ancestor_table` re-pointed onto it, or the plan's statement of how row → table and cell → table differ (§1.8).
  **The nested cell**: a cell of a table nested in a `table[cellpadding]` takes its own table's attribute. The
  plan derives that cell and either pins it right or names the defect, with a mapping delta. This is the item
  "`cellpadding` nested table propagation" of `presentational.rs:7`–`:10` and of the crate doc, which names no
  defect itself. **F4-3p-src**: the dimension-attribute-source query, returning the `img` itself where elidex selects
  no source (SQ-6), with the generator's `img` arm reading through it. In both, the census does not change, except by
  a delta the plan names.
- **F4-3p-dim**: first, PM 1167 item 3's check. `push_dimension_attr` and `parse_dimension_value` as one
  conversion module of `elidex-plugin`. It returns the value, and the generator builds the `Declaration`, since
  `elidex-plugin` cannot name `elidex_css::Declaration` (B3). The ignoring-zero form, which stays in
  `elidex-dom-compat`, calls the moved parser. The docstrings cite HTML §15.2's "maps to the dimension property"
  and §2.3.4.4. No parser's accepted set changes (§3.1), and the census does not change. The E0 §5 item 5 row
  of §4.3 for this conversion.
- **F4-3b**: each mapping's declared dependencies and status, with its evidence (§1.3); the facts it reads,
  through the queries the prerequisites landed (§1.1), and the dimension form in `elidex-plugin` (§1.8; no
  integer parser); **the crate edge `elidex-style → elidex-form-core`** (§1.1), which F4-3b adds when the cascade
  first resolves the auto-directionality fact — no cycle, since `elidex-form-core` lists `elidex-plugin` and
  `elidex-ecs` only (B19) — and which its Layering check names (rev 5.1; R4 Ax1 MIN-2: rev 4.1 assigned the other
  two new edges, to F4-3p-dir, and not this one); T-DEP and T-FACT, with I32's cells at the entries that attach no
  `FormControlState`; the census ratchet switched to declared dependencies;
  `crates/dom/elidex-dom-compat/src/tests.rs` (790 lines) migrated. **Each moved mapping is read against its spec
  sentence**; a difference is a defect against the spec, fixed there as a **mapping delta** — the sentence, the
  cells before and after, no right cell turning wrong — or given slot text in that plan (D-12). Known inputs to
  that reading: `caption[align]` (§3's §15.3.8 row); the Image Button condition (§1.3; its clause after the type
  state, with §15.4.2's neighbouring rule, the receiver `#11-input-image-state` and the cost of needing it: k6 (c)); the `dir` mapping's trimmed
  keyword match (§1.1; rev 5.1); and the pixel-length form's parser, `parse_attr_f32`, a float parse where HTML
  §15.2 has the rules for parsing non-negative integers, whose one implementation the form can call (§1.8; §0.3a
  Dr-1; rev 5.3). **Three deltas are not
  left to that reading; they are this memo's**: `center`'s centering as a hint (Δ9; k12; c22); the `dir`
  mapping's `unicode-bidi`, which must meet k14 on c13b and c13i (Δ10) — rev 3 listed it among the "known inputs"
  and left the fix optional; and MathML's mapping, which sets `direction` only (Δ7; c15mu). **`canvas`**: by
  F4-0's c11u measurement the plan knows which case of k9 holds. In the first, the dimension hint is removed
  (Δ6). In the wait branch it is declared as a compat overlay on `canvas`, with the docstring k9 requires and the
  id of the receiver of its removal, or the plan stops. **The two source comments that list deferred work are
  dispositioned, not erased** (R1 Ax3 IMP-2; R2 Ax3 MIN-5; R3 Ax3 MIN-3). `presentational.rs:7`–`:10`'s "Phase 4
  TODO" has two lines. "`<font size="+2">` relative sizes (needs parent reference in cascade)" is **stale**:
  `push_font_attrs` already applies a signed value relative to 3 (`:645`–`:665`), which is what HTML §15.3.4's
  rules for parsing a legacy font size do (steps 5 and 9), and they need no parent; the plan checks the remaining
  steps (digit collection, clamping) and deletes the comment. "`cellpadding` nested table propagation" is
  F4-3p-tbl's (above). The crate doc's "Phase 4 deferred items"
  (`crates/dom/elidex-dom-compat/src/lib.rs:24`–`:35`) are ten lines. Four are hint items: `valign` ("not in
  `ComputedStyle`") is stale — `push_valign_attr` exists (`presentational.rs:498`); `background` ("image
  pipeline") is stale as to the mapping, which exists (`:118`–`:133`); the `font` size and `cellpadding` lines
  are the two above. `<marquee>` has its `display` rule from S-1 (the seam memo's §5.1), and the rest of its rendering
  (HTML
  §15.5.13) is §9.8 PF-5's, its animation `#11-marquee-animated-rendering`'s (ledger `:2029`; PM 1283 (2)). **The
  other six** were reported in rev 3 as having no receiver, and are ruled since
  (§9.6 (12)):
  - `font-style: oblique <angle>`, `document.write`, `document.all` and the `document.images` / `forms` / `links`
    live collections get their receivers from the PM's registration of the records file's Part A (A1 – A4; PM
    1173 (12); PM 1176 item 2, with the premise check due 2026-11-28). F4-3b's plan cites each slot id from the
    ledger at its base, and does not rewrite the comment while one of these lines has none. Two facts for that
    premise check, from R3 Ax3 MIN-3. The three collections have VM getters
    (`crates/script/elidex-js/src/vm/host/document.rs:454`–`:456`), so that line's defect, if there is one, is
    liveness and not absence. And `document.write`, `document.all` and the collections are listed a second time,
    in `crates/dom/elidex-dom-compat/src/legacy_dom.rs:6`–`:13`, a file this program does not rewrite; each
    slot's "Where" should name both sites.
  - The `-webkit-text-size-adjust` / `-webkit-font-smoothing` line (PM 1195 (A5), **re-ruled by PM 1225**; rev
    5.1, R4 Ax4 IMP-1). The properties are dropped today (B28), and the line itself says "(non-standard,
    dropped)". F4-3b moves the line out of the deferred list. Its `text-size-adjust` half is not F-4's deferred
    work but a registered defect, **`#11-css-text-size-adjust-unsupported`** (Owner L1; ledger `:2013`, read
    2026-12-02), and the moved text names that slot. **The rustdoc restatement.** `DROP_PROPERTIES`' rustdoc
    (`vendor_prefix.rs:16`) says these properties "have no standard equivalent", which is false of
    `text-size-adjust`. F4-3b rewrites it, in the PR that rewrites the crate doc, to cite the slot and these
    grounds: `text-size-adjust` is a standard property (CSS Mobile Text Size Adjustment 1 §3); Compatibility
    Standard §3.4.2 (Prefixed legacy name aliases) says "The following -webkit- vendor prefixed properties must be
    supported as legacy name aliases of the corresponding unprefixed properties", and lists
    `-webkit-text-size-adjust` (`webref body compat css-prefixed-aliases`); elidex ships neither, so the prefixed
    name is dropped where a standard requires it, and CSSOM and `CSS.supports` see an unknown property. **The
    rustdoc does not say the drop is spec-correct** (PM 1225): it names the drop as the slot's defect. Rev 4.1's
    ground, "dropping the declaration gives the outcome the specification gives", is withdrawn. `-moz-` and
    `-ms-text-size-adjust` are in no specification's alias list, and `font-smoothing` has no specification
    (§3.2); those names stay dropped with that ground.
  - `blink`: no blinking is owed. HTML §15 states no rendering for the element (`webref body html rendering`
    piped to `/usr/bin/grep -c -i blink` → 0; control on the same output: `-c -i marquee` → 18), so the
    comment's "(animation mechanism required)" has no ground. S-1 deletes the `<blink>` half of `lib.rs:35`, naming
    the same two receivers (the seam memo's §5.1; PM 1283 (2)), so F4-3b finds it gone; the `<marquee>` half S-1
    leaves names `#11-marquee-animated-rendering`. The two
    real defects found beside it have owners by content (PM 1174 (2)): the missing `HTMLUnknownElement`
    interface is L3's, and `text-decoration-line`'s rejected `blink` value is L1's (the records file's A6a and
    A6b).

  **The crate's dependencies at the end** (R3 Ax1 MIN-4). After F4-3b `elidex-dom-compat` calls neither
  `elidex-bidi` (the walk left in F4-3p-dir) nor `elidex-form-core` (added there for the re-pointed arm).
  Whether it still needs `elidex-ecs` depends on whether a compat unit or the install names one of its types,
  which the plan checks at its base. No CI task finds an unused dependency (B32), so the plan compares the
  manifest's `[dependencies]` with the crate's `use` lines and removes what is unused. For OQ-2 (i') (PM 1162, PM
  1163 P1), the plan **derives the expected cells** of the family moving to core: c11, c11i, c13 and c13i in
  every mode and entry, c11c and c11u for `canvas` (k9), c13b (k14), the foreign `dir` cells (k11), and the
  exposures `IBP-layout`'s cell test would have derived. Its inputs are `IBP-layout`'s dimension-hint input
  (list-counter memo rev 3.7 (`f619a19b`) §1.9, §9 item (d)) and the input of `#11-dir-attribute-ua-rule-in-core`
  (that memo's §7 F-2). Under IBP §0.6 item 7, a cell is evaluated under elidex's current cascade (IBP
  `:886`–`:887`), so the core-mode cascade change for `iframe[width]` and its siblings is stated as cells there,
  before code. It also takes the first record's item (d) amendments (E0 §3.1, §5 item 5; `convert.rs:461`,
  `:467`; design docs `15` §15.3 and `29` §29.5; the crate doc's hint list,
  `crates/dom/elidex-dom-compat/src/lib.rs:16`–`:18`).

---

## §6. Test and cell plan (input to the slices)

### §6.1 The census

§5.2. It is the program's main instrument: a slice is correct when the census changes only by its named deltas.

### §6.2 Cells the census does not give

| Cell | Markup / setup | Expectation | Slice |
|---|---|---|---|
| T-ORD1 | an element matched by two core units setting one property at equal specificity (found by a search over the registry; if none exists, a test-only handler) | the later-declared unit wins, in every tree | F4-1b |
| T-ORD2 | a core unit and a compat overlay unit on one element, one property, equal specificity (test overlay) | the overlay's wins (core before compat) | F4-1b |
| T-ORD3 | a UA rule of the global contribution and an element's own unit, one property, equal specificity (test units) | the element's own wins (D-9 step 1). Beside it, the test that pins the HTML global contribution's population | F4-1b, which creates the global contribution (D-3); on test units where the contribution is empty at that base |
| T-ORD4 | an equivalence *x → y* (test kinds), a unit of *y*, a unit of *x* and a global unit, one property, equal specificity | *x*'s own wins on an *x* element (D-9 step 2); *y*'s wins over the global one on both a *y* and an *x* element (step 1); the *y* element is untouched by *x*'s unit | LC-3, with the equivalence table |
| T-SPEC | one element that matches **two** selectors of one rule's list, of different specificity. No list of `UA_CSS` has such an element at this base (in each list, by reading `ua.rs:15`–`:192`, the selectors name different tags or disjoint `type` values; R2 Ax4 MIN-11), so the cell is built on a test rule in the old form and its units in the new | before the split the matcher takes the highest specificity among the matching selectors (B10); after it the two units carry their own specificities and the higher still decides. The census shows no change for the real rules | F4-1b |
| T-HINT1 | `<table bgcolor=red>` + `* { background-color: blue }` | blue (an author rule of specificity 0 beats a hint) | F4-3a (kept), F4-3b |
| T-HINT2 | `<td align=center style="text-align:left">` | left | F4-3a (kept), F4-3b |
| T-HINT3 | `<table bgcolor=red>` against a UA rule setting `background-color` on `table` (test unit) | red (a hint beats a normal UA declaration) | F4-3a (kept), F4-3b |
| T-HINT4 | `<div align=center>` as a shadow host; its shadow tree's sheet has `:host { text-align: left }`. (The example with a `table[bgcolor]` host came from R1 Ax4 IMP-1, not from PM 1163 as rev 2 said; `table` is not a valid shadow host name — DOM §4.9 Interface Element's *attach a shadow root*, enforced by `is_valid_shadow_host`, `crates/core/elidex-ecs/src/dom/shadow.rs:134` — so the cell uses a host that can exist. Accepted, PM 1167 item 7) | `left` (an author declaration from the inner context beats a hint; Δ5). At `fda881fb`: `center` | F4-3a |
| T-HINT5 | `<table bgcolor=red slot=s>` slotted into a shadow tree whose sheet has `::slotted(table) { background-color: blue }` | blue (Δ5). At `fda881fb`: red | F4-3a |
| T-HINT6 | a hint against an important UA declaration on the same property (test unit) | the UA declaration wins (important UA is above every normal origin) | F4-3a |
| T-SH1 | `<strike>` inside an author shadow tree, compat registry | `line-through` (Δ1). It may already pass at F4-2a's base, if `IBP-ua-display`'s repair has landed | F4-2a |
| T-SH2 | `<tt>` inside an author shadow tree, compat registry / core registry | monospace / the initial family (k1, Δ2) | F4-1b |
| T-SH3 | a hint on an element inside a shadow tree, and on a slotted element | applied, as at W0 | F4-3 |
| T-MODE1 | one DOM, `re_render` under `BrowserCompat` then `BrowserCore` then `BrowserCompat` | each result equals a fresh pipeline's in that mode (I6) | F4-1b, F4-2a, F4-3b |
| T-ENTRY | every production call of B13, `resolve_styles`, and the print entry's registry choice (`build_paged_pipeline`, called by tests only, B12) | a core unit applies at each (I5) | F4-1b (rules), F4-3b (hints: the core dimension and `dir` mappings of OQ-2 (i')) |
| T-NS | `<svg>`-namespace element named `a` / `title` / `style`, MathML likewise | per Δ3's rule | F4-0 (measured), F4-1c or the slot |
| T-NS2 | `<svg dir=rtl>`, `<math dir=rtl>`, `<math dir=ltr>`, `<math dir=auto>`, `<math dir=RTL>` | no hint; `rtl`; `ltr`; no hint; `rtl` (MathML Core §2.1.4: ASCII case-insensitive) — in every mode (Δ7). On each `<math>`, the mapping sets `direction` and no `unicode-bidi` (c15mu) | F4-0 (measured), F4-3b (k11) |
| T-BDO | `<bdo dir=rtl>`, `<bdo dir=RTL>`, `<bdo>`; `<span dir=rtl>`, `<span dir=RTL>` | each `bdo` computes the `unicode-bidi` of `bdo`'s UA rule, and never `isolate`; each `span` computes `isolate` — in every mode (Δ10, k14; c13b, c13i) | F4-0 (measured at W0), F4-3b |
| T-WIT | on a test sheet run through the census's derivation: a rule with a child combinator; a rule inside `@media` whose condition's input exists; a rule of a test UA shadow sheet with a `:host x` selector; a rule with a selector form the derivation does not know; a rule inside `@media (scripting)` while `MediaEnvironment` has no such input | the first two get witnesses that match, and deleting each rule changes the census; the other three fail the census and are not recorded as non-matches (I28). The third fails because no UA shadow tree writer exists at F4-0's base (§5.2 item 3; rev 5.1, R4 Ax2 IMP-1: rev 4.1 had it pass at F4-0, which the base cannot do) | F4-0. **Its positive UA-shadow case** — a UA shadow sheet rule whose witness, built through the writer, matches, and whose deletion changes the census — lands with the first UA shadow sheet (CV-details, or F4-1b if it moves one; §9.4) |
| T-DEP | change an attribute that is no mapping's key, no declared fact's input and no unit selector's test | the element's UA-default candidates are unchanged (I10). From F4-1e the declared facts include each forced value's condition, and the forced values the element gets are unchanged too (I34; rev 5.3) | F4-3b; F4-1e (forced values) |
| T-FACT | change a declared fact's related-element input, one cell per input the fact names (I11; R3 Ax2 MIN-4). The cell's table: the `table`'s `cellpadding` for a cell, and for a cell of a nested table the outer table's; the cell, and its row, moved to another table (the tree between them; rev 5.1). Auto directionality: a descendant's text under `dir=auto`; a descendant inserted and one removed (the child lists; rev 5.1); a descendant gaining a `dir` attribute, or becoming a `bdi` (the skip list); the value of an auto-directionality form-associated element, and its `type` state; a `slot`'s assigned nodes, read from P2's entry (§1.1; slice B is on main, #850), in manual mode and in named mode, as right values the plan derives at its base (rev 5.3: rev 5.1 recorded two P2 defects here, which are gone); an element with `dir=auto` whose descendant has generated `::before` text, resolved twice, recorded as the named defect of `#11-render-constructs-in-dom-tree` and not pinned as right (rev 5.3; R5 Ax5 IMP-2); the `dir` attribute of the host of a shadow tree whose `slot` is a descendant, and of that host's ancestor. `img`'s dimension attribute source (rev 5.1): the source's `width` / `height` changed (at this base the source is the `img` itself, SQ-6). A re-selection of the source has no cell while nothing records one; its cell lands with the writer, `#11-img-responsive-source-selection`'s lander (§1.1; rev 5.3) | the element's hint output follows the input the fact names, and no other element's does | F4-3b (the same inputs have their module-level cells in F4-3p-dir, F4-3p-tbl and F4-3p-src) |
| T-REJ | a `rules` unit whose subject compound is not its handler's element; an overlay for an unregistered tag; **a unit of non-conforming status among the core built-ins; a unit of *current* status in the compat contribution; a contribution whose units have two layers; a deprecation record on a contribution whose status maps to core; a unit of non-conforming status in the core build whose subject and property are not a row of the §16.3.3 core set (`dir { margin: … }`; `tt`); a compat unit that declares a row's property for a row's subject (`listing { display: block }` in the compat contribution)**; from F4-1e, a forced value for a property outside the closed allow-list of admitted properties, which is `display` alone at F4-1e (a test `font-size`; D-1, rev 5.3; an allow-list since rev 5.4, F5-N3). Admitted: a core unit that is a row of the set (rev 5; I31). Not rejected: a UA shadow sheet's unit whose subject is not the host (a test template with a `:host x` rule), which is owned by scope (I23) | rejected when the registry is built / installed (I21) | F4-1b (subject, both builds, the two-layer contribution, the shadow-unit boundary), F4-1d (the record), F4-1e (the forced value's property) |
| T-FORCE | a test handler's forced value, whose condition is a member the `ElementFact` set holds at F4-1e's base, so that a production writer can change its input; an author `!important` declaration, a hint and an inherited value for the property, one at a time; a child that inherits the property; a second property set so that `adjust_display` would transform the first (a float, a flex parent). **Dynamic** (rev 5.3): after a first resolution the condition's input is changed by its production writer, in both directions. **Where a force exists** (`audio`'s): each value of the condition at each entry, reached through the production writer of the input that gives it — `controls` through the parser and through `setAttribute` / `removeAttribute`; the scripting state through the entry's own document-root creation | condition true: the forced value is the computed value in every case, at every entry, after `adjust_display`, and the child inherits it; condition false: the cascade's value; after the input changes, the next resolution gives the other value (I34); a value an entry cannot reach is recorded unreachable with its receiver, not set by the test (I35); the pinned population of forced values equals its recorded list (empty, unless `IBP-ua-display` built the `audio` force first; D-1, I33). Rev 5.1, R4 Ax2 IMP-3; rev 5.3, R5 Ax2 IMP-2, Ax3 IMP-1 | F4-1e; the **Where a force exists** cells (the dynamic `controls` toggle through the production writer, and I35's per-entry cells) are F4-1e's if `IBP-ua-display` lands first, or `IBP-ua-display`'s PR's, if it lands after F4-1e (§9.4 line 7; rev 5.4, F5-N1) |
| T-EQ | (LC-3's) `dir` against `ul` under each registry | every property a UA default writes computes equal on the two, overlays included (I7). `dir` has no own `display` unit after LC-3: the PR that declares the equivalence removes the set's row, so `display` has one source (rev 5; §9.2). W-DIR's `display` part is green before LC-3, from S-dir, and stays green. An author rule `ul { … }` does not apply to the `dir`. The cells of the rules that name only `ul` are the reading's (D-6 (b)): `dir`'s `counter-reset`, and `dir[type]` | LC-3 |
| T-CLS | the kind classification of every element under the core registry and under the compat registry — **read by the one lookup from each of the two registry values, not through a production query** (rev 5.5.3: a query that reads only the core value gives one answer twice, and would pass whatever the install did) — over **a named list of the classification facets landed at the PR's base** (rev 5.5.2). Each facet in the list has a *witness*: a current element for which the facet has a value, given a compat overlay in the test. The kinds the slice adds (`tt`, `center`, `font`) are compared for every facet in the list as well | the witness's value is present in what the lookup returns from each registry value, and equal in the two, and each added kind's result is equal under both (I18). **An empty list, or a facet with no witness, fails the cell** (PM 1890). The list is never empty: `IBP-classify`'s first nested PR lands the `input` type state, whose witness is an `input` with a test overlay (so this cell adds no wait for a later nested PR) | F4-1b (`tt`), F4-2a (`center`, and one of the five members' handlers), F4-3b (`font`); **and each later nested PR of `IBP-classify` that lands a classification facet after one of them**, which adds its facet and witness to the list and compares the compat kinds installed at its base (§9.4, `IBP-classify` input line 7) |

### §6.3 Greps that close the program (also §10)

Each is a 0-hit claim and carries its control in the slice that makes it true:
`git grep -n -E 'UA_CSS|ua_stylesheet|LEGACY_UA_CSS|legacy_ua_stylesheet|get_presentational_hints|hint_generator|extra_ua_sheets|no_hints|default_style' -- crates`
→ 0 lines (control at `fda881fb`: the same command → non-zero; each slice shows the count falling to the names it
still owns).

---

## §7. The order against `IBP-classify` (scope item 6) — ruled B (PM 1162), amended to B′ (PM 1862); the orders kept as the record

**Since rev 5.5 the current ruling is B′ (PM 1862; §7.6), and the rule itself is §5.2's k7.** §7.1 – §7.5 are the
record of PM 1162's ruling and of what it weighed, and are not rewritten. Where one of them states "`IBP-classify`
first", or a wait of F4-1 or LC-3 on E3 / E31, as the order in force, §7.6 says what replaced it; §7.3's heading, its
record (4) and its re-evaluation condition, §7.4's last lines and §7.5 carry a mark, and the other sentences of the
record are read under this paragraph.

### §7.1 What the two programs share

IBP's ratified text gives the seam's **connection** to `IBP-classify`: §4's row ("classification by kind of HTML
elements through the `HtmlElementHandler` plugin seam, which it connects", IBP `:1365`), §1's Home column for F4 and
F7 ("`elidex-plugin` (`HtmlElementHandler`, Home grounds)", `:1174`, `:1177`) and the Home-grounds paragraph
("IBP-classify connects it", `:1200`); the revision note at `:174`–`:176` records why (Plugin-first; "connect, not
bypass"). §1's Home and Owner columns and §4's sub-PR set, order and edges are in IBP's approval scope (`:3`–`:9`);
§4's obligations and the appendices are input. `IBP-classify` is gated by E3 (`IBP-sandbox`) and E31 (the
`#11-document-base-url` program's gate) (`:1396`, `:1422`). The E26 memo's edge c5 (`IBP-classify → CV-details`, "data
flow (the `HtmlElementHandler` seam, D7)") rests on the same connection.

"Connecting the seam" is, concretely: a registry of handlers that production code reads; the lookup key; where the
built-ins live; the trait's shape beyond its dead sample. D-1, D-3, D-7, D-8 and D-15 of this memo decide those for
UA defaults. `IBP-classify`'s facets (which elements are replaced by kind; the widget and button-layout classes;
the one `input@type` mapping) are further methods on the same trait, read through `EcsDom` queries.

### §7.2 Order A — F-4 first (F4-1 connects the seam) — not taken (PM 1162); kept as the record

- **Keeps** in IBP's ratified text: every Home and Owner of §1 (F4 and F7 stay `IBP-classify`'s, on
  `HtmlElementHandler`, in `elidex-plugin`; the queries stay in `elidex-ecs`); the sub-PR set; every edge E1 – E31;
  `IBP-classify`'s gate. Keeps PM 1153's intent that F-4 "runs first", with no wait on E3 / E31: LC-3 – LC-6 are
  blocked by F-4 alone.
- **Overturns** in IBP's ratified text: the clause "which it connects" in §4's `IBP-classify` row (`:1365`), and
  the sentence "IBP-classify connects it" of §1's Home grounds (`:1200`) with the revision note that states it
  (`:174`–`:176`). `IBP-classify` then *extends* a connected seam: it adds its facets to the handlers and its
  `EcsDom` queries read the registry F4-1 built. That is an amendment of a ratified decision of #526, recorded in
  IBP's idiom (recorded, not edited) by whoever the PM names.
- **Overturns** in the E26 memo: c5's ground. The edge stays an order fact (it is "implied by the parent's E4 → E5
  → E20 with D9", not a parent-edge addition), but the data flow it names — the seam — is supplied by F4-1; the
  E26 record is a line, not a re-plan.
- **Changes for IBP's input text** (not ratified; each owning plan re-derives): F15's Home ("UA rules in the core /
  compat sheets"; `elidex-style`, `elidex-dom-compat`, `elidex-css`, `:1186`) — F15's Home column **is** ratified,
  and it changes to the handlers' units under both orders, earlier under A; `IBP-ua-display`'s seed "compat-sheet
  placement for shadow trees decided with the `tt` precedent" (`:1586`–`:1587`) has nothing left to decide (D-8); its
  `walk.rs` hunk (`:1607`'s table row, "only if IBP-ua-display's placement decision adds the compat sheet there")
  disappears.
- **Costs / risks**: F4-1's registry is designed without `IBP-classify`'s plan in hand. The named risk is the
  lookup's reach: `IBP-classify`'s queries live in `elidex-ecs` and take no registry argument, so they need the core
  registry reachable from there (its built-ins are declared in `elidex-plugin`, which `elidex-ecs` depends on —
  B3; how it is reached is F4-1's mechanism), and they
  must not depend on the compat install (a classification by kind that changed with the mode would be a new
  decision; IBP has none). F4-1's plan takes IBP §1 (F4, F7) and Appendix B as input lines and shows the registry
  admits them; `IBP-classify`'s plan re-checks.

### §7.3 Order B — `IBP-classify` first — **Ruled (PM 1162)**; amended to B′ by PM 1862 (§7.6), kept as the record

- **Keeps**: IBP's ratified text verbatim, including "which it connects"; E26's c5 as written.
- **Overturns**: nothing in IBP. Rev 2 said so without counting D-16: the freeze stops `IBP-ua-display` adding
  a compat rule that, under E12, it would have built before PR-1a (R2 Ax5 IMP-2). Rev 3 met that by amending IBP
  (PM 1168 Q1). Form B met it with no amendment (PM 1174). **Since PM 1224 the seam memo meets it, also with no
  amendment** (§4.6): the members' rules are bounded repairs, landed by S-1 before the census or by
  `IBP-ua-display`, and no pin exists. What does change in IBP by a recorded decision is
  F15's Home alone (below). The order **strains PM 1153** ("F-4
  runs first, as its own program"): F-4's first
  code slice then waits for `IBP-classify`, which waits for E3 and E31, and LC-3 – LC-6 wait for all of it —
  LC-3's only gate today is F-4 (list-counter memo rev 3.7 (`f619a19b`) §5.1; its §5.2 notes that any dependency on
  `IBP-classify` "reaches LC-3 through F-4's sequencing").
- **Changes**: `IBP-classify`'s plan fixes the registry's shape — key, built-ins' home, static / dynamic split —
  for classification alone. This memo's D-3 (global contribution), D-6 (equivalence step), D-7 (install and
  overlays), D-8 (namespace key; one declared tree input) and D-15 then become **input lines to `IBP-classify`'s
  plan**, or
  F4-1 reshapes a landed registry (a second change to a seam one PR after it was connected).
- **Costs / risks**: `IBP-ua-display` follows `IBP-classify` (E7) and writes UA rules (F15). If it lands before
  F4-1, it writes them into the sheets and F4-1 moves more; if F4-1 can be ordered between the two, F15's rules are
  written once, in this form. Under B the old forms stay the place every program adds UA defaults for the longest.
- **Recorded under B (PM 1162).** (1) The registry decisions D-3, D-6, D-7, D-8 and D-15 are routed as **input lines
  to `IBP-classify`'s plan** (§9.4). Where that plan declines one, F4-1's plan states the reshape and its cells
  (§5.3). (2) **F15's Home** (IBP `:1186`, a ratified Home column: "UA rules in the core / compat sheets";
  `elidex-style`, `elidex-dom-compat`, `elidex-css`) changes, at F4-1's landing, to units of the
  `HtmlElementHandler` handlers: core handlers in `elidex-plugin`, compat handlers and overlays in
  `elidex-dom-compat`, and the global contribution for rules with no element subject. The Home's quoted part is its
  first clause; its next, "a computed-value force for a non-exposing `audio`", changes at F4-1e's landing to a forced
  value on `audio`'s handler (D-1; rev 5.1, R4 Ax2 IMP-3). **That part is decided by PM 1377 (user; rev 5.2)**, not
  by this memo: the content of the force is unchanged, only its home moves (§9.6 (28)). Rules `IBP-ua-display` lands
  before F4-1 are written in the sheets and moved by F4-1, and the census ratchet (§5.2) makes them visible. Rules it
  lands after F4-1 are written as units. This is recorded in IBP's idiom by the PM's decision; for the force part,
  the annotation of `:1186` is owed at F4-1e's landing (§9.3). IBP is not edited by this program. (3) IBP `:1365`,
  `:1200`, `:174`–`:176` and E26's c5 are kept verbatim. (4) LC-3 – LC-6 wait for
  `IBP-classify` through F4-1 (k6, k7), which is the PM 1153 strain named above, accepted by the ruling.
  *((4) is superseded in rev 5.5 by PM 1862: they wait for the first nested PR only, §7.6. (1) – (3) stand.)*
- **The window under B (PM 1163 P6; PM 1167 item 1; PM 1174; R1 Ax5 IMP-1 (b)).** If `IBP-ua-display` or
  CV-details lands before F4-2a, the old compat sheet still does not reach shadow trees (B7), so a compat rule
  added to it there would repeat #408's regression. Hence D-16 / k8: from F4-0's census onward the old compat
  sheet's rule set is frozen. A core rule of a *current* element may still be added to `UA_CSS` in the window (it
  reaches every tree, B5), and F4-1b moves it; a rule of a non-conforming element may not (D-16's second half).
  What this means for the two programs: a compat rule `IBP-ua-display` writes takes the form the seam memo's §4.3
  gives for its base, and the five members are in the legacy sheet from S-1, before the census; its plan's placement
  decision for shadow trees (IBP `:1586`–`:1587`) is its own, and this memo gives it no form (rev 5; D-16's second
  exception); a compat rule
  CV-details needs lands after F4-2a, in F-4's form. A slice that is blocked only by the freeze
  reports to the PM, which sequences it (PM 1167 item 1).
- **Re-evaluation condition (PM 1162).** If `IBP-classify` (gated on E3 / E31) has **no landing estimate by
  2026-12-16**, the PM reopens OQ-3. §7.5 gives the status (unchanged at rev 2, the same day).
  **Spent (rev 5.5).** The PM reopened OQ-3, and **PM 1862 (2026-12-19) is the outcome**: B′ (§7.6). The condition
  asks for nothing further.

### §7.4 Common to both

- No order makes `IBP-css-machinery` a prerequisite of F-4. A slice moves the text its source holds at that
  slice's base, through the parser that parsed it there, so whatever `UA_CSS` holds, parses: at `fda881fb` only
  the forms of B6, and, if `IBP-ua-display` has landed before F4-1b, also its `i`-flag selectors and its `@media
  (scripting)` rule, which IBP's E18 orders after the machinery. (Rev 3 said the moved units "use only the
  selector forms that parse at" its base, which that order breaks; R3 Ax5 IMP-4.) F-4 writes no unit of its own
  that needs a new selector form, with one possible exception that the plan choosing it must state: form (ii) of
  k14.
- CV-details lands `details`' UA shadow sheet in this form if it lands after F4-1b, and in a sheet file of its own
  choosing if before; then F4-1b moves it (D-11) and re-derives E26's §11 D7 check. Either way one lander, one form
  at the end. A sheet landed before F4-1b is a UA-origin source of a fourth kind; the census's source population
  and its site check find it (§5.2), so it is moved with cells, not without (R2 Ax3 IMP-4). In this form its
  `:host` units are reachable through the lookup's tree inputs (D-8), and are owned by scope (D-11).
- F4-1 (second, under B, and under B′ second to the first nested PR, k7) adds its facets to `IBP-classify`'s trait
  and registry; neither adds a second registry (I12).

**The memo did not choose; the PM ruled B (PM 1162), and amended it to B′ (PM 1862; §7.6).** The record file's §8
OQ-3 keeps the question as the record.

### §7.5 E3 / E31 status (reported for PM 1162's re-evaluation, as of 2026-11-27) — the condition is spent (PM 1862; rev 5.5)

| Edge | What it is (IBP) | State | Landing estimate |
|---|---|---|---|
| E3 | `IBP-sandbox → IBP-classify`, data flow F10 (IBP `:1396`) | `IBP-sandbox`'s node plan was approved by #532 (`6270e219`, 2026-10-02) with ten nested nodes, N1 – N9 with N2 split into N2a / N2b (`docs/plans/2026-09-ibp-sandbox.md:536`–`:545`). **Two have landed**: N2a `IBP-sandbox-flagset` (#544 `fd6955e8`, 2026-10-25) and N1 `IBP-sandbox-handler-gates` (#580 `27b50dfe`, 2026-11-01). N2b, N3 – N9 have not landed, and none of them has a per-PR plan-memo on origin/main (`git ls-tree --name-only origin/main docs/plans/` lists only the `ibp-sandbox`, `-input`, `-flagset` and `-handler-gates` memos; `git log origin/main -i --grep=sandbox` shows no later node) | **none** — no record in the ledger, the PORTFOLIO or the plan gives one |
| E31 | the `#11-document-base-url` program's **gate** → `IBP-classify`, data flow (the API base URL through one canonical path; USER DECIDED 2026-09-30, option (2′); IBP `:1422`) | The slot was opened 2026-09-30 (#526 `f1cf5d67`). The program has **no umbrella plan-memo** on origin/main (the same `ls-tree` shows none, with a control hit for the pattern: `2026-11-focus-fixup-change-on-blur-baseline.md`). Its ledger entry (`#11-document-base-url`, `:660`) carries Re-eval-date 2027-01-31 (PM 618) | **none**. The slot's own re-eval date falls after OQ-3's 2026-12-16 |

So neither edge has a landing estimate. Unless one is produced before 2026-12-16, PM 1162's condition is met on that
date, and the PM reopens OQ-3.

**Spent (rev 5.5).** The condition was met, the PM reopened OQ-3, and PM 1862 is its outcome (§7.6). The table is the
state as of 2026-11-27 and is not re-measured in rev 5.5: neither edge is in front of F4-1 or LC-3 any more (k6, k7).
Each still stands in front of the later nested PR of `IBP-classify` that uses its fact (k7 item 7) and, through it,
of what waits for that PR; their owners and
estimates are the PM's (PM 1862 item 4).

### §7.6 Order B′ — `IBP-classify`'s first nested PR first — **the current ruling (PM 1862, 2026-12-19)**

PM 1862 adopts the architect's ruling r2 of 2026-12-05 (`rulings/2026-12-05-lc3-order-oq3.md` in the PM's records)
and amends PM 1162's OQ-3 = B. Its user gate is none. **The rule is k7's (§5.2) and is not restated here**; this
subsection records what the ruling is, what it keeps and what it replaces.

- **What it is.** `IBP-classify` is divided into nested PRs under IBP's own node rule (IBP `:1373`–`:1385`), by its
  plan-memo and that memo's plan-review. Its first nested PR connects the seam and lands F7, with a production
  reader, reading neither E3's nor E31's data. F4-1 waits for that PR's landing and for nothing else of the node.
  The two terms are defined in k7.
- **Its ground** (the ruling's, at the design-principle rung). An order edge is a data dependency. What F4-1 needs
  of `IBP-classify` is the connection (§7.1). E3 carries F10 (IBP `:1396`) and E31 carries the base URL that F6's
  URL resolution and the loader read (IBP `:1422`; k7 item 7); the connection reads neither. So under B the wait of F4-1, and of
  LC-3 – LC-6 behind it, on E3 and E31 came from how the node was bundled and not from a fact F4-1 consumes. By the
  ruling's facts LC-3 is what closes a slot marked wrong in production (`#11-list-counter-baking-ua-rule-and-hints`),
  and neither edge had an estimate (§7.5).
- **Keeps.** IBP's ratified text verbatim, "which it connects" included (IBP `:1365`, `:1200`, `:174`–`:176`): the
  node connects the seam, in its first nested PR, and the division is the procedure IBP gives a node's plan-memo.
  E26's c5 as written. PM 1153 (the user's Z). The reason PM 1162 did not take A: the registry's shape is decided
  with `IBP-classify`'s plan in hand, since the first nested PR's plan decides it, I19 included (k7 item 4).
- **Replaces.** PM 1162's OQ-3 = B, a PM ruling that carried its own re-evaluation condition, in one respect: what
  F4-1 waits for. In this memo that is k7, k6 and the sentences that point to them. §7.3's record (1) – (3) stands
  under B′: the registry decisions are input lines, now to the first nested PR's plan (§9.4); F15's Home changes as
  recorded; IBP's sentences and c5 are kept. §7.3 (4) is superseded: LC-3 – LC-6 wait for the first nested PR only.
  The strain on PM 1153 that B accepted is reduced to that one PR.
- **Unchanged.** The window and the freeze (D-16, k8; §7.3's window paragraph); §7.4; §7.3's cost that F15's rules
  are written into the sheets if `IBP-ua-display` lands before F4-1. Under B′ F4-1 no longer waits for what
  `IBP-ua-display` waits for, the later nested PR that supplies F16 (IBP's E7), so F4-1b can land first and F15's
  rules are then written once, as units.
- **Not taken.** A (§7.2) stays not taken: it is where the question goes if the first nested PR's plan cannot show
  k7's conditions, by a separate ruling with a user gate. Taking LC-3 out of the chain, by landing the list hints
  in the generator's form or in a module of their own for F-4 to move later, is rejected by the ruling: it overturns
  Z and leaves hints in two forms for a time.
- **Not this memo's.** The nested PRs' names and cut (the `IBP-classify` plan-memo's). Whether a later nested PR is
  divided again, and where E3, E31, E4 and E7 then attach (k7 item 7; IBP's rule). The owners and estimates of E3
  and E31 (the PM's; `#11-document-base-url` has no umbrella plan-memo on origin/main at `30ef1bfa`: `git ls-tree --name-only origin/main docs/plans/` piped to `/usr/bin/grep -c -i base-url` → 0, control `-c -i ibp-sandbox` → 4). The architect's
  `dependency-order.md`, which the ruling's record says was split accordingly.

---

## §8. Open questions for the PM → moved verbatim to the record file, `docs/plans/2026-11-ua-defaults-in-html-element-handlers-record.md` (§8.1 – §8.5 keep their numbers there); two operative tables are here (rev 5.3)

The questions, their options and the rulings are the record's. Two tables that went there with them are inputs a
slice and §10 act on, not record, so rev 5.3 brings them back (R5 Ax3 MIN-5): OQ-1's table of where each deleted
facet's concern lives, which F4-1a re-greps (§5.3; I17), and §8.6's map of the two sibling memos' rows, which §10
checks. **Each is moved byte-identical** — the five lines of OQ-1's table, and §8.6's lead paragraph and table —
from the record file at `86906d7a`; nothing in either was edited, §8.6's heading loses only its last words, "(the
record)", and the record file keeps a pointer where each stood. §8.2, §8.4 and §8.5, which §8.6's rows name, are
the record file's sections.

### §8.0 OQ-1's table — where each deleted facet's concern lives (the input of F4-1a's re-grep; at `fda881fb`)

  | Facet | Concern | Where it lives today | Class | Slot |
  |---|---|---|---|---|
  | `create_element` / `ElementData` (the plugin `Attributes` alias is its parameter type) | creating an element and its intrinsic data | The spawn: `EcsDom::create_element_with_owner` (`crates/core/elidex-ecs/src/dom/mod.rs:411`) and `create_element_ns` (`:434`), tag-agnostic. The creation-time derivation of intrinsic components: `derive_created_element_components` (`crates/dom/elidex-custom-elements/src/created_element.rs:56`), the one projection both creation paths call (the parser, `crates/dom/elidex-html-parser/src/element_init.rs:109`; `createElement`, `crates/dom/elidex-dom-api/src/document.rs:219`). Its per-kind part is a hard-coded tag test: `iframe_data: (local_name == "iframe").then(…)` (`created_element.rs:71`) | The algorithm is canonical: one derivation, both paths, namespace-gated (`:64`). The **per-element-kind dispatch is a hard-coded branch, a Plugin-first defect** (narrow: one tag today) | §9.8 PF-1 |
  | `parse_behavior` / `ParseBehavior` (`Normal`, `Void`, `RawText`, `EscapableRawText`) | how a tag parses | The strict tier's tree builder dispatches on the tag name in each insertion mode, as HTML §13.2.6.4.7 *The "in body" insertion mode* does (for example the void arm `"area" \| "br" \| "embed" \| "img" \| "keygen" \| "wbr"`, `crates/dom/elidex-html-parser-strict/src/tree_builder/modes/in_body.rs:166`). The generic raw-text / RCDATA algorithms are at `tree_builder/text_only.rs:34`, `:43`, and the fragment case's tokenizer states (HTML §13.4 *Parsing HTML fragments*) at `tree_builder/mod.rs:285`–`:289`, HTML-namespace-gated (`:280`). The tolerant tier is html5ever (`crates/dom/elidex-html-parser/Cargo.toml`). The serializer's lists (HTML §13.3 *Serializing HTML fragments*) are `VOID_ELEMENTS` (`crates/dom/elidex-dom-api/src/element/markup.rs:263`) and `RAW_TEXT_ELEMENTS` (`:22`) | **Canonical mechanism elsewhere.** Tag-keyed parse behaviour is the parsing algorithm's own closed dispatch. HTML defines it per insertion mode and per token, not per element kind: `noscript` depends on the scripting flag, `textarea` drops a leading newline, `plaintext` never exits. An element the parser does not name is "any other start tag" whatever a plugin declares. One `ParseBehavior` value per handler cannot express the algorithm and may not change it. Not a Plugin-first defect | none. Incidental spec defects, not Plugin-first, are routed as §9.8 PF-3 |
  | `accessibility_role` / `AccessibilityRole` (seven roles) | an element's default role (HTML-AAM) | `tag_to_role` (`crates/dom/elidex-a11y/src/roles.rs:13`), a `match` on the tag string: 26 arms, 25 tag arms plus the default (`sed -n 14,42p` of the file, `grep -c '=>'` → 26). `determine_role` (`crates/dom/elidex-a11y/src/tree.rs:150`) has further tag tests: `img` / `alt` (`:163`), `a` without `href` (`:175`), and the context-dependent `header` / `footer` / `section` / `form` arms (`:181`–`:211`) | **Ad hoc hard-coded branch: a Plugin-first defect.** A per-element-kind fact held in a tag `match`, off the seam | §9.8 PF-2 |

### §8.6 What rev 5 carries from the two sibling memos, by row

The decisions are the user's (PM 1224, PM 1292, PM 1310, PM 1330) and the PM's (PM 1317, PM 1320 (2), PM 1340, PM
1353, PM 1357, PM 1360). Each row's text is its memo's; this table says only where it is carried. "n/a" means the row
names a site that rev 5 deletes, with the reason.

| Row | Carried in |
|---|---|
| S-dir memo §7 **RD-1** — the form for an obsolete element's core rule at F4-1b, for four subjects | D-5 (the §16.3.3 core set; the lens); D-6 (a); I30, I31; F4-1b's row (§5.1) and its obligations (§5.3); T-REJ; §9.6 (22) |
| **RD-2** — D-16's freeze exception for the four; the census's record of them | D-16 (the second half's first exception); §5.2's pinned sets and c25; F4-0's row |
| **RD-3** — the edge S-dir → F4-0 | F4-0's row (§5.1); k18; D-13 |
| **RD-4** — the cells | c23, c24, c25 (§5.2); §1.3's rows; D-6's "Which own units land"; §9.6 (2) (W-DIR, the `dir` witness, the sentence on Appendix G's population); §9.8 PF-7's T-EQ line. `:2520`–`:2521` (§8.5): n/a as an edit — the section is the record of a question with no subject, headed so |
| **RD-5** — the hand-overs | §9.2's LC-3 line; D-5's yield rule and D-6; §9.8 PF-7 |
| **RD-6** — the amendment of the list-counter memo, withdrawn for `display` | §4.4 (the lead paragraph, (ii) – (iv), the rows marked rev 5); §9.4's input line 5; §4.2 |
| **RD-7** — the annotation of `:1924`; §3's rows | §4.4's annotation; §8.2's PM 1168 Q2 row reads with it; §3's rows for §15.3.3 and §15.3.7 |
| **RD-7a** — D-6 (a)'s exception widened to §15.3.5's `isolate` (PM 1360) | D-6 (a); D-5 (the set's second property); §3's row for §15.3.5; §4.5; §9.5 |
| Seam memo §8.1 **RD-8** — every compat count | §1.3's member row (five); §5.2's pinned sets (eight subjects, eight shadow-tree witnesses) and c5, c23, c24; D-12 (Δ8 retired); F4-2a's row and obligations (the four absence assertions); I31; §10 |
| Seam memo §8.1, the other rows — seam text removed or re-pointed; Δ1 conditional; the additions | §4.6 (the pointer and the list of what is owed); the header; §0.1, §0.2; D-8, D-12, D-13, D-16; §1.1, §1.5; §2 (K withdrawn, I24, I27, I14); §3; §4.3; §5.1 – §5.3; §6.2; §7.3; §8.4, §8.5; §9.2 – §9.4, §9.6, §9.8, §9.9; §10 |

---

## §9. Routing and records (applied by the PM / pmo; nothing here is applied by this PR)

### §9.1 The seven input lines (list-counter memo rev 3.7 (`f619a19b`) §9, the F-4 entry)

| # | Input line | Answered by |
|---|---|---|
| 1 | The list hints are classified by B — `ol[start]`, `ol[reversed]`, `li[value]`, `ol[type]` core; `li[type]`, `ul[type]`, `dir[type]` compat — which a per-tag `HtmlSpecLevel` cannot express | D-5: status per unit, by positive evidence (§1.3's rows); core mappings on `ol` / `li`, overlays on `li` / `ul`; `dir[type]` through D-6's equivalence, in the overlay's layer |
| 2 | Every cascade entry gets the core hints, whatever hint argument it passes | D-10: no entry has a hint argument, and every registry contains the core registry (I5; T-ENTRY) |
| 3 | Every cell of that memo's §6 that is right in the window F-4 lands in stays right across it | D-12 and §5.2: F-4 moves `ol` / `ul` / `li`'s existing rules with a census on both sides and touches neither the bake nor the counter step (c14); each slice runs the suites that hold the landed LC cells (§5.3) |
| 4 | The UA rules of §15.3.7 are core in every mode; `dir`'s rules are in `ul`'s layer by §16.3.3 — #408's second exception, which a per-tag status classification cannot express | D-5 (the rules are units of current elements → core) and D-6: `ul`'s units reach `dir` by the equivalence, in `ul`'s layers, and `dir`'s own §15 rules are compat units by its status — except its `display` (and §15.3.5's `isolate`), which are core by the §16.3.3 core set (rev 5; D-5, D-6 (a)). So the "second exception" wording stands for `display`, as a row of one closed set, and is amended by §4.4's record for the rest |
| 5 | D-6's invariant: the rule's text, layer and modes do not change with the form | D-2, D-9: the rule is the same CSS text, UA origin, on `ol`, `ul` and `menu`'s handlers (three units, one per subject), core; it reaches `dir` by D-6's equivalence, so its selector stays the spec's `ol, ul, menu` |
| 6 | A ruling, not a design input: §16.1's obsolete-but-conforming features → compat (PM 1158) | D-5's layer function maps both obsolete classes to `Legacy`; §1.3's `img[border]` row |
| 7 | The order against `IBP-classify` is for F-4's umbrella and the PM | §7 (both orders), OQ-3 — routed to the PM, by instruction not chosen. **Ruled B (PM 1162)**: `IBP-classify` first (§7.3). **Amended to B′ (PM 1862; rev 5.5)**: `IBP-classify`'s first nested PR first (k7, §7.6) |

### §9.2 What LC-3, LC-5 and LC-2k get from this form (their slices are not redesigned here)

- **LC-3**: (a) `counter-reset: list-item` as one rule unit on each of `ol`, `ul`, `menu`'s handlers; (b) `dir` by
  declaring the equivalence `dir → ul` in the core registry — LC-3 is its first user (D-6), and it lands the
  equivalence table, the lookup step and the UA-origin matcher's input with it (§5.1), with T-ORD4 and T-EQ. It
  writes no `dir` selector into `ul`'s rules and declares no unit of `dir`'s own. **The hand-over of `display`**
  (rev 5; the S-dir memo's §4.6.1 and RD-5, by reference; PM 1310 (4), PM 1317 (f)3(b)): one own unit of `dir`'s
  exists at LC-3's base, the core `display` unit of the §16.3.3 core set, which S-dir landed and F4-1b holds. The
  equivalence carries `ul`'s `display` unit to `dir`, so the PR that declares `dir → ul` removes `dir`'s row of the
  set, with its D-5 and D-16 exceptions, and `display` has one source after LC-3. No computed value changes: `block`
  before and after, in every mode and tree. No pin exists on the cell, so LC-3 flips none (PM 1310 (3)). If LC-3's
  plan finds a §15 rule that names `dir`
  without `ul`, it stops (D-6; §4.5); (c) the `start` / `reversed` hint as one mapping on `ol` with **two** keys
  (the declaration depends on both attributes), and `value` as a mapping on `li`, both *current*; (d) the namespace
  restriction from the lookup (D-8) — LC-3 pins W-NS, on F4-1's site; (e) the one HTML integer parser, **which exists** (rewritten in rev 5.3; R5 Ax1 IMP-1, Ax5 IMP-1): that memo's SQ-1
  ("which crate below both") is answered on main by `elidex_plugin::html_integer` (#847, `c332ce1a`; §0.3a Dr-1;
  §1.8), in the crate core mappings live in, which has no elidex dependency (B3). LC-3's `start` / `value` mappings
  call `parse_html_integer`; **LC-3 lands no integer rule and re-points no copy** (rev 5.2 sent it both, which #847
  has done). What LC-3's plan states is the narrowing from the parsed integer to its counter's integer type: the
  function returns `Option<i128>`, `None` where HTML §2.3.4.1 returns an error, and the clamp to `i32` in
  `parse_integer` is the `long` IDL getter's, not the mapping's; (f) the deletion of the bake is unaffected by the
  form.
- **LC-5**: `ol[type]` as a core mapping on `ol`; `li[type]` / `ul[type]` as overlays in `elidex-dom-compat`;
  `dir[type]` needs nothing (I7: `ul`'s overlay is called for `dir` through the entry). The shared keyword table
  (`OL_TYPE_VALUES`) has the answer (e) had before #847, and still has it, since the table has not moved: one table
  in `elidex-plugin`, landed by LC-5 as its first core
  user, with the reflection re-pointed at it (§1.8; R3 Ax1 MIN-5). The rule units go on their subjects' handlers.
- **LC-2k**'s search for `list-item` over "every form the UA rules take at its base": in this form it is `git grep
  -n 'list-item' -- crates/core/elidex-plugin/src/handlers crates/dom/elidex-dom-compat/src`, with the control hit
  `li`'s `display: list-item` unit, which this form holds from F4-1 on.
- **A consequence for LC's re-derivation, accepted (PM 1162; §9.6 (2))**: under D-6, `dir` receives every unit `ul`
  has at the moment the equivalence is declared, margins and padding included; `display` it has already, from S-dir
  (rev 5), and LC-3 takes over its source. It does not get
  `counter-reset` in LC-3 and the rest in LC-5. §9.6 (2) names the cells.

### §9.3 E0, A0 and #408

§4.3's record is the program's, and §4.4's amends the list-counter memo's `dir` text (PM 1163 P2; PM 1168 Q2; PM
1174). **None of the records below is applied now** (PM 1176): they are held until the approval PR for this
revision lands, then regenerated against it, with that merge commit as their provenance. Pointers owed by the PM
/ pmo: the slot row of `#11-ua-defaults-in-html-element-handlers` names this memo; E0's landing line in the
landings ledger names §4.3 and PM 1153 beside the first record's pointer; the list-counter memo's ledger line
names §4.4, with the two annotations of its user-ruling record (`:1924`, as amended in rev 5 — the text is the seam
memo's §9.4 (12) and (14) — and `:1955`, §9.6 (24)). **Both annotations are on main since #839 (`ffd3c0c7`) and are
not owed** (rev 5.3; §0.3a Dr-5); what the ledger line still owes is the pointer to §4.4. **No IBP record and no line-box umbrella row is owed by this
memo** (rev 5; the seam memo's §9.2): rev 4.1's record of §4.6 "as a reading under PM 1174" and its pin record after
A164 are withdrawn with form B. **One IBP record is owed later, at F4-1e's landing, and not with this memo's
approval** (rev 5.2; PM 1377 (user)): the annotation of IBP `:1186` that its F15 Home's force part, "a computed-value
force for a non-exposing `audio`", is from then a forced value on `audio`'s handler (D-1), the content of the force
unchanged. The PM / pmo writes it, in IBP's idiom, as the rest of F15's Home change is recorded by the PM's decision
(§7.3 (2)); this program does not edit IBP, and the annotation is not in this memo's approval record set (§9.6 (13)).
**One line is added to this memo's approval record set** (the seam memo's §8.1, R1 U3;
OQ-S1's condition, PM 1236): re-point the two S-1 comments that name PF-5 through this plan — the doc comment of
`LEGACY_UA_CSS` (`legacy_ua.rs`) and the `<marquee>` line under "Phase 4 deferred items"
(`elidex-dom-compat/src/lib.rs`) — to PF-5's registered slot ID. No such line is owed for PF-7: its slot is registered
and S-dir's comment cites it directly. And `IBP-classify`'s lane record, or the input section of its plan when that is
written, points to
§9.4's eight input lines, which exist only in this memo (R2 Ax5 MIN-6). Since rev 5.5 "its plan" there is the plan
of its first nested PR (k7; PM 1862 item 2).

### §9.4 IBP and the E26 program

- IBP, under Order B (ruled, PM 1162) and unchanged under B′ (PM 1862; §7.6): `:1365`, `:1200` and `:174`–`:176`
  are **kept**. Order A's amendment of them (§7.2) is not taken. F15's Home (`:1186`) changes to the handlers' units at F4-1b's landing (§7.3), and, for its
  "computed-value force for a non-exposing `audio`", to a forced value on `audio`'s handler at F4-1e's (D-1; rev
  5.1; decided by PM 1377 (user), rev 5.2: the content of the force is unchanged, only its home moves).
  Nothing else in IBP changes. E12, Appendix G's population and `IBP-ua-display`'s
  obligations stand as ratified; how they apply to the compat members is the seam memo's (§4.6). F15's Home change is
  recorded in IBP's idiom by
  the PM's decision; for the force part, PM 1377's, with the annotation of `:1186` owed at F4-1e's landing (§9.3).
  IBP is not edited by this program.
- `IBP-classify` input lines (OQ-3 B; §7.3; R1 Ax3 IMP-4, Ax5 IMP-1 (a) — rev 1.1 had the first line only).
  **Since rev 5.5 they go to the plan of `IBP-classify`'s first nested PR** (PM 1862 item 2; k7), the PR that
  connects the registry. For each line that plan states the form it admits, or that it declines the line with the
  reshape and the verification cells left to F4-1b, or to LC-3 for line 3. Lines 7 and 8 cannot be declined (k7 item
  5; rev 5.5.2). They bind the later nested PRs too, wherever
  one adds a classification facet or a query. The
  registry it connects must admit, or its plan says which it declines, so that F4-1b (LC-3 for line 3) can state the reshape:
  1. **D-3** — a global contribution beside the per-element entries, keyed by namespace (D-8).
  2. **D-5** — a status on every handler, a spec level per contribution derived from it (and from a deprecation
     record), and a check of each contribution where the registry is built.
  3. **D-6** — an equivalence table (*x → y*), readable by the UA-origin matcher.
  4. **D-7** — an install step that adds overlays and compat handlers to a built core registry, giving a second
     registry value; the core one is unchanged by it.
    5. **D-8** — the key (namespace, local name), with a namespace half that `elidex-plugin` can name (B30); and
     the lookup's two tree inputs (the host of the UA shadow tree the element is in; whether the element hosts
     one). The namespace half is one type with `elidex_ecs::Namespace`, moved or reused, not a second type (§1.8;
     rev 5.1, R4 Ax1 MIN-3).
  6. **D-15** — the registry is a per-resolution resource, not entity state.
  7. **I18** — a kind's classification does not vary with the mode: the compat install adds no classification
     facet, and a classification query does not read what it added (§7.2's named risk; SQ-3). A PR that lands a
     facet after F4-1b, F4-2a or F4-3b carries T-CLS for it (rev 5.5.2).
  8. **I19** — its queries take no registry while the registry is per resolution; its plan picks one of
     I19's choices and does not word it as a limit on extensions (§2, I19; rev 5.5.2). The first nested PR decides it (k7
     item 4; rev 5.5).
- `IBP-layout` input lines (OQ-2 ruled (i'), PM 1162; PM 1163 P1). (1) The dimension hints of `embed`, `iframe`,
  `object`, `video`, `input` (Image Button) and `img` (from its dimension attribute source) are core from
  **F4-3b**, which derives their cells (§5.3). For this part, the P-1b repair the list-counter memo's §1.9 and §9
  item (d) gave to `IBP-layout` is F4-3b's. If F4-3b has landed when `IBP-layout` starts, those hints are core in
  its base cascade. If not, F4-3b's plan derives its cells against `IBP-layout`'s state at F4-3b's base. (2)
  `canvas` has **no dimension hint** after F4-3b (Δ6): its size comes from its natural dimensions, the bitmap's
  (HTML §4.12.5), which is F14's contract. k9 orders the removal against that (PM 1167 item 2). (3) F14's named risk,
  "the natural-aspect-ratio channel" (IBP `:259`), meets §9.8 PF-4: the `aspect-ratio` hints are of the form `auto
  w / h`, which prefers a natural ratio where one exists.
- `IBP-ua-display` input lines (rev 5). **Its lines for the compat members are the seam memo's §8.2, and its one line
  for `dir`, `listing`, `plaintext` and `xmp` is the S-dir memo's §8.3.** Rev 4.1's lines 1, 2, 4 and 6 here are
  removed and not restated: they spoke of pins, of F4-2b as the flip event, of "no compat rule before F4-2b", of a
  placement that "adds no sheet to the shadow list", and of own-deferral counts. Two lines remain this memo's, with
  their rev 4.1 numbers:
  3. Its core rules are units on their subjects' handlers (D-2) if it lands after F4-1b, and text in `UA_CSS` if
     before. There, every feature a selector names must be in the census's pinned set of *current* features, and each
     rule gets a witness that matches it, with its combinator's tree position and its at-rule's condition (D-16; I28).
     **A rule with no element subject (`[hidden]`, `[popover]`) has one home, the HTML global contribution, which
     F4-1b creates.** Before F4-1b such a rule is text in `UA_CSS`, and F4-1b moves it; after, it is a unit of that
     contribution. `IBP-ua-display` creates no registry member in either order (D-3; I26). If its base precedes S-dir,
     the four tokens it then builds are the same tokens in the same rule, placed by F-12 (the S-dir memo's §4.4, DO2);
     that base precedes F4-0.
  5. HTML §16.3.3's five sentences (the list-counter memo's F-12) stay its rung-1 input for where an X element's
     `display` rule is placed, with no limit added. **The input is recorded as followed for the four pairs that have a
     `display` rule** (rev 5; the S-dir memo's RD-6 and §8.2): each rule is where its Y's is, in the core sheet, built
     by S-dir. It declares no equivalence: the table is LC-3's (D-6), and the other four equivalences are §9.8 PF-7's.
     (Rev 3 had it declare them "by whichever of it and LC-3 lands second", which made it a possible first lander of
     the table against D-6 and §10, and put core work on it that is not in its population; R3 Ax5 IMP-5.)

  A line rev 5.1 adds (R4 Ax2 IMP-3), numbered after rev 4.1's six:
  7. Its computed-value force for a non-exposing `audio` (HTML §15.4.1; its F15, `:1186`) is a **forced value**
     (D-1; PM 1377 (user), rev 5.2). If it lands after F4-1e, it writes the force as data on `audio`'s handler, and
     with it the *exposing a user interface* member of the closed set of declared facts, as that member's first
     declarer: the member names F16's query and its inputs (rev 5.3; D-1, I34). It creates neither the kind nor the
     set, which exist by then (F4-1e; F4-3b), and adds no second exposing query. In that order the PR also owns T-FORCE's
     **Where a force exists** cells: the dynamic cell that toggles `controls` through its production writer (the
     parser, `setAttribute` / `removeAttribute`) in both directions, and I35's per-entry cells, each value of the
     condition at each entry through the input's production writer, a value an entry cannot reach recorded
     unreachable with its receiver (`#11-sandbox-flag-set-sources` for an entry with no F9 stamp) — F4-1e's base had
     no force, so no other PR takes them (I34, I35; rev 5.4, F5-N1). If
     before, the form is its own
     plan's, the census gives it a cell for each value of its condition, at each entry, through the input's
     production writer (§5.2, Sources; I35), and F4-1e moves it. Its
     plan's choice of form is not constrained by this line (PM 1243). Which of the two
     lands first is not estimated: F4-1e follows F4-3b (k19), and this PR follows the later nested PR that supplies F16
     and so E3, which has no estimate (§7.5). No cell is wrong in either order (rev 5.5.2).
- E26 / CV-details input lines: the UA shadow sheet is declared by `details`' handler (D-11); c5 stands as written
  (Order B, ruled; unchanged under B′ — which nested PR of `IBP-classify` supplies c5's fact is stated by that
  node's plan-memo, PM 1877); the §11 D7 check re-derived on this form (§1.6); the named risk of §1.5 item 3. **One more** (rev
  5.1; R4 Ax2 IMP-1): CV-details' instantiation is the production writer of a UA shadow tree for the census (§5.2
  item 3; I28). The PR that lands the first UA shadow sheet lands with it T-WIT's positive UA-shadow case, its
  witness built through that writer on a host created by a production path, and the matcher's `:host` non-subject
  compound with a host passed for UA-origin sheets (E26 memo `:929`), which the case needs. Until then a UA shadow
  sheet rule fails the census.
- F-17 `#11-disclosure-counter-styles`: its two homes (§1.6). No change to its text.

### §9.5 Slots this program touches without closing

- `#11-dir-attribute-ua-rule-in-core` (F-2 of the list-counter memo; **registered 2026-11-26, PM 1148**, owner
  Layout, Re-eval-date 2026-12-31; ledger `:1966` as read 2026-12-02 for rev 5.1, `:1963` at rev 1 – 4.1 and
  `:1964` at rev 5. Rev 1 said "not yet registered",
  which was stale): the `dir` mapping moves to **core** in F4-3, still as a hint (OQ-2 ruled (i'), PM 1162). For
  that part the slot points to F4-3 (§9.9). The UA-rule position stays the slot's, written as a
  global-contribution rule. **The slot's second trigger is consumed by this program** (R2 Ax3 MIN-2): it reads
  "the next change to `push_dir_attr`", which F4-3p-dir makes and F4-3b completes by deleting the function. What stays on the slot after F4-3b needs
  a trigger that can still fire, so this memo proposes the replacement, for the PM to write into the ledger:
  *F4-3b's landing, at which the slot's text is re-read and restated as what F4-3b left — the UA-rule position,
  `:dir()`, and any `dir=auto` difference F4-3p-dir's plan routed here.* The first trigger (a core mode becoming
  production-selectable) stands. **One input line is proposed for the slot** (rev 4): the sheet's `bdo {
  unicode-bidi: bidi-override }` (`ua.rs:105`), where HTML §15.3.5 has `bdo, bdo[dir] { unicode-bidi:
  isolate-override }` (B25). It is a defect of a rule's text in the family this slot names (its "Where" has "the
  `bdo[dir]` rules"); F-4 moves the text verbatim, and Δ10 only stops the `dir` mapping from overriding it.
- `#11-html-element-type-tests-without-namespace` (L3; ledger `:1704`): Δ3's receiver if the census forbids the
  restriction in F4-1c. If F4-1c lands the restriction, the slot gets a record that the UA-default lookup is no
  longer one of its sites (§5.2; R1 Ax5 MIN-4).
- `#11-ua-sheet-flow-relative-box-properties` (F-9; registered 2026-11-26, PM 1148, ledger `:1968`) and
  `#11-form-control-ua-rendering-fidelity` (ledger `:801`): defects of the rule *text* (physical for flow-relative
  properties, form-control fidelity). F-4 moves text verbatim; each slot's repair is then an edit of a unit. The
  first slot's ledger text says "LC-5 adds `menu`'s and `dir`'s rules in the sheet's existing physical form"; under
  the accepted `dir` move that is `menu`'s only (§4.4), and the PM / pmo updates the line (R2 Ax5 MIN-3). The
  second gets one input line, the color-well hint of HTML §15.5.9, which is a hint on a control's inner box and
  has no unit in this form (D-4).
- `#11-form-control-state-at-every-cascade-entry` (L3; registered PM 1167, text widened by PM 1168; ledger
  `:1992`): the two gaps of B18 — no state writer at the `resolve_styles` and print entries, and none for a later
  change of `disabled`. F-4 cites it and changes neither; the census states its cells for a static DOM.
- `#11-ancestor-walk-depth-cap-default` (L3; PM 1144; ledger `:1963`): the class of the moved `dir=auto` walk's
  depth cap. F4-3p-dir's module has no such cap (§1.1), so it adds no site to that slot and removes one that was
  never listed there.
- `#11-ua-sheet-html-rendering-display-fidelity` is **not a registered slot** (ledger `:704`: "NOT REGISTERED …
  registered by IBP-ua-display only if a remainder exists"). Rev 1 cited it as a slot (R1 Ax5 MIN-2). §15's missing
  *rules* are `IBP-ua-display`'s to build; if it registers that slot for a remainder, the remainder's rules are
  written as units. §15's missing *hints* are §9.8 PF-5's.
- `#11-css-wide-revert-keyword` (owner L1; ledger `:719`): its facet (PM 1146 / PM 1161; source = list-counter
  memo §7 F-3, `:1467`–`:1471` at `703737ef`) is **divided** (PM 1163 P4). The hint-origin part — "is a
  presentational hint in its own origin?" — **moves to F-4** and is discharged by F4-3a (D-9, Δ5); its stated
  ground, that no reader can tell today, is false (B17). The facet keeps only `revert`'s origin rollback (§6.5: for
  `revert` the hint origin counts as part of the author origin). The ledger line already says so, in a note
  under PM 1163 that names the receiver as "F4-3"; the one edit left is F4-3 → F4-3a (R3 Ax5 MIN-5; rev 3 still
  asked the PM to "update the ledger").
- The three legacy-colour slots rev 5.2 cited in `presentational.rs` are **closed** (rev 5.3; R5 Ax5 MIN-5; §0.3a
  Dr-4): `#11-dom-compat-legacy-color-code-points` (#801), `#11-dom-compat-legacy-color-named-colors` (#840) and
  `#11-dom-compat-legacy-color-whitespace-empty-order` (#843); ledger `:1955`–`:1957`, read 2026-12-03. The parser
  stays in `elidex-dom-compat` (§1.8) and this program touches none of them.
- **Slots rev 5 and rev 5.1 cite, as the ledger reads on 2026-12-02** (this memo edits no ledger).
  `#11-dir-attribute-ua-rule-in-core` (`:1966`): widened by PM 1357 to every HTML §15.3.5 UA rule absent from the core
  UA sheet, and by PM 1360's note the sole receiver of the four's §15.3.5 `isolate` (D-6 (a)).
  `#11-html-iso-8859-8-bidi-override-compat` (`:2042`; PM 1357; compat): the ISO-8859-8 `bidi-override` rule, `*|*`
  included, which D-8 names as a third subject class. `#11-html-obsolete-element-rendering-equivalences` (`:2041`; PM
  1340 (2)): §9.8 PF-7. `#11-a11y-default-role-on-handler` (`:1990`; registered under PM 1164): by PM 1353 it also
  holds the "in terms of semantics" half of HTML §16.3.3 for `dir` and the other pairs.
  `#11-list-counter-baking-ua-rule-and-hints` (`:1483`): its row names `dir`'s core display rule and S-dir.
  `#11-marquee-animated-rendering` (`:2029`; registered under PM 1285, after PM 1283 (2)). Rev 5.1 adds two:
  `#11-css-text-size-adjust-unsupported` (`:2013`; registered under PM 1225, Owner L1), the receiver of
  `-webkit-text-size-adjust`'s drop (§5.3, F4-3b); and `#11-shadow-slot-assignment-flat-tree` (`:693`, its REGISTER
  row; P2), the source of a slot's assigned nodes (§1.1; rev 5.1 had it as the receiver of two defects, which its
  slice B removed, #850).
- **Slots and programs rev 5.3 cites for the first time, as the ledger reads on 2026-12-03** (this memo edits no
  ledger; each is a pointer this program adds, and none is closed by it).
  - `#11-render-constructs-in-dom-tree` (`:2008`; registered 2026-12-03, PM 1383; Owner rendering, lead Layout;
    PM 1385 for the marker's direct writers): the receiver of the generated-content defect F4-3p-dir's cell records,
    and of what the table fixup does to the cell → table walk (§1.1, §5.3; R5 Ax5 IMP-2). **Two input lines for
    that program**, for the PM to route: a UA shadow tree's template is declared by its host kind's handler and
    built by CV-details (D-11; E26 D7), and whether the tree it instantiates is a render construct under that
    program's exit is that program's question, not answered here; and this memo builds no pseudo-element route
    (I16), so the first UA rule with a pseudo-element meets that program's form of a generated entity, whichever
    lands second.
  - `#11-enginemode-full-session-threading` (`:800`; Re-eval 2026-12-31, PM 472): the iframe builders and the
    navigation rebuild fix `BrowserCompat`, and the CSS parse path strips vendor prefixes before any mode is read
    (the site of B28's `DROP_PROPERTIES`). D-7 and I4 are the shape that slot's repair lands on: `elidex-style` takes
    a registry and reads no mode, so threading `EngineMode` through those builders is a choice of registry at each,
    by D-7's rule, with nothing changed in the cascade. This program changes no mode plumbing; from F4-1b those
    sites get the compat registry, as they get the compat arm today (§5.3; R5 Ax5 MIN-2).
  - The tree-model program (`docs/plans/2026-11-tree-model-shadow-root-is-a-root-umbrella.md` and its census file,
    both on main; slot `#11-shadow-root-is-a-tree-root`, `:1583`): F4-3p-tbl and F4-3p-dir move or replace climbs
    its census holds and add one, and each names its relation and updates the census rows in its own PR (§5.3; R5
    Ax5 MIN-3).
  - `#11-img-responsive-source-selection` (the ledger points to IBP `:1679`): the writer of `img`'s dimension attribute
    source, whose lander chooses how the recorded source is represented and re-points F4-3p-src's query to it in the
    same PR (§1.1; k6 (a); R5 Ax3 MIN-3). Until it lands, the hint of an `img` with a selected `source` is wrong.
  - `#11-input-image-state` (the ledger has the ID alone at 2026-12-19; its gap, owner, trigger and date are proposed to
    the PM with rev 5.5.2): the Image Button's request state, if F4-3b's plan needs it (k6 (c)).
  - `#11-runtime-handler-element-classification` (PM 1887; in the PM's queue for registration at 2026-12-19): the classification of an element whose
    handler is registered at run time (I19).
  - `#11-form-numeric-attr-html-integer-parsing` (`:345`; Owner L3; its #847 facet): the receiver of the inline
    numeric getters in `vm/host` that are no copy of an HTML integer rule (§0.3a Dr-1). This program touches none.

### §9.6 For the PM — consequences that cross a ratified record or another program (no principle splits)

1. **`tt` (§4.2, Δ2).** The criterion is PM 1152's; the recorded carve's extent grows by `tt` in `BrowserCore` /
   `App`. The first record (list-counter memo §9, `:1924`) words carve (2) as "the rules of §16.2-obsolete elements
   (#408's compat sheet), less `dir`'s, which HTML §16.3.3 equates with `ul` (D-6)" (rev 2 quoted it without its
   last clause; §4.4 annotates that clause); `tt` was not in that sheet. The PM confirms the growth falls under PM
   1152, or routes it.
   **Ruled (PM 1162)**: inside PM 1152's carve (`tt` is obsolete under HTML §16.2), on the condition that #408's
   reason is not rung 1. #408 gives three reasons (PN-4, verbatim with sources). §4.2's table gives each its rung:
   R-a and R-b are pragmatic. R-c serves a rung-1 requirement (reach), which F-4 keeps (D-8, k1, T-SH2), but as a
   reason for **core placement** it is a workaround and so pragmatic. None is a rung-1 reason for the exception, so
   the overturn of #408's exception is recorded (§4.2). **PM 1164 agrees with the reading**; the overturn is
   recorded under PM 1163 / PM 1164.
2. **`dir` under D-6 (§9.2).** *(Rev 5: `display` is no longer among the units this item moves. S-dir lands it before
   F4-0 and LC-3 takes over its source; the rows below are marked. The S-dir memo's RD-4, RD-6.)* Declaring the
   equivalence gives `dir` all of `ul`'s units at once. That moves units
   between slices of two other plans: the list-counter program's LC-5 (`dir`'s non-counter units) and
   `IBP-ua-display` (`dir`'s `display`, its F-12 input). Every cell involved turns right earlier, none wrong; the
   ownership lines of those two memos change. **Accepted (PM 1162).** The cells, from the units' side and from the
   cells' side:

   | Unit (list-counter memo rev 3.7 (`f619a19b`) §4.3; identical at `703737ef`) | `dir`'s part was | Now | `dir`'s value today → at LC-3 |
   |---|---|---|---|
   | U1 `dir, …, ul { display: block }` | `IBP-ua-display`, via that memo's §7 F-12. IBP Appendix G seeds `dir` in the
   compat `dir, listing, plaintext, xmp { display: block }` rule (IBP `:1954`–`:1956`) | rev 4.1: LC-3. **Rev 5: as
   the list-counter memo wrote it** — `IBP-ua-display`'s population, placed by F-12 in the core sheet, and found built
   by **S-dir** before F4-0 (PM 1310; the seed's word "compat" is input only). At LC-3 the equivalence takes over the
   source | `inline` → `block` at S-dir, in every mode and tree; `block` → `block` at LC-3 |
   | U3 `dir, dl, menu, ol, ul { margin-block: 1em }` | LC-5 | **LC-3**, as `ul` holds it at LC-3's base (physical `margin-top` / `-bottom`, `ua.rs:53`–`:57`; F-9 is the flow-relative repair) | 0 → 1em |
   | U6 `dir, menu, ol, ul { padding-inline-start: 40px }` | LC-5 | **LC-3**, as `ul` holds it (physical `padding-left`) | 0 → 40px |
   | U7 `counter-reset: list-item` | LC-3 | LC-3 (unchanged) | — |
   | U4, U9 – U11, and `dir[type]` (U12, through `ul[type]`'s overlay) | LC-5 | LC-5, unchanged: `ul` gets them at LC-5 and `dir` follows in the same change, so LC-5 writes nothing for `dir` | — |

   **Rev 2's check of every `dir` cell under the rewritten D-6 (PM 1163 P2's condition).** Rev 1.1's model was
   "`dir` resolves to `ul`'s entry and holds no unit of its own". Rev 2's is "`dir` gets `ul`'s units by the
   equivalence, and §15's `dir`-subject rules are compat units of `dir`'s own". Cell by cell:

   | `dir` cell | Rev 1.1's outcome | Under rev 2's D-6 | Changed? |
   |---|---|---|---|
   | U7 `counter-reset: list-item` on `dir` (LC-3) | every mode, from `ul`'s core unit | every mode, from `ul`'s core unit, by the equivalence | no |
   | U1 `display: block` (at LC-3) | `block` in every mode | `block` in every mode. Rev 5: from S-dir's core rule
   until LC-3, from `ul`'s core unit after it; `dir` has no compat `display` unit | no for the value; it is right
   earlier, from S-dir (PM 1310) |
   | U3 margins, U6 padding (at LC-3) | `ul`'s values in every mode | `ul`'s values in every mode | no |
   | U4, U9 – U11 (at LC-5) | follow `ul` | follow `ul`; the nested rules' ancestor compounds match a `dir` ancestor by its own name or as `ul` (D-6 (b)) | no |
   | U12 `dir[type]` | `ul[type]`'s overlay: compat registry only | the same overlay, called for `dir` through the entry: compat registry only | no |
   | W-DIR (`dir`'s computed `display`, margins and padding equal `ul`'s in every mode) | holds from LC-3 | rev 5: its
   `display` part is green from S-dir, in every mode, and stays green; its margins and padding hold from LC-3 | no for
   the end state; the `display` part is green earlier |
   | W-H5 (`dir`'s counter, b = 1) | unchanged, LC-3 | unchanged, LC-3 | no |
   | IBP Appendix G's `dir` witness (computes `inline`, spec `block`) | (rev 1.1's cell named an order against PR-1d
   and a compat rule; both withdrawn, rev 5) | rev 5: **the `dir` witness never fires.** `dir`'s `display` is repaired
   before any exposer, by S-dir's core rule or, if its base comes first, by `IBP-ua-display`'s (the S-dir memo's §4.4)
   — not by a compat unit, and not under a pin | no for the end value (`block`). No pin is recorded on the cell at any
   base (PM 1310 (3)) |
   | T-EQ | "equal UA-default candidates" | equal computed values; the candidate sets differ under the compat registry
   by `dir`'s own compat units, of which none is landed | no outcome changes; the cell's wording moves from candidates
   to computed values (§6.2) |

   No `dir` cell outcome changes, so PM 1163's stop condition is not met.

   *From the cells' side.* (a) The list-counter memo's §6: **no cell there measures `dir`'s `display`, margins or
   padding** (R3 is `menu`; R1, P18 and R4 are `ul`), so no §6 cell changes its first-green slice. W-H5 (`dir`'s
   counter, b = 1) keeps its value and LC-3; the implicit counters key on the tag, so it does not move with `dir`'s
   `display` (the S-dir memo's SB15). The moved units have no cell, so LC-3's plan owes one, proposed here as
   **W-DIR**: `<div><ul><li>a</ul><dir><li>b</dir></div>`, where `dir`'s computed `display`, margins and padding equal
   `ul`'s in every mode. **Rev 5: it is the only cell that asserts `dir`'s `display` equals `ul`'s; its `display` part
   is green from S-dir and stays green, and its first green as a whole is LC-3**, for the margins and the padding. For
   `listing`, `plaintext` and `xmp`, PF-7's T-EQ cells stand in W-DIR's place (§9.8). (b) IBP: **`dir` stays in
   Appendix G's derived population and is found built** (rev 5; rev 4.1's "`dir` leaves Appendix G's population" is
   withdrawn: the S-dir memo's §0.3, D-S10). The class is "Spec `block` / `inline-block`, element computes `inline`"
   (`:1954`–`:1956`), exposed at PR-1d; E12 has `IBP-ua-display` before PR-1a, and in every order the rule is built by
   then, so the witness does not fire and nothing is pinned. **No cell of this program turns wrong.** Each of U3 and
   U6 goes from a non-spec value to `ul`'s at LC-3, and U1 at S-dir, which HTML §16.3.3 requires. W-H5's value is
   unchanged. The class's witness, an empty element with `line-height` that adds nothing to its neighbour's line, is
   right as a block too (IBP `:1957`–`:1959`).
3. **The record of §4.3** is owed with F4-2a's and F4-3's landings, not with this memo's. §4.4's record (the
   list-counter memo's D-6) is owed with this memo's approval: PM 1163 has approved it, and the ledger pointer is
   the PM's / pmo's.
4. **Sequencing in the window (PM 1163 P6).** **Ruled (PM 1167 item 1; PM 1174)**: the old compat sheet is
   frozen from F4-0 onward; core additions are not; a slice blocked only by the freeze reports to the PM (D-16,
   k8). Rev 5: the compat members of `IBP-ua-display`'s population are landed by S-1 before the census, and none is
   pinned
   (the seam memo; §4.6).
5. **`canvas` and k9 (PM 1163 P1).** **Ruled (PM 1167 item 2)**: accepted as written; if removing the hint would
   turn a right production cell wrong, F4-3b's `canvas` part waits for `canvas` sizing from its bitmap's natural
   dimensions, and the PM sequences that against IBP F14 (k9). F4-0's c11u measurement decides which case holds.
   In the wait branch the hint's home is a compat overlay (k9; rev 4).
6. **Where the hint-origin fix sits (PM 1163 P4).** **Ruled (PM 1167 item 3)**: F4-3a lands ahead of
   `IBP-classify` if it touches neither the handler connection nor the unit model, and stays behind otherwise. Its
   plan's first step is that check (§5.1, §5.3); the window table has the column (W0a). (Rev 5.5: what "behind"
   names is k7's, §5.1.)
7. **`li[value]`'s status (PM 1163 P5's definition).** **Ruled (PM 1167 item 4)**: *current*, so core. The
   attribute is among `li`'s content attributes; the parent condition is a conformance condition on the document
   (§1.3).
8. **State writers and the entries (B18).** **Ruled (PM 1167 item 5; PM 1168 Q4)**:
   `#11-form-control-state-at-every-cascade-entry` (L3) is registered, and its text covers both gaps of B18 — no
   writer at the `resolve_styles` and print entries, and none for a later change of the `disabled` attribute or a
   `fieldset` toggle. F-4 cites it (§1.7, §9.5). `:visited` has no writer at all (B18), by a privacy choice stated
   at `walk.rs:494`–`:495`; the `a:visited` unit is unreachable until that changes.
9. **P2's first constraint, as this memo reads it.** "§15's own `dir`-subject rules keep matching" is kept as: they
   are units with subject `dir`, and they match `dir` elements wherever they are installed — the compat registry,
   since `dir` is non-conforming (D-6 (a)). In the core modes they are carved like every §16.2 element's own rules
   (PM 1152's carve (2)), and `dir`'s rendering there is `ul`'s core units, by the equivalence. No `dir` cell
   depends on this (§9.6 (2)), because every declaration those rules make, `ul`'s units make too. **Ruled (PM 1167
   item 6)**: accepted, on the enumeration of §4.5 — fourteen rules name `dir`, each naming `ul` in the same rule;
   no `dir`-only rule exists.

**Sent in rev 3, and what became of each.**

10. **A sibling of PM 1168 Q1's ruling** (Appendix G's fourth compat row, `:1946`, and the restated edge).
    PM 1173 (10) approved rev 3's E12b as an ordering; **PM 1174 withdrew that approval and reversed Q1 (b)**.
    Under form B the row was a member of the one population like the others (rev 4's §4.6; since PM 1224 its four
    elements are S-1's, the seam memo's M1 – M4), so the question of a sibling
    is moot. The report of the correction to the user is the PM's (PM 1174).
11. **The slice of `center`'s centering (PM 1168 Q5).** **Ruled (PM 1173 (11))**: F4-3b, as this memo placed it
    (k12; Δ9). The two reasons stand: before F4-3a a hint on a slotted element beats `::slotted()` (B17), so a
    conversion in F4-2a would turn c22 wrong; and in F4-2a the only hint form is the generator.
12. **Six deferred items with no receiver** in `crates/dom/elidex-dom-compat/src/lib.rs:24`–`:35`. **Ruled**:
    PM 1173 (12) asked for a record for each (the records file's Part A); PM 1176 registers them after the PM's
    premise check; PM 1174 (2) set the owners of the two defects beside `blink`; PM 1195 (A5) gave the `-webkit-`
    line no slot and its corrected ground to F4-3b, and **PM 1225 re-ruled it**: the `text-size-adjust` half is
    `#11-css-text-size-adjust-unsupported` (Owner L1), which F4-3b's rustdoc cites, with Compatibility Standard
    §3.4.2, without calling the drop spec-correct (rev 5.1). §5.3's F4-3b entry has each disposition. Rev 3 missed that the
    same items are listed in `legacy_dom.rs:6`–`:13` too, and that two of the six are not deferred work at all
    (R3 Ax3 MIN-3).
13. **Records for the PM / pmo to apply.** **Ruled (PM 1173 (13), PM 1176)**: PM 1173 (13) has Layout put every
    record row in one file with exact wording, which the PM checks and pmo applies (rev 5.1; R4 Ax5 MIN-1: rev 4.1
    named PM 1176 alone); PM 1176 holds them until this revision's approval PR lands,
    then regenerated against it. The set, from this revision: PF-4 – PF-6 (§9.8; PF-7 is registered); the color-well input line on
    `#11-form-control-ua-rendering-fidelity`, the replacement trigger and the `bdo` input line on
    `#11-dir-attribute-ua-rule-in-core`, the F-9 slot's `dir` clause, and the one-word edit of the `revert`
    facet's note (§9.5); the pointers of §9.3 (rev 5: no pin record; PF-7 is registered already, so the set registers
    PF-4 – PF-6 and re-points S-1's two PF-5 comments). None of them
    describes E12b.

**New in rev 4.**

14. *(Superseded; moved verbatim to the record file.)*
15. **The gate of F4-3p-dir, F4-3p-ecs and F4-3p-dim.** PM 1167 item 3 lets F4-3a land ahead of `IBP-classify`
    if it touches neither the `HtmlElementHandler` connection nor the unit model. The three prerequisites meet
    that condition by what they edit (§5.1). The PM's lens for item 3 reads the same for them: rung 1, a defect
    observable today (the `dir=auto` walk is not HTML's algorithm; the nested `cellpadding` cell); Ideal over
    pragmatic, no reason to wait; Order B kept, since IBP's connection is untouched. The ruling named F4-3a only,
    so the PM confirms the gate, or holds them behind `IBP-classify`. **Confirmed on a condition (PM 1211)**:
    they may go before `IBP-classify` only if none touches `HtmlElementHandler`'s wiring or the per-element
    unit model, and one that needs to stays after it under Order B. Rev 4's "the three meet that condition"
    is withdrawn for two of them: §5.1's table says F4-3p-dim is ahead on this base's facts, and names the
    deciding question for F4-3p-dir and for F4-3p-ecs. (Since rev 5.5.2 the table answers it for F4-3p-ecs's two
    PRs, ahead on this base's facts; F4-3p-dir's is open. Rev 5.5: what "after it" names is k7's, §5.1.)
16. **One sentence for design doc 07 §7.6** (§4.3; R3 Ax5 MIN-4). "A deprecation record needs a `Legacy` status"
    narrows §7.7's usage-only criterion for `Deprecated`. PM 1163 P3 kept the `Deprecated` layer on the ground
    that dropping it "edits the ratified design SSoT, which needs the user"; this sentence edits the same SSoT's
    criterion. The PM rules it, or takes it to the user. F4-1d does not land before that. **Not ruled by the PM
    (PM 1211)**: 07 is an SSoT that CLAUDE.md's core / compat / deprecated principle names, so **the user
    decides**. The PM has the text of §7.6 and of the §7.7 lines the sentence narrows, before and after, to put
    to the user. Rev 4.1: F4-1d waited for that ruling, and nothing else in this memo did. **Ruled by the user (PM
    1226 (user), 2026-11-28; folded in rev 5.1)**: option A. The text the user saw, to be inserted after the §7.6
    enum block: 「HtmlSpecLevelの`Deprecated`は、`Legacy`に分類された機能（HTML仕様がobsoleteとする要素・属性）にのみ付く。HTML仕様で現行の機能は、使用率が1%以下でもコア（`Html5`）のままである。7.7節の使用率基準は、HTMLについてはこの範囲の中で適用する。」
    The user's answer: 「設計書 07 §7.6 については足していいです」. It approves the narrowing itself: §7.7's usage
    criterion applies to HTML only within the `Legacy` scope. The final wording is still settled by F4-1d's per-PR
    plan and its plan-review; if that wording changes the meaning (the scope, or which layers it covers), it comes
    back to the PM. F4-1d is unblocked on this point (§5.1, k16, §5.3).
17. *(Superseded; moved verbatim to the record file.)*
18. **PF-7** (§9.8): a receiver for HTML §16.3.3's four equivalences other than `dir`'s, which are in no
    program's population. The alternative, that LC-3 declares all five when it creates the table, is named
    there; this memo does not redesign LC-3. **Accepted as proposed (PM 1211)**: LC-3 stays the sole creator of
    the equivalence table. Rev 4.1: "PF-7 is registered with rev 4's record set when the approval PR lands (PM 1176),
    not
    now" — **superseded by PM 1340 (2)**: registered 2026-12-01 (`#11-html-obsolete-element-rendering-equivalences`,
    ledger `:2041`).

**New in rev 4.1.** Items 19 – 21, all superseded, are moved verbatim to the record file.

**New in rev 5.**

22. **The form of RD-1, decided here** (D-5). The S-dir memo requires a form and does not choose one; the seam memo's
    record names two. This memo takes the named, closed set, and D-5 gives the lens line by line. No principle picks
    the other form, so it is reported and not asked. Two rulings stand against the other form: PM 1340 (1) (`display`
    only) and PM 1211 on (18) (LC-3 is the table's sole creator).
23. **The census also pins the properties of the five recorded subjects that are not current** (§5.2). Neither sibling
    memo asks for it. Without it D-16's exception, which is for `display` (and the `isolate`), would be enforced as an
    exception for any rule of the four. Lens: the fail-safe direction and *Supported-surface testing* pick it; no
    principle is against it.
24. **The annotation of the list-counter memo's `:1955` has no drafted successor.** Rev 4.1's annotation (PM 1174)
    says this memo's criterion "has no exception" and that `dir`'s core rendering "comes from the equivalence". Since
    PM 1310 `:1955`'s own words, "with `dir` as its second exception (D-6)", are true as written for `display`. PM
    1317 (f)2 and PM 1340 (4) rule `:1924` only. Two readings. (A) `:1955` needs no annotation for `dir` any more, and
    keeps only the part on `tt` (Δ2), which is not wording; this follows *One issue, one way* (the same treatment as
    `:1924`, whose clause now reads as written) and PM 1317 (f)2's precedent. (B) `:1955` is annotated as `:1924` is,
    with a named exception for `display`, because the line is inside the user-ruling record and PM 1174 ruled it
    "annotated … the same as `:1924`"; this follows the record's integrity (PM 1168 Q2's lens). The two agree on every
    cell and differ in what the PM / pmo attaches to the record. **For the PM**; this memo drafts neither. **Ruled (PM
    1362 (1))**: reading B — `:1955` is annotated with a named exception, as `:1924` is; the line is added in the
    `:1924` extension PR, not by this memo (rev 5.1).
25. **What rev 5 did not fold — folded in rev 5.1.** PM 1224 item 3 gave rev 5 three things: the seam's removal,
    which rev 5 did; "the 6 independent IMPs + MINs" of round 4; and then a full round 5. With them PM 1225 and PM
    1226 (user). Rev 5's brief was the sibling plans' requirements, so it left the other two to its next revision.
    **Rev 5.1 folds them** (PM 1362 (2)): the six IMPs and every MIN rev 5 did not make moot, PM 1225 (§5.3's F4-3b
    bullet, B28, §3.2, §9.6 (12)) and PM 1226 (user) (D-5, §4.3, §5.1's F4-1d gate, k16, §5.3's F4-1d bullet, §9.6
    (16), §10). Nothing of PM 1224 item 3 is pending before round 5.
26. **Pre-existing ledger line numbers — resolved in rev 5.1** (PM 1362 (3)). Rev 5 had re-read only the rows it
    added or changed, and found `#11-dir-attribute-ua-rule-in-core` moved from `:1963` to `:1964`. Rev 5.1 cites every
    ledger row slot ID first, with the line as an auxiliary pointer (§0.1), and re-read each cited row on 2026-12-02.
    Lines restated, old → new: `#11-dir-attribute-ua-rule-in-core` `:1964` → `:1966`;
    `#11-html-element-type-tests-without-namespace` `:1703` → `:1704` (`:1703` is
    `#11-dom-interface-objects-exposure`); `#11-ancestor-walk-depth-cap-default` `:1960` → `:1963`;
    `#11-ua-sheet-flow-relative-box-properties` `:1965` → `:1968`; `#11-created-element-components-on-handler` (PF-1)
    `:1986` → `:1989`; `#11-a11y-default-role-on-handler` `:1988` → `:1990` (PF-2's line, `:1987`, was already
    off); `#11-form-control-state-at-every-cascade-entry` `:1989` → `:1992`; `#11-marquee-animated-rendering` `:2027`
    → `:2029`; `#11-html-obsolete-element-rendering-equivalences` (PF-7) `:2039` → `:2041`;
    `#11-html-iso-8859-8-bidi-override-compat` `:2040` → `:2042`. Unchanged: `#11-form-control-ua-rendering-fidelity`
    `:801`, `#11-css-wide-revert-keyword` `:719`, `#11-ua-sheet-html-rendering-display-fidelity`'s NOT REGISTERED row
    `:704`, `#11-html-fragment-serializer-conformance` `:1294`, `#11-list-counter-baking-ua-rule-and-hints` `:1483`,
    `#11-document-base-url` `:660`. New in rev 5.1: `#11-css-text-size-adjust-unsupported` `:2013`,
    `#11-shadow-slot-assignment-flat-tree` `:693` (its REGISTER row). The ledger gained rows while it was read, which
    is why the ID is the reference.

**New in rev 5.1.**

27. **F4-3p-ecs is two PRs, F4-3p-tbl and F4-3p-src** (§5.1; R4 Ax3 IMP-6). The terminality test now has a second
    half, that a cut's pieces must be ones a review or the order sees apart (a different gate or predecessor, or a
    different axis). With it the test and the slices agree: it cuts F4-3p-ecs (two readers, and different axes: F4-3p-tbl
    touches D and E, F4-3p-src does not; §5.1, rev 5.5.2), and keeps F4-3p-dir (its cut is a two-step), F4-1a and F4-3p-dim (pieces of one kind) whole,
    each with the cut it rejects stated. PM 1211 (15)'s condition applies to each of the two PRs separately, as this
    memo already applied it to each prerequisite (§5.1); "F4-3p-ecs" names the node. Lens: *Edge-dense work*
    (the narrowest slice the test allows) picks the cut; no principle is against it. (Rev 5.5.3: the second lens given
    until now, that no slice waits behind its partner's gate, no longer tells them apart, since both are ahead.) Reported, not asked.
28. **D-1's third kind, the forced value, and F4-1e** (D-1, I33, §5.1, §9.4 line 7; R4 Ax2 IMP-3). HTML §15.4.1's
    `audio` force is a UA default outside §15.2's two positions, so rev 4.1's "no third" was false. It gets one home
    on the element kind's handler and one creator, F4-1e, with a reader and a pinned population, which is D-3's form
    for the global contribution. It touches a ratified record of another program: IBP's F15 Home (`:1186`) names the
    force. Rev 5.1 reported this as not asked; because it changes IBP's ratified record, the PM took it to the user
    (PM 1224 (2)). **Decided by the user (PM 1377 (USER DECISION), 2026-12-02; folded in rev 5.2)**: option (a), the
    PM's recommendation. HTML §15.4.1's `audio` force goes on F-4's handler as D-1's third kind, the forced value, and
    the force part of IBP's ratified F15 Home moves to F-4 at F4-1e's landing. The text the user saw:
    「F-4 の handler に移す。F-4 の『1 つの持ち主、1 つの作り手』の形に揃い、lens (plugin-first、One issue, one way) は全部こちら。移るのは置き場所だけで、強制するという中身は変わらない」
    The content of the force is unchanged; only its home moves. §7.3 and §9.4 move that part of the Home at
    F4-1e's landing, recorded in IBP's idiom by the PM's decision as the rest of the Home is (§7.3 (2)); the
    annotation of `:1186` is owed at F4-1e's landing and written by the PM / pmo (§9.3). The form `IBP-ua-display`
    builds the force in before F4-1e stays its plan's (PM 1243). The lens rev 5.1 gave, which the option text
    restates: *Plugin-first* and *One issue, one way* (no tag branch outside the seam; one home) pick it; *設計優先*
    and the no-dead-window rule are met by D-3's idiom; no principle picks a home outside the handler.
29. **An input line for CV-details** (§9.4; R4 Ax2 IMP-1). T-WIT's positive UA-shadow case cannot pass at F4-0's
    base, which has no UA shadow tree writer and no matcher support for a UA-origin `:host` compound. It moves to the
    PR that lands the first UA shadow sheet, which is CV-details' (or F4-1b's, if it moves one). That PR already
    builds both prerequisites under E26 D7; the line adds the census case to it. The PM routes the line with this
    memo's record set (PM 1176).

**New in rev 5.3** (round 5, on `86906d7a`). No item asks for a ruling: on each, every principle picks one option or
is indifferent, and none overturns a ruling listed in §0.2.

30. **`ElementFact` has one creator, F4-3b, and F4-1e follows it** (D-1, k19, §5.1; R5 Ax2 IMP-1). Rev 5.2 had the
    set created "(NEW)" by F4-3b and needed by F4-1e, with the two unordered. Three ways to one creator were open:
    F4-1e after F4-3b; F4-3b after F4-1e; or a condition type of the forced value's own. D-1 gives the lens line by
    line: *One issue, one way* rejects the third; *設計優先* (no dead window), *ECS-native first*,
    *Supported-surface testing* and the order's effect on LC-3 pick the first; no line picks the second. **What it
    changes for the PM**: one edge is added to the program's order, F4-3b → F4-1e, behind LC-3's gate and not in
    front of it, so `dependency-order.md` gains that edge and LC-3's chain is unchanged; and the annotation of IBP
    `:1186`, owed at F4-1e's landing (PM 1377; §9.3), comes later than rev 5.2's order allowed. PM 1377's content is
    untouched: the home, and "at F4-1e's landing".
31. **The forced value is the computed value, written after `adjust_display`** (D-1, I33, §1.8; R5 Ax4 MIN-2, Ax1
    MIN-1). HTML §15.4.1's "compute to" names CSS Cascade 5 §4.4's stage. The existing step that rewrites computed
    `display` is not merged with the forced-value step and is not moved; the force is the last write. D-1 gives the
    lens; every line picks that order. For `display: none` the two orders give one result at this base, so the
    decision is for the kind. One mechanism comes with it, reported because it is a check no ruling asked for: the
    kind admits a forced value only for a property in a closed allow-list, `display` alone at F4-1e; a lander that
    needs another property adds it and states where its value is written. Rev 5.3 stated a deny-list (reject a
    property from which another's computed value is derived), which fails open when the derivation is not listed;
    the allow-list fails closed, the fail-safe direction (rev 5.4, F5-N3).
32. **The base stays `fda881fb`, with the moved state recorded at `99032917`** (§0.1, §0.3a; the status line gives
    the reason). The alternative was to re-anchor every `file:line` to `99032917`. Lens: *claims a slice acts on are
    true at the base it lands on* — a line number is re-grepped by its slice at that slice's base (§5.3), so
    re-anchoring it here makes nothing true at a landing; a claim that routes work is acted on from this memo
    without a re-grep, so it is the one restated. *Ideal over pragmatic* does not pick the re-anchor: it would
    restate several hundred pointers and leave them stale at the next commit on main. What rev 5.3 did not do
    is said in §0.3a Dr-9: a state claim in a changed file that no Dr row names was not re-measured.
33. **Candidates for the PM; this memo registers nothing and invents no slot.**
    - *An append to an existing slot.* `#11-form-numeric-attr-html-integer-parsing`'s text names `size`,
      `maxLength` / `minLength` and `html_textarea_proto.rs`'s getter; `long_get_with_default`
      (`html_input_proto.rs:668` at `99032917`), a whole-string `parse::<i32>`, is a sibling its text does
      not name (§0.3a Dr-1). The candidate is one "Where" line on that slot.
    - *A classification off the seam with no slot found.* `element_subject`'s tag list (`walk.rs:92`–`:123` at
      `99032917`) decides CSS Display 3 Appendix B's unusual elements by a hard-coded `match` on the tag. It is a
      fact of the element kind held outside `HtmlElementHandler`, like PF-1 and PF-2, but it is not a UA default,
      so it is outside this program's mandate, and it is of the family `IBP-classify` moves onto the seam (IBP F4,
      F7). The ledger has no row naming it (`/usr/bin/grep -c 'element_subject\|UnusualHtml'` over the ledger → 0;
      control `tag_to_role` → non-zero). The candidate is an input line to `IBP-classify`'s plan, or a slot.
    - *A receiver F4-1e's census may need.* If an entry builds a Window document root without F9's stamp, the *not
      exposing* value is unreachable there (I35), and the cell needs a receiver by id. Rev 5.3 named the owner
      (F9's writer set, `IBP-sandbox`'s) and not a slot. **Ruled (PM 1416 item 3; rev 5.4)**: the receiver is the
      existing `#11-sandbox-flag-set-sources`, as a facet of that slot, not a new slot (I35, §5.3 F4-1e).
    - *Pointers for other programs*, each one line, in §9.5: two input lines for
      `#11-render-constructs-in-dom-tree`; one line on `#11-enginemode-full-session-threading` (D-7 and I4 as the
      shape its repair lands on); the tree-model census rows F4-3p-tbl and F4-3p-dir move.
    - *Changes to this memo's approval record set* (§9.6 (13)). PF-4's proposed text is rev 5.3's (its lander
      lands no integer rule). The two annotations of the list-counter memo's user-ruling record are no longer in
      the set: they landed with #839 (§9.3).

**New in rev 5.5** (PM 1862). One ruling is recorded; no item asks for a new one.

34. **The order against `IBP-classify` is B′ (PM 1862, 2026-12-19, amending PM 1162's OQ-3 = B).** k7 is rewritten
    and is the one statement of the order; §7.6 records the ruling; k6 follows LC-3's chain and finds no edge to E3
    or E31 on what this memo decides. **What it leaves with the PM**: (a) k6's backstop and its question (c) — a
    per-PR plan in front of LC-3 that finds it needs a fact that neither its base nor the first nested PR supplies
    reports before code, and the PM then sequences it or rules; (b) the return path of k7 — if the first nested PR's plan cannot show a condition,
    the question comes back for a ruling on Order A; (c) the owners and estimates of E3 and E31, which the later
    nested PRs that consume them, and `IBP-layout` through those, still wait for (§7.5). **Records it does not write**: IBP, the list-counter memo and
    the E26 memo are not edited by this revision. Their sentences that speak of the node as one PR are, for their owners
    to annotate: IBP `:1365`, `:1396`, `:1397`, `:1400` and `:1422`; the E26 memo's c5 (`:697`, `:946`); the list-counter
    memo `:1061`, `:1477`, `:1496` – `:1502`, `:1751` and `:1799` – `:1800` (rev 5.5.3). The `IBP-classify` plan-memo's own list has the first two. `IBP-classify`'s plan-memo, which makes the cut, is
    Layout's to write and takes §9.4's lines and k7's conditions as input.

### §9.7 Scout questions (facts the slices' plans need; not blocking this memo)

- **SQ-1**: which SVG / MathML elements does elidex create whose local name an HTML rule names, and what does each
  compute today? And what does `dir` compute on an SVG and a MathML element in each mode? (c15, c15s, c15m, c15ma;
  F4-0 measures.)
- **SQ-2** — *answered in rev 1.1 by OQ-1's table, §8.0 here (PM 1162 replaces the question, in the record file's §8)*: where do the parser's void /
  raw-text element tables and the accessibility role table live, and how many tag-keyed branches does each have?
- **SQ-3**: does `IBP-classify`'s Appendix B site list include any reader that would need the *compat* registry?
  (§7.2's named risk. Under B, and under B′, it is an input line to the plan of `IBP-classify`'s first nested PR, §9.4
  and k7, and F4-1 re-asks it at its base.)
- **SQ-4**: what does `elidex-navigation` use from `elidex-dom-compat` (`crates/shell/elidex-navigation/Cargo.toml`
  lists it)? (F4-2a.)
- **SQ-5** — *answered in rev 3* (B19): there is no directionality algorithm outside the hint generator, and the
  selector matcher has no `:dir()` arm. `elidex-ecs` hosts tree algorithms over its own components, and
  `elidex-form-core` read-only derivations over the tree and form-control state; step 1 of *auto directionality*
  reads a control's value, so the home is `elidex-form-core` (§1.1). F4-3p-dir's plan re-greps at its base.
- **SQ-6**: does elidex select a `source` for an `img` in a `picture` (HTML §4.8.3's dimension attribute source)?
  If not, the fact's query returns the `img` itself, which is the spec's initial value. (F4-3p-src.)
- **SQ-7**: what size does layout give a `canvas` that has `width` / `height` attributes, no author size and no
  drawn context, in `BrowserCore`? (c11u, k9; F4-0 measures it.)
- **SQ-8**: do `IBP-classify`'s planned queries need a handler registered at run time to be visible (I19)? (An
  input line to its first nested PR's plan, which decides it: §9.4; k7 item 4.)

### §9.8 Findings for the PM — slots this program found (PF-1, PF-2 and PF-7 registered; PF-4 – PF-6 proposed)

PF-1 and PF-2 are the Plugin-first defects in the homes of the facets F4-1a deletes (PM 1162, OQ-1); the PM
**registered both** (PM 1164). PF-7 is registered since 2026-12-01 (PM 1340 (2)). PF-4 – PF-6 are proposed slot texts
for the PM to register; nothing here is applied
by this PR, and the records are held until its approval (PM 1176). Each is a defect independent of F-4.

- **PF-1** — **registered (PM 1164)**: `#11-created-element-components-on-handler`, owner L3, **Re-eval-date**:
  2026-12-31 (ledger `:1989`). *Defect*: which intrinsic components an element kind
  gets at creation (DOM §4.9 Interface Element's *create an element*; for elidex, `IframeData` for HTML `iframe`, HTML §4.8.5) is decided by
  a hard-coded tag test inside the canonical derivation, not on `HtmlElementHandler`. *Where*:
  `derive_created_element_components` (`crates/dom/elidex-custom-elements/src/created_element.rs:56`, the branch
  at `:71`), called by the parser (`crates/dom/elidex-html-parser/src/element_init.rs:109`) and `createElement`
  (`crates/dom/elidex-dom-api/src/document.rs:219`). The derivation itself stays one site (One issue, one way);
  only its per-kind dispatch moves to the seam.
- **PF-2** — **registered (PM 1164)**: `#11-a11y-default-role-on-handler`, owner L3 (`docs/architecture/dom.md`
  covers `elidex-a11y`, and L3 is the DOM lane), **Re-eval-date**: 2026-12-31 (ledger `:1990`). *Defect*: an HTML
  element's default role (HTML-AAM) is a hard-coded `match` on the tag string, with further tag tests in the tree
  builder; these are per-element-kind facts off the seam. It is also tag-string-only: the lookup takes `tag:
  &str`, so the role tree's namespace handling is the slot's to check. *Where*: `tag_to_role`
  (`crates/dom/elidex-a11y/src/roles.rs:13`) and `determine_role` (`crates/dom/elidex-a11y/src/tree.rs:150`; tag
  tests at `:163`, `:175`, `:181`–`:211`). The deleted `AccessibilityRole` (seven roles) was not a candidate home:
  AccessKit's `Role` is what the tree emits.
- **PF-3** — no new slot (the parser concern is canonical, §8.0's second row; PM 1164). Reading the serializer's lists for
  the table showed spec defects against HTML §13.3, which are **already slotted**:
  `#11-html-fragment-serializer-conformance` (owner L3; ledger `:1294`; its items (a)
  and (d)). `VOID_ELEMENTS` (`markup.rs:263`) lacks `basefont`, `bgsound`, `frame` and `keygen`, which §13.3 lists
  beside the void elements in "serializes as void". `RAW_TEXT_ELEMENTS` (`:22`) lacks `plaintext` and treats
  `noscript` as raw whatever the scripting flag (`webref body html serialising-html-fragments`). No action for
  F-4.
- **PF-4** — proposed `#11-aspect-ratio-property-and-html-hints` (R1 Ax3 IMP-1, Ax5 IMP-4; PM 1163 P1's "the one
  aspect-ratio receiver"). *Defect*: elidex has no `aspect-ratio` property (CSS Sizing 4 §4.1; B20), so the two
  mapping forms HTML §15.2 defines for it have no implementation, and four mappings HTML §15.4.3 requires are
  missing in every mode: `width` / `height` → `aspect-ratio` on `canvas` (the plain form, the only mapping
  `canvas`'s attributes have), and → `aspect-ratio` (using dimension rules) on `img`, `video` and `input` in the
  Image Button state. All four are *current* features, so they are core (D-5). *Where they land*: the two forms as
  functions beside the dimension form in `elidex-plugin` — the plain form calling the non-negative integer rule,
  `html_integer::parse_html_nonnegative_integer` (NEW: on main since #847), which this slot's lander neither
  lands nor re-points (rev 5.3; §0.3a Dr-1; rev 5.2 gave it both), the form using dimension rules with the
  dimension-value parser (§1.8) — and the four mappings as core hint
  mappings of their handlers, in F-4's form. *Why deferred*: a mapping to a property that
  does not exist is dead code, and the property is layout work (preferred aspect ratio in sizing) outside this
  program's axes. *Check against IBP F14* (R1 Ax5 IMP-4): F14 is the natural-size contract of replaced elements, in
  the layout crates (IBP `:1185`); it is not the receiver of a cascade hint. Its named risk, "F14's
  natural-aspect-ratio channel" (IBP `:259`), is the neighbouring fact, since `auto w / h` prefers a natural ratio.
  *Owner*: proposed **Layout**; the PM confirms. *Trigger*: the first of — a program that implements the
  `aspect-ratio` property; `IBP-layout`'s plan (which says whether it does); F4-3b's landing (after which
  `canvas`'s attributes map to nothing, Δ6). **Re-eval-date**: 2026-12-31.
- **PF-5** — proposed `#11-html-presentational-hints-without-mapping` (R1 Ax3 MIN-3, Ax5 IMP-4; R2 Ax3 MIN-1, Ax4
  MIN-5). *Defect*: HTML §15 states presentational hints for which elidex has no mapping, so they are ignored in
  `BrowserCompat` too. The population is "§15's hint statements, less the registry's mappings", derived at the
  trigger. Members known at `fda881fb`, from §15.3.3, §15.3.4, §15.3.8, §15.4.3 and §15.5.13 as read for this
  memo (not a complete list): `align` on `embed`, `iframe`, `img`, `input` (Image Button) and `object`; `hspace` /
  `vspace` on `embed`, `img`, `object` and `input` (Image Button) — not on `iframe`, which §15.4.3 does not list
  for them; `iframe[frameborder]`; `border` on `object` and `input` (Image Button); `br[clear]`; `pre[wrap]`; `td`
  / `th[nowrap]`; `table[bordercolor]`, `table[rules]`, `table[frame]`; `height` on `thead`, `tbody`, `tfoot`,
  `tr`; `col[width]`; `caption[align=bottom]`; the "align descendants" half of `center`'s and `div[align]`'s
  centering (§15.3.3); and for `marquee` (§15.5.13; rev 5, the seam memo's §8.1) its hint statements — `bgcolor` (a
  legacy colour value → `background-color`), `width` / `height` (the dimension properties), `hspace` / `vspace` (the
  margins). `marquee`'s two remaining **rule declarations**, `text-align: initial` and `overflow: hidden !important`,
  are no hint statements, so the population's definition does not find them; they are named here as members so that
  they have this receiver. Its animation is not this slot's: `#11-marquee-animated-rendering` (ledger `:2029`). Each
  is non-conforming under D-5
  (none is in its element's content-attribute list), so each is a compat overlay or compat unit when it lands.
  *Why deferred*: none needs a mechanism beyond the one F4-3b lands, and none is forced into F4-3b by a ruling
  or by a cell. That is the difference from what F4-3b does add (R3 Ax3 MIN-5: rev 3's reason, that adding
  them "would make a move a feature PR", did not say why c11i, MathML's `dir` and `center`'s hint are there):
  `input`'s mapping is part of the family PM 1163 P1 moves to core (Δ4); MathML's mapping is forced by c15m the
  moment HTML's becomes HTML-only (k11); `center`'s conversion is PM 1168 Q5's (Δ9). Each member here is new
  compat behaviour that no existing cell needs, and compat is best-effort under Supported-surface testing. *Owner*: proposed **Layout** (the lane that owns the mapping form and
  `elidex-dom-compat`'s hints); the PM confirms. *Trigger*: F4-3b's landing — from then each member is one overlay
  in the form, and the slot's population is re-derived against the registry — or `IBP-ua-display` registering a
  remainder slot for §15's rules, which this could join. **Re-eval-date**: 2026-12-31.
- **PF-6** — proposed `#11-print-entry-has-no-production-caller` (R2 Ax3 MIN-4). *Defect*: the paged pipeline's
  entry, `build_paged_pipeline` (`crates/shell/elidex-shell/src/pipeline.rs:401`), is `#[allow(dead_code)]`
  ("Exposed for future print/PDF integration", `:400`) and is called only by
  `crates/shell/elidex-shell/src/pipeline/page_unit_tests.rs` (B12). CLAUDE.md *設計優先*: dead code is connected
  or deleted, and "future" names no receiver. **This memo's decision for F-4: neither, and a slot.** Lens: *設計
  優先* rejects leaving it as it is. *Edge-dense work* rejects connecting it inside F-4: that is the shell's
  print / PDF feature, a subsystem this program does not touch. *Supported-surface testing* rejects deleting it
  inside F-4: it is the only driver of the paged-pipeline tests, and of the print entry the census and the
  list-counter program's paged cells measure. *TODO 先送り禁止* then requires a receiver, which is this slot. F-4's
  slices edit the function only as a caller of signatures they change, and this memo does not call it production
  code (rev 2 did). *Owner*: proposed **L1** (paged media); the PM confirms. *Trigger*: print / PDF integration in
  the shell, or the next change to the function that is not such a caller edit. **Re-eval-date**: 2026-12-31.
- **PF-7** — **registered**: `#11-html-obsolete-element-rendering-equivalences` (ledger `:2041`, read 2026-12-02: "open (registered 2026-12-01, PM 1340; Owner Layout;
  Re-eval-date 2026-12-31)"; first receiver PF-7). Rev 4; R3 Ax5 IMP-5; **rewritten in rev 5** (the S-dir memo's RD-5,
  §4.6.2). *Defect*: HTML §16.3.3 requires that user agents treat `listing`, `plaintext` and `xmp` elements as `pre`
  elements, and `acronym` elements as `abbr` elements, "in terms of semantics and for purposes of rendering". Each is
  a "must" outside §15, so by D-6 it holds in every engine mode. elidex declares none of the four. **Its base, as rev
  5 has it**: from S-dir each of `listing`, `plaintext` and `xmp` has a core `display: block` in every engine mode and
  every tree (rev 4.1 had "after F4-2b … a `display: block` of its own under the compat registry only"); what the
  three lack of `pre`'s UA defaults is `white-space: pre`, the monospace family and the margins (`ua.rs:66`, `:73`,
  `:82`). `abbr` has no rule at this base, so `acronym`'s equivalence decides nothing yet. *Why no program has it*:
  the list-counter program decides `dir → ul` only (its D-6 and F-12; `dir`'s rules beyond `display` are that
  program's slot, `#11-list-counter-baking-ua-rule-and-hints`, ledger `:1483`, and not this one's, whatever this
  slot's catch-all reads); `IBP-ua-display`'s
  population is what the cell test finds for `display` in the production cascade, and the other defaults of `pre` are
  outside it. *Where it lands*: four declarations in the registry's equivalence table, which LC-3 creates (D-6), each
  with T-EQ's cells for its pair. **For the three pairs those cells stand where W-DIR stands for `dir`**: their
  `display` part is green from S-dir and stays green, and the rest holds from this receiver. **The hand-over of
  `display`** (D-5's yield rule): the PR that declares `listing` / `plaintext` / `xmp` `→ pre` removes that element's
  row of the §16.3.3 core set, with its D-5 and D-16 exceptions, in the same PR — each declaration its own element's,
  if they land one at a time — and no computed `display` changes. Its base check finds each of the three computing
  `block` and a unit naming it. Under this memo's reading (D-6 (b)) the equivalences also carry rules that name only
  `pre`: `<xmp wrap>` and `<listing dir=auto>` get cells when `pre[wrap]`'s mapping (PF-5) and `pre[dir=auto]`'s rule
  exist. **What this slot does not receive**: the four's §15.3.5 `unicode-bidi: isolate`, which it yields to
  `#11-dir-attribute-ua-rule-in-core` (ledger `:1966`; PM 1360); and the semantics half of §16.3.3, a facet of
  `#11-a11y-default-role-on-handler` (ledger `:1990`; PM 1353). *Why deferred*: the table does not exist before LC-3,
  and F-4 lands no equivalence. *Owner*: Layout. *Trigger*: LC-3's landing. **Re-eval-date**: 2026-12-31 (the
  ledger's). *The alternative, for the PM*: LC-3 declares all five when it creates the table — one section's five
  sentences, one lander. This memo does not redesign LC-3's slice (§9.2), so it kept the slot and names the
  alternative. **Accepted as proposed (PM 1211)**. Rev 4.1's "registered with the record set at this memo's approval
  (PM 1176), not before" is **superseded by PM 1340 (2)**, which had pmo register the slot ahead of this memo's
  approval; this memo's approval record set registers nothing for PF-7 and re-points no comment of S-dir's, which
  cites the slot directly. **PF-7 stays in this memo as the three's first receiver**; if a later revision drops or
  re-homes it, that revision says so, so that the slot's owner names another first receiver (the S-dir memo's §4.6.2).

### §9.9 Records re-pointed to this program (PM 1162, OQ-2 (i'); PM 1163 P1, P4; PM 1168)

For the part this program now takes, these records point to the named slice. Each record's other parts are
unchanged.

- The list-counter memo rev 3.7 (`f619a19b`) §1.9 ("moving them is `IBP-layout`'s repair, under the ratified
  P-1b"), its §9 item (d) ("amended when `IBP-layout` applies P-1b to the width / height hints") and its
  `IBP-layout` input line: for `embed`, `iframe`, `object`, `video`, `input` (Image Button) and `img`, the repair
  and the item (d) amendments are **F4-3b's**. `canvas` is not among them: its dimension hint is removed (PM 1163
  P1; Δ6), and its `aspect-ratio` mapping is §9.8 PF-4's.
- `#11-dir-attribute-ua-rule-in-core` (registered, PM 1148): moving the `dir` mapping to core is **F4-3b's**. The
  slot keeps the UA-rule position (§15.3.5's `[dir]` rules as a global-contribution rule), the `:dir()` question,
  and the differences of the moved `dir=auto` walk from HTML §3.2.6.4 that F4-3p-dir's plan does not fix (§1.1). Its
  second trigger is replaced as §9.5 proposes.
- `#11-css-wide-revert-keyword`'s facet (PM 1146 / PM 1161): the hint-origin part is **F4-3a's** (PM 1163 P4). The
  facet keeps `revert`'s origin rollback. Its ledger entry (`#11-css-wide-revert-keyword`, `:719`) already records it; its note says "F4-3", and
  F4-3a is the slice (§9.5).
- The list-counter memo's `dir` text, on three surfaces: amended by §4.4's record (PM 1163 P2), and its
  user-ruling record annotated at two lines (PM 1168 Q2; PM 1174).
- IBP: **nothing is re-pointed** (PM 1174; rev 3's entry here is withdrawn). E12 and Appendix G stand. Rev 5: the
  compat members of `IBP-ua-display`'s population are landed by S-1 and the four's core rules by S-dir, both before
  F4-0, and no cell of either is pinned (the seam memo; the S-dir memo; §4.6).
- The line-box umbrella: **no record** (rev 5; rev 4.1 proposed a pin record after A164, withdrawn with form B).
- `#11-dir-attribute-ua-rule-in-core`: one more input line, `bdo`'s rule text (§9.5).
- `#11-form-control-ua-rendering-fidelity`: one input line, the color-well hint (§9.5).

---

## §10. Definition of done (the program)

- **This section is the program's one completion condition** (rev 5.3; R5 Ax3 MIN-2): the slot
  `#11-ua-defaults-in-html-element-handlers` closes when every line below holds, and at no single slice's landing.
  F4-3b is not the last slice: F4-1e follows it (k19), and F4-1c and F4-1d are unordered against it (k11, k16).
- The 0-hit grep of §6.3 holds, with its control shown in the slice that brings it to 0 — F4-3b, which deletes the
  last of those names (rev 5.2 said "the last slice").
- Every HTML element that has a UA default has a handler (core in `elidex-plugin`, compat in `elidex-dom-compat`),
  and every UA default is a unit of a handler, an overlay, or a global contribution; a test enumerates the
  registry and finds no `rules` unit whose subject is not its owner, and no UA shadow sheet unit outside a
  template (I23). A rule with no element subject is a unit of the HTML global contribution, which F4-1b created
  and whose population a test pins (D-3).
- The census holds in every window, and every change in it is in the delta set (D-12): Δ1 – Δ7, Δ9, Δ10, the
  conditional delta if it arose, and the mapping
  deltas the F4-3 plans named, each with its spec sentence and cells. Every rule is tested on a witness that
  matches it (I28). Every state-dependent unit is tested on an element that meets its writer's precondition, on a
  static DOM, or is recorded unreachable with a forced-state cell; every UA-origin source is in the census.
  T-ORD1 – T-ORD3, T-SPEC, T-HINT1 – T-HINT6, T-SH1 – T-SH3, T-MODE1, T-ENTRY, T-NS2, T-BDO, T-WIT, T-DEP, T-FACT,
  T-CLS, T-REJ and T-FORCE are tests (T-ORD4 and T-EQ land with the first equivalence, in LC-3); T-WIT's positive
  UA-shadow case is a test from the first UA shadow sheet's PR (§9.4).
- A value HTML §15 forces "irrespective of CSS rules" is a forced value on its element's handler (D-1; I33),
  created by F4-1e, after F4-3b, with its step and a pinned population; `audio`'s, if `IBP-ua-display` has landed
  it, is one (rev 5.1). It is the property's computed value, written after `adjust_display`; its condition is a
  member of the one closed set of declared facts, which F4-3b created and nothing else did; the condition's inputs
  are in the element's dependency set and have a dynamic cell (I34), and each value of the condition is census-tested
  through a production writer or recorded unreachable with a receiver (I35) (rev 5.3). Its home there is PM 1377's (user; rev 5.2), and the annotation of IBP `:1186` is the PM's / pmo's
  at F4-1e's landing (§9.3).
- A unit's status is the one source of its layer, beside the rows of the §16.3.3 core set while one exists (a test
  pins them; none is left once LC-3 and PF-7's receiver have landed, and the set is then deleted): the core build and
  the compat install each reject a
  contribution of the other layer (T-REJ), the trait has no `spec_level()` method, and a test pins the list of
  contributions that carry a deprecation record (empty at this program's end unless a record was declared with its
  survey measurement).
- A hint is in the author presentational hint origin: an author declaration from any encapsulation context wins
  over it (T-HINT4, T-HINT5), and it wins over a normal UA declaration (T-HINT3).
- No hint mapping function can read what its mapping did not declare: its input holds the declared dependencies'
  values only, and the DOM-side facts are queries in `elidex-ecs` and one module of `elidex-form-core` (§1.1).
  `elidex-style` holds no DOM algorithm for them. `elidex-bidi` has one first-strong function, HTML's
  three-valued one, and `elidex-dom-compat` lists no dependency it does not use. The dimension form has one implementation, in `elidex-plugin`;
  the ignoring-zero and pixel-length forms have one each, in `elidex-dom-compat`, and no core mapping calls them.
  The HTML integer rules have one implementation, `elidex_plugin::html_integer`, which this program did not land
  and which every mapping that parses an integer calls (§1.8; rev 5.3).
- `git grep -n -E 'EngineMode|StyleCompatPolicy' -- crates/css/elidex-style` → 0 lines (control: the same pattern
  over `crates/shell/elidex-shell/src/lib.rs` → non-zero).
- No comment or rustdoc states #408's criterion with an exception other than the §16.3.3 core set's rows, which are
  stated once, at the set's declaration; the criterion is stated once, at the layer
  function.
- §4.3's and §4.4's records exist in this memo, and §4.6 points to the seam memo; their ledger pointers are the PM's /
  pmo's to apply, after this memo's approval (PM 1176), and no pin record is among them. OQ-1 – OQ-3's outcomes (rev
  1.1, PM 1162), P1 – P6's (rev 2, PM 1163), those of PM 1164 (A), PM 1167 and PM 1168 Q2 – Q5 (rev 3), those of PM
  1174 and PM 1195 (A5) (rev 4) and those of PM 1211 (rev 4.1) are folded, as superseded for the compat members by PM
  1224 (rev 5), those of PM 1225 and PM 1226 (user) (rev 5.1) and that of PM 1377 (user) (rev 5.2); round 5's
  findings are folded (rev 5.3), with no new ruling; PM 1862's amendment of OQ-3 to B′ is folded (rev 5.5; k7,
  §7.6); the two
  sibling memos' rows are carried (§8.6); and design doc 07 §7.6 carries the sentence the user approved (PM 1226 (user)), in the wording
  F4-1d's plan settled. §9.8's proposed slot texts (PF-4 – PF-6), §9.5's proposals and §9.9's re-pointings are the PM's /
  pmo's to apply; PF-7 is registered.
- The legacy sheet's rules are units of compat handlers — eight subjects, the five members S-1 landed among them (c5,
  c23) — moved once, by F4-2a, and no compat unit declares `display` for `dir`, `listing`, `plaintext` or `xmp` (I31).
  **No F-4 slice was ordered ahead of an IBP sub-PR or an umbrella PR** (IBP §0.6 item 12), and none recorded or
  flipped a pin: no pin exists on a member's document-tree cell or on a cell of the four (the seam memo's §4.4; the
  S-dir memo's §4.5).
- `dir`, `listing`, `plaintext` and `xmp` compute `display: block` in every engine mode and every tree at every base
  from S-dir's landing through this program's completion (c25; I30), from one stated source at each.
- **The registry F4-1 extended is the one `IBP-classify`'s first nested PR connected, read through that PR's one
  lookup** (k7; I12; rev 5.5): F4-1a's base was that PR's landing, and no slice in front of LC-3 waited for a later
  nested PR of `IBP-classify`, or one did by the PM's sequencing, recorded (k6). The check of
  the first nested PR is F4-1a's first step (§5.3); at the program's end it is confirmed from F4-1a's record and not
  re-run on the code, where a later nested PR may by then have landed an F4 consumer or a base-URL read (rev 5.5.3).
- `HtmlElementHandler` has no `create_element`, `parse_behavior` or `accessibility_role`, and `elidex-plugin` has no
  `ElementData`, `ParseBehavior`, `AccessibilityRole` or `Attributes` alias (OQ-1 (a)):
  `git grep -n -E 'ElementData|ParseBehavior|AccessibilityRole|fn parse_behavior|fn accessibility_role' -- crates`
  → 0 lines (control at `fda881fb`: the same command → non-zero under `crates/core/elidex-plugin/`).
- The `width` / `height` hints of `embed`, `iframe`, `object`, `video`, `input` (Image Button) and `img`, and the
  `dir`-attribute hint, apply in every mode and at every entry (c11, c11i, c13; OQ-2 (i')). `canvas` has no
  dimension hint in any mode (c11c; PM 1163 P1), and its used size did not turn wrong (c11u, k9) — or, if k9's
  second case held, the hint is a compat overlay on `canvas`, a named defect whose removal has a receiver the PM
  sequenced against IBP F14. `dir` gives a hint on HTML elements and, for `ltr` / `rtl`, on MathML elements, and
  on no other (T-NS2); it never overrides a UA rule's `unicode-bidi` (T-BDO; k14), and `center`'s centering is a
  hint (c22). The aspect-ratio
  mappings are not part of this program's end state: they are §9.8 PF-4's.
- Design doc 07 §7.2 / §7.6 and the architecture notes describe the trait and the registry that exist.
- LC-3 can start: a core hint mapping, a core rule unit and an overlay can each be added by editing one handler
  module or one install list, with no change to `elidex-style`. The equivalence is the exception: its table, the
  lookup step and the matcher's input land with LC-3, their first user (§5.1).

## Changelog → moved verbatim to the record file, `docs/plans/2026-11-ua-defaults-in-html-element-handlers-record.md`
