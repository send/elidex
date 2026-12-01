# `#11-ua-defaults-in-html-element-handlers` (F-4) — every HTML element's UA rules and presentational hints on the `HtmlElementHandler` seam (umbrella plan-memo)

This memo is the **umbrella** for slot `#11-ua-defaults-in-html-element-handlers` (owner Layout; a slot since PM 1146,
a prerequisite program to the list-counter program's LC-3 since **PM 1153**, 2026-11-27, the user's ruling of that
program's OQ-2: 「これは Z ですね」). The work is edge-dense (cascade origin and order × spec-status classification ×
engine modes × shadow trees × the plugin seam × three other programs' ratified text), so by CLAUDE.md *Edge-dense
work* it is a multi-PR program: this memo fixes the end state, the slices and their order, and each slice then gets
its own plan-memo and `/elidex-plan-review` before code. Rev 5, 2026-12-02 (rev 4.1 is `b70053aa`, rev 4 `8cfc69e6`).
Branch
`layout-ua-defaults-handlers-plan`, worktree `wt-f4-plan`, base `fda881fb` (origin/main, merged into the branch
for rev 4, and not moved by rev 5; rev 3 was written at `c1c71c31`, revs 1 – 2 at `301eae83`). **Docs only.**

**Status (rev 5).** Rev 5 carries what two sibling plans require of this memo, and nothing else. It is not a review
round. The two plans: **the seam memo**, `docs/plans/2026-11-compat-member-handoff-seam.md` (rev 4.3, `fc8cb3a3`),
which since **PM 1224** (USER DECISION, 2026-11-28) owns how the compat members of `IBP-ua-display`'s population land;
and **the S-dir memo**, `docs/plans/2026-12-s-dir-core-display-rule.md` (rev 3.5, `49a7d293`), which owns the core
`display: block` rules of `dir`, `listing`, `plaintext` and `xmp` (USER DECISIONS PM 1292, PM 1310, PM 1330). Their
requirements on this revision are the S-dir memo's §7, rows RD-1 – RD-7 and RD-7a, and the seam memo's §8.1, with its
row RD-8 (PM 1320 (2): no merged copy). This memo cites each by memo and row and restates none; §8.6 lists where each
is carried.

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
- **Not folded by this revision**: round 4's findings that are independent of the seam, PM 1225 (the `DROP_PROPERTIES`
  rustdoc's slot) and PM 1226 (the user's answer on §9.6 (16)). PM 1224 item 3 assigns them to rev 5 as well; they are
  owed by this memo's next revision, before round 5 (§9.6 (25)). Until then the sentences on F4-1d's wait are as rev
  4.1 wrote them.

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

**What rev 4 changes in the structure.** (1) The seam: §4.6 is no longer an amendment of IBP; it states how IBP's
own rules apply with F-4 as "another program", and what F4-2 takes from IBP. Edge E12b and constraint k13 are
gone, and §2 has an axis for the seam (K). (2) The global contribution has one home and one creator, F4-1b (D-3).
(3) F4-3b is cut by its own terminality test: three prerequisites (F4-3p-dir, F4-3p-ecs, F4-3p-dim) land the facts
and the dimension form ahead of it, and the deprecation record is its own PR, F4-1d (§5.1). (4) The delta set is
Δ1 – Δ10 plus the mapping deltas the F4-3 plans name (D-12): Δ9 is `center`'s centering, Δ10 the `unicode-bidi`
half of the `dir` mapping. (5) The census derives each rule's witness with its tree position and at-rule
condition and asserts that the witness matches (§5.2). §8.4 had one open question, OQ-4, **ruled (b) in rev 4.1** (PM
1211). §9.6 lists what rev 4 sent to the PM, with each ruling.

**What this memo decides** (§0.5): the one form UA defaults take (§1), the per-feature status classification and how
a layer follows from it (§1.3, §4), how cascade origin, specificity and order are kept and tested, and the origin
hints enter at (§1.4, §2, §6), what a hint mapping may read and which crate owns each read (§1.1, §1.8), the reach
into shadow trees (§1.5), the placement of `details`' UA shadow sheet (§1.6), the slices and their order with the
window table that grounds it (§5), the further amendment of E0 this program causes (§4.3), and where the program
meets IBP's lane, which since PM 1224 is the seam memo's to state (§4.6 points to it). The order against
`IBP-classify` is the PM's ruling (B, PM 1162; §7), recorded here, not decided by this memo. **What it does not
decide**: any slice of the list-counter program (§9 states only what LC-3 and LC-5 get from this form), and
`IBP-classify`'s registry shape (§7.3: this memo's registry decisions are input lines to that plan).

**The PM's six scope items** are answered in: (1) the move and its form — §0.5 D-1 – D-4, D-14, §1.1 – §1.2, §5;
(2) per-attribute status — D-5, §1.3; (3) origin, order, specificity and shadow reach — D-8, D-9, §1.4 – §1.5, §2,
§6; (4) E0's gate and #408 — §4; (5) CV-details' UA shadow sheet and F-17 — D-11, §1.6; (6) the order against
`IBP-classify` — §7 (ruled B, PM 1162).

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
- "The list-counter memo" is `docs/plans/2026-11-list-counter-ua-rule-and-hints.md` at rev 3.7. It is **on main**
  since #793 (`703737ef`) and in this tree; the text at `703737ef` is the text of commit `f619a19b`, and it has not
  changed since (`git diff --quiet 703737ef fda881fb -- docs/plans/2026-11-list-counter-ua-rule-and-hints.md`). It
  is cited as **"list-counter memo rev 3.7 (`f619a19b`)"** with § ids, and with `:line` numbers where a line is
  named.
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
  presentational hint.
- "**Unreachable**" (of a unit, in the census) means: no production code path at the base can put an element into
  the state the unit's selector needs. It is recorded with the command that shows it, not as "does not apply"
  (§5.2).
- R1's findings are cited as "R1 Ax*n* IMP-*m* / MIN-*m*" (axis and number in the round-1 reports on `31e1c36a`),
  R2's as "R2 Ax*n* IMP-*m* / MIN-*m*" (the round-2 reports on `7f7745c1`), and R3's as "R3 Ax*n* IMP-*m* /
  MIN-*m*" (the round-3 reports on `5d8fd717`).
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
  Ledger rows are cited as `project_open-defer-slots.md:<line>`, read 2026-12-02 for the rows rev 5 adds.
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
  rev 1's options kept as the record: OQ-1 (a) and OQ-2 (i') in §8, OQ-3 B in §7 and §8, §9.6 (1) and (2) in §4.2 and
  §9.6.
- **PM 1163 (2026-11-27)**, the rulings on R1's items P1 – P6. Each is recorded where it applies ("PM 1163 P*n*");
  §8.1 lists the six with the PM's lens.
- **PM 1164 (A), PM 1167 and PM 1168 (2026-11-27)**, the rulings on rev 1.1's records, on rev 2's §9.6 (4) – (9)
  and on R2's five PM-bound items. Each is recorded where it applies; §8.2 lists them. PM 1168 Q1 is reversed by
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
- **PM 1174 (2026-11-27)**, the terminator call on round 3 and form B (§8.3; superseded for the compat members by PM
  1224); with it **PM 1173 (11)**,
  **PM 1174 (2)**, **PM 1176** and **PM 1195 (A5)** (§8.3).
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
| B18 | Element states and who writes them (rewritten in rev 3; R2 Ax2 IMP-1, IMP-2). **Link state.** `set_link_state` (`crates/css/elidex-style/src/walk.rs:496`–`:507`) runs before the cascade at every entry (`:147`, `:263`). Its precondition is `is_link_element` (`:513`): an `a`, `area` or `link` with an `href` attribute. On such an element it inserts `LINK` (`:505`) and **removes `VISITED`** (`:506`); on any other element it writes nothing. `ElementState::VISITED` has no production writer: `git grep -n 'ElementState::VISITED' -- crates` → `walk.rs:506`, `matching.rs:352` (the pseudo-class name table) and two lines inside `#[cfg(test)]` of `crates/dom/elidex-dom-api/src/computed_style.rs` (`:297`, `:325`; the test module opens at `:62`). So a `VISITED` bit that a test sets on an `<a href>` is erased before the cascade, and one set on an `<a>` without `href` survives on an element `:visited` cannot match by spec. **`DISABLED`, by mutation kind.** Every writer is in `elidex-form` (`git grep -n 'ElementState::DISABLED' -- crates/dom/elidex-form`, less test lines → `init.rs:92`, `:157`, `fieldset.rs:66`). (1) *Bulk, after a parse*: `init_form_controls` (`init.rs:37`) writes per control (`:157`) and then propagates a disabled `fieldset` (`fieldset.rs:66`). Its production callers are the shell pipeline's four (`crates/shell/elidex-shell/src/pipeline.rs:576`, `:664`, `:754`, `:859`; rev 2 listed three). (2) *One element, at creation or insertion*: `create_form_control_state` (`init.rs:63`; the write for a disabled `fieldset` ancestor at `:92`), called by the reconciler on insert (`reconciler.rs:95`), by clone (`clone.rs:134`), by the inert-document path (`inert_document.rs:173`) and by the VM's `createElement` hook (`crates/script/elidex-js/src/vm/host/document_factories.rs:83`). (3) *An attribute change*: **no writer.** The reconciler's `"disabled"` arm (`reconciler.rs:255`) sets `fcs.disabled` and never `ElementState` (`/usr/bin/grep -c ElementState crates/dom/elidex-form/src/reconciler.rs` → 0; control: `/usr/bin/grep -c 'fcs\.' crates/dom/elidex-form/src/reconciler.rs` → 33). So `setAttribute('disabled')`, `removeAttribute('disabled')` and a `fieldset`'s `disabled` toggle leave `:disabled` stale. (4) *Entries*: `elidex-style` calls none of these (`/usr/bin/grep -rn 'init_form_controls\|create_form_control_state' crates/css/elidex-style` → 0 lines; control: `init_form_controls` over `crates/shell/elidex-shell/src/pipeline.rs` → 4), so `resolve_styles` and `prepare_print_style` see the `disabled` attribute and not the state unless their caller ran a writer. (3) and (4) are `#11-form-control-state-at-every-cascade-entry`'s (L3; PM 1167 item 5, widened by PM 1168 Q4; ledger `project_open-defer-slots.md:1989`) | R1 Ax2 IMP-1, IMP-2; R2 Ax2 IMP-1, IMP-2 |
| B19 | Crate order around the cascade (`[dependencies]` of each `Cargo.toml`). `elidex-dom-api` lists `elidex-style`; `elidex-form` lists `elidex-dom-api`. So neither can be called from `elidex-style`. The DOM-side crates `elidex-style` reaches today are `elidex-ecs` (direct) and `elidex-custom-elements` (through `elidex-css`). **`elidex-form-core`** lists `elidex-plugin` and `elidex-ecs` only, and only `elidex-form` lists it, so `elidex-style` and `elidex-css` can depend on it without a cycle (rev 2 left it out; R2 Ax1 IMP-2). It defines `FormControlState` (`crates/dom/elidex-form-core/src/lib.rs:348`, `value` at `:352`), which `elidex-ecs` cannot name. `elidex-bidi` lists no `elidex-*` crate. No directionality algorithm exists outside the hint generator: `git grep -n -i -E 'directionality\|first_strong_direction' -- crates ':!crates/dom/elidex-dom-compat'` → `elidex-bidi/src/lib.rs:58`, `:63` and its tests, the re-export at `crates/text/elidex-text/src/lib.rs:7`, and a module doc line in `elidex-plugin`. The selector matcher has no `:dir()` arm (`/usr/bin/grep -rn -i ':dir\|"dir"' crates/css/elidex-css/src/selector` → 0 lines; control: `/usr/bin/grep -c '"disabled"' crates/css/elidex-css/src/selector/matching.rs` → 7). **Precedent for a home** (SQ-5): `elidex-ecs` hosts tree algorithms whose inputs are its own components (`assigned_nodes`, `crates/core/elidex-ecs/src/dom/shadow.rs:399`; `appropriate_template_contents_owner_document`, `dom/template_owner.rs:37`; `is_html_namespace`, `dom/classify.rs:135`); `elidex-form-core` hosts read-only derivations over the tree **and** form-control state (`is_fieldset_disabled`, `crates/dom/elidex-form-core/src/fieldset.rs:46`; `resolve_input_list`, `input.rs:752`) | by reading the manifests and the two crates' `pub fn` lists |
| B20 | elidex has no `aspect-ratio` property: `/usr/bin/grep -rn -i 'aspect-ratio\|aspect_ratio\|AspectRatio' crates --include='*.rs'`, less the media-query files (`crates/css/elidex-css/src/media*`), → 8 lines: two test-function names in `crates/layout/elidex-layout-block/src/block/tests/height_replaced.rs` (`:107`, `:124`; they test the natural ratio of an image), six lines about SVG's `preserveAspectRatio` (five in a VM test, one in the strict parser's attribute-name table), and — new with #794 — one doc-comment line about a replaced element's natural ratio (`crates/layout/elidex-layout-block/src/block/sizing.rs:95`), so 9 lines at this base. Control: the same command without the exclusion → 53 lines | R1 Ax3 IMP-1 |
| B21 | The shared conversions are private functions of `elidex-dom-compat`: `push_dimension_attr` (`presentational.rs:196`), `push_nonzero_dimension_attr` (`:214`), `parse_dimension_value` (`:240`), and the pixel-length parser `parse_attr_f32` (`:548`). They use `CssValue` and `LengthUnit`, which are `elidex-plugin` types (`:15`). **Who calls each** (by reading `:98`–`:115`, `:163`–`:189`, `:563`–`:700`): the dimension form is called for `table[height]` and `hr[width]` (both §16.2) and for the `width` / `height` of `img`, `canvas`, `video`, `embed`, `object`, `iframe` (current attributes); the ignoring-zero form only for `table[width]` and `td` / `th[width]`, `[height]`; the pixel-length parser only for `table[border]`, `[cellspacing]`, `[cellpadding]` and `img[border]`. Every caller of the last two is a §16.2 attribute (R2 Ax1 IMP-1). **HTML number parsers, four copies**: `parse_integer` of `elidex-dom-api`'s `numeric_reflect` module (`crates/dom/elidex-dom-api/src/element/numeric_reflect.rs:88`), above `elidex-plugin` in the crate order; `parse_positive_with_fallback` (`crates/dom/elidex-form-core/src/reflect.rs:48`); `parse_canvas_dim` (`crates/api/elidex-api-canvas/src/component.rs:166`), whose input is the pair PF-4's `canvas` mapping reads; and `parse_attr_f32` above (R2 Ax1 MIN-1). "The table a row belongs to" has a second implementation, `ancestor_table` (`crates/dom/elidex-dom-api/src/element/table_mutation/mod.rs:621`, private), beside the generator's walk (`presentational.rs:673`) | R1 Ax1 IMP-1, MIN-1 |
| B22 | `canvas` and its size. The generator gives `canvas` dimension hints (`presentational.rs:111`–`:114`, the arm shared with `img`; PM 1163 cites it as `:109`). No file under `crates/layout` names `canvas` (`/usr/bin/grep -rn -i 'canvas' crates/layout --include='*.rs'` → 0 lines; control: `img` → 27). The bitmap's dimensions are resolved by `canvas_dimensions` (`crates/api/elidex-api-canvas/src/component.rs:29`), and a canvas gets an `ImageData` component only when its 2D context has been drawn to (`sync_dirty_canvases`, `:127`) | by reading; for Δ6 (§5.2) |
| B23 | UA-origin sheets are constructed at two sites | `git grep -n 'Origin::UserAgent' -- crates`, less test lines → `crates/css/elidex-style/src/ua.rs:199` and `crates/dom/elidex-dom-compat/src/legacy_ua.rs:38` (the two `parse_stylesheet` calls), and the two arms of `importance_layer` (`cascade/mod.rs:95`, `:96`) |
| B24 | The `dir` hint has no namespace test and also sets `unicode-bidi`: `push_dir_attr` is called for every element before the tag switch (`presentational.rs:61`) and pushes `direction` and `unicode-bidi: isolate` for `ltr`, `rtl` and `auto` (`:426`–`:451`). `Namespace` has `Svg` and `MathMl` (`crates/core/elidex-ecs/src/components.rs:67`, `:69`) | by reading; R2 Ax2 IMP-4; for Δ7 (§5.2) |
| B25 | `unicode-bidi` in the UA sheets. `UA_CSS` sets it on two subjects, `bdi { unicode-bidi: isolate; … }` (`ua.rs:104`) and `bdo { unicode-bidi: bidi-override; }` (`:105`), and has two attribute rules for `direction`, `bdo[dir='ltr']` and `bdo[dir='rtl']` (`:106`, `:107`). No sheet has a `[dir…]` rule without a type selector, and none has §15.3.5's block-element `isolate` list. HTML §15.3.5 gives all of these by UA rules: `[dir=ltr i], [dir=rtl i], [dir=auto i]` in the `unicode-bidi: isolate` list, `bdo, bdo[dir] { unicode-bidi: isolate-override; }`, and `input[dir=auto i]:is(…), textarea[dir=auto i], pre[dir=auto i] { unicode-bidi: plaintext; }` (§3.2). So today, wherever the hint applies, `<bdo dir=rtl>` computes `isolate`: the hint's declaration beats the UA rule (B17). Where no hint applies it computes `bidi-override` | `git grep -n 'unicode-bidi' -- crates/css/elidex-style/src/ua.rs crates/dom/elidex-dom-compat/src/legacy_ua.rs` → `ua.rs:104`, `:105` and two test lines (`:390`, `:395`); `git grep -n -F '[dir' --` the same two files → `ua.rs:106`, `:107`; R3 Ax2 IMP-1; for Δ10 (§5.2) |
| B26 | `first_strong_direction` (`crates/text/elidex-bidi/src/lib.rs:63`) has one production caller, the hint generator (`presentational.rs:435`, imported at `:12`). The other lines are its own tests (`lib.rs:427`–`:447`) and a re-export nothing uses (`crates/text/elidex-text/src/lib.rs:7`) | `git grep -n 'first_strong_direction' -- crates` → those nine lines; R3 Ax1 MIN-3 |
| B27 | The probe's vocabulary at this base: 301 distinct string literals in the six `.rs` files of `crates/dom/elidex-dom-compat/src/`, of which 158 have the shape of a tag or attribute name | `find crates/dom/elidex-dom-compat/src -name '*.rs' -exec cat {} + \| /usr/bin/grep -o '"[^"\\]*"' \| sort -u \| wc -l` → 301; the same piped to `/usr/bin/grep -c -E '^"[a-z][a-z0-9-]*"$'` → 158; R3 Ax3 IMP-4 |
| B28 | The prefix strip already drops the two `text-size-adjust` / `font-smoothing` families whole: `DROP_PROPERTIES` (`crates/dom/elidex-dom-compat/src/vendor_prefix.rs:19`–`:26`; its only reader is at `:192`) lists `-webkit-text-size-adjust`, `-moz-text-size-adjust`, `-ms-text-size-adjust`, `-webkit-font-smoothing`, `-moz-osx-font-smoothing` and `-webkit-tap-highlight-color`. Its rustdoc (`:14`–`:18`) gives the ground as "These properties have no standard equivalent — stripping just the prefix would leave a meaningless declaration", which is false for `text-size-adjust` (§3.2) | `git grep -n DROP_PROPERTIES -- crates` → `vendor_prefix.rs:19`, `:192`; PM 1195 (A5) |
| B29 | The line-box umbrella (`docs/plans/2026-08-line-box-decorated-inline-content.md`) has no record of F-4. Its amendment ledger ends at row A164 (`:863`); rows A152 – A164 (`:851`–`:863`) are the records IBP's approval PR added | `git grep -c -E 'ua-defaults-in-html-element-handlers\|F4-2' -- docs/plans/2026-08-line-box-decorated-inline-content.md` → no line; control: `git grep -c 'IBP-ua-display' --` the same file → 3. `/usr/bin/grep -n -E '^\| A1[0-9]{2} '` over it, last line → `:863` (A164); R3 Ax5 IMP-2 |
| B30 | `elidex-plugin` has no namespace type and no MathML or SVG concept | `git grep -n -i 'namespace' -- crates/core/elidex-plugin/src` → 0 lines; `git grep -n -i 'mathml\|svg' --` the same directory → 0 lines; control: `git grep -c -i 'html' -- crates/core/elidex-plugin/src/handlers/html.rs` → 17; R3 Ax1 MIN-6 |
| B31 | `elidex-form-core`'s crate doc states its dependencies and that it is a leaf: "Deps are `elidex-ecs` + `elidex-plugin` + `regex` + `url` + `tracing` only — a true leaf with no path to `elidex-dom-api` / `elidex-css` / `elidex-script-session`" (`crates/dom/elidex-form-core/src/lib.rs:14`–`:16`), which matches its manifest. `lib.rs` is 960 lines | by reading; `wc -l`; R3 Ax1 MIN-2, Ax5 MIN-7 |
| B32 | No CI or `mise` task checks for an unused dependency | `/usr/bin/grep -n -i 'machete\|udeps\|unused.dep\|unused_crate' mise.toml .github/workflows/ci.yml Cargo.toml deny.toml` → 0 lines; control: `/usr/bin/grep -c 'cargo deny\|cargo-deny' mise.toml .github/workflows/ci.yml` → 1 and 2; R3 Ax1 MIN-4 |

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

