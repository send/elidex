# Citation hygiene — umbrella plan

**Status**: umbrella. Governs the slices below; each slice carries its own plan-memo and its own `/elidex-plan-review`.
**Owner lane**: L3 (DOM/form) — but slices A–C are engine-wide tooling and are *not* L3-specific. **B1, A-ii, B2 and B3 are the CI/tools lane's** (A-ii lands after B1 and before B3 in that lane's order), and so is the prototype branch they take input from (architect ruling `handoff/architect/rulings/2026-12-12-cite-check-inside-citation-hygiene-umbrella.md`, r2, user-approved as PM 1777; "the ruling" below). **C's owner is not assigned** (the PM assigns it); c-2 is the review-dedup program's.

## Why this program exists

Two carves, both forced by the same rule, both discovered by a gate rather than at authoring time.

1. **PR-A0** (`domform-submittable-category`) bundled a WHATWG-HTML constraint-validation citation sweep with a general-purpose detector (`webref cite-audit`), a shared spec-label refactor, and a behaviour change to `preflight.py` — the hard gate every plan review runs. `/code-review max` returned 15 confirmed findings and `/elidex-review` 0 CRIT / 26 IMP / 20 MIN; the decisive one was the shape, not any single defect. Tooling is 41% of that diff, the sweep 14%, and the dependency runs one way only.
2. **The carve** (`webref-cite-audit-tool`) then produced a plan-memo whose own §9 concedes the edge-dense trigger fires on both counts and that the base case does not apply — and proceeded as a single PR anyway. `/elidex-plan-review` returned 0 CRIT / 22 IMP / 19 MIN.

CLAUDE.md § "Design discipline": *"Edge-dense work = multi-PR program + 実装前 plan-review 必須 … (judgment でなく rule)"*. Its **base case** — *"承認済 umbrella 配下で plan-review を通った narrowly-scoped per-PR slice は terminal 単位"* — is what terminates the recursion. What was missing at recurrence 2 was not more slicing; it was this document.

**This umbrella is the approval boundary.** A slice below that passes `/elidex-plan-review` is a terminal unit and is not re-split for touching the same subsystem.

## Slices — the ordering is forced, not preferred