- **D-1 — one form, on the element kind.** A UA default is a unit of one of two kinds, the two cascade positions
  HTML §15.2 names: a **UA rule** (a rule of the user-agent level style sheet) or a **hint mapping** (a
  presentational hint). Both are declared, as data, by the element kind's `HtmlElementHandler`, in one value —
  `UaDefaults` (NEW) — that replaces `default_style`. The three forms of B5, B7 and B8 and the plugin's own
  `CssRule` form (B3) are deleted (D-14). *Rung 1*: HTML §15.2 (two positions, no third). *Rung 2*: Plugin-first
  (HTML tag behaviour on the plugin trait, not in a sheet, a second sheet and a `match`); One issue, one way.
- **D-2 — a UA rule belongs to its subject element; the spec's selector lists are split by subject.** Each rule
  unit's selector has, as its subject compound's type, the element whose handler declares it; a spec rule with a
  list of *n* subjects is *n* units. (A UA shadow sheet's rules are a different kind of unit, owned by scope, not
  by subject: D-11.) Rule text is CSS, parsed once by the existing parser as `Origin::UserAgent`. A unit's text
  may wrap its rules in a conditional group rule, and a selector may have combinators; the subject test reads the
  subject compound of each style rule inside. Neither occurs at this base (B6), and both are in `IBP-ua-display`'s
  population (`@media (scripting) { noscript { … } }`, HTML §15.3.1; the table `form` rule), so the form admits
  them whether that sub-PR lands before F4-1b or after (rev 4; R3 Ax5 IMP-4).
  *Rung 1*: specificity is per selector, not per list (Selectors 4 §15), so the split changes no specificity.
  *Rung 2*: the unit of status is the subject, not the spec's block (PN-5) — a block cannot be classified, a
  subject can; and the registry key becomes the rule index, so the cascade reads an element's own rules instead of
  every rule (B10). "新しい型を足す前に既存の抽象": the text goes through the parser that exists; no selector type
  moves into `elidex-plugin` (B3).
- **D-3 — rules with no element subject are the global-attribute contribution, which has one home and one
  creator.** One `UaDefaults` value for "every HTML element" (HTML §3.2.6 Global attributes) is held by the
  registry beside the per-element entries (`global(Html)` in §1.1's sketch). It is **the one home of every UA
  default whose subject compound has no type selector**: `[hidden]`, `[popover]`, `[dir]` and their like.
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
  element, a **declared fact** from a closed set (`ElementFact` (NEW); §1.1 lists the three this base needs). It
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
  `#11-form-control-ua-rendering-fidelity` (the form-control widget rendering slot; ledger
  `project_open-defer-slots.md:801`), as an input line the PM appends (§9.9; R2 Ax3 MIN-9). *Rung 1*: HTML §15.2's
  definitions. *Rung 2*: ECS-native first (a pure function of declared component data; the dependency is data, not a
  convention); One issue, one way (one implementation per named form).
- **D-5 — status is the one source of the layer.** Every UA rule unit, every hint mapping and every handler carries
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
    the one case is `canvas`'s dimension hint (HTML §15.4.3 maps `canvas`'s `width` / `height` to `aspect-ratio`
    only), which matters only in k9's wait branch (§5.2).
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
  is carried by each unit (`UaRule`, `HintMapping`), by each handler (its element's own) and by a UA shadow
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
  criterion. F4-1d's edit of §7.6 would say so in those words, and that sentence is an edit of the design SSoT,
  so it goes to the user before F4-1d writes it (PM 1211; §4.3, §9.6 (16); R2 Ax5 MIN-5, R3 Ax5 MIN-4). A record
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
    The `isolate` is written by `#11-dir-attribute-ua-rule-in-core` (ledger `project_open-defer-slots.md:1964`, read
    2026-12-02: "this slot is its sole receiver"), with the four in that rule's element list; not by S-dir (`display`
    only, PM 1340), not by PF-7 (ledger `:2039`, which yields it to `:1964`), and not by any slice of this program.
    Every other unit this item counts stays a compat unit by D-5: §15.3.3's and §15.3.7's other rules, the ISO-8859-8
    `bidi-override` list (its receiver is `#11-html-iso-8859-8-bidi-override-compat`, ledger `:2040`, PM 1357) and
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
  `IBP-classify`'s to shape (Order B; input line 5 of §9.4), under one constraint this memo adds to that line: the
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
  PRs (F4-1a / b / c / d; F4-2a, the F4-2 node's one PR since rev 5; F4-3a, the three prerequisites F4-3p-dir /
  F4-3p-ecs /
  F4-3p-dim, and F4-3b; §5.1; R1
  Ax3 IMP-6, R3 Ax3 IMP-1). §5.1 gives the reason each nested PR is a terminal slice.
  Every PR has its own plan-memo and `/elidex-plan-review`. F4-1 starts after `IBP-classify` has landed (OQ-3 ruled
  B, PM 1162; §5.2 k7); F4-0 does not wait for it (its predecessors are S-1 and S-dir, §5.1), and F4-3a and the three
  F4-3 prerequisites may not have to (PM 1167 item 3; §5.1).
- **D-14 — the old forms are deleted, in the slice that moves their content.** `UA_CSS`, `ua_stylesheet` and the
  trait's unread `spec_level()` method (F4-1b; D-5); the plugin `CssRule`, `default_style` and the two unread
  values (F4-1a); the dead facets
  `create_element` / `ElementData`, `parse_behavior` / `ParseBehavior`, `accessibility_role` / `AccessibilityRole`
  and the plugin's `Attributes` alias (F4-1a; OQ-1 ruled (a), PM 1162; §8); `LEGACY_UA_CSS` and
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
        shadow:  Option<UaShadowTemplate (NEW; E26 D7's)>   // shape + UA shadow sheet; rules owned by scope (D-11)

HTML element registry (connected by IBP-classify, OQ-3 B; F4-1 adds the UA-default parts below)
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
  (a), §8).
- **A mapping's input** (rewritten in rev 2; R1 Ax1 IMP-2, Ax2 IMP-3, MIN-3). A mapping function receives a
  `HintInput`: the values of the dependencies it declared, and nothing else. There is no view trait and no access
  to the DOM from `elidex-plugin` or `elidex-dom-compat` mappings. The cascade (`elidex-style`) fills the input: an
  `Attr` dependency is a read of the element's `Attributes`; a `Fact` dependency is one call of a DOM-side query.
  Because the function cannot read what it did not declare, I10 holds by structure and needs no "panicking view"
  test. The facts this base needs, each with the inputs it reads and the crate that owns its query:

  | `ElementFact` | Spec | Related-element inputs it reads | Query's home | Today |
  |---|---|---|---|---|
  | the named attribute of the cell's table | HTML §15.3.8: `cellpadding` maps to padding "of any td and th elements that have corresponding cells in the table corresponding to the table element" | the `table` the cell corresponds to (the tree between them), and that table's attribute | `elidex-ecs` (NEW query; one implementation with `ancestor_table`, B21). Lands in F4-3p-ecs | `get_cellpadding_hints` walks up to four parents (`presentational.rs:673`) |
  | the element's auto directionality | HTML §3.2.6.4 (*auto directionality*, with *contained text auto directionality* and *text node directionality*) | the algorithm's own inputs: for an auto-directionality form-associated element, its **value** and the type state that makes it one (step 1); for a `slot` in a shadow tree, its **assigned nodes** (step 2; DOM §4.2.2.1 Slots), read through `EcsDom::assigned_nodes` (below); otherwise descendant `Text` data in tree order, the child lists on the way, and each descendant's element kind and `dir` attribute state (the skip list); and, at a descendant `slot`, the directionality of its shadow root's host, which reads the `dir` state of that host and of its ancestors (the **host chain**) | **`elidex-form-core`** (NEW module; the reasons are below), on a three-valued first-strong function of `elidex-bidi`. Lands in F4-3p-dir (§5.1) | `push_dir_attr`'s walk in `elidex-dom-compat` (`presentational.rs:426`–`:475`), which reads descendant text only |
  | `img`'s dimension attribute source | HTML §4.8.3 ("An img element has a dimension attribute source, initially set to the element itself") | the element chosen as source, and its `width` / `height` | `elidex-ecs` (NEW query; returns the `img` itself where no source selection exists, SQ-6). Lands in F4-3p-ecs | the generator reads the `img`'s own attributes |

  **The homes** (rev 3; R2 Ax1 IMP-2, Ax2 MIN-4; SQ-5 answered by B19). These are DOM algorithms, so they do not
  go in `elidex-style` (and `elidex-plugin` cannot name `EcsDom`, B3). `elidex-dom-api` and `elidex-form` sit above
  `elidex-style` in the crate order (B19), so the cascade cannot call them. Each query goes in the lowest crate
  that can name every component it reads:
  - *The cell's table* and *`img`'s dimension attribute source* read the tree, `TagType` and `Attributes`, all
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
    paragraph rules**: HTML takes "the first code point in text's data whose bidirectional character type is L,
    AL, or R" (§3.2), with nothing skipped. R3 Ax1's note is that UAX #9's rule P2 skips the characters between
    an isolate initiator and its matching PDI, so that `"\u{2068}a\u{2069}\u{0628}"` is `ltr` by HTML's rule and
    `rtl` by P2; UAX #9 is not a `webref` source, so that half is the reviewer's, and F4-3p-dir's plan checks it
    against the UAX text. The function's docstring cites HTML §3.2.6.4 and names the difference it finds. The two-valued function then has no
    production caller (B26), and F4-3p-dir deletes it with its `elidex-text` re-export (D-14). If that plan
    finds a second caller at its base, the two-valued one becomes the new one with a default. One implementation.
  - *The assigned nodes have one source* (rev 4; R3 Ax2 MIN-3). Step 2 reads them through
    `EcsDom::assigned_nodes` (`crates/core/elidex-ecs/src/dom/shadow.rs:399`), the tree-derived query. It does
    not read the `SlotAssignment` component directly: in named mode that component is written by
    `distribute_slots` during the style walk, after the host's own style (`crates/css/elidex-style/src/walk.rs:346`),
    so a direct read would make the fact depend on the walk's phase. F4-3p-dir's plan re-reads `assigned_nodes`
    at its base and states which component it reads in each slot-assignment mode.
  - *No native recursion and no silent cap* (R2 Ax3 MIN-8; restated in rev 4, R3 Ax2 MIN-6). The moved walk
    recurses on the native stack, with a depth cap of 100 (`presentational.rs:464`–`:475`). HTML's algorithm
    refers to itself in two places: *contained text auto directionality* returns "the directionality of that
    shadow root's host" at a descendant `slot`, and the directionality of an element with no `dir` state is its
    *parent directionality*, which at a shadow root is the host's. Rev 3 said "no recursion" beside that. What
    the module must be: the descendant walk is a loop in tree order; the upward chain (parent, or host at a
    shadow root) is a loop; and where one calls the other, the pending work is an explicit stack in the heap. So
    the depth of page content cannot exhaust the native stack, and no cap returns a default past some depth (the
    class `#11-ancestor-walk-depth-cap-default` names, PM 1144; ledger `project_open-defer-slots.md:1960`).

  **The moved walk is not HTML's algorithm.** `push_dir_attr` concatenates every descendant's text to a
  depth of 100. HTML's *contained text auto directionality* skips a descendant when it, or an ancestor of it inside the
  element, is a `bdi`, `script`, `style` or `textarea` element or an element whose `dir` attribute is not in the
  Undefined state (so `dir=foo`, an invalid value, does not skip; R2 Ax4 MIN-10); it stops at the first text node
  that has a strong character; and the algorithm has steps for slots and for form controls' values. Those
  differences are defects against the spec. F4-3p-dir's plan lists them against `webref body html
  the-dir-attribute` and fixes each with a mapping delta (D-12), or, where a fix needs what that PR does not
  have, routes it to `#11-dir-attribute-ua-rule-in-core`, whose `dir=auto` question this is (§9.5). The module
  lands there with the generator's `dir=auto` arm re-pointed onto it, so the walk is never ported and then
  rewritten (§5.1).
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
the hint origin (D-9). The pseudo-element path (`generate_pseudo_entity`,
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
   display: block }` on specificity, as HTML §15.5.5 needs. No such unit exists at `fda881fb` (B14); the mechanism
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
| the HTML integer rules a core mapping needs: non-negative integers (§2.3.4.2; the plain *aspect-ratio* form only, which `canvas` uses — the form "using dimension rules" parses dimension values, §2.3.4.4, with the parser of the row above; R3 Ax4 MIN-4) and signed integers (§2.3.4.1; LC-3's `start` / `value`) | four copies (B21): `parse_integer` (`numeric_reflect.rs:88`, above `elidex-plugin`), `parse_positive_with_fallback` (`reflect.rs:48`), `parse_canvas_dim` (`component.rs:166`), `parse_attr_f32` | **one implementation of each rule, in `elidex-plugin`**: a core mapping lives there, and `elidex-plugin` depends on no elidex crate (B3), so no existing crate is below it. **The place is fixed here and each rule lands with its first core user**, which re-points the copies of that rule: LC-3 for signed integers (the list-counter memo's SQ-1 resolves to this), PF-4's lander for non-negative integers. No F4-3 PR lands either: the only parser the node moves is the dimension-value one. Rev 2 named two deciders (R2 Ax1 MIN-2) |
| the keyword table of `ol`'s `type` (`1`, `a`, `A`, `i`, `I`) | `OL_TYPE_VALUES` (`crates/dom/elidex-dom-api/src/element/enumerated_reflect.rs:155`), in a crate above `elidex-plugin` (`elidex-dom-api` lists `elidex-plugin` and `elidex-style`) | **one table, in `elidex-plugin`**, landed by LC-5, the first core user (`ol[type]` is a core mapping, §1.3, and a core mapping cannot name an `elidex-dom-api` item); LC-5 re-points the reflection at it. The same answer as the integer rules, by the same reason. Rev 3 left it as an open "crate question" in §9.2 after that question was decided (R3 Ax1 MIN-5) |
| the cell's table (`ElementFact`) | `ancestor_table` (`table_mutation/mod.rs:621`, private) and the generator's walk (`presentational.rs:673`) | one query in `elidex-ecs` (§1.1); F4-3p-ecs re-points both, or its plan states how the two differ (row → table against cell → table) |
| auto directionality (`ElementFact`) | `collect_descendant_text` (`presentational.rs:457`) and `first_strong_direction` of `elidex-bidi` (`lib.rs:63`), which is two-valued | one module in `elidex-form-core` (§1.1), on a three-valued first-strong function in `elidex-bidi` that follows HTML's sentence; the two-valued one is deleted with its re-export (B26). F4-3p-dir |
| the legacy colour parser | `presentational.rs:262`–`:420` | stays in `elidex-dom-compat` (only compat mappings use it), with its three slots (§9.5) |
| element states in rule selectors | `ElementState` and its writers (B18) | read by the matcher as today; no store is added |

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
| I10 | A × G | A hint mapping reads exactly its declared dependencies: its key attributes, and its declared facts with the related-element inputs each fact names (§1.1). This holds by structure: the function's input contains nothing else (D-4). An attribute that is no mapping's key, no fact's input and no selector's test is not a UA-default style input of the element | F4-3b |
| I11 | G × overlays | The dependency set of an element is the union, over the global contribution's, its handler's, its equivalence target's and its installed overlays' mappings, of their keys **and their facts' related-element inputs**: the `table`'s `cellpadding` for a cell; and for `dir=auto` every input §1.1's row names — descendant text, child lists and the skip list's element kinds and `dir` states; a form control's value and type state; a `slot`'s assigned nodes; the `dir` states of the host chain (R3 Ax2 MIN-4: rev 3 named descendant text only). Installing the compat contribution adds dependencies and removes none | F4-3b (T-FACT has one cell per input) |
| I12 | F × D-1 | One trait, three programs: this program's `UaDefaults`, IBP-classify's element-kind classifications (F4's identity part, F7), E26's template. Each adds a facet; none adds a second registry or a second lookup. `IBP-classify` connects the registry and F4-1 extends it (OQ-3 ruled B, PM 1162; §7). The UA shadow sheet's units come through the same lookup, by its two tree inputs (D-8) | §7; F4-1b |
| I13 | F × D-11 | A UA shadow sheet's rules are declared by the host kind and by no sheet file; the E26 "no non-UA writer" check and the LC-2k `list-item` search (§9.2) read the handler modules | CV-details / F4-1, whichever is second |
| I14 | H × D-14 | Between F4-1 and F4-3 old and new forms coexist **by source, never by element**: a given source (core sheet, legacy sheet, hint generator) is wholly in one form in every window. The generator calling a query or a conversion that an F4-3 prerequisite moved is still one source in one form: its arms are its arms until F4-3b (§5.1). What another program may add to an old form in the window is bounded by checks of the census, not by a promise (R1 Ax3 MIN-1): a rule added to the core sheet gets a census witness that matches it (I28), and every feature its selector names must be in the pinned set of *current* features (D-16); a rule added to the legacy sheet fails the pinned rule set (D-16); an arm added to the generator is found by the probe ratchet; and a UA-origin source that is none of the three is found by the source census (§5.2). **A PR outside this program that turns a census-recorded shadow-tree cell right under `IBP-ua-display`'s placement decision updates the recorded value in the same PR; that change is not a delta of this program** (rev 5; the seam memo's §4.6 (iii)) | §5 |
| I15 | H × the census | Every census cell that is right in the window before a slice is right after it; a census cell that changes outside the delta set (D-12: Δ1 – Δ7, Δ9, Δ10, the conditional delta, and the mapping deltas the F4-3 plans name) fails the slice | every slice |
| I16 | A × pseudo-elements | A UA rule whose selector has a pseudo-element is a unit of its originating element's handler and reaches `generate_pseudo_entity` through the same lookup. None exists at `fda881fb` (B6), so F-4 builds no route for one (rev 2 built it in F4-1b, with no user; R2 Ax3 MIN-6). The lander of the first such rule (a `::marker` rule, or `q`'s `::before`) adds the route through the lookup, and no second list | the first such rule's lander |
| I17 | B × the dead facets | The facets B15 lists have no reader. F4-1a deletes them (OQ-1 ruled (a), PM 1162), so the connected trait has no dead half. Each concern keeps its present home (§8 OQ-1's table), and the Plugin-first defects among those homes are the PM's slots (§9.8) | F4-1a |
| I18 | F × C (classification × mode) | An element kind's classification (`IBP-classify`'s facets) does not vary with the engine mode. The compat install adds UA-default units only: it adds no classification facet to a kind the core registry holds, and a classification query never reads what the install added. So `tt`, `center` or `font` classifies the same under both registries (R1 Ax3 IMP-5) | an input line to `IBP-classify`'s plan (§9.4); T-CLS, in each slice that lands a compat handler |
| I19 | D-15 × `IBP-classify`'s queries | `IBP-classify`'s queries live in `elidex-ecs` and take no registry, while the registry is a per-resolution resource (D-15). The two agree only for the static core built-ins, which `elidex-ecs` can reach in `elidex-plugin`. A handler registered at run time is then invisible to a registry-less query. Which of the two gives way (the queries take a registry, or a run-time handler declares no classification) is `IBP-classify`'s decision: under Order B (PM 1162, OQ-3) that plan shapes the registry first, and this memo routes the question to it as an input line. PM 1162 ruled the order, not this question (R2 Ax3's side note). F-4 requires only that the UA-default lookup and the classification read one registry content for the built-ins | an input line to `IBP-classify`'s plan (§9.4); F4-1b re-checks at its base |
| I20 | A × D (origin × encapsulation context) | A hint is compared with an author declaration by origin, before context: an author declaration wins from any context (the outer scope, `:host`, `::slotted()`, the style attribute). A hint is compared with a UA declaration by origin too, and wins. Context orders only declarations of one origin (CSS Cascade 5 §6.1, §6.5; D-9) | F4-3a (T-HINT4, T-HINT5) |
| I21 | B × the declaring crate | A unit's layer has one source, its status. The crate that declares a unit is checked against the contribution's spec level when the core registry is built and when the compat contribution is installed; a mismatch builds no registry (D-5). A deprecation record is accepted only on a `Legacy` contribution | F4-1b (core build and install); F4-1d (the record); T-REJ |
| I22 | J × C (state × entry) | A rule unit whose selector tests an element state is census-tested on an element that meets the **precondition of that state's production writer**, with the writer run at every entry, on a static DOM. A state no production writer can leave set is recorded **unreachable**, with a forced-state cell taken where no writer runs (§5.2). No census cell records "does not apply" for a reason that is not a UA default's, and none claims a state a later mutation should have changed (B18) | F4-0 |
| I23 | D-11 × D-2 | A UA shadow sheet's unit is owned by its host kind's template, not by its subject. It is a candidate only inside that kind's UA shadow tree and for its host, and never through an element's own entry. The subject test of D-2 is run on `rules` units only | CV-details (the first such unit); F4-1b's T-REJ states the boundary |
| I24 | the seam with IBP's lane | **Stated in the seam memo, cited here by reference (rev 5; PM 1224).** Its IS3 (a member that has a rule at S-1's base is skipped), IS4 (no pin on a member's document-tree cell), IS5 and IS7, and **IS8**, which binds this program: a shadow-tree cell `IBP-ua-display`'s repair made right stays right across F4-1b and F4-2a, in whichever form the repair was built. Rev 4.1's I24 (one builder, F4-2b) and I25 (pins and their flip) are withdrawn with form B; the number I25 is not reused | the seam memo's §2; F4-1b and F4-2a (IS8) |
| I26 | H × D-3 (the window × the global contribution) | A core rule with no element subject has one home in every order of `IBP-ua-display` and F4-1b: text in `UA_CSS` until F4-1b, which moves it into the HTML global contribution it creates; a unit of that contribution after | F4-1b |
| I27 | H × D-16 (the window × the freeze) | A core rule `IBP-ua-display` adds to `UA_CSS` before F4-1b names only pinned *current* features and has a matching census witness, whatever combinator, at-rule or `i` flag it uses (I28). A compat rule it writes in the window takes the form the seam memo's §4.3 gives for its base, and the placement of a compat element's rule for a shadow tree is its own decision, which D-16's second exception admits (rev 5; rev 4.1 had "it writes no compat rule, in any form, before F4-2b") | F4-0 (the pins); the seam memo's §4.3, §4.6 |
| I28 | A × D × the census | **Every census witness matches its own rule.** The element the census derives for a rule satisfies the subject compound, the precondition of each state's writer, the **tree position** its combinators or its UA shadow scope require (ancestors, siblings, a host of the right kind) and its at-rule's condition; the census asserts the match, and a rule for which it can build no matching witness fails the census. It never records a non-match for a rule's own witness (R3 Ax2 IMP-4) | F4-0 |
| I29 | A × E (the `dir` mapping × `unicode-bidi` UA rules) | The `dir` mapping, in any namespace's contribution, sets no `unicode-bidi` that beats a UA rule's on the same element: `<bdo dir>` keeps the value of `bdo`'s rule in every mode, and an element with no UA rule of its own keeps `isolate` (Δ10, k14) | F4-3b (c13b, c13i) |
| I30 | B × E × H (status × the §16.3.3 sentences × the window) | **The `display` of each of `dir`, `listing`, `plaintext` and `xmp` is `block` in every engine mode and every tree at every base from S-dir's landing, and has one stated source at each**: the token in `UA_CSS` until F4-1b; a core unit of the §16.3.3 core set from F4-1b (D-5), which F4-1b does not move to compat; and, from the element's equivalence, *y*'s unit (LC-3 for `dir`, PF-7's receiver for the three). No slice turns one of these cells from right to wrong, and none is pinned by any PR. This is the S-dir memo's IS13 and ISD-4, held here for this program's slices | S-dir (its T-SD-a, T-SD-b), which pass unchanged through F4-1b and F4-2a; F4-0 (c25's record); F4-1b (the set, T-REJ); LC-3 and PF-7's receiver (the hand-overs, §9.2, §9.8) |
| I31 | B × the two builds (the set's two sides) | The §16.3.3 core set is closed and is read by the two checks only: the core build admits a unit of non-conforming status only if it is a row of the set, and the compat install rejects a unit that declares a row's property for a row's subject. So neither a fifth subject nor a compat `display` for one of the four can be registered (the compat side is the seam memo's IS6 and RD-8). `layer_of` is unchanged and total | F4-1b (T-REJ's set cells; the test that pins the rows); F4-2a (the four absence assertions, kept as a check on the compat registry) |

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
mathml-core 2.1.4`, and in rev 4 `html 15.3.1 html 15.5.13`. The Touch column names the slice; the sites are §1's.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.1.8 Conformance classes | "may be designated … as supporting the suggested default rendering"; "must, while so designated, implement the rules the Rendering section defines" | the designation reading | none — input (DR-4, PM 1152; §0.2) | ✓ (ruled) | no |
| WHATWG HTML §15.1 Introduction | "expected to render an element so that it conveys … the meaning"; *being rendered* | — | none — frame for §15's "expected" | ✗ | no |
| WHATWG HTML §15.2 The CSS user agent style sheet and presentational hints | UA-level rules vs "author-level zero-specificity presentational hints" | rule / hint — the two unit kinds (D-1) | the registry's rule units → UA origin (F4-1b); hint mappings → the hint origin (F4-3a, F4-3b) | ✓ | yes (hints) |
| WHATWG HTML §15.2 The CSS user agent style sheet and presentational hints | the five named mapping forms (pixel length; dimension; dimension ignoring zero; aspect-ratio; aspect-ratio using dimension rules) | one implementation per form (D-4) | of the three existing forms, the dimension form moves to `elidex-plugin` (F4-3p-dim) and the pixel-length and ignoring-zero forms stay in `elidex-dom-compat`, where F4-3b makes them callees of compat mappings (§1.8; rev 3's row still said all three move, R3 Ax1 MIN-1); the two aspect-ratio forms have no implementation and land with the `aspect-ratio` property (§9.8 PF-4) | ✗ (three of five; the other two have a named receiver) | yes |
| WHATWG HTML §15.3.1 Hidden elements | `area, base, basefont, datalist, head, link, meta, noembed, noframes, param, rp, script, style, template, title { display: none }`; `[hidden]:not([hidden=until-found i]):not(embed)`; `@media (scripting) { noscript { display: none !important } }` | per subject (D-2): `basefont`, `noembed`, `noframes`, `param` are non-conforming, so compat; a rule with no element subject is the global contribution's (D-3); a rule inside `@media` is a unit with its wrapper (D-2) | the four compat subjects' rules are landed by **S-1**, in the legacy sheet, before F4-0 (the seam memo's §5.1), and moved as units by F4-2a. The section's other missing rules are `IBP-ua-display`'s, core; F4-1b moves the ones `UA_CSS` holds at its base | ✗ (the compat subjects only) | no |
| WHATWG HTML §15.3.3 Flow content | the block rules; the hints: `pre[wrap]`, `center`'s centering, `div[align]` | per subject (D-2): conforming subjects core, `center` compat, its centering a hint (§1.3); `listing` / `plaintext` / `xmp` have no rule at `fda881fb`; their `display: block` is a **core** rule from S-dir, on HTML §16.3.3's "must" (PM 1330), their other own units are compat, and `pre`'s reach them by the equivalence (D-6, F-12) | rule units moved (F4-1b, F4-2a); the `display: block` rules of `listing`, `plaintext`, `xmp` are S-dir's core rules, which F4-1b moves and holds core by the §16.3.3 core set (D-5; the S-dir memo's RD-7); `div[align]` moved and `center`'s centering made a hint (F4-3b; Δ9) | ✗ (only the rules and hints `UA_CSS`, `LEGACY_UA_CSS` and the generator hold; the section's other rules are `IBP-ua-display`'s, and the hints with no mapping are §9.8 PF-5's) | yes (`align`) |
| WHATWG HTML §15.3.4 Phrasing content | the phrasing rules; `font` hints | per subject: `tt`, `strike`, `big` compat (§4.2); `font` mappings compat; `acronym[title]` has no rule at this base | rule units moved (F4-1b, F4-2a); `font` mappings moved (F4-3b) | ✗ (as above) | yes (`font`) |
| WHATWG HTML §15.3.5 Bidirectional text | `[dir]` rules; `bdi`, `bdo`; the `unicode-bidi: isolate` list (unconditional) and the ISO-8859-8 `bidi-override` list, both naming `dir`, `listing`, `plaintext`, `xmp` and `ul`, `pre`; the ISO-8859-8 list's `*\|*` | the `dir` attribute is generated as a compat hint today (B8); `*\|*` matches every namespace (D-8) | `bdi` / `bdo` units moved (F4-1b); the `dir`-attribute mapping moved to core, still as a hint (F4-3b; OQ-2 ruled (i')), without overriding `bdo`'s `unicode-bidi` (Δ10, k14; `bdo, bdo[dir] { unicode-bidi: isolate-override }`); the `isolate` list has no rule at this base and F-4 lands none: its receiver is `#11-dir-attribute-ua-rule-in-core` (ledger `:1964`, widened by PM 1357), and the four's names in it are core (D-6 (a); PM 1360); the ISO-8859-8 block has no unit and F-4 lands none: its receiver is `#11-html-iso-8859-8-bidi-override-compat` (ledger `:2040`), compat | ✗ | yes (`dir`) |
| WHATWG HTML §15.3.7 Lists | the list rules and hints; nine rules name `dir` (seven, and two in the quirks-mode block; §4.5) | the list-counter program's (D-6, D-7 of its memo); `dir`'s own rules are compat units, except its `display: block`, which is a core rule from S-dir (D-6 (a); PM 1292), and `ul`'s reach it (D-6 here) | none by F-4 beyond moving `ul, ol` margins / padding, `li`, `ol` (F4-1b) with `dir`'s `display: block`, S-dir's core rule, which F4-1b holds core by the §16.3.3 core set (D-5; the S-dir memo's RD-7); LC-3 / LC-5 write the rest in this form | ✗ | yes (LC's) |
| WHATWG HTML §15.3.8 Tables | table rules; `bgcolor`, `align`, `border`, `cellpadding`, `cellspacing`, `width`, `height`, `valign`, `background` hints; the `align` hints of `p` and `h1` – `h6`, and `caption[align=bottom i] { caption-side: bottom }`, which this section's hint sheet holds (R2 Ax4 MIN-7) | each hint's status by D-5 (§1.3): all non-conforming, `thead` / `tbody` / `tfoot[bgcolor]` without a §16.2 entry | rule units moved (F4-1b); mappings moved as overlays (F4-3b); `cellpadding` through the cell's-table fact (§1.1). The generator maps `caption[align]` to `text-align` (`presentational.rs:147`, in the `push_align_attr` arm), where the spec maps only `align=bottom`, to `caption-side`: a defect F4-3b's reading names (§5.3) | ✗ (the units that exist; the section's hints with no mapping are §9.8 PF-5's) | yes |
| WHATWG HTML §15.3.9 Margin collapsing quirks | the "elements with default margins" set (it has `dir`, `listing`, `plaintext`, `xmp` and `ul`, `pre`); four quirks-mode rules | quirks mode only | none — elidex has no quirks mode (IBP §0.4's ground); read for §4.5 | ✗ | no |
| WHATWG HTML §15.3.10 Form controls | form-control rules | per subject | rule units moved (F4-1b) | ✗ (defects of the moved rules are `#11-form-control-ua-rendering-fidelity`'s, moved verbatim) | no |
| WHATWG HTML §15.4.3 Attributes for embedded content and images | `width` / `height` map to the dimension properties on `embed`, `iframe`, `object`, `video`, `input` (Image Button, "that either represents an image or that the user expects will eventually represent an image") and, from its dimension attribute source, `img`; to `aspect-ratio` on `canvas`, and (using dimension rules) on `img`, `video`, `input` (Image Button); `img[border]`; `align` on `embed`, `iframe`, `img`, `input` (Image Button), `object`; `hspace` / `vspace` on `embed`, `img`, `object`, `input` (Image Button) | the dimension family core (OQ-2 ruled (i'); PM 1163 P1); `canvas` → `aspect-ratio` only; `border` > 0 non-conforming; `align` / `hspace` / `vspace` non-conforming (§16.2 names each) | the dimension mappings moved to core, `input`'s added, `canvas`'s dimension hint removed (F4-3b; Δ4, Δ6); the aspect-ratio mappings by §9.8 PF-4's lander; `align` / `hspace` / `vspace` have no mapping (§9.8 PF-5) | ✗ | yes |
| WHATWG HTML §15.5.5 The details and summary elements | document form and shadow form of the `summary` rule | two homes (D-11) | none by F-4; CV-details, the document form's lander and F-17 write in this form (§1.6) | ✗ | no |
| WHATWG HTML §16.1 Obsolete but conforming features | "Authors should not specify a border attribute on an img element. If the attribute is present, its value must be the string "0"" | status *obsolete but conforming* → compat (PM 1158) | `HtmlFeatureStatus` (NEW) and its layer function (F4-1b) | ✓ (§16.1 has no feature with a mapping unit: `border` on `img` is conforming only as "0", and that value has no mapping, §1.3. So the class is reachable and has no unit at this base; rev 3 called it "the one §16.1 feature with a §15 mapping", R3 Ax4 MIN-5) | yes |
| WHATWG HTML §16.2 Non-conforming features | the obsolete elements and attributes, by name | supporting evidence for status *non-conforming*; not the criterion (D-5, PM 1163 P5) | each unit's status (F4-1b – F4-3b) | ✗ (the features that have a UA default at this base; §1.3) | yes |
| WHATWG HTML §16.3.3 Other elements, attributes and APIs | "must treat *x* elements in a manner equivalent to *y* elements … for purposes of rendering" — `acronym`/`abbr`, `dir`/`ul`, `listing`/`pre`, `plaintext`/`pre`, `xmp`/`pre` | five equivalences | the registry's equivalence table and the UA-origin matcher's input (D-6); none declared by F-4. Until an element's equivalence is declared, the `display` rule §15 gives it is a core rule on the same "must": S-dir's, then a unit of the §16.3.3 core set (D-5; `acronym` has no such rule). The sentence's "in terms of semantics" half is not this program's: `#11-a11y-default-role-on-handler` (ledger `:1988`; PM 1353) | ✓ (five sentences; `webref body html other-elements,-attributes-and-apis`) | no |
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
| MathML Core §2.1.4 Attributes common to HTML and MathML elements | "The dir attribute … the user agent is expected to treat the attribute as a presentational hint setting the element's direction property" | `ltr` / `rtl` (no `auto`) | the MathML global contribution's `dir` mapping, `direction` only (F4-3b; D-8, Δ7, k11) | ✓ (the one sentence) | yes |
| WHATWG HTML §15.5.13 The marquee element | `marquee { display: inline-block; … }` | `marquee` is non-conforming (§16.2), so compat | the `display` rule is landed by **S-1**, before F4-0, and moved as a unit by F4-2a; its rule declarations beyond `display` and its hints are §9.8 PF-5's, and its animation `#11-marquee-animated-rendering`'s | ✗ (`display` only) | no |
| WHATWG HTML §4.8.3 The img element | "An img element has a dimension attribute source, initially set to the element itself" | the `img` itself, or the source chosen for it | the dimension-attribute-source fact (the query: F4-3p-ecs; the mapping that reads it: F4-3b; §1.1, SQ-6) | ✗ | yes |
| WHATWG HTML §15.5.9 The input element as a color well | the hint is on "a single block-level block container child box" | not an element hint mapping (D-4) | none — F-4 has no unit for it | ✗ | no |

**Breadth**: K = 5 specs, M = 31 rows — a multi-PR program by rule (preflight's verdict for an umbrella of this
breadth is to split, which this memo does); each slice's plan carries its own map. Preflight verifies the HTML and
Selectors rows; its label table has no entry for the two CSS labels `webref coverage-map` emits ("CSS CASCADE 5",
"CSS SHADOW 1") or for MathML Core, so those eight rows were verified by hand: `webref heading css-cascade-5 6` →
§6.1 Cascade Sorting Order, §6.2 Cascading Origins, §6.5 Precedence of Non-CSS Presentational Hints; `webref heading
css-shadow-1 3` → §3.2.1, §3.2.2, §3.2.3, §3.2.4 with the titles above; `webref heading mathml-core 2.1` → §2.1.3
Global Attributes, §2.1.4 Attributes common to HTML and MathML elements (2026-11-27). SVG 2 is cited for an absence
(§3.2) and has no row: this program touches no site for it. CSS Sizing 4 §4.1 (the `aspect-ratio` property) is cited
by §9.8 PF-4 and is not in the map: this program touches no site for it (`webref heading css-sizing-4 4` → §4.1
Preferred Aspect Ratios: the aspect-ratio property). Three more are cited without a row, for the same reason, and
were looked up for rev 4 (2026-11-28): DOM §4.9 Interface Element, which defines *attach a shadow root* and
*create an element* (`webref dfn dom "attach a shadow root"` → §4.9 `#concept-attach-a-shadow-root`; `webref dfn
dom "create an element"` → §4.9 `#concept-create-element`; R3 Ax4 MIN-6); DOM §4.2.2.1 Slots, which defines a
slot's *assigned nodes* (`webref dfn dom "assigned nodes"` → §4.2.2.1 `#slot-assigned-nodes`); and CSS Mobile Text
Size Adjustment 1 §3 (`webref heading css-size-adjust-1 3` → §3 Size adjustment control: the text-size-adjust
property), cited by §5.3 for a rustdoc's ground.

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
(F4-3p-dir for the `dir=auto` walk, F4-3p-ecs for the two queries, F4-3b for the rest); a difference is named a
defect against the spec there, and is either fixed with a mapping delta (D-12) or given slot text in that plan
(§5.3). The known defects of the moved colour parser keep their slots
(`#11-dom-compat-legacy-color-whitespace-empty-order`, `#11-dom-compat-legacy-color-named-colors`,
`#11-dom-compat-legacy-color-code-points`, cited in `presentational.rs:278`–`:365`). UA rule text is static. A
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
  **`font-smoothing` has no specification**: `webref specs smooth` → no line, and `webref css css-fonts-4
  font-smooth` and `webref css css-fonts-5 font-smooth` → "not found"; controls in the same run: `webref specs
  size-adjust` → `css-size-adjust-1 CSS Mobile Text Size Adjustment Module Level 1`, and `webref css css-fonts-4
  font-kerning` → the property (PM 1195 (A5); B28).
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
to the PM (§9.6 (16)), and **PM 1211 sends it to the user**: 07 is an SSoT that CLAUDE.md's core / compat /
deprecated principle names. F4-1d waits for the user's ruling; no other slice does. The edit is made where each part
lands (R2 Ax5 MIN-5): the status and the rule for `Html5` / `Legacy` in F4-1b, with §7.2 losing `spec_level()`;
the deprecation record, and that sentence if ruled, in F4-1d. `docs/architecture/core.md:5` and the `css.md` /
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
| Consequence | F-9's slot text, `:1541`–`:1543` (and the ledger entry, `project_open-defer-slots.md:1965`) | "LC-5 adds `menu`'s and `dir`'s rules in the sheet's existing physical form and names them in the slot" | LC-5 adds `menu`'s; `dir` has `ul`'s, from LC-3. The ledger text is the PM's / pmo's to update (§9.5; R2 Ax5 MIN-3) |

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
writes that extension of the `:1924` annotation in its next memo PR (PM 1340 (4)). The PM reports the amendment to the
user.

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
1310. No ruling has drafted the amended annotation of `:1955` (PM 1317 (f)2 and PM 1340 (4) name `:1924`); it is
reported to the PM (§9.6 (24)) and not drafted here.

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
| **F4-1a** | The trait without its dead half: the facets with no reader are deleted (OQ-1 (a)) | D-14 | the plugin `CssRule`, `default_style` and its two values; the dead facets `create_element` / `ElementData`, `parse_behavior` / `ParseBehavior`, `accessibility_role` / `AccessibilityRole` and the plugin `Attributes` alias; the six sample handlers' sample bodies | F4-0; **`IBP-classify` landed** (OQ-3 ruled B, PM 1162; k7) |
| **F4-1b** | The registry as the cascade's source of UA rules. The UA-default shape for rules (`UaDefaults`, `UaRule`, `HtmlFeatureStatus`, `layer_of`, a contribution's spec level — all (NEW)), added to the element registry `IBP-classify` connected; **both builds with their checks**: the core build, and the compat install function (NEW) in `elidex-dom-compat`; core handlers for every *current* subject of `UA_CSS`, with its rules as their units; **the HTML global contribution**, with the lookup step that reads it and its pinned population (D-3), holding whatever rule with no element subject `UA_CSS` has at this PR's base; **`tt`'s compat handler, installed** (Δ2); **the §16.3.3 core set**, with the four `display` units it holds at this base, its two checks and the test that pins its rows (D-5; the four rules are not moved to compat); the lists of the compat sheet's subjects at `ua.rs:111`–`:114` and `:249`, completed or removed with the file's rewrite; the cascade reads UA-origin candidates from the registry, in every tree; the shell's two policy readers pass a registry. Types, built-ins, the reader, the install and the deletion land in **one PR** | D-1, D-2, D-3, D-5 (the status, both checks, the set), D-6 (a), D-7, D-8 (the tree half; the namespace keys), D-9 (rules), D-10 (rules), D-15, §4.2 | `UA_CSS`, `ua_stylesheet`; the trait's `spec_level()` method | F4-1a |
| **F4-1c** | The namespace key's reach (Δ3), if the census allows it | D-8 (the namespace half) | — | F4-1b |
| **F4-1d** | The deprecation record (NEW; population empty): its shape, the install's admission of `Deprecated`, the check that a record sits only on a `Legacy` contribution, and the test that pins the empty population | D-5 (`Deprecated`) | — | F4-1b; **and the user's ruling** on the sentence for design doc 07 §7.6 (§9.6 (16); PM 1211: it is not the PM's to rule). F4-1d waits for it, and no other slice does |
| **F4-2a** | The legacy sheet's rules as units of compat handlers — eight subjects: `strike`, `big`, `center` and the five members S-1 landed — which then reach shadow trees by the registry (Δ1, for the cells still wrong at its base). The F4-2 node's one PR since rev 5 | D-8 (compat reach of the legacy rules) | `LEGACY_UA_CSS`, `legacy_ua_stylesheet`; the `extra_ua_sheets` parameter | F4-1b. It waits for nothing outside the program (PM 1211). |
| **F4-3a** | The hint origin (Δ5): hints leave author origin for the author presentational hint origin, compared before context | D-9 (hints) | — | F4-0. **It lands ahead of `IBP-classify` if its plan shows that it touches neither the `HtmlElementHandler` connection nor the per-element unit model** (PM 1167 item 3): it fixes the origin in the existing cascade path, which in code depends only on F4-0. If its plan finds it needs the handler, it stays behind `IBP-classify` under Order B; its gate is then the F-4 slice that lands what it needs, which its plan names (F4-1b at the earliest), and k10 holds either way. (Rev 3 added "and lands after F4-2", which PM 1167 item 3 does not say; R3 Ax5 MIN-6) |
| **F4-3p-dir** | The §3.2.6.4 module in `elidex-form-core` (NEW) and the three-valued first-strong function in `elidex-bidi` (NEW); the generator's `dir=auto` arm re-pointed onto the module; the moved walk's differences from HTML's algorithm, as mapping deltas its plan names | D-4 (the fact), D-14 | the generator's own walk (`collect_descendant_text` and its recursive helper); the two-valued `first_strong_direction` and its `elidex-text` re-export (B26) | F4-0, on PM 1167 item 3's condition (below; §9.6 (15)) |
| **F4-3p-ecs** | The two `elidex-ecs` fact queries (NEW): the cell's table, and `img`'s dimension attribute source; the generator's `cellpadding` walk and its `img` arm, and `ancestor_table`, re-pointed onto them | D-4 (the facts) | the generator's four-parent walk; the private `ancestor_table`, if the two are one algorithm (§1.8) | as F4-3p-dir |
| **F4-3p-dim** | The dimension form and the dimension-value parser in `elidex-plugin`; the generator and the ignoring-zero form call them there | D-4 (the form) | the private copies in `elidex-dom-compat` | as F4-3p-dir |
| **F4-3b** | Hint mappings: `HintMapping`, `HintDep`, `ElementFact`, `HintInput`, the hint sink (NEW); every arm of the generator as a mapping on its element (overlays for obsolete attributes of current elements, the `font` handler), reading the facts and the form the three prerequisites landed; the hint side of the HTML global contribution, with the `dir` mapping as its first hint member; the current-status family moved to **core** (OQ-2 ruled (i'), PM 1162, as restated by PM 1163 P1; Δ4): `width` / `height` on `embed`, `iframe`, `object`, `video` and (new) `input` in the Image Button state, on `img` from its dimension attribute source, and the `dir` attribute; `canvas`'s dimension hint removed (Δ6), or in k9's wait branch kept as a compat overlay; MathML's global contribution with its `dir` mapping, and HTML's `dir` mapping HTML-only (Δ7; k11); `center`'s centering as a hint (Δ9; k12); the `dir` mapping's `unicode-bidi` (Δ10; k14); the mapping deltas its plan names (D-12); the cascade calls mappings through the lookup | D-3 (the hint side), D-4, D-5, D-10 (hints), D-14 | `get_presentational_hints`; the `hint_generator` parameter; both `no_hints`; `elidex-dom-compat`'s dependencies it leaves unused | F4-3a, F4-2a, F4-3p-dir, F4-3p-ecs, F4-3p-dim |

**The division is this memo's decision, not each plan's option** (R1 Ax3 IMP-6). Rev 1 had F4-1 as one node that
"may" be divided. F4-1 is four PRs, F4-2 is one (F4-2a; rev 5) and F4-3 is five, each with its own plan-memo and
`/elidex-plan-review`. Below and above, "F4-1", "F4-2" and "F4-3" without a letter name the node, that is, all of
its nested PRs, and "the F4-3 plans" are the plans of F4-3a, the three prerequisites and F4-3b.

**F4-2 is one PR, F4-2a** (rev 5; PM 1224). Rev 4.1 divided the node in two under OQ-4 (b) (PM 1211) and had a table
here that said which half each earlier "F4-2" named. F4-2b is deleted with the seam, so every "F4-2" in a ruling or in
earlier text names **F4-2a** — D-14, k2, k4, k8 and k12, PM 1173 (11), and F4-3a's test sheet "until F4-2" — with two
exceptions that name nothing of this program any more: PM 1174's "F4-2 lands those rows" and "F4-2 as the flip event"
(superseded, PM 1224), and the part of PM 1167 item 1's "after F4-2" that concerned `IBP-ua-display`'s members
(narrowed by the seam memo's §4.3 and §9.4 (1), (7)). The letter is kept so that the rulings and the two sibling memos
that write "F4-2a" still point at the PR; "F4-2b" is retired and not reused. §4.3's record is owed with F4-2a's
landing, for Δ1.

**What this section's test gives, and what it does not** (rev 4.1; PM 1211 on (d)). F4-3p-dir, F4-3p-ecs,
F4-3p-dim and F4-1d, the slices rev 4 cut, are per-PR slices under this umbrella, and so is F4-2a.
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
two forms at once (I14), or a unit declared with a status it does not have? **The test is applied in both
directions.** Where a cut without a fault exists, the slice is cut. Where none exists, the slice is as narrow as
this program can make it, and its own plan-review still judges whether it can be reviewed as one PR (the last
bullet). Rev 3 used the test only to show that slices could not be cut. Applied the other way, it cuts two
things:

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
- **F4-2a** is one source, the legacy sheet, moved: eight subjects' rules of one kind.
- **F4-3a** is the cascade-origin axis PM 1163 P4 adds, on one comparator.
- **F4-3p-dir, F4-3p-ecs, F4-3p-dim** are each one query or one conversion with its present reader re-pointed.
  Each is on axis G (what a hint reads) and touches no cascade position, no status and no registry.
- **F4-3b is one source, the hint generator, moved into the form.** Its arms cannot move in halves (k5; I14).
  What can be cut is cut: the origin (F4-3a), the facts and the dimension form (the three prerequisites), the
  aspect-ratio forms (PF-4), every integer parser (§1.8). What remains with the move are the deltas that are
  properties of it, each ruled or forced by a cell: Δ4 (the family's layer follows its status the moment a
  mapping has one), Δ6, Δ7 (k11), Δ9 (k12) and Δ10 (k14). If F4-3b's plan-review finds that too much for one
  review, the PM re-slices before code; this memo does not pre-divide the mapping deltas, whose members do not
  exist yet.

**The gate of the three prerequisites** (confirmed on a condition: PM 1211, (15)). Each depends in code only on
F4-0. PM 1167 item 3's condition is applied **to each of the three separately**: a slice may land ahead of
`IBP-classify` only if it touches neither the `HtmlElementHandler` connection nor the per-element unit model. One
that needs to stays behind `IBP-classify` under Order B, and its gate is then the PR that lands what it needs,
which its plan names. Rev 4 said that none of the three touches either, from the list of crates they edit. That
list decides it for one of them. For each, which it is, or the question its per-PR plan answers first:

| Slice | Which it is | The deciding question for its per-PR plan |
|---|---|---|
| F4-3p-dim | **ahead**, on this base's facts. It moves two free functions, `push_dimension_attr` and `parse_dimension_value` (`presentational.rs:196`, `:240`), into a conversion module of `elidex-plugin` and re-points their callers. It adds nothing to the trait, the registry or a handler, and no unit type exists yet | its plan shows, at its base, that no item of the trait, the registry or `handlers/` names the moved module. If one must, it stays behind |
| F4-3p-dir | **not decided here** | Step 1 of HTML §3.2.6.4's *auto directionality* asks whether the element is an auto-directionality form-associated element, which depends on an `input`'s type state (§1.1). The generator's walk has no such test today (`presentational.rs:426`–`:475` reads descendant text only), so the module adds one. IBP gives "every production site that maps an `input@type` string to a kind or a predicate" to `IBP-classify`'s one mapping in `elidex-plugin`, on the seam it connects (F7, IBP `:1177`). **Does the module get the type state without adding such a site**, from a component that already holds it? If so: ahead. If it must map the `type` string itself, or needs `IBP-classify`'s mapping: behind `IBP-classify` |
| F4-3p-ecs | **not decided here** | The two queries read `TagType` and `Attributes`, and sit beside IBP's ratified element queries in `elidex-ecs` (§1.1). **(i) Does either query test an element's kind by a route `IBP-classify` moves onto the seam** (F4, F7; IBP `:1174`, `:1177`)? **(ii) Does `img`'s dimension attribute source read `img`'s image-request state**, whose marker and writers are `IBP-classify`'s (F6, IBP `:1365`)? Where no source selection exists the query returns the `img` itself (SQ-6), which reads neither. If both answers are no: ahead. Otherwise: behind `IBP-classify` |

A slice that stays behind changes no cell and no other slice's gate: all three still precede F4-3b (k15), which
is behind `IBP-classify` in any case (k4, k7). They are unordered against F4-3a and against one another, and all
four precede F4-3b (k10, k15).

**No dead window, applied evenly** (R1 Ax3 MIN-2; R2 Ax3 MIN-6; R3 Ax3 IMP-3). Every PR lands a type together
with its reader, and nothing lands for a user that does not exist yet. So: the equivalence table and the
matcher's input for it land with LC-3, their first user, and never in F-4; the pseudo-element route lands with
the first UA rule that has a pseudo-element (I16); each fact query lands with the generator re-pointed onto it.
Two registry members land with a reader and a **pinned population that may be empty**, which is not a dead
window, because the reader runs at every resolution or every install and the pin is a test: the HTML global
contribution, with the lookup step that reads it (F4-1b; D-3), and the deprecation record, with the install's
check that reads it (F4-1d). Rev 3 applied R2's finding to the first of these and not to the second, and the first
then had no home in one order. LC-3 follows F4-3b (k6; §9.2). The program's own work is
done when F4-3b has landed (rev 5: with F4-2b deleted, the program has one last slice).

### §5.2 Why this order: the window table

**The census (F4-0).** Population, defined by the property under test — "every UA default elidex applies" — not by
a list of known cases:

- **Sources** (rev 3; R2 Ax3 IMP-4). The population of *sources* is itself derived: every sheet that enters the
  cascade at UA origin at any entry, in the document's list and in each shadow tree's list, and every hint
  source. At this base that is the core sheet, the legacy sheet and the generator (B5, B7, B8, B23). The census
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
     `summary` inside `details`' UA shadow tree; a `<summary>` in the document does not match it);
  4. the rule's **at-rule condition**: the witness of a rule inside `@media` is resolved with the condition true,
     and once more with it false, where the rule must not apply.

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
  before mappings have declared keys is long. A probe of the generator's behaviour closes it.
  - *Vocabulary* V: every string literal in every source file under `crates/dom/elidex-dom-compat/src/`, found by
    walking the directory at test time (301 at this base, B27). It is the crate's module scope, not one file, so
    a touch-time split of `presentational.rs` (838 lines) keeps its literals in V. *Names* N ⊂ V: the literals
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
    other inputs too (§1.1), which get theirs in that PR.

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
nested PRs land in windows of their own, and what each changes in this table is: F4-1d, nothing;
F4-3p-ecs and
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
`#11-html-element-type-tests-without-namespace` (L3's slot, ledger `project_open-defer-slots.md:1703`), that the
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
  therefore also wait for `IBP-classify`, and through it for E3 / E31 (§7.3, status §7.5).
- **k7** — `IBP-classify` precedes F4-1 (OQ-3 ruled B, PM 1162). This is a program order, not a cell: `IBP-classify`
  connects the seam (IBP `:1365`, `:1200`, kept), and F4-1 extends the registry it lands. F4-0 is not gated by k7,
  and F4-3a is not if it meets PM 1167 item 3's condition (§5.1); the same condition is applied to each of the three
  F4-3 prerequisites separately (PM 1211; §5.1's table).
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
  `#11-dir-attribute-ua-rule-in-core` finds it. (ii) The `unicode-bidi` half becomes UA rule units: §15.3.5's
  three `[dir=…]` selectors in the HTML global contribution, and `bdo[dir]` on `bdo`'s handler. That is the
  spec's own position, but it takes part of that slot's work into F4-3b, and to keep c13i right for `dir=RTL` it
  needs the attribute selector's `i` flag, which is `IBP-css-machinery`'s (IBP's E18); a plan that picks (ii)
  states that edge. The rules HTML gives `pre`, `textarea` and `input` under `dir=auto` (`unicode-bidi:
  plaintext`) do not exist at this base (B25); whoever lands one meets this constraint on its element.
- **k15** — F4-3p-dir, F4-3p-ecs and F4-3p-dim precede F4-3b: the mappings read the facts and call the form they
  land (code predecessors). The three are unordered against F4-3a and against one another.
- **k16** — F4-1d follows F4-1b (the install it extends) and is ordered against nothing else in code. It waits
  for the user's ruling on design doc 07 §7.6's sentence (PM 1211; §9.6 (16)).
- **k17** — *withdrawn in rev 5.* Rev 4.1's k17 ordered F4-2b after F4-1b and after `IBP-ua-display`'s approved
  plan-memo, and against nothing else. F4-2b is deleted (PM 1224), so no slice of this program waits for a docs
  artefact of IBP's. The number is not reused.
- **k18** (rev 5) — **S-1 and S-dir precede F4-0.** If the census ran first, it would record the five members'
  `inline` and the four's `inline` as the base's values, the five rules would then enter a frozen sheet, and the four
  tokens would enter `UA_CSS` against D-16's second half with no recorded subject to admit them. The two PRs have no
  predecessor and are unordered against each other (the seam memo's §4.2; the S-dir memo's §4.2). LC-3's gate is
  unchanged (k6): both edges are in front of F4-0 and add no wait behind it.

### §5.3 Obligations per slice (requirements; mechanism is each plan's)

- **Every slice**: its plan re-greps B1 – B32 at its base; runs the census before and after; states its deltas
  against the delta set (D-12); carries the ECS-native and Layering check sections, the latter against §1.8's
  table; names the other programs' UA defaults landed since `fda881fb` (the ratchet makes them visible) and moves
  them with their source. **Docstrings** (R1 Ax4 MIN-5): every new type and function that implements spec text
  carries a rustdoc citation of the section it implements, with the number and title checked by `webref` in that
  plan, and states the step's condition of application where it has one (CLAUDE.md *Spec citation*). Where
  elidex's behaviour differs from the cited text, the docstring names the difference as a defect against the spec.
  **A file near 1000 lines is not grown**: `crates/shell/elidex-shell/src/pipeline.rs` is 976 lines,
  `crates/core/elidex-ecs/src/dom/mod.rs` 957 and `crates/dom/elidex-form-core/src/lib.rs` 960 (B31; rev 3 left
  the third out, R3 Ax5 MIN-7); a slice that must add to one splits it first, as a standalone prerequisite, or
  adds a module beside it (R2 Ax5 MIN-4).
- **F4-0**: a new test module — `crates/shell/elidex-shell/src/tests.rs` is 1081 lines and is not edited (a slice
  that must edit it splits it first, as a standalone prerequisite, on its engine-mode seam at `:925`); the snapshot's
  format and location; the source census and its site check; the witness derivation, with the tree position and
  the at-rule condition, and its match assertion (I28); the state table, the writers run at each entry, and the
  unreachable list with its matcher-level forced-state cell (§5.2); the probe ratchet with V, N, the saturated
  form, its recall control and its measured wall time in the test profile; the two pinned sets, the core sheet's
  as a feature set with each feature's evidence; the twelve negative controls; c15's measurement, the foreign
  `dir` cells (c15mu among them), the W0 values of c13b and c13i, and the proposed outcome of Δ3's rule; c11u's
  measurement (k9).
- **F4-1a**: its base is `IBP-classify`'s landing (k7). The three dead facets and the `Attributes` alias are
  deleted (OQ-1 (a)), after a re-grep at its base of each concern's home in §8 OQ-1's table, so that the table
  holds at the deletion. `default_style` and the plugin `CssRule` go with them (nothing reads them, B1 – B3). Design
  doc 07 §7.2.
- **F4-1b**: it extends `IBP-classify`'s registry with D-5's checks, D-7, D-8 and D-15 as far as `IBP-classify`'s
  plan took them as input lines (§9.4). Where that plan shaped the registry otherwise, F4-1b's plan states the
  reshape and its cells. It re-asks SQ-3 and I19 against the landed classification readers. `handlers/html/` (NEW)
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
  passes, with `build_paged_pipeline` edited as a caller (B12); T-CLS for `tt`; the migration of `ua.rs`'s tests
  (`:237`–`:435`) onto registry assertions; the lookup cost measured with the existing bench
  (`crates/css/elidex-style/benches/style_resolve.rs`) before and after, as a regression guard; design doc 07
  §7.2 and §7.6's status part (§4.3); the shell comments and `StyleCompatPolicy` rustdoc of §4.3 that describe the
  arm it changes. It states how the lookup takes its two tree inputs (D-8) so that CV-details' units are
  reachable, without building a UA shadow tree, and how the namespace half of the key is named in `elidex-plugin`
  (D-8; B30). If a UA shadow sheet has landed before it (§7.4), it moves that source too, under D-11's ownership
  by scope. It lands no equivalence table and no pseudo-element route (§5.1).
- **F4-1c**: Δ3's rule applied to F4-0's c15 cells; the record on L3's slot (§5.2). It does not touch the `dir`
  mapping, which is the generator's until F4-3b (k11).
- **F4-1d**: the deprecation record's shape; the install's admission of `Deprecated` and its check that a record
  sits only on a `Legacy` contribution; the test that pins the empty population; T-REJ's record cell. Design doc
  07 §7.6's record part, and the sentence that narrows §7.7. **F4-1d waits for the user's ruling on that
  sentence** (PM 1211; §4.3; §9.6 (16)), and its plan is not written before it. If the user declines the
  sentence, D-5's check and §7.7's text say different things; F4-1d's plan then stops before code, and that
  conflict goes back to the PM.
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
  its re-export deleted, if they have no other caller at its base (B26). The assigned-nodes source (§1.1).
  Loops and an explicit work stack, no native recursion and no cap (§1.1). **`elidex-dom-compat` gains a
  dependency on `elidex-form-core`** for the re-pointed `dir=auto` arm, until F4-3b removes the generator; no
  cycle (`elidex-form-core` lists `elidex-plugin` and `elidex-ecs` only, B19). **The walk's differences from the
  algorithm, each a mapping delta** with its sentence in `webref body html the-dir-attribute` and its cells
  before and after in `BrowserCompat`, the one mode the hint applies in until F4-3b: the skip list; stopping at
  the first text node that has a strong character; the form-control value step; the two `slot` steps; the host
  chain; and what a null result gives. A difference it cannot fix is routed to
  `#11-dir-attribute-ua-rule-in-core` (§9.5). A cell for each input the module reads. Where an entry has attached
  no `FormControlState`, step 1 has no value; that is `#11-form-control-state-at-every-cascade-entry`'s (B18), and
  the cell says so.
- **F4-3p-ecs**: first, PM 1167 item 3's check. Each query as its own module under
  `crates/core/elidex-ecs/src/dom/`, with `dom/mod.rs` gaining only the `mod` lines. The cell's-table query read
  against HTML §15.3.8's "the table corresponding to the table element"; the generator's four-parent walk and
  `ancestor_table` re-pointed onto it, or the plan's statement of how row → table and cell → table differ (§1.8).
  **The nested cell**: a cell of a table nested in a `table[cellpadding]` takes its own table's attribute. The
  plan derives that cell and either pins it right or names the defect, with a mapping delta. This is the item
  "`cellpadding` nested table propagation" of `presentational.rs:7`–`:10` and of the crate doc, which names no
  defect itself. The dimension-attribute-source query, returning the `img` itself where elidex selects no source
  (SQ-6), with the generator's `img` arm reading through it. The census does not change, except by a delta the
  plan names.
- **F4-3p-dim**: first, PM 1167 item 3's check. `push_dimension_attr` and `parse_dimension_value` as one
  conversion module of `elidex-plugin`. It returns the value, and the generator builds the `Declaration`, since
  `elidex-plugin` cannot name `elidex_css::Declaration` (B3). The ignoring-zero form, which stays in
  `elidex-dom-compat`, calls the moved parser. The docstrings cite HTML §15.2's "maps to the dimension property"
  and §2.3.4.4. No parser's accepted set changes (§3.1), and the census does not change. The E0 §5 item 5 row
  of §4.3 for this conversion.
- **F4-3b**: each mapping's declared dependencies and status, with its evidence (§1.3); the facts it reads,
  through the queries the prerequisites landed (§1.1), and the dimension form in `elidex-plugin` (§1.8; no
  integer parser); T-DEP and T-FACT; the census ratchet switched to declared dependencies;
  `crates/dom/elidex-dom-compat/src/tests.rs` (790 lines) migrated. **Each moved mapping is read against its spec
  sentence**; a difference is a defect against the spec, fixed there as a **mapping delta** — the sentence, the
  cells before and after, no right cell turning wrong — or given slot text in that plan (D-12). Known inputs to
  that reading: `caption[align]` (§3's §15.3.8 row); the Image Button condition (§1.3). **Three deltas are not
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
  F4-3p-ecs's (above). The crate doc's "Phase 4 deferred items"
  (`crates/dom/elidex-dom-compat/src/lib.rs:24`–`:35`) are ten lines. Four are hint items: `valign` ("not in
  `ComputedStyle`") is stale — `push_valign_attr` exists (`presentational.rs:498`); `background` ("image
  pipeline") is stale as to the mapping, which exists (`:118`–`:133`); the `font` size and `cellpadding` lines
  are the two above. `<marquee>` has its `display` rule from S-1 (the seam memo's §5.1), and the rest of its rendering
  (HTML
  §15.5.13) is §9.8 PF-5's, its animation `#11-marquee-animated-rendering`'s (ledger `:2027`; PM 1283 (2)). **The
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
  - The `-webkit-text-size-adjust` / `-webkit-font-smoothing` line gets **no slot** (PM 1195 (A5)). It is not
    deferred work: the properties are dropped today (B28), and the line itself says "(non-standard, dropped)".
    F4-3b moves the line out of the deferred list. **It carries the corrected ground as an input.**
    `DROP_PROPERTIES`' rustdoc says these properties "have no standard equivalent", which is false of
    `text-size-adjust`. The ground to state instead: `text-size-adjust` is a standard property (CSS Mobile Text
    Size Adjustment 1 §3), each value of which acts only "when displaying on a small device"; elidex does no
    small-device size adjustment, so dropping the declaration gives the outcome the specification gives.
    `font-smoothing` has no specification (§3.2). The rustdoc is rewritten to that in the PR that rewrites the
    crate doc.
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
| T-WIT | on a test sheet run through the census's derivation: a rule with a child combinator; a rule inside `@media`; a rule of a test UA shadow sheet with a `:host x` selector; a rule with a selector form the derivation does not know | the first three get witnesses that match, and deleting each rule changes the census; the fourth fails the census, and is not recorded as a non-match (I28) | F4-0 |
| T-DEP | change an attribute that is no mapping's key, no declared fact's input and no unit selector's test | the element's UA-default candidates are unchanged (I10) | F4-3b |
| T-FACT | change a declared fact's related-element input, one cell per input the fact names (I11; R3 Ax2 MIN-4). The cell's table: the `table`'s `cellpadding` for a cell, and for a cell of a nested table the outer table's. Auto directionality: a descendant's text under `dir=auto`; a descendant gaining a `dir` attribute, or becoming a `bdi` (the skip list); the value of an auto-directionality form-associated element, and its `type` state; a `slot`'s assigned nodes; the `dir` attribute of the host of a shadow tree whose `slot` is a descendant, and of that host's ancestor | the element's hint output follows the input the fact names, and no other element's does | F4-3b (the same inputs have their module-level cells in F4-3p-dir and F4-3p-ecs) |
| T-REJ | a `rules` unit whose subject compound is not its handler's element; an overlay for an unregistered tag; **a unit of non-conforming status among the core built-ins; a unit of *current* status in the compat contribution; a contribution whose units have two layers; a deprecation record on a contribution whose status maps to core; a unit of non-conforming status in the core build whose subject and property are not a row of the §16.3.3 core set (`dir { margin: … }`; `tt`); a compat unit that declares a row's property for a row's subject (`listing { display: block }` in the compat contribution)**. Admitted: a core unit that is a row of the set (rev 5; I31). Not rejected: a UA shadow sheet's unit whose subject is not the host (a test template with a `:host x` rule), which is owned by scope (I23) | rejected when the registry is built / installed (I21) | F4-1b (subject, both builds, the two-layer contribution, the shadow-unit boundary), F4-1d (the record) |
| T-EQ | (LC-3's) `dir` against `ul` under each registry | every property a UA default writes computes equal on the two, overlays included (I7). `dir` has no own `display` unit after LC-3: the PR that declares the equivalence removes the set's row, so `display` has one source (rev 5; §9.2). W-DIR's `display` part is green before LC-3, from S-dir, and stays green. An author rule `ul { … }` does not apply to the `dir`. The cells of the rules that name only `ul` are the reading's (D-6 (b)): `dir`'s `counter-reset`, and `dir[type]` | LC-3 |
| T-CLS | the kind classification of `tt`, `center` and `font` (and of a current element that has a compat overlay) under the core registry and under the compat registry | equal (I18) | F4-1b (`tt`, a test overlay), F4-2a (`center`, and one of the five members' handlers), F4-3b (`font`), against the classification `IBP-classify` landed |

### §6.3 Greps that close the program (also §10)

Each is a 0-hit claim and carries its control in the slice that makes it true:
`git grep -n -E 'UA_CSS|ua_stylesheet|LEGACY_UA_CSS|legacy_ua_stylesheet|get_presentational_hints|hint_generator|extra_ua_sheets|no_hints|default_style' -- crates`
→ 0 lines (control at `fda881fb`: the same command → non-zero; each slice shows the count falling to the names it
still owns).

---

## §7. The order against `IBP-classify` (scope item 6) — ruled B (PM 1162); both orders kept as the record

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

### §7.3 Order B — `IBP-classify` first — **Ruled (PM 1162)**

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
  `elidex-dom-compat`, and the global contribution for rules with no element subject. Rules `IBP-ua-display` lands
  before F4-1 are written in the sheets and moved by F4-1, and the census ratchet (§5.2) makes them visible. Rules it
  lands after F4-1 are written as units. This is recorded in IBP's idiom by the PM's decision. IBP is not edited by
  this program. (3) IBP `:1365`, `:1200`, `:174`–`:176` and E26's c5 are kept verbatim. (4) LC-3 – LC-6 wait for
  `IBP-classify` through F4-1 (k6, k7), which is the PM 1153 strain named above, accepted by the ruling.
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
- F4-1 (second, under B) adds its facets to `IBP-classify`'s trait and registry; neither adds a second registry
  (I12).

**The memo did not choose; the PM ruled B (PM 1162).** §8 OQ-3 keeps the question as the record.

### §7.5 E3 / E31 status (reported for PM 1162's re-evaluation, as of 2026-11-27)

| Edge | What it is (IBP) | State | Landing estimate |
|---|---|---|---|
| E3 | `IBP-sandbox → IBP-classify`, data flow F10 (IBP `:1396`) | `IBP-sandbox`'s node plan was approved by #532 (`6270e219`, 2026-10-02) with ten nested nodes, N1 – N9 with N2 split into N2a / N2b (`docs/plans/2026-09-ibp-sandbox.md:536`–`:545`). **Two have landed**: N2a `IBP-sandbox-flagset` (#544 `fd6955e8`, 2026-10-25) and N1 `IBP-sandbox-handler-gates` (#580 `27b50dfe`, 2026-11-01). N2b, N3 – N9 have not landed, and none of them has a per-PR plan-memo on origin/main (`git ls-tree --name-only origin/main docs/plans/` lists only the `ibp-sandbox`, `-input`, `-flagset` and `-handler-gates` memos; `git log origin/main -i --grep=sandbox` shows no later node) | **none** — no record in the ledger, the PORTFOLIO or the plan gives one |
| E31 | the `#11-document-base-url` program's **gate** → `IBP-classify`, data flow (the API base URL through one canonical path; USER DECIDED 2026-09-30, option (2′); IBP `:1422`) | The slot was opened 2026-09-30 (#526 `f1cf5d67`). The program has **no umbrella plan-memo** on origin/main (the same `ls-tree` shows none, with a control hit for the pattern: `2026-11-focus-fixup-change-on-blur-baseline.md`). Its ledger entry (`project_open-defer-slots.md:660`) carries Re-eval-date 2027-01-31 (PM 618) | **none**. The slot's own re-eval date falls after OQ-3's 2026-12-16 |

So neither edge has a landing estimate. Unless one is produced before 2026-12-16, PM 1162's condition is met on that
date, and the PM reopens OQ-3.

---

## §8. Open questions for the PM — OQ-1 – OQ-3 ruled (PM 1162); OQ-4 (§8.4) and OQ-5 (§8.5) superseded for the compat members by PM 1224; rev 1's options kept as the record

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

  | Facet | Concern | Where it lives today | Class | Slot |
  |---|---|---|---|---|
  | `create_element` / `ElementData` (the plugin `Attributes` alias is its parameter type) | creating an element and its intrinsic data | The spawn: `EcsDom::create_element_with_owner` (`crates/core/elidex-ecs/src/dom/mod.rs:411`) and `create_element_ns` (`:434`), tag-agnostic. The creation-time derivation of intrinsic components: `derive_created_element_components` (`crates/dom/elidex-custom-elements/src/created_element.rs:56`), the one projection both creation paths call (the parser, `crates/dom/elidex-html-parser/src/element_init.rs:109`; `createElement`, `crates/dom/elidex-dom-api/src/document.rs:219`). Its per-kind part is a hard-coded tag test: `iframe_data: (local_name == "iframe").then(…)` (`created_element.rs:71`) | The algorithm is canonical: one derivation, both paths, namespace-gated (`:64`). The **per-element-kind dispatch is a hard-coded branch, a Plugin-first defect** (narrow: one tag today) | §9.8 PF-1 |
  | `parse_behavior` / `ParseBehavior` (`Normal`, `Void`, `RawText`, `EscapableRawText`) | how a tag parses | The strict tier's tree builder dispatches on the tag name in each insertion mode, as HTML §13.2.6.4.7 *The "in body" insertion mode* does (for example the void arm `"area" \| "br" \| "embed" \| "img" \| "keygen" \| "wbr"`, `crates/dom/elidex-html-parser-strict/src/tree_builder/modes/in_body.rs:166`). The generic raw-text / RCDATA algorithms are at `tree_builder/text_only.rs:34`, `:43`, and the fragment case's tokenizer states (HTML §13.4 *Parsing HTML fragments*) at `tree_builder/mod.rs:285`–`:289`, HTML-namespace-gated (`:280`). The tolerant tier is html5ever (`crates/dom/elidex-html-parser/Cargo.toml`). The serializer's lists (HTML §13.3 *Serializing HTML fragments*) are `VOID_ELEMENTS` (`crates/dom/elidex-dom-api/src/element/markup.rs:263`) and `RAW_TEXT_ELEMENTS` (`:22`) | **Canonical mechanism elsewhere.** Tag-keyed parse behaviour is the parsing algorithm's own closed dispatch. HTML defines it per insertion mode and per token, not per element kind: `noscript` depends on the scripting flag, `textarea` drops a leading newline, `plaintext` never exits. An element the parser does not name is "any other start tag" whatever a plugin declares. One `ParseBehavior` value per handler cannot express the algorithm and may not change it. Not a Plugin-first defect | none. Incidental spec defects, not Plugin-first, are routed as §9.8 PF-3 |
  | `accessibility_role` / `AccessibilityRole` (seven roles) | an element's default role (HTML-AAM) | `tag_to_role` (`crates/dom/elidex-a11y/src/roles.rs:13`), a `match` on the tag string: 26 arms, 25 tag arms plus the default (`sed -n 14,42p` of the file, `grep -c '=>'` → 26). `determine_role` (`crates/dom/elidex-a11y/src/tree.rs:150`) has further tag tests: `img` / `alt` (`:163`), `a` without `href` (`:175`), and the context-dependent `header` / `footer` / `section` / `form` arms (`:181`–`:211`) | **Ad hoc hard-coded branch: a Plugin-first defect.** A per-element-kind fact held in a tag `match`, off the seam | §9.8 PF-2 |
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

### §8.6 What rev 5 carries from the two sibling memos, by row (the record)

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
| 7 | The order against `IBP-classify` is for F-4's umbrella and the PM | §7 (both orders), OQ-3 — routed to the PM, by instruction not chosen. **Ruled B (PM 1162)**: `IBP-classify` first (§7.3, k7) |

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
  restriction from the lookup (D-8) — LC-3 pins W-NS, on F4-1's site; (e) the one HTML integer parser: core mappings
  live in `elidex-plugin`, which has no elidex dependency (B3), so that memo's SQ-1 ("which crate below both")
  resolves to `elidex-plugin` (§1.8). LC-3 is the first core user of the signed integer rule, so it lands that rule
  there and re-points the copies of it (B21); (f) the deletion of the bake is unaffected by the form.
- **LC-5**: `ol[type]` as a core mapping on `ol`; `li[type]` / `ul[type]` as overlays in `elidex-dom-compat`;
  `dir[type]` needs nothing (I7: `ul`'s overlay is called for `dir` through the entry). The shared keyword table
  (`OL_TYPE_VALUES`) has the same answer as (e): one table in `elidex-plugin`, landed by LC-5 as its first core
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
memo's §9.4 (12) and (14) — and `:1955`, §9.6 (24)). **No IBP record and no line-box umbrella row is owed by this
memo** (rev 5; the seam memo's §9.2): rev 4.1's record of §4.6 "as a reading under PM 1174" and its pin record after
A164 are withdrawn with form B. **One line is added to this memo's approval record set** (the seam memo's §8.1, R1 U3;
OQ-S1's condition, PM 1236): re-point the two S-1 comments that name PF-5 through this plan — the doc comment of
`LEGACY_UA_CSS` (`legacy_ua.rs`) and the `<marquee>` line under "Phase 4 deferred items"
(`elidex-dom-compat/src/lib.rs`) — to PF-5's registered slot ID. No such line is owed for PF-7: its slot is registered
and S-dir's comment cites it directly. And `IBP-classify`'s lane record, or the input section of its plan when that is
written, points to
§9.4's eight input lines, which exist only in this memo (R2 Ax5 MIN-6).

### §9.4 IBP and the E26 program

- IBP, under Order B (ruled, PM 1162): `:1365`, `:1200` and `:174`–`:176` are **kept**. Order A's amendment of them
  (§7.2) is not taken. F15's Home (`:1186`) changes to the handlers' units at F4-1b's landing (§7.3).
  Nothing else in IBP changes. E12, Appendix G's population and `IBP-ua-display`'s
  obligations stand as ratified; how they apply to the compat members is the seam memo's (§4.6). F15's Home change is
  recorded in IBP's idiom by
  the PM's decision. IBP is not edited by this program.
- `IBP-classify` input lines (OQ-3 B; §7.3; R1 Ax3 IMP-4, Ax5 IMP-1 (a) — rev 1.1 had the first line only). The
  registry it connects must admit, or its plan says which it declines so that F4-1b can state the reshape:
  1. **D-3** — a global contribution beside the per-element entries, keyed by namespace (D-8).
  2. **D-5** — a status on every handler, a spec level per contribution derived from it (and from a deprecation
     record), and a check of each contribution where the registry is built.
  3. **D-6** — an equivalence table (*x → y*), readable by the UA-origin matcher.
  4. **D-7** — an install step that adds overlays and compat handlers to a built core registry, giving a second
     registry value; the core one is unchanged by it.
    5. **D-8** — the key (namespace, local name), with a namespace half that `elidex-plugin` can name (B30); and
     the lookup's two tree inputs (the host of the UA shadow tree the element is in; whether the element hosts
     one).
  6. **D-15** — the registry is a per-resolution resource, not entity state.
  7. **I18** — a kind's classification does not vary with the mode: the compat install adds no classification
     facet, and a classification query does not read what it added (§7.2's named risk; SQ-3).
  8. **I19** — its queries take no registry while the registry is per resolution; its plan says how a handler
     registered at run time is seen, or that it declares no classification.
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
- E26 / CV-details input lines: the UA shadow sheet is declared by `details`' handler (D-11); c5 stands as written
  (Order B, ruled); the §11 D7 check re-derived on this form (§1.6); the named risk of §1.5 item 3.
- F-17 `#11-disclosure-counter-styles`: its two homes (§1.6). No change to its text.

### §9.5 Slots this program touches without closing

- `#11-dir-attribute-ua-rule-in-core` (F-2 of the list-counter memo; **registered 2026-11-26, PM 1148**, owner
  Layout, Re-eval-date 2026-12-31; ledger `project_open-defer-slots.md:1963` at rev 1 – 4.1, `:1964` as read
  2026-12-02. Rev 1 said "not yet registered",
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
- `#11-html-element-type-tests-without-namespace` (L3; ledger `:1703`): Δ3's receiver if the census forbids the
  restriction in F4-1c. If F4-1c lands the restriction, the slot gets a record that the UA-default lookup is no
  longer one of its sites (§5.2; R1 Ax5 MIN-4).
- `#11-ua-sheet-flow-relative-box-properties` (F-9; registered 2026-11-26, PM 1148, ledger `:1965`) and
  `#11-form-control-ua-rendering-fidelity` (ledger `:801`): defects of the rule *text* (physical for flow-relative
  properties, form-control fidelity). F-4 moves text verbatim; each slot's repair is then an edit of a unit. The
  first slot's ledger text says "LC-5 adds `menu`'s and `dir`'s rules in the sheet's existing physical form"; under
  the accepted `dir` move that is `menu`'s only (§4.4), and the PM / pmo updates the line (R2 Ax5 MIN-3). The
  second gets one input line, the color-well hint of HTML §15.5.9, which is a hint on a control's inner box and
  has no unit in this form (D-4).
- `#11-form-control-state-at-every-cascade-entry` (L3; registered PM 1167, text widened by PM 1168; ledger
  `:1989`): the two gaps of B18 — no state writer at the `resolve_styles` and print entries, and none for a later
  change of `disabled`. F-4 cites it and changes neither; the census states its cells for a static DOM.
- `#11-ancestor-walk-depth-cap-default` (L3; PM 1144; ledger `:1960`): the class of the moved `dir=auto` walk's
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
- The three legacy-colour slots cited in `presentational.rs`: the parser stays in `elidex-dom-compat` with its
  pointers (§1.8).
- **Slots rev 5 cites, as the ledger reads on 2026-12-02** (this memo edits no ledger). `:1964`
  `#11-dir-attribute-ua-rule-in-core`: widened by PM 1357 to every HTML §15.3.5 UA rule absent from the core UA sheet,
  and by PM 1360's note the sole receiver of the four's §15.3.5 `isolate` (D-6 (a)). `:2040`
  `#11-html-iso-8859-8-bidi-override-compat` (PM 1357; compat): the ISO-8859-8 `bidi-override` rule, `*|*` included,
  which D-8 names as a third subject class. `:2039` `#11-html-obsolete-element-rendering-equivalences` (PM 1340 (2)):
  §9.8 PF-7. `:1988` `#11-a11y-default-role-on-handler` (registered under PM 1164): by PM 1353 it also holds the "in
  terms of semantics" half of HTML §16.3.3 for `dir` and the other pairs. `:1483`
  `#11-list-counter-baking-ua-rule-and-hints`: its row names `dir`'s core display rule and S-dir. `:2027`
  `#11-marquee-animated-rendering` (registered under PM 1285, after PM 1283 (2)).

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
   plan's first step is that check (§5.1, §5.3); the window table has the column (W0a).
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
    line no slot and its corrected ground to F4-3b. §5.3's F4-3b entry has each disposition. Rev 3 missed that the
    same items are listed in `legacy_dom.rs:6`–`:13` too, and that two of the six are not deferred work at all
    (R3 Ax3 MIN-3).
13. **Records for the PM / pmo to apply.** **Ruled (PM 1176)**: held until this revision's approval PR lands,
    then regenerated against it. The set, from this revision: PF-4 – PF-6 (§9.8; PF-7 is registered); the color-well input line on
    `#11-form-control-ua-rendering-fidelity`, the replacement trigger and the `bdo` input line on
    `#11-dir-attribute-ua-rule-in-core`, the F-9 slot's `dir` clause, and the one-word edit of the `revert`
    facet's note (§9.5); the pointers of §9.3 (rev 5: no pin record; PF-7 is registered already, so the set registers
    PF-4 – PF-6 and re-points S-1's two PF-5 comments). None of them
    describes E12b.

**New in rev 4.**

14. *(Superseded for the compat members by PM 1224: no compat pin exists, so no count is raised.)* **The own-deferral
    counts of the umbrella PRs under form B** (rev 4's §4.6). PM 1174 rules that a compat pin is its
    exposer's own deferral. With A156's counts that brings PR-1d, and PR-1c if it fires one, to at most 3, the cap
    IBP item 13 sets (decided by the user). Nothing passes the cap on the figures this memo can see, and the
    figures are the deriver's. Reported because the cap is a user decision, and because a later pin on PR-1d
    would have no room. **Accepted (PM 1211)**: at most 3, against item 13's cap.
15. **The gate of F4-3p-dir, F4-3p-ecs and F4-3p-dim.** PM 1167 item 3 lets F4-3a land ahead of `IBP-classify`
    if it touches neither the `HtmlElementHandler` connection nor the unit model. The three prerequisites meet
    that condition by what they edit (§5.1). The PM's lens for item 3 reads the same for them: rung 1, a defect
    observable today (the `dir=auto` walk is not HTML's algorithm; the nested `cellpadding` cell); Ideal over
    pragmatic, no reason to wait; Order B kept, since IBP's connection is untouched. The ruling named F4-3a only,
    so the PM confirms the gate, or holds them behind `IBP-classify`. **Confirmed on a condition (PM 1211)**:
    they may go before `IBP-classify` only if none touches `HtmlElementHandler`'s wiring or the per-element
    unit model, and one that needs to stays after it under Order B. Rev 4's "the three meet that condition"
    is withdrawn for two of them: §5.1's table says F4-3p-dim is ahead on this base's facts, and names the
    deciding question for F4-3p-dir and for F4-3p-ecs.
16. **One sentence for design doc 07 §7.6** (§4.3; R3 Ax5 MIN-4). "A deprecation record needs a `Legacy` status"
    narrows §7.7's usage-only criterion for `Deprecated`. PM 1163 P3 kept the `Deprecated` layer on the ground
    that dropping it "edits the ratified design SSoT, which needs the user"; this sentence edits the same SSoT's
    criterion. The PM rules it, or takes it to the user. F4-1d does not land before that. **Not ruled by the PM
    (PM 1211)**: 07 is an SSoT that CLAUDE.md's core / compat / deprecated principle names, so **the user
    decides**. The PM has the text of §7.6 and of the §7.7 lines the sentence narrows, before and after, to put
    to the user. **F4-1d waits for that ruling. Nothing else in this memo waits for it.**
17. *(Superseded for the compat members by PM 1224.)* **OQ-4** (§8.4): what F4-2 takes as "IBP's derivation" when
    `IBP-ua-display`'s plan-memo does not exist yet.
    **Ruled (PM 1211): (b)** — F4-2a and F4-2b (§5.1).
18. **PF-7** (§9.8): a receiver for HTML §16.3.3's four equivalences other than `dir`'s, which are in no
    program's population. The alternative, that LC-3 declares all five when it creates the table, is named
    there; this memo does not redesign LC-3. **Accepted as proposed (PM 1211)**: LC-3 stays the sole creator of
    the equivalence table. Rev 4.1: "PF-7 is registered with rev 4's record set when the approval PR lands (PM 1176),
    not
    now" — **superseded by PM 1340 (2)**: registered 2026-12-01 (ledger `:2039`).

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
    cell and differ in what the PM / pmo attaches to the record. **For the PM**; this memo drafts neither.
25. **What rev 5 does not fold.** PM 1224 item 3 gives rev 5 three things: the seam's removal, which this revision
    does; "the 6 independent IMPs + MINs" of round 4; and then a full round 5. With them PM 1225 (F4-3b's
    `DROP_PROPERTIES` rustdoc cites `#11-css-text-size-adjust-unsupported` and Compatibility Standard's alias
    sentence, and must not call the drop spec-correct) and PM 1226 (the user approved option A for §9.6 (16); F4-1d is
    unblocked on that point). None of the three is a sibling plan's requirement, and this revision's brief was those.
    They are owed before round 5, and the sentences they change (§5.1's F4-1d gate, k16, §5.3's F4-1d and F4-3b
    bullets, §9.6 (16), §10) still read as rev 4.1 wrote them.
26. **Pre-existing ledger line numbers.** The ledger has grown since rev 4.1, and the `:line` of a slot this memo
    cited before rev 5 may be off (`#11-dir-attribute-ua-rule-in-core` was `:1963` and is `:1964`). Rev 5 re-reads
    only the rows it adds or changes (§9.5); the others are re-read with the record set at approval (PM 1176).

### §9.7 Scout questions (facts the slices' plans need; not blocking this memo)

- **SQ-1**: which SVG / MathML elements does elidex create whose local name an HTML rule names, and what does each
  compute today? And what does `dir` compute on an SVG and a MathML element in each mode? (c15, c15s, c15m, c15ma;
  F4-0 measures.)
- **SQ-2** — *answered in rev 1.1 by §8 OQ-1's table (PM 1162 replaces it there)*: where do the parser's void /
  raw-text element tables and the accessibility role table live, and how many tag-keyed branches does each have?
- **SQ-3**: does `IBP-classify`'s Appendix B site list include any reader that would need the *compat* registry?
  (§7.2's named risk. Under B it is an input line to `IBP-classify`'s plan, §9.4, and F4-1 re-asks it at its base.)
- **SQ-4**: what does `elidex-navigation` use from `elidex-dom-compat` (`crates/shell/elidex-navigation/Cargo.toml`
  lists it)? (F4-2a.)
- **SQ-5** — *answered in rev 3* (B19): there is no directionality algorithm outside the hint generator, and the
  selector matcher has no `:dir()` arm. `elidex-ecs` hosts tree algorithms over its own components, and
  `elidex-form-core` read-only derivations over the tree and form-control state; step 1 of *auto directionality*
  reads a control's value, so the home is `elidex-form-core` (§1.1). F4-3p-dir's plan re-greps at its base.
- **SQ-6**: does elidex select a `source` for an `img` in a `picture` (HTML §4.8.3's dimension attribute source)?
  If not, the fact's query returns the `img` itself, which is the spec's initial value. (F4-3p-ecs.)
- **SQ-7**: what size does layout give a `canvas` that has `width` / `height` attributes, no author size and no
  drawn context, in `BrowserCore`? (c11u, k9; F4-0 measures it.)
- **SQ-8**: do `IBP-classify`'s planned queries need a handler registered at run time to be visible (I19)? (An
  input line to its plan, §9.4.)

### §9.8 Findings for the PM — slots this program found (PF-1, PF-2 and PF-7 registered; PF-4 – PF-6 proposed)

PF-1 and PF-2 are the Plugin-first defects in the homes of the facets F4-1a deletes (PM 1162, OQ-1); the PM
**registered both** (PM 1164). PF-7 is registered since 2026-12-01 (PM 1340 (2)). PF-4 – PF-6 are proposed slot texts
for the PM to register; nothing here is applied
by this PR, and the records are held until its approval (PM 1176). Each is a defect independent of F-4.

- **PF-1** — **registered (PM 1164)**: `#11-created-element-components-on-handler`, owner L3, **Re-eval-date**:
  2026-12-31 (ledger `project_open-defer-slots.md:1986`). *Defect*: which intrinsic components an element kind
  gets at creation (DOM §4.9 Interface Element's *create an element*; for elidex, `IframeData` for HTML `iframe`, HTML §4.8.5) is decided by
  a hard-coded tag test inside the canonical derivation, not on `HtmlElementHandler`. *Where*:
  `derive_created_element_components` (`crates/dom/elidex-custom-elements/src/created_element.rs:56`, the branch
  at `:71`), called by the parser (`crates/dom/elidex-html-parser/src/element_init.rs:109`) and `createElement`
  (`crates/dom/elidex-dom-api/src/document.rs:219`). The derivation itself stays one site (One issue, one way);
  only its per-kind dispatch moves to the seam.
- **PF-2** — **registered (PM 1164)**: `#11-a11y-default-role-on-handler`, owner L3 (`docs/architecture/dom.md`
  covers `elidex-a11y`, and L3 is the DOM lane), **Re-eval-date**: 2026-12-31 (ledger `:1987`). *Defect*: an HTML
  element's default role (HTML-AAM) is a hard-coded `match` on the tag string, with further tag tests in the tree
  builder; these are per-element-kind facts off the seam. It is also tag-string-only: the lookup takes `tag:
  &str`, so the role tree's namespace handling is the slot's to check. *Where*: `tag_to_role`
  (`crates/dom/elidex-a11y/src/roles.rs:13`) and `determine_role` (`crates/dom/elidex-a11y/src/tree.rs:150`; tag
  tests at `:163`, `:175`, `:181`–`:211`). The deleted `AccessibilityRole` (seven roles) was not a candidate home:
  AccessKit's `Role` is what the tree emits.
- **PF-3** — no new slot (the parser concern is canonical, §8 OQ-1; PM 1164). Reading the serializer's lists for
  the table showed spec defects against HTML §13.3, which are **already slotted**:
  `#11-html-fragment-serializer-conformance` (owner L3; ledger `project_open-defer-slots.md:1294`; its items (a)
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
  functions beside the dimension form in `elidex-plugin` — the plain form with the non-negative integer rule,
  the form using dimension rules with the dimension-value parser (§1.8) — and the four mappings as core hint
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
  they have this receiver. Its animation is not this slot's: `#11-marquee-animated-rendering` (ledger `:2027`). Each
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
- **PF-7** — **registered**: `#11-html-obsolete-element-rendering-equivalences` (ledger
  `project_open-defer-slots.md:2039`, read 2026-12-02: "open (registered 2026-12-01, PM 1340; Owner Layout;
  Re-eval-date 2026-12-31)"; first receiver PF-7). Rev 4; R3 Ax5 IMP-5; **rewritten in rev 5** (the S-dir memo's RD-5,
  §4.6.2). *Defect*: HTML §16.3.3 requires that user agents treat `listing`, `plaintext` and `xmp` elements as `pre`
  elements, and `acronym` elements as `abbr` elements, "in terms of semantics and for purposes of rendering". Each is
  a "must" outside §15, so by D-6 it holds in every engine mode. elidex declares none of the four. **Its base, as rev
  5 has it**: from S-dir each of `listing`, `plaintext` and `xmp` has a core `display: block` in every engine mode and
  every tree (rev 4.1 had "after F4-2b … a `display: block` of its own under the compat registry only"); what the
  three lack of `pre`'s UA defaults is `white-space: pre`, the monospace family and the margins (`ua.rs:66`, `:73`,
  `:82`). `abbr` has no rule at this base, so `acronym`'s equivalence decides nothing yet. *Why no program has it*:
  the list-counter program decides `dir → ul` only (its D-6 and F-12; `dir`'s rules beyond `display` are that
  program's slot, ledger `:1483`, and not this one's, whatever the catch-all of `:2039` reads); `IBP-ua-display`'s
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
  `#11-dir-attribute-ua-rule-in-core` (ledger `:1964`; PM 1360); and the semantics half of §16.3.3, a facet of
  `#11-a11y-default-role-on-handler` (ledger `:1988`; PM 1353). *Why deferred*: the table does not exist before LC-3,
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
  facet keeps `revert`'s origin rollback. The ledger entry (`:719`) already records it; its note says "F4-3", and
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

- The 0-hit grep of §6.3 holds, with its control shown in the last slice.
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
  T-CLS and T-REJ are tests (T-ORD4 and T-EQ land with the first equivalence, in LC-3).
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
- `git grep -n -E 'EngineMode|StyleCompatPolicy' -- crates/css/elidex-style` → 0 lines (control: the same pattern
  over `crates/shell/elidex-shell/src/lib.rs` → non-zero).
- No comment or rustdoc states #408's criterion with an exception other than the §16.3.3 core set's rows, which are
  stated once, at the set's declaration; the criterion is stated once, at the layer
  function.
- §4.3's and §4.4's records exist in this memo, and §4.6 points to the seam memo; their ledger pointers are the PM's /
  pmo's to apply, after this memo's approval (PM 1176), and no pin record is among them. OQ-1 – OQ-3's outcomes (rev
  1.1, PM 1162), P1 – P6's (rev 2, PM 1163), those of PM 1164 (A), PM 1167 and PM 1168 Q2 – Q5 (rev 3), those of PM
  1174 and PM 1195 (A5) (rev 4) and those of PM 1211 (rev 4.1) are folded, as superseded for the compat members by PM
  1224 (rev 5); the two sibling memos' rows are carried (§8.6); and the user's ruling on design doc 07 §7.6's sentence
  precedes F4-1d. §9.8's proposed slot texts (PF-4 – PF-6), §9.5's proposals and §9.9's re-pointings are the PM's /
  pmo's to apply; PF-7 is registered.
- The legacy sheet's rules are units of compat handlers — eight subjects, the five members S-1 landed among them (c5,
  c23) — moved once, by F4-2a, and no compat unit declares `display` for `dir`, `listing`, `plaintext` or `xmp` (I31).
  **No F-4 slice was ordered ahead of an IBP sub-PR or an umbrella PR** (IBP §0.6 item 12), and none recorded or
  flipped a pin: no pin exists on a member's document-tree cell or on a cell of the four (the seam memo's §4.4; the
  S-dir memo's §4.5).
- `dir`, `listing`, `plaintext` and `xmp` compute `display: block` in every engine mode and every tree at every base
  from S-dir's landing through this program's last slice (c25; I30), from one stated source at each.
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