| # | Slice | Branch | Scope | Why it must precede the next |
|---|---|---|---|---|
| A-i | The shared spec-label map | `webref-cite-audit-tool` (landed, #501) | **Generic tree, plus one comment in the adapter.** Create `.claude/tools/_webref/spec_labels.py` **pinned-map-only**; point `coverage_map` and `cli` at it; the `DESIGN.md` bullet; author the generic-tree `test_spec_labels.py`; rewrite every consumer list and rationale naming an elidex file path (by role) or a Slice-B artifact, and author the copy-count claim at the five sites that carry it. ⚠ **The K2 enforcement is NOT in this row — it is slice A-i-wire below** (#501 design re-gate 5). It was added here at review round 68, *after* A-i's plan-review, and carried the wire (**a figure that was quoted here as "1089 lines" and is retired** — it conflated the scanner with its controls, and A-i-wire's memo §0 derives both halves with a command instead), its `REQUIRED_WIRES` registration and edits to `ci.yml` and `CLAUDE.md`; CLAUDE.md makes plan-review a rule for work of that shape, and the base-case clause that lets an approved slice be one PR does not reach an instrument added after the approval. A-i-wire carries it with its own plan-review. ⚠ **Amended at landing per A-i §13 item 2 (the four scope-grant clauses), measured against the `origin/main` base** — this row used to say *touches no adapter file* (A-i §4.1 rewrites one three-line comment in `preflight.py`, nothing else), *delete the 8 inert parse aliases* (`origin/main` has none; A-i **omits** them), *move the 8 label-map tests* (`git grep -lI '_SPEC_LABEL_MAP\|COMMON_SHORTNAMES' origin/main -- '*test*'` → empty; A-i **authors** them) and *correct the copy-count claim at five sites* (`origin/main` carries none under `.claude/`; all five are **authored**). §9 barred A-i from amending its own approval boundary mid-review; the amendment narrows and relabels, it grants nothing (Codex R10). ⚠ **`preflight.py`'s copy migrates in A-ii, not here** (revised 2026-08-01 after A-i round 2). Two drafts tried to land it in A-i and both regressed the gate, in opposite directions — measured against `origin/main` with the tools tree absent: a **guarded** import takes default mode `exit 1 → exit 0` (fail-open), and a **hard** import takes `--no-verify` `exit 0 → traceback`. Preserving both requires a capability check at the verification stage suppressed by `--no-verify`, which *is* A-ii's act-site 1. **The gate's copy is not separable from the gate's failure semantics**, so it goes with them. A-i therefore collapses two of the three copies and A-ii the third; K1 completes across the pair. | A-ii's whole subject is the failure mode this import *creates*. If A-ii landed first there would be nothing to fail closed; if B landed the import, `main` would carry a fail-open plan-review gate for the duration of B. |
| A-i-wire | The K2 trip-wire | `webref-generic-core-trip-wire`, stacked on A-i | **The slice memo is the one list, and this row does not restate it**: `docs/plans/2026-09-citation-hygiene-Ai-wire-k2-trip-wire.md` §4 = the artifacts, §8 = the defer slots and the declared blind spots; §11.1 of its companion `docs/plans/2026-09-citation-hygiene-Ai-wire-k2-trip-wire-review-rounds.md` (the memo's §10–§11, split out by PR #527's CR2 round) = the environment inputs, sorted by the direction they fail. ⚠ **These pointers (§4 and §8 of `2026-09-citation-hygiene-Ai-wire-k2-trip-wire.md`, §11.1 of `2026-09-citation-hygiene-Ai-wire-k2-trip-wire-review-rounds.md`) describe the wire as of #519.** For the file set, `_fgit` and the D6 criterion after slice A-i-wire-fgit, see `2026-09-citation-hygiene-k2-fgit-hermetic-reviews.md` §8.1 for the file set, and `2026-09-citation-hygiene-k2-fgit-hermetic.md` §3 for the fixture-build window (which replaces `_fgit`), and §0.1 for the criterion. A-i-wire's defer slots stay in the parent's §8. ⚠ This row used to copy both — the file list, a slot verdict and a blind-spot count — and was stale on all three once the memo moved on (Codex PR519 R8). **Carved out of A-i at #501 design re-gate 5** — see that row. ⚠ Its plan-review owned two decisions A-i could not make, and **both are answered in that memo**: (a) how a required, ungated wire records what it cannot see — §8; (b) the contention with open PR #510 — **§6**, which states the answer, its ground, its standing with respect to #510 and what it leaves open. | K2's closed part is unenforced until it lands: A-i discharges K2 by diff review, which is finite but not a gate. Stacked rather than deferred for that reason. |
| A-i-wire-fgit | K2 fixture git built from nothing | `k2-wire-fgit-hermetic`, stacked on A-i (#501, which already contains #519) | **The slice memo is the one list, and this row does not restate it**: `docs/plans/2026-09-citation-hygiene-k2-fgit-hermetic.md` (§0.2: why this is one slice; §0.3: the threat model; §3: the window built from nothing; §5.1: what the window does not close (class (c), out of scope), §5.2: the other residuals, both now in `…-k2-fgit-hermetic-residuals.md`; §9: the commits, now in `…-k2-fgit-hermetic-landing.md` with §11). Its corpus, the evidence and the mutation records, is in `…-k2-fgit-hermetic-corpus.md`; its provenance in `…-k2-fgit-hermetic-provenance.md`; its review record in `…-k2-fgit-hermetic-reviews.md`, and PR #527's in `…-k2-fgit-hermetic-pr527.md` (through plan-review round 14) and `…-k2-fgit-hermetic-pr527-r15.md` (from round 15, closed by the §13 rollover); its census (§4's second half: P-g's population, the boundary, the working files) in `…-k2-fgit-hermetic-census.md`; its implementation record from PR #527's review round 3 on in `…-k2-fgit-hermetic-impl.md` (§R, closed by the §13 rollover) and, after it closed, in `…-k2-fgit-hermetic-impl-cr.md` (§S, whose §S.1 backfills the code review's first-half results; the slice memo's §13 names where entries go). The plan of PR #527's CR round and its ledger are `…-k2-fgit-hermetic-cr-plan.md` and `…-k2-fgit-hermetic-cr-sweep.md` (approved by plan-review R1–R3 and a focused re-check; the sweep file's §E holds the instruments the slices run). The plan of PR #527's CR2 round is `…-k2-fgit-hermetic-cr2-plan.md` with its companion `…-k2-fgit-hermetic-cr2-plan-exitpath.md`, its sweep and instruments `…-k2-fgit-hermetic-cr2-sweep.md` with the instrument companions `…-k2-fgit-hermetic-cr2-instruments-probes.md`, `…-k2-fgit-hermetic-cr2-instruments-texts-r2-r3.md` and `…-k2-fgit-hermetic-cr2-instruments-texts-r4-r5.md` (accepted by plan-review R1–R4 and the driver's diff read; the sweep file's §E holds the instruments its claims cite, its index naming the file of each), with its plan delta for Codex R29 and the TERMINAL fix, `…-k2-fgit-hermetic-cr2-plan-liveness.md` (accepted by plan-review R1, R2 and the r3 fix pass; the authority for the plan lines its §5 changes), and its successor for slice R29-E, `…-k2-fgit-hermetic-cr2-plan-liveness-2.md` (accepted by plan-review rounds 1 and 2 and the r3 fix pass; the authority for the lines its §5 changes), and the final-head narrowing of PR #527's step 1, `…-k2-fgit-hermetic-cr2-plan-finalhead.md` (accepted by plan-review; the authority for the lines its §5 changes), with its companion `…-k2-fgit-hermetic-cr2-plan-finalhead-runbook.md` (its §6, moved out) and its checker `…-k2-fgit-hermetic-cr2-plan-finalhead-check.sh`, and the implementation record continues, after `…-impl-cr.md` closed, in `…-k2-fgit-hermetic-impl-cr2.md` (§T) and, after that closed, in `…-k2-fgit-hermetic-impl-cr2-d.md` (§T, from §T.6). It answers #501's open Codex P2 on `_fgit` through a rebuild the user decided on 2026-09-27 (option (a)). ⚠ This row was added under that memo's plan-review round 2, where the amendment to a ratified surface is reviewed | #501 cannot merge while its Codex P2 on `_fgit` is open, and that P2 is in a wire this program owns. |
| A-ii | The gate's copy **and** its failure semantics | new, cut from `main`. **Depends on**: A-i (landed, #501). **Entry**: its per-PR plan, re-derived against `main` at its turn (after B1 in the CI/tools order), passes `/elidex-plan-review` | **Owns how the gate fails and how it reaches the shared library**: the fail-closed capability verdict, both act-sites, the three remedy strings, the no-spec-surface declaration and `SKILL.md`'s contract of record; `preflight.SPEC_LABEL_REVERSE` deleted, with the two gate-output strings that name it, and the gate connected to the one shared answer **as the A-ii / B1 contract below states** — B1's entry point with the catalog declined when B1 has landed, never the pinned map beside it; `verify_citation` collapsed onto the in-process resolver, `WEBREF` and the subprocess deleted; the gate's reading of a memo's blocks moved onto the reader `main` already has (`.claude/tools/plan_memo_blocks.py`, #510) — A-ii adds no fence module of its own. Its landing lists the rows that gain a verdict (the contract). The draft it is re-derived from is in the memo table below | Every lane runs this gate. It must be correct before anything downstream relies on its verdict. |
| A-iii | The suite scheduler | landed (#545), without A-ii ("Slice B re-sliced" below) | `scripts/python-suites.sh` (A-iii §4.2's Location paragraph; this row said `.claude/tools/`); `[tasks.tools-test]` in `[tasks.ci].depends`; an **ungated** `tools` job in `ci.yml`; the interpreter floor | Nothing downstream is guarded until the suites actually run. `.claude/**` is in **neither** `ci.yml` path filter today, so a tooling-only PR triggers zero *validation* jobs (`Detect changes` and, since #496, `trip-wires` run) — verified. Landing it means B and C are enforced from their first commit. |
| B1 | The resolver: one answer to *which document does this written label name* | new, cut from `main`. **Depends on**: A-i (landed, #501). **Entry**: its per-PR plan, authored against `main` at its turn, passes `/elidex-plan-review` | **Owns what both the detector and the gate read**: the only entry point from a label as written to **one fixed document, or "unresolved" with the reason** — the pinned map, the catalog fall-through behind it (its population derived from the data layer at run time, never a literal) and the boundary between the two (A-i's S7); the rule for a spelling that names no level (reported as level-less, never resolved — "Constraints" below); the offline contract of the fall-through; the one section-number grammar, exported from `section_sort.py` (question 2 below); the removal of the level choice `main`'s data layer makes today ("What is retired" below); and what PM 777, PM 807 and A-i handed to the old Slice B about the table and its data access ("Where each item went" below). **It does not touch the gate**: the gate keeps the copy it has until A-ii connects it to B1's entry point, and a row that verifies or fails today keeps that verdict from B1's landing until B3 ("Coupled invariants" below). The `webref` commands whose answer to a level-less spelling changes at B1's landing are listed in its plan | B2's detector and B3's gate ask the same question. A detector or a gate planned before the answer is fixed carries its own answer, and that is the third resolver the ruling refuses. |
| B2 | The detector: finding citations and checking each one | new, cut after B1 lands; no order with B3. **Depends on**: B1. **Entry**: its own per-PR plan and `/elidex-plan-review` | **Owns the one detector subcommand — an adapter command** (`DESIGN.md`: repository citation scanning is the elidex adapter's; elidex words, paths and populations stay on that side, and what it reads from the generic core carries none): where a citation starts and ends in text (comment gating, word boundaries, the forms without a `§`), which label it hands B1 whole, the per-citation check (number ↔ title, AO name → section, step existence), every reported class and its residue (unattributed, unknown label, level-less, unread file, unverified), one result object that both output formats and the exit status read and that carries its results per check kind, and **the measurement of its precision and reach, per population** — one of the populations is the one C retires requirements for, the citation-drift sweep's. Sweep totals and the per-citation check of a diff or a memo are two reports over one extraction, not two detectors | C retires a discovery method on a supersession claim, admissible only once B2 has **measured** the detector. D re-derives a sweep against B2's output. c-2 hands a lookup to B2's tool. |
| B3 | Connection to the existing gates | new, cut after B1 lands; no order with B2. **Depends on**: B1 **and A-ii** (unlanded — see "Slice B re-sliced" below). **Entry**: its own per-PR plan and `/elidex-plan-review` | **Owns the gate side**: the part that changes verdicts, on the one path A-ii leaves: `preflight.py` takes B1's whole answer, catalog fall-through included, and B1's section grammar (no second label table, no second section grammar in the gate); which rows fail the gate and which only warn once more labels resolve, the catalog-unavailable verdict pinned through that path, and the plan-review `SKILL.md` contract text for those verdicts | Every lane runs the gate. Until B3 turns B1's catalog answers on there, a §3 row that names a CSS module is verified by nothing (`#11-preflight-css-module-labels`). |
| C | Policy retirement: the sweep's initial-search requirements | new. **Depends on**: B2's measurement. **Entry**: its own per-PR plan and `/elidex-plan-review` | `.claude/skills/elidex-review/axes.md` Axis 4, the `[plan]` citation-drift-sweep line's requirements (2) and (4) and nothing else on that axis; in `CLAUDE.md` § "Spec citation", only wording about the sweep's search, if C's plan finds any (the per-citation lookup duty there is c-2's subject); `DESIGN.md` | Retiring the alternative method while the replacement's reach is unproven converts a visible gap into an invisible one. Blocked on B2's measurement of precision and reach over the sweep's population; C's plan fixes its pass line **before** it reads the figure. |
| c-2 | Per-citation lookup moves from the Axis 4 agent to the tool | the review-dedup program's unit; this row fixes only its condition and its border with C (question 3 below). **Depends on**: B2 landed, **not** on C | `axes.md` Axis 4's "Verification tool" section and the per-citation lines of its "Detect" list. A check moves only when a comparison against past Axis 4 findings shows the tool misses none of them; a check with no demonstrated replacement stays with the agent | It may land before C: its evidence is per check, C's is per population. Where it would also cut the sweep's search duty, that part waits on C's condition. |
| D | Constraint-validation sweep | `domform-submittable-category` (rebase) | The existing `crates/**` comment repairs, **re-derived** on B2's detector; the 8 newly-authored wrong citations found by `/elidex-review` | PR-A's blast-radius map is expressed in line anchors and grep counts that D moves. |
| E | `is_submittable` category repair | `domform-submittable-category` → PR-A | Per `docs/plans/2026-07-form-submittable-category-repair.md`, **re-derived** — 17 of its anchors/counts are already falsified by PR-A0's own edits | Slice 1 regresses `<button type=submit>:valid` without it. |
| F | Slice 1 keystone | `domform-slice1` | Delete the `ElementState` form-bit cache | — |

⚠ **Two of those source branches — named across three rows — are not pushed, so the plan depends on
artifacts only the authoring machine holds.** Measured: `git ls-remote origin domform-submittable-category` and
`git ls-remote origin domform-slice1` each print **0 refs**, and neither branch ever had a PR
(`gh pr list --state all --head <branch>` → `[]`), so neither has a `refs/pull/<n>/head` to fall back on
either — this is A-i §14's rule applied to a branch instead of a SHA. ⚠ **An earlier revision of this note exempted Slice E** — "it derives from the tracked memo
`docs/plans/2026-07-form-submittable-category-repair.md`" — and granted that exemption without measuring it,
in a paragraph whose other four figures are commands. Measured: `git ls-files` and
`git ls-tree -r origin/main` both return **0** for that path, and
`git for-each-ref --contains $(git log -1 --format=%H -- …)` names only `domform-submittable-category`. The
memo is tracked *on the unpushed branch*, so E carries exactly the gap it was exempted from. **All three
rows depend on unpushed artifacts**, and the same gap makes the first command under "Derivation" below
unrunnable off this machine. Landing D, E or F therefore carries a prerequisite: push the branch (or
re-derive its content from `main`) **before** the slice's plan-review, not at implementation time. The
remedy is one `git push` per branch and it is deliberately *not* taken here — pushing another lane's branch
is that lane's call, not this PR's.

Slices A–C are engine-wide tooling; D–F are the L3 form program. The join is real but one-directional: D's exit criterion is a command that B2 must make trustworthy.

### ⚠ Slice A re-sliced into A-i / A-ii / A-iii (2026-08-01, user-approved)

**Why**: nine `/elidex-plan-review` rounds on a single Slice-A memo, and round 9 was **worse than round 8**
(3 CRIT / 33 IMP vs 0 CRIT / 30 IMP). Four consecutive rounds produced the same root at ascending levels —
executable-described-in-prose (R6), the fix inverting the predicate (R7), the harness not covering its own
claims (R8), the discharge written in the memo but not executed in the artifact (R9). A loop whose severity
rises is not approaching real-gap exhaustion; per `feedback_defer-accumulation-signals-mis-drawn-slice` the
boundary is the defect.

**Where the seam actually is**: round 9's findings separate by axis almost perfectly — every Axis 1
(layering) finding lives in the map extraction, and every Axis 2 finding, including both CRITs, lives in the
gate's failure semantics. Those two had been sharing one memo because one *enables* the other, which is an
ordering relation, not a cohesion one. The earlier candidate seam (J1-J3 vs J4/J5) was tested and rejected
for the wrong reason — it measured where findings landed rather than whether the slices separate.

**What does not change**: the ordering is still forced (A-i → A-ii → A-iii), the umbrella is still the
approval boundary, and each of the three is a terminal unit once it passes its own plan-review.

### ⚠ Slice B re-sliced into B1 / B2 / B3 (PM 807, 2026-11-18; confirmed by the ruling, 2026-12-12)

**Why**: PM 807 cut the single Slice B three ways after two full plan-review rounds on it each returned
about twenty IMP and the fix round between them opened two new holes. The ruling confirmed the cut when a
second detector appeared, and fixed what each part owns. The single Slice B was *detector correctness* —
repairs to a `cite-audit` subcommand. That
subcommand never landed (`git ls-tree --name-only origin/main .claude/tools/_webref/commands/ | grep -c cite`
→ **0** at `30ef1bfa`; control: the same command with `heading.py` → 1), and a second detector was written
outside this umbrella: `webref cite-check`, branch `tools-webref-cite-check` at `60cf1997`, unpushed. Each
candidate answers *which document does this label name* for itself, and the plan-review gate answers it a
third time (`preflight.py`'s `SPEC_LABEL_REVERSE` and the case-insensitive scan beside it). Slice B's subject is
therefore no longer one tool's defects. It is the three things that must each exist once.

**Where the seam is**: one resolver (B1), one detector (B2), one binding of the existing gates to that
resolver (B3). The dependencies are **B1 → {B2, B3}** and nothing else inside B: B2 and B3 are not
serialised, and which of them is planned first is B1's plan's call. What makes that possible is the rule in
B1's row — anything both the detector and the gate read is B1's — so neither of the two has to land for the
other to be written.

**B3 also waits on A-ii, and A-ii has not landed.** Measured at `30ef1bfa`:
`git grep -c SPEC_LABEL_REVERSE origin/main -- .claude/skills/elidex-plan-review/preflight.py` → 7 and
`git grep -c 'subprocess.run' origin/main -- .claude/skills/elidex-plan-review/preflight.py` → 1, i.e. the
gate still holds its own copy and still reaches the library through a subprocess. A-iii landed without it
(#545), so the order *A-ii → A-iii* of the 2026-08-01 re-slice did not hold. A-ii's row above is written to the
contract that follows. B1 and B2 do not wait on A-ii (question 1 below).

**The contract between A-ii and B1: whichever lands later adapts.** There is no edge between the two, so
the text must hold in either order, and in either order the way the gate resolves a label changes once
before B3, not twice. **In either order, no row that verifies or fails today changes verdict at A-ii.** What
does change there: a row whose label the gate's own copy lacks and the pinned map knows goes from the
unmapped-label warning to verified. The map is not narrowed to the gate's old keys to prevent that; A-ii's
landing lists those rows, per memo, for the PM. The list is derived at that landing by a method and is not
held to a count: over every tracked `docs/plans/*.md`, the coverage-map rows the gate parses for which
`preflight.shortname_from_label` returns `None` and `spec_labels.shortname_for` answers, each then checked
with `webref heading --exact`. Run at `610c1eb6`, the method gives 4 rows in 4 memos (labels `WebIDL`, `XHR`,
`Fetch`), and all 4 verify.

- **B1 first — the order the CI/tools lane has** (B1 → A-ii → B3). A-ii connects the gate to **B1's entry
  point**, not to the pinned map behind it, and declines the fall-through to the catalog (A-ii's own
  fail-closed verdict for a library it cannot read is a different subject and stays A-ii's). Reading the
  map directly would be the second reader path the "One resolver" constraint refuses. B3 then holds only
  what changes the verdict of a row that verifies or fails today, or gives one to a row only the catalog
  knows: which rows fail and which warn, the verdict when the catalog is unavailable, the section grammar,
  and the `SKILL.md` contract text for them.
- **A-ii first**: A-ii connects the gate to the pinned map (`spec_labels.py`), the only shared answer there
  is at that point, and B3 moves that one path onto B1's entry point together with the verdict changes.
  In this order a row B1 adds to `SPECS` gives a verdict to the gate rows with its label at B1's landing,
  so B1 lists them.

How B1's entry point lets a caller decline the fall-through is B1's plan's to state, because A-ii's plan is
written against it; so are the reasons a caller must be able to tell apart, "catalog not consulted"
(declined, or unreadable) among them. The option to decline exists for A-ii's interval: **B3 removes it**
unless B3's plan names a reader that still needs it.

**Coupled invariants.** Six rules meet in B1, A-ii, B2 and B3. Each is stated once, at the site named;
the second table is where two of them constrain the same edit.

| | Invariant | Stated at |
|---|---|---|
| I1 | One resolver, one detector | "Constraints" |
| I2 | A level-less spelling is reported, never resolved | "Constraints" |
| I3 | The catalog fall-through has an offline contract | "Constraints" (the network bullet) |
| I4 | One section-number grammar | question 2 below |
| I5 | A gate row that verifies or fails today keeps that verdict until B3 | the contract above |
| I6 | Precision and reach are measured per population | B2's row |

| Pair | What it requires | Whose |
|---|---|---|
| I1 × I2 | A level chosen anywhere outside the resolver is a second resolver — the data layer's index ("What is retired") | B1 |
| I1 × I3 | "Catalog unreadable" is an answer of the one entry point, not a path beside it, and the gate's verdict for it is pinned through that path | B1 the answer, B3 the verdict |
| I1 × I5 | The gate reaches the entry point before it takes the catalog's answers, so a caller can decline the catalog for that interval | B1 the option, A-ii its use, B3 its removal |
| I2 × I3 | With the catalog not consulted, a level-less spelling cannot be told from an unknown one, so the two outcomes carry different reasons | B1 |
| I2 × I5 | The pinned row `webcrypto` (label `Web Cryptography API`) names a series, and gate rows verify through it today (`docs/plans/2026-12-rsa-0-10-migration.md` §3). Re-keying the pinned row does not protect them by itself: until A-ii the gate uses its own copy and runs `webref heading --exact webcrypto <N>`, which answers only through the data layer's series step (`headings/webcrypto.json` does not exist). So until A-ii that command keeps answering, and from A-ii until B3 B1's entry point, with the catalog declined, resolves this label to the document it verifies against today. Any other effect on a row is B3's and is in B3's list. How this is done is B1's plan's; the B1 draft's Q9, under which neither the label nor `webcrypto` resolves, cannot hold in that interval | B1 |
| I2 × I6 | A level-less citation is its own reported class: neither a match nor a miss in any population's figure | B2 |
| I3 × I5 | Until B3 the gate does not resolve a **label** through the catalog. Reading the catalog's index to locate a data file is separate, and the `webcrypto` rows depend on it today: with the index unreadable they fail, on `main` and in the interval for as long as the lookup goes through the index. Declining the catalog (the contract above) declines label resolution, not that lookup. From B3 a row that needs the catalog hard-fails while it is unreadable (pin P-CSS, under "The two slots" below) | B3 |
| I3 × I6 | A run that could not read the catalog yields unverified citations, not a reach figure | B2 |
| I4 × I5 | The gate keeps its own `SECTION_REF_RE` until B3; a row whose reading changes under B1's grammar is a verdict change and is in B3's list | B3 |

**Where each item went** — the old row B's, then what PM decisions and A-i handed to the old Slice B.
Nothing is copied from the old B memo; each line below is a requirement its new owner's plan re-derives against `main`, and an item that no longer reproduces there is
dropped *in that plan*, with the command that shows it.

| Item | Goes to | Note |
|---|---|---|
| The catalog fall-through and its lookup semantics | **B1** | Including the two under-report paths that are the resolver's: the catalog that cannot be loaded and fails open, and the reverse lookup that is ambiguous and answers anyway |
| The under-report paths in extraction and reporting — a label cut short or matched without a boundary, extraction not gated on comment text, a strict mode that cannot fail on the unattributed bucket, the per-citation blanket handler, a file dropped whole, the citation forms without a `§` | **B2** | As properties the one detector must have, with the old memo's measured cases as fixture candidates. They are not repairs to `cite_audit.py`: that file is not on `main` |
| The gate-bucket findings from A's plan-review | **B3** | Their text lived in the deleted Slice-A memo (recovery pointer: A-i §14). B3's plan re-derives them from `preflight.py` on `main` |
| The grammar findings from A's plan-review; one section-number grammar | **B1** exports it; **B2** is written on it; **B3** moves the gate onto it | The gate's own `SECTION_REF_RE` (`preflight.py`) is the copy B3 removes |
| `AuditResult` | **B2**, as a requirement; **dropped** as a named edit | It was a refactor of `cite_audit.py`'s two emitters. What survives is the property: one result object, read by every output format and by the exit status, so that a run with unverified citations cannot exit as clean |
| "Re-points spec labels to their current level" ("Cross-lane coordination", until this revision) | **dropped — overturned** | The ruling's item 3: a level-less spelling is reported. See that section |
| The offline contract for the fall-through ("Constraints") | **B1** | |
| The numbers slice D's exit criterion reads | **B2** | |
| The reach measurement C waits on | **B2** | Now precision and reach, per population |
| The old B memo's two deferrals, `cleanup-webref-agent-brief-attribution` and `cleanup-webref-audited-set-provenance` | **B2**'s plan disposes of each | The first is a second whole-repo `§` scanner that attributes nothing; the second is which files the detector audits, i.e. the denominator of reach |
| PM 777's four items, moved from A-ii to the old Slice B: the `wasm-js-api-2` row in `SPECS`; its label, spelled with its level; the rule for the frozen pins that vendor a snapshot of the map when a row is written to `SPECS`; the handling of the plan-memo rows that cite that document (the ones PM 749 covers and the VM P4 memo's) | **B1** | A memo row gains a verdict where its label first resolves at the gate, and the landing that does it lists the row (the contract above, or B3's list) |
| PM 807's condition on the resolver: **zero silent misattribution**, ranked above the amount reported | **B1** | A spelling B1 cannot fix to one document is reported and is never attached to a neighbouring label. The case that set it: `mimesniff §4.6` read as HTML §4.6 |
| PM 807's second condition: the gap of `#11-preflight-css-module-labels` is closed, or has an owner and a count | **B1** measures the count, **B3** owns the gap | B1's plan counts the gate rows still without a verdict after its landing, by a stated method, and hands the figure to B3 |
| A-i's "Owed to Slice B" paragraphs and its "Second known hole" | **B1** | The first two S6 assertions, which pin `coverage-map`'s fall-back label, are conditional: deleted in the commit that changes that output, and B1's plan says whether B1 is that commit or where the obligation stands. The third (`shortname_for("CSS TEXT 3") is None`) is unconditional, and B1's plan names the slice that disposes of it (PM 831); if `shortname_for` becomes B1's entry point, the normalisation under "Constraints" makes it false at B1. `partition` and `_catalog`: the catalog API is B1's to introduce. The `@lru_cache` on `try_fetch_data`: B1 **adds** it, as the owner of the fall-through and its data access. The pinned series row `webcrypto`: "Coupled invariants" above |

**The prototype is input, not a detector.** `60cf1997` does not land outside this umbrella and is not
approved as B2: as written it would settle B1's policy by implementation. Measured on that commit
(`git show 60cf1997:.claude/tools/_webref/commands/cite_check.py`): `Webref.spec` builds document candidates
from catalog keys, titles and suffix-stripped titles; `Webref.series_current` and the caller in `check`
replace a level-less CSS shortname with the catalog's current level; and `run` returns 0 while it lists `§`
references it did not check. What may move, into a slice whose plan has passed review and only where it fits
that plan:

- **to B2** — the extraction over comment text, text units and added diff lines; the title, AO and step
  checks; the fixtures of `test_cite_check.py`; and the data-layer readers the prototype added so that
  *absent* and *outage* stay apart (`heading_table`, `aoid_rows`, `section_body`).
- **to B1, as cases and not as code** — the spellings its catalog path meets (a title, a series name, a
  name followed by a level).
- **nowhere** — `Webref.spec`, `Webref.series_current` and the level substitution in `check`. They are the
  second resolver.

The prototype's measurement over the plan memos is a comparison input for B2, not a reach figure: it counts
what was processed, and gives no denominator for what was missed. The second opinion's item 6
(`handoff/architect/second-opinion/2026-12-12-cite-check-inside-citation-hygiene-umbrella.md@r1.answer.md`)
is the list B2's and c-2's plans start from — the mixed exit values, lines that say only "per HTML", a
citation that is missing altogether, and dfn / anchor checks.

**What is retired, so that one of each remains.**

- *Detectors.* The `cite-audit` implementation (PR #501's carve commit `b3a7d469`, reachable through
  `refs/pull/501/head`; also on the local branch `domform-submittable-category`) is not grafted, repaired or
  landed: it is written against a base that no longer exists, and the paths it under-reports are B2's
  fixtures. The prototype is not landed as it stands either. B2 lands **one** detector subcommand; its name
  is B2's plan's to choose, and wherever a document says "B's `cite-audit`" it means that subcommand.
- *Resolvers.* The prototype's own (above) is never landed. The gate's own (`SPEC_LABEL_REVERSE` and the
  scan beside it) leaves with A-ii (the contract above), and B3 turns the catalog answers on. **The data
  layer's level choice leaves with B1.** `_data_index()` in `sources/webref_data.py` maps a series
  shortname to the series' current specification, so `main` answers a level-less spelling as if a level
  were written: at `26eae0cd`, `webref heading css-text 4.1.3` prints css-text-3's §4.1.3 and
  `webref coverage-map css-text 4.1.3` prints a row for it. The index is not the only path: a data file named for
  the series is fetched directly, so `webref css css-text text-align` and `webref idl cssom StyleSheet` answer
  without it. After B1 no `webref` command answers a
  level-less CSS shortname that way: it reports the spelling, and may list the levels. Locating a data file
  for a document already fixed is not a level choice and may stay in the data layer; B1's plan draws that
  line and lists the commands whose answer changes. One series answer stays past B1: `webcrypto`, for the interval
  I2 × I5 states. After B3, a label table or a level rule defined outside
  B1's module is found nowhere in the tools tree or the gate — B3's plan turns that sentence into a check,
  scoped to what it can see: where a table or a rule is defined, not who reads it.

**C and c-2 are two units.** They change different sentences of Axis 4 on different evidence, and neither
edits the other's:

| Unit | Changes | Condition |
|---|---|---|
| C | The `[plan]` citation-drift-sweep line: requirement (2), the four-or-more grep patterns, and (4), the count per pattern. Requirements (1) and (3) stay | B2's measurement of precision and reach over the sweep's population, read against a pass line C's plan fixed beforehand |
| c-2 | The "Verification tool" section and the per-citation lines of "Detect" — who looks one citation up | B2's detector on `main`, and, for each check that moves, a comparison against past Axis 4 findings on recent PR diffs with no miss (which findings is the review-dedup program's to name). Not C |

c-2 may land before C within that range. If c-2 would also cut the sweep's search duty, that part carries
C's condition. Checks with no demonstrated replacement — the applicability condition of a step, VM-defined
wording, a named departure from the spec — stay with the agent; the three are the last bullet of
`CLAUDE.md` § "Spec citation".

**The two slots keep their closing conditions.**

- `#11-preflight-css-module-labels` closes on **both faces of pin P-CSS**, a pin in the gate's own suite:
  with the catalog readable, a memo whose §3 row cites `CSS Text 3 §4.1.3` passes the gate's citation
  check; with the catalog unreadable, the same memo hard-fails. **B3** meets it. B1 passing its own tests
  does not: the gate does not use B1's catalog answers until B3. Its prerequisite A-ii stands. Its three
  members: CR#15 (`shortname_for` unused while the gate keeps a hand copy) is discharged by **A-ii**;
  ER-A4-1 and ER-A4-2, two comments above `SPECS` in `spec_labels.py`, are **B1's**, which rewrites the
  table they describe. Both still hold at `26eae0cd`. ER-A4-1: the comment says every abbreviation the
  labels are written with lower-cases to its own shortname, while `WHATWG WebIDL` is written
  (`git grep -cI 'WHATWG WebIDL' origin/main -- crates`, summed → 3) and `shortname_for` returns `None`
  for it. ER-A4-2: the comment gives "the label is not the upstream title" as the criterion for its seven
  rows, and that predicate also selects `html`, `dom`, `url`, `fetch` and `streams`
  (`webref specs html` → `HTML Standard`), so the criterion that yields seven is unstated.
- `#11-webidl-label-spelling-sweep` is triggered by the detector on `main` listing its **class**: every
  spelling B1 does not resolve to one fixed document (`WHATWG WebIDL` is one member; the level-less series
  spellings are others). **B2** meets the trigger, and must report every such spelling, never drop it; the
  slot itself is closed by the cite-sweep program's re-spelling, as before.

**A leading unit of B2 may be proposed** through the PM if the wait is long and the duplicated Axis 4
lookups, or the findings only the prototype makes, are costing more than the wait saves: the part that
checks a diff's added lines, reading B1. It never brings a resolver of its own to `main` (the ruling's
item 5).

**What does not change**: the umbrella is the approval boundary; each of B1, B2, B3 and C is a terminal
unit once its own plan passes `/elidex-plan-review`; D keeps its place, after B2.

#### The three questions the structural review answered

The architect's structural review of the re-slice (the ruling's item 4) passed at `5e7df138`
(`handoff/architect/reviews/2026-07-citation-hygiene-umbrella.md-5e7df138.md`, r1) and confirmed all three
recommendations. Its note 1 is the A-ii / B1 contract above; its notes 2–4 are inputs to B1's plan.

1. **Where A-ii stands.** It is unlanded and B3 needs it; the CI/tools order is B1 → A-ii → B3.
   *Recommendation*: A-ii stays its own slice, re-derived against `main`, and is a prerequisite of **B3
   only**; it is not folded into B3. *Principle*: Edge-dense work — a terminal unit stays narrow, and this
   umbrella's own finding is that the gate's copy cannot be separated from the gate's failure semantics,
   which is A-ii's subject and not gate *integration*; One issue, one way — until A-ii lands, B1 changes
   nothing the gate reports, so no lane meets a half-migrated gate.
2. **Who owns the one section-number grammar.** The old row gave it to the single B. With B2 and B3
   unordered, giving it to either one orders them. *Recommendation*: B1 exports it (from `section_sort.py`,
   which already holds section-number ordering) and neither consumer keeps a copy. *Principle*: One issue,
   one way. The cost is that B1 is "what both read" and not only "the label resolver"; the alternative is
   an edge B2 → B3 that the ruling excludes.
3. **Which program c-2 belongs to.** Its text was drafted in the PM's review-dedup proposal; its condition
   is B2. *Recommendation*: c-2 stays that program's unit, and this umbrella fixes only the condition and
   the border with C in the table above. *Principle*: One issue, one way — one sentence of Axis 4 has one
   place that decides it, and the two units' sentences are disjoint.

### Slice memos (re-sliced 2026-07-28, Slice A further split 2026-08-01, Slice B on 2026-11-18)

The 785-line single-PR memo `2026-07-webref-cite-audit-detector.md` was partitioned into A/B/C; the 1196-line Slice-A memo `2026-07-citation-hygiene-A-enforcement-plumbing.md` was then partitioned into A-i/A-ii/A-iii and **deleted** — keeping it would be a second statement of every decision the three now own, which is the duplication this program exists to remove. Each carved memo's §14 carries its provenance, and **A-i's §14 is the single site** both for the recovery pointer to the deleted memo and for the rule that governs such pointers: a SHA is durable only while a *permanent* ref keeps it reachable, and under CLAUDE.md's squash merge this branch is not one — `refs/pull/501/head` is. Three revisions of that pointer were stated here and each was wrong in a different way; they are corrected once, at that site, rather than re-narrated in this document. Nothing is
summarised across memos — each concern is stated once, in one slice's memo, and the others link to it.

> **Carved 2026-08-23 (Codex R47–R50 on #501):** the A-ii / A-iii / B / C memos and the harness parts that
> re-derive them (`-Aii.sh`, `-Aiii.sh`, `-B.sh`; the `_proto` graft stays in `-common.sh` on that branch and
> its call site is in `-Aii.sh`) travel on branch **`citation-hygiene-slice-memos`**, which is **PR #514, open
> and stacked on this one**. Each slice memo passes `/elidex-plan-review` at its own slice (CLAUDE.md base
> case). This PR = A-i's deliverable, this umbrella and A-i's memo — **and no harness part at all**.
> ⚠ **This sentence assigned `integrity`, `common` and `Ai` to this PR until #501 R67**; the harness was
> dropped from it entirely (below, and A-i §15), so those three are not here and never land. ⚠ **What #514
> carries is derived, not listed** — `git ls-tree -r cfcb4ae6 --name-only | grep rederive` → **7** files
> (`-Ai.sh`, `-Aii.sh`, `-Aiii.sh`, `-B.sh`, `-common.sh`, `-integrity.sh`, `-rederive.sh`), i.e. the whole
> harness including the three this PR dropped. By the same rule **none of the seven land**. This sentence named three of the seven until #501 gate 4.
>
> **#514 is not rebased, reviewed or landed.** Its successor is the PR that opens from the re-derived
> drafts (below the table's heading); when that PR opens, #514 is closed with a pointer to it (PM 503,
> confirmed by the user on 2026-11-29). Its tip `cfcb4ae6` predates #501's last rounds, so nothing is
> taken from it except as a source to re-derive from.
>
> ⚠ **The carve's justification carried a bare count, in the document whose own rule below is "Counts are
> commands".** Derivable from the artifact: `git log -1 --format=%s` over `6b6c0534` / `b7a65335` /
> `0015d13a` records R47 **5**, R48 **4**, R49 **6** = **15**; R50's **6** were transferred rather than fixed
> here, so no commit carries them and they are enumerated instead in #514's body. The deliverable half IS
> derivable and holds: `git show --stat` over those commits lists only `docs/plans/` paths, **no `.claude/`
> path in any of the four rounds**. What is *not* the partition the earlier wording implied — "all on that
> plan-text" — is where the fixes landed: R48 and R49 also edited `-common.sh`, and R48 edited this
> umbrella, both of which stay.

**The re-derived drafts.** PM 503 had the #514 memos re-derived against `main`, not merged. They are on the
unpushed local branch `citation-hygiene-aii-b-c-rederive` at `0a0d9aab` ("the re-derive branch" in the
table), under the file names the table gives; #514 holds the older July drafts of the same memos. Every one
of them is an **input**: its slice's plan is re-derived against `main` at that slice's turn, and none is
resumed as the plan.

⚠ **The carved rows below — every row whose memo is not in this checkout — used to carry live measurements** (`preflight` EXIT codes, `K=2`) of memos
this branch no longer holds. No commit on either branch can update such a cell, and no gate can read both
sides — the *figure with two homes* this document diagnoses below at "Duplicated decision surface",
re-introduced one level up, at a branch boundary instead of a paragraph. They are pointers now. A-i's row
stays measured because A-i's memo is in this checkout.

| Slice | Memo | Status |
|---|---|---|
| A-i | `2026-07-citation-hygiene-Ai-spec-label-map.md` | **landed (#501)**. As measured at its review: `preflight` EXIT 0, K=2 (`fetch`, `html`), **0 hard / 1 soft** grep-pass — the soft is `948 catalog entries`, which A-i's §13.1 Slice-B row quotes as *the old B memo's own figure* under that memo's S1 heading and does not assert, so the artifact that would clear it is B1's to supply (located by that quoted phrase — this cell carried a line number until #501 R67, and it had already moved). ⚠ This cell read `0 soft` from the carve until R51 measured it; the gate had been reporting 1 the whole time |
| A-i-wire | `2026-09-citation-hygiene-Ai-wire-k2-trip-wire.md` and its companion `2026-09-citation-hygiene-Ai-wire-k2-trip-wire-review-rounds.md` (its §10–§11, split out by PR #527's CR2 round) | on **#519** (the companion on **#527**), in this checkout. Both files' `preflight` EXIT **1 is by design** — the same no-spec-surface declaration A-iii and C make, and for the same reason (A-ii's §4.2.5 is not landed). ⚠ Listed here because the repo-half command below runs preflight over **every** tracked plan memo; a by-design exit 1 with no row to explain it reads as a regression |
| A-i-wire-fgit | `2026-09-citation-hygiene-k2-fgit-hermetic.md`, its companion `2026-09-citation-hygiene-k2-fgit-hermetic-provenance.md`, its review record `2026-09-citation-hygiene-k2-fgit-hermetic-reviews.md`, its corpus `2026-09-citation-hygiene-k2-fgit-hermetic-corpus.md`, PR #527's record `2026-09-citation-hygiene-k2-fgit-hermetic-pr527.md` and its continuation `2026-09-citation-hygiene-k2-fgit-hermetic-pr527-r15.md`, its census `2026-09-citation-hygiene-k2-fgit-hermetic-census.md`, its implementation record `2026-09-citation-hygiene-k2-fgit-hermetic-impl.md` and its continuations `2026-09-citation-hygiene-k2-fgit-hermetic-impl-cr.md`, `2026-09-citation-hygiene-k2-fgit-hermetic-impl-cr2.md` and `2026-09-citation-hygiene-k2-fgit-hermetic-impl-cr2-d.md`, its CR-round plan `2026-09-citation-hygiene-k2-fgit-hermetic-cr-plan.md` and ledger `2026-09-citation-hygiene-k2-fgit-hermetic-cr-sweep.md`, its CR2-round plan `2026-09-citation-hygiene-k2-fgit-hermetic-cr2-plan.md`, that plan's companion `2026-09-citation-hygiene-k2-fgit-hermetic-cr2-plan-exitpath.md`, its plan deltas `2026-09-citation-hygiene-k2-fgit-hermetic-cr2-plan-liveness.md`, `2026-09-citation-hygiene-k2-fgit-hermetic-cr2-plan-liveness-2.md` and `2026-09-citation-hygiene-k2-fgit-hermetic-cr2-plan-finalhead.md` with its runbook `2026-09-citation-hygiene-k2-fgit-hermetic-cr2-plan-finalhead-runbook.md`, and sweep `2026-09-citation-hygiene-k2-fgit-hermetic-cr2-sweep.md` with the sweep's instrument companions `2026-09-citation-hygiene-k2-fgit-hermetic-cr2-instruments-probes.md`, `2026-09-citation-hygiene-k2-fgit-hermetic-cr2-instruments-texts-r2-r3.md` and `2026-09-citation-hygiene-k2-fgit-hermetic-cr2-instruments-texts-r4-r5.md`, its landing plan `2026-09-citation-hygiene-k2-fgit-hermetic-landing.md`, and its residuals `2026-09-citation-hygiene-k2-fgit-hermetic-residuals.md` | on **#527**, in this checkout. Of the twenty-five files, twenty-two have `preflight` exit **1 by design**, from the same no-spec-surface declaration A-iii, C and A-i-wire make, and for the same reason: A-ii's §4.2.5 has not landed; `…-cr2-plan-liveness.md`, `…-cr2-plan-liveness-2.md` and `…-cr2-plan-finalhead.md` exit 0 (each one's §3 maps its own sections, one row each, the form `preflight` accepts; measured at R29-D, `…-impl-cr2-d.md` §T.J, at R29-E, §T.K, and at the final head, §T.L); the runbook `…-cr2-plan-finalhead-runbook.md` exits 1 by its §0's declaration, as `…-cr2-plan-exitpath.md` does. ⚠ It is listed here because the repo-half command below runs preflight over **every** tracked plan memo, and a by-design exit 1 with no row to explain it would read as a regression |
| A-ii | not authored against `main` | Authored at A-ii's turn, against B1's entry point (the A-ii / B1 contract). Input: draft 2 on the re-derive branch — `2026-07-citation-hygiene-Aii-gate-failure-semantics.md` with its companions `2026-07-citation-hygiene-Aii-block-reading.md` and `2026-07-citation-hygiene-Aii-provenance.md` — which is written to the pinned map and predates the contract |
| A-iii | `2026-07-citation-hygiene-Aiii-suite-scheduler.md` | **landed (#545)**, memo on `main`. Its `preflight` EXIT **1 is by design**: A-iii declares **no spec surface**, which is A-ii's feature and is not landed yet |
| B1 | not authored | Authored against `main` at B1's turn in the CI/tools order. Inputs, none of them a plan to implement: the old B memo below, and the B1 draft on the re-derive branch (`4f9cc054` and its round-1 fix round) — `2026-07-citation-hygiene-B1-resolver-label-table.md` with its companions `2026-07-citation-hygiene-B1-specs-writes.md`, `2026-07-citation-hygiene-B1-pins.md` and `2026-07-citation-hygiene-B1-coordination.md` — which predates the ruling |
| B2 | not authored | Authored after B1's plan-review. Inputs: the old B memo's under-report paths, the prototype at `60cf1997`, and the second opinion's item 6 |
| B3 | not authored | Authored after B1's plan-review. Inputs: §4.2 (the seams), §4.6.3 and §4.6.4 of the old B memo as it stands on the re-derive branch, and A-ii's plan |
| B (old, single) | `2026-07-citation-hygiene-B-detector-correctness.md` (`git mv` of the 785-line memo, so its provenance survives) and its companion `2026-07-citation-hygiene-B-coordination.md` | on the re-derive branch, as PM 793's fix round and PM 807's re-slice left it. **Superseded as a plan** by B1 / B2 / B3 — a source its three successors are re-derived from. It does not land |
| C | `2026-07-citation-hygiene-C-policy-retirement.md` | draft 2 on the re-derive branch, not plan-reviewed; re-derived against `main` and B2's landed detector at C's turn. Its `preflight` EXIT **1 is by design**, the same no-spec-surface declaration A-iii makes |
| c-2 | none under this umbrella | Its wording is the review-dedup proposal's; this umbrella holds its condition only ("C and c-2 are two units" above) |

None of the B1 / B2 / B3 / C memos is on `main`: `git ls-tree -r --name-only origin/main -- docs/plans | grep -cE 'citation-hygiene-(Aii-|B[0-9]?-|C-)'` → **0** at `30ef1bfa` (control: the same command with `Aiii-` → 1; on `origin/citation-hygiene-slice-memos` → 3).

**Two corrections the re-slice produced**, both by executing rather than reading, and both recorded at
their site: the fail-closed tri-state does **not** work where the pre-slice memo sited it (a memo whose
`§3` rows carry no spec label still exits 0 — measured against the proposed patch), and the suites' network
behaviour is not what the pre-slice memo assumed.

⚠ **The second correction was itself wrong and is corrected here.** This document said wiring the suites
into CI takes a **live-network dependency** ("the 48-test `_webref` suite fetches 2 URLs"). Measured
(`git grep -hF urlopen origin/main -- '.claude/tools/_webref/test_*.py' | wc -l`): **0 `urlopen` calls**. The figure came from a
branch-measured run, and the branch's catalog fall-through — which the re-slice moved to the old Slice B, and which is now B1's — was the
thing fetching. A-i ships a pinned-map-only resolver and adds no network requirement; **B1 owns the offline
contract for the fall-through it introduces**, which is a constraint below.

## Constraints each slice inherits

- **A slice may not carry another slice's concern.** Specifically: A may not change detector semantics; B1, B2 and B3 may not edit review policy — only C and c-2 do, each its own sentences; C may not repair citations.
- **One resolver, one detector.** No slice lands a second way to turn a written label into a document, or a second extractor of citations — not as a fallback, not for one output mode, not for the duration of a later slice. A reader that needs the answer calls B1; a report that needs citations reads B2's extraction.
- **A spelling that names no level is reported, never resolved.** *Level-less* means a CSS spelling that is no catalog entry's **own** shortname and names a series (`css-text`); an entry's own shortname resolves whether or not it ends in a digit (`css-style-attr`). A level-less spelling is reported as such, with its text and position, and is not counted as a match against a fixed document — even when the catalog holds exactly one current candidate, because that does not say which level the author meant. The only normalisation that resolves is the PM 824 range: case ignored, whitespace written as `-`, and the result equal to one entry's own shortname (`CSS TEXT 3` → `css-text-3`). Through the catalog, no title match and no series alias chooses a level. The rule covers every answer a `webref` command gives, not only the gate's ("What is retired", Resolvers). The pinned map's series row (`webcrypto`, A-i's "Second known hole") is the same class of spelling; B1's plan disposes of it within the bound "Coupled invariants" sets.
- **Per-PR ≤3 own deferrals** (`feedback_defer_cap_policy`). Gate-uncovered pre-existing defects are a separate category.
- **Counts are commands.** No slice memo carries a quantity it did not derive; every quantity ships its derivation.
- **A claim is admissible only if something mechanically checks it.** A slice memo's "claims vs checks" table must mark unchecked rows UNCHECKED rather than omitting them.
- **A slice memo may only cite spec labels that slice's own resolver maps.** Round 9 found the merged
  Slice-A memo citing `CSSOM View §4.2` in its own coverage map — a label resolving only through the catalog
  fall-through this program routes to Slice B1, so the memo was certified by machinery its own slice removes
  and would have soft-warned against itself after landing. ⚠ The rule ranges over **every citation surface**
  (§0.5, §3, prose), not §3 alone — the defect appeared at two surfaces, and a §3-only rule under-covers the
  case it came from. A label the slice does not map may appear only as *fixture content*, where being
  unmapped is the property under test, and must be marked as such.
- **A check must derive its own coverage, not only its values.** Round 8 and round 9 of Slice A's review both found blocks that printed a correct number while their stated derivation ranged over the wrong set — a grep that discarded the lines the memo cited it for, instrumentation sited in the branch where the defect was already fixed. A derivation that cannot witness the claim's negation is not a check.
- **No slice may make label resolution require the network without shipping its offline degradation in the same slice.** Slice B1 introduces the catalog fall-through and therefore owns the offline contract for it.
- **The plan-review gate reaches its shared library one way.** **A-ii**, which rewrites the gate's
  resolution path, collapses `verify_citation`'s subprocess onto the in-process resolver **in its own
  slice**. ⚠ Revised at #501 R36: this bullet assigned the collapse to B while A-ii registered it as a defer
  slot, so both slices declined it and two resolution paths with different offline semantics would have
  survived B's landing. A-ii's in-process path answers from the pinned
  map only (through B1's entry point if B1 has landed — the A-ii / B1 contract above), and the
  catalog-unavailable verdict at the gate is then pinned by B3 **through that single path**. No
  `#11-webref-preflight-inprocess-resolution` slot exists or is to be registered.
- **Review cost tracks blast radius.** ⚠ Added after A-i's round 2 returned 38 IMP of which **one** was a
  defect in the change and the rest were defects in its description. A slice memo is a record of decisions,
  not a second specification: where the diff and the tests are the canonical statement of what the code does,
  the memo links to them rather than restating them. ⚠ **This does not turn on the edge-dense trigger, and an
  earlier revision of this bullet said it did** — it reasoned from "A-i has one invariant", which A-i's own
  §9 does not claim and the memo falsifies (measured: `grep -cE '^- \*\*K[0-9]'` → **4** coupled invariants,
  `grep -cE '^\| K[0-9] × K[0-9]'` → **5** pairwise intersections). The trigger **fires** on A-i's text, and
  CLAUDE.md's prescribed remedy — *umbrella plan + PR ごとの plan に分割し各 PR を個別に full review* — has
  been applied twice over, to the 785-line memo and then to Slice A, which is clause (c)'s base case. What
  this constraint turns on is **blast radius** (zero `crates/**`, two consumers, a dict lookup), which is a
  separate axis: a terminal slice under an approved umbrella does not inherit the review apparatus of the
  slice it was carved from.
- **`docs/plans/2026-07-citation-hygiene-A-rederive.sh` was shared and owed a split.** ✅ **Moot — the
  harness was dropped from A-i's PR entirely** (A-i §15). A `/code-review max` pass over it found four of
  the gates A-i named as its exit criteria were false-GREEN, and this program's own ratified rule — *a plan
  memo holds no measurements and no self-measuring apparatus; what needs measuring goes in a test or CI* —
  had already excluded the mechanism for every slice after A-i. The one obligation that outlives it, K2's
  enforcement, is the trip-wire — registered in `scripts/trip-wires.sh`'s `REQUIRED_WIRES` and run on
  every PR to `main`. ⚠ Since #501 design re-gate 5 it ships in **slice A-i-wire**, not A-i.
  ⚠ **A-ii / A-iii / B carry harness parts of their own on `citation-hygiene-slice-memos` (#514). By the
  same rule those do not land either** — and #514 is closed, not reviewed ("Slice memos" above).


## Cross-lane coordination

- **Slice A-ii changes `preflight.py`'s failure semantics** from silent-exit-0 to fail-closed. Every lane runs that gate. A-ii's landing checklist must re-run preflight on every worktree that authors a plan-memo and record the result, and it lists the rows that gain a verdict there (the A-ii / B1 contract). ⚠ **The worktree set is machine-local and is not derivable from a landed tree** — it exists in no commit, so a checklist command here cannot produce it and a hand-written list goes stale (the one this bullet used to carry named `elidex-wt-c4fix`, which does not exist, and omitted `elidex-wt-submittable` and `elidex-wt-tripwire-ci`, which do). Split the obligation: the local half is `git worktree list`, run by A-ii's author at landing time; the **repo** half — every *tracked* plan memo still passing the fail-closed gate — is not a checklist item at all but a command over the landed tree, `git ls-files 'docs/plans/*.md' | xargs -n1 python3 .claude/skills/elidex-plan-review/preflight.py`, which is CI-shaped and is where A-ii should put it. ⚠ **This bullet named `docs/plans/2026-07-citation-hygiene-A-rederive.sh lanes` until #501 R66** — a file the harness drop removed, twelve lines below a bullet that says so.
- **Slice B1 resolves a spelling to one fixed document and reports every other one** (the level-less rule under "Constraints"). What a lane meets: from B1's landing, a `webref` command given a level-less CSS shortname reports it and no longer answers for the series' current level; a memo row whose label is a CSS shortname without its level is reported and does not verify; and the rows that *gain* a verdict — a CSS module written as its levelled shortname — gain it at **B3's** landing, when the gate takes B1's catalog answers. How the pinned series row `webcrypto` (A-i's "Second known hole") is re-keyed, and when that reaches the gate, is B1's plan's to state, within the bound "Coupled invariants" sets; B3's landing lists every memo row whose verdict changes, per memo, for the PM. ⚠ **This bullet said B *re-points labels to their current level*** (`CSSOM`→`cssom-1`, `Selectors`→`selectors-4`) **until the ruling**: choosing a series' current level for the author is the defect, not the fix.
- **CI topology is decided across two lanes, not one.** The Layout lane's [PR #496](https://github.com/send/elidex/pull/496) lands an **ungated** trip-wire job and argues in-file that gating `.claude/tools/**` behind a path filter makes the tamper path of an allowlist gate itself an allowlist entry. Slice A-iii **adopts that shape** rather than adding a competing filter — one question, one answer. ⚠ **"Whichever lands second is a textual merge, not a decision" was false and is withdrawn** (#501 design re-gate 5): open PR [#510](https://github.com/send/elidex/pull/510) registers a wire that requires `python3` and raises the `trip-wires` job's `timeout-minutes`, while the A-i-wire slice's rationale rests on the wire set needing **no toolchain**. That is a design decision about what the ungated job may cost, and A-i-wire's plan-review owns it. The sentence was written from a hand-listed set of contending branches; the derivation over every local branch returns a third, and it is the one with the open PR. ⚠ **ANSWERED (2026-09-21) — the answer, its ground, its standing with respect to #510 and what it does not settle are stated once, in A-i-wire's memo §6**, and are not restated here. It was raised to #510 ([comment](https://github.com/send/elidex/pull/510#issuecomment-5757095202)). ⚠ **The budget half is nobody's**: what the always-run job may *cost* has three claimants (#510, `stale-claim-detector`, A-i-wire). Whoever lands a fourth heavy wire inherits the question.
- **Slice B2 moves the numbers slice D's exit criterion reads** (UNATTRIBUTED and per-spec counts). D re-baselines rather than carrying A/B-era figures.

## Records this program owns

`MEMORY.md` L3 lane bullet and `memory/project_slice1-elementstate-cache-deletion-state.md` both record a 3-PR chain (PR-A0 → PR-A → Slice 1). That shape is superseded by the table above and is updated at the same time as this document, not at landing — the fourth branch already exists, so the stale form is stale now.

## Derivation

```sh
# diff composition that forced carve 1 — ⚠ requires the local `domform-submittable-category`
# branch, which is unpushed (see the note under the slice table); it does not run from a fresh clone
git diff --numstat origin/main...domform-submittable-category -- docs/plans/ '.claude/**' crates/
# the CI hole that makes slice A first
sed -n '/filters:/,/^  check:/p' .github/workflows/ci.yml
# detector state — no detector subcommand is on `main` before B2 (the catalog fall-through is
# B1's, the detector B2's, and its name is B2's plan's); until B2 lands this prints 0
git ls-tree --name-only origin/main .claude/tools/_webref/commands/ | grep -c cite
```
