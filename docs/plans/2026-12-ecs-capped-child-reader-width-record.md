# Capped child-reader width, PR-1 — the record (revision history, plan-review maps)

The record part of `docs/plans/2026-12-ecs-capped-child-reader-width.md` (PR-1's per-PR plan-memo for `#11-capped-child-reader-width`), moved **verbatim** from its R2.1 (`e61b9e11`) by a touch-time split (CLAUDE.md *1000-line debt = touch-time split*; PM 1584). The live design stays in that memo. Section numbers are the memo's: a § number below names the memo's section; "§13" in the memo names this file.

## §13. Revisions (moved from the memo)

### R2.2 — PM 1588 (clerical, driver)

OQ-11 closed (receiver `#11-hand-rolled-sibling-loop-bounds`; §8 member (i), §12); OQ-12 closed (the VM-side five
go to the CS cite-sweep; the four in the reset code stay on the output slot; §0.3 row 10, §12); the output slot's
trigger = L3's form work after ccrw PR-1, Re-eval 2026-12-31 (§0.3 row 10). No design change; no re-review
(clerical, `/elidex-plan-review` Step 5).

### R2.1 — Step 4.5 of R2 + PM 1584

Applies the driver's fix decisions on the focused re-review of R2 (`1b08b0c7`; `step35-R2.md`, H1-H13) and PM 1584.
Every new or changed file:line cite was read at HEAD (crates identical to `78c34407`); spec numbers and the output
reset steps by `webref heading html 4.10.12` / `4.10.13` and `webref body html the-output-element`.

| H | Fixed in |
|---|---|
| H1 | §8 member (i) (PM 1198's first half, C1; PM 1429's innerHTML facet, `html_fragment.rs:104`, E2 / H1; PM 1198's second half not PR-1's); §12 OQ-11 (its receiver); §12 U-3, header (the one ledger row read) |
| H2 | §8 member (ii) (#850 `4b2c3e7c` as evidence); §11 P-8 |
| H3 | §8 X10 item (already applied in `dependency-order.md` v22, base `a15f483d`; STATE.md cited by entry name) |
| H4 | §10 item 11 (new); §3.1 (backstop sentence points to it) |
| H5 | §0.3 row 10 (trigger: the PM's registration, PM 1579 Q2) |
| H6 | §2 TERM × LIVE; §12 U-5 (up to an out-of-memory abort for k ≥ 2) |
| H7 | §7 C6 (struct and `snapshot` field `pub(super)`; chosen over an installer, reason in the row); §7.1 |
| H8 | §7 T10 (`attached_element(dom, "output", &[])`, `test_support.rs:31`); §7 helpers paragraph |
| H9 | §7 D1 (`live_tests.rs:89` / `:369` cited for the call only; dispatcher installed after the wide build) |
| H10 | §0.4 item 4 (#863 precedent; no Design-philosophy principle decides it) |
| H11 | §7 T10 (reset steps 1-2 quoted; *default value override* → `OutputValueOverride` + `OutputDefaultValue`) |
| H12 | §0.3 row 10 (stale "§4.10.13" at `components.rs:398`, `:404`, `submit.rs:455`, `:482`); §12 OQ-12 (the VM-side cites) |
| H13 | §1.1; §12 OQ-10 closed (PM 1584) |

Also: Status, §9 (Step 4.5 tallies), §12 U-7. H12 adds `components.rs:398` (`OutputDefaultValue`, same file and
number as `:404`), which the review row did not name.

Checks on R2.1 (2026-12-06):
`python3 .claude/skills/elidex-plan-review/preflight.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 0;
K=8, M=41 (unchanged); SPLIT-DEFAULT (answered by PM 1570 (1) and PM 1572, §1, §3); citation verify ok (30 unique);
0 hard, 11 soft grep-pass notes (the same kinds as R2); the five unmapped labels as in R2.
`python3 .claude/tools/plan-memo-umbrella-check.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 2: not
scanned (no umbrella table), as on R2; not the same as clean.

### R2 — full re-review of R1 + PM 1572/1579

Applies the driver's fix decisions on the full re-review of R1 (`a4d1b724`; `step35-R1.md`, G1-G16; Axes 1-5 all
done) and PM 1572 / PM 1579. Every new or changed file:line cite was read at HEAD (crates identical to `78c34407`).

| G | Finding (short) | Fixed in |
|---|---|---|
| G1 | T10 not red at base (reset returns early without `OutputValueOverride`; empty default appends nothing) | §7 T10 (moved to `elidex-form`, value-mode setup in order, base re-derived from `submit.rs:489-525`); §0.3 row 10 (default-mode defect → `#11-output-reset-default-mode-skips-replace-all`, PM 1579 Q2); §3 lookup note; §7.1; §10 item 10 (`-p elidex-form`); §11 P-7 |
| G2 | D1 from a hand-written list is green at base; M5 cannot kill it | §7 D1 (installed `make_range_only_test_dispatcher`, `live_tests.rs:331` / `:501` pattern forbidden, M1 + M5 kill it); §7 helpers paragraph; §12 U-2 |
| G3 | descend-walkers' k-level blow-up / vertical cycle | §2 TERM × LIVE and §6 family B (the PM 1579 Q1 (a) line, no `visited` set); §0.3 row 2 (receiver widened); §8 new receiver rows; §12 U-5 |
| G4 | LC-1 edge missing; capped-walker width part not split | §8 (LC-1 edge with D-L1-10 "Width" and the reach clause; ledger width part split into (i) C5 / C7, (ii) checked family `walk.rs:382` / `:445`, (iii) LC-1c2, held by the Layout lane, PM 1579 Q3); §11 P-8 |
| G5 | OQ-8 / OQ-9 answered; PR-1 mutants must kill PR-1 cells | §0.3 row 5, §1, §8, §12 (OQ-8 / OQ-9 closed, PM 1572); §7 cell × mutant table (every PR-1 cell; C3 added to M1 / M2); §10 item 7 |
| G6 | upgrade() walk is not a full duplicate | §0.3 row 5 (b) (same walk shape, different filter; no multi-name engine API) |
| G7 | §6 families incomplete | §6 A (`html_fragment.rs:104`, `submit.rs:517`, style `walk.rs:562` / `:573`, render `walk.rs:770`; `styleSheets` out), B (`styleSheets`, `clone.rs:299` / `:446`, the shift walk with `layout/mod.rs:235` and `inline/mod.rs:513`), C (`harness.rs:136`; 8 `composed_children` consumers with their guards), and the unread list (2 carried depth, 9 not read) |
| G8 | `install_mock` keeps no descendants | §7 C6 (`DescendantSnapshotHook`, reused as `pub(super)`); §7.1; §12 U-2 |
| G9 | rank (2) without a principle | §0.4 item 4 (*Security by structure, not review convention*; #863 as precedent) |
| G10 | M3 reds 2 assertions; deletion reason | §0.1 row 6, §5.6 (2 rewritten, 1 deleted; duplicate of `destroy.rs:457-461` and C1), §7 M3 |
| G11 | §0.3 row 8 names two receivers | §0.3 row 8 (`tc`, umbrella §1.3; callers named; not the Range slot) |
| G12 | coexistence lacks an end | §1.1 (trigger: PR-2 stacked after PR-1, R-1 when PR-1 lands); §12 OQ-10 (date) |
| G13 | COST "none in kind" unjustified | §3.1 (cost class per consumer; read sites named; unchecked ones listed) |
| G14 | CSS 2 §E step | §3 row and §7 Y3 (*Painting order* step 8, quoted from `webref body CSS2 elaborate-stacking-contexts`; cited by title, webref has no "§E.2") |
| G15 | U-1 / U-4 closable | §5.1 (reconciliation, PM 1579 64 / 11); §12 U-1, U-4 closed; §8 (counts for the slot text) |
| G16 | slot IDs beside facets; X10 | §8 (facet (e) and the `childElementCount` width facet of `#11-capped-child-reader-width`; X10 routed by the PM, PM 1579 Q4) |

Also: Status, §9 (R1 re-review tallies, next step), §12 (PM 1579's answers recorded), U-7.

Checks on R2 (2026-12-06):
`python3 .claude/skills/elidex-plan-review/preflight.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 0;
K=8, M=41 (unchanged from R1); SPLIT-DEFAULT (answered by PM 1570 (1) and PM 1572, §1, §3); citation verify ok (30
unique); 0 hard, 11 soft grep-pass notes (the same kinds as R1); the five unmapped labels as in R1.
`python3 .claude/tools/plan-memo-umbrella-check.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 2: not
scanned (no umbrella table), as on R1; not the same as clean.

### R1 — plan-review R0 (A1-A4; A5 pending) + PM 1570 split

Applies the driver's fix decisions on the R0 plan-review (`step35.md`, F1-F16) and PM 1567 / PM 1570.

| F | Finding (short) | Fixed in |
|---|---|---|
| F1 | edge-dense single PR; seam (b) carries DEDUP | Title, Status, §1 (2-PR shape, stacking condition, PR-1 not split further), §1.1 (PR-2 pointer: carries, R-1 inputs, closure), §0.1 row 4, §0.3 row 9, §4.2, §5.4, §11 R-1; threshold quote fixed in §3 (K≥6 or M≥30 → default; K≥4 or M≥20 → recommend); K/M re-measured after F7 (§3, U-7) |
| F2 | P1/P2/R1/E1 contradict PM 1567 (1) | §0.2 (order B only; order A paragraphs removed), §0.4 item 3, §3.1 (exposure removed is `tidx`'s), §3 preamble (`tidx`'s rows leave the map), §5.3 groups 1 / 10, §7 "Adopted from `tidx`" (W7b, E9, W9, W1, W4; P1 / P2 / R1 / E1 removed), §10 item 2 |
| F3 | §2 missing DEDUP, TERM×LIVE, DIR×SKIP | §2: DEDUP named as PR-2's, all 15 pairs written (empty ones as empty), TERM×LIVE and DIR×SKIP; new cell C2r |
| F4 | erratum not in scope | §0.1 row 8 (PR-1's half: `tidx` row 11's "capped iterator"), §8 (PR-2's half: umbrella §1.3 `:243`, accessor name), §10 item 8 |
| F5 | childElementCount host facet without receiver | §0.3 row 5 (a) → `#11-vm-host-child-element-count-layering` (PM 1570 (3)); §8 facet move |
| F6 | corrupt-chain cost class wrong for descend-walkers | §6 rewritten per caller family of the three readers (A flat / B descend, no `visited` / C depth-bounded); the `child_list_uncapped` descend-walkers moved to §1.1 as R-1's input; §0.4 item 4 (childNodes repeats only after PR-2); U-5 evidence command |
| F7 | §3 rows missing for surfaces the cells assert | §3: rows for DOM §4.4 *string replace all*, §4.5 `doctype`, §4.11 *child text content*; HTML §4.2.6, §4.6.8.11, §4.8.4.3.5, §4.9.1, §4.9.5, §4.9.8, §4.10.12, §4.11.2, §8.1.8.1; CSS Positioned Layout L3 §2; CSS 2 §E. Cells T4-T10, H2, Y3 added so each row has one; K/M re-measured |
| F8 | VM `customElements.upgrade` walker duplicate not listed | §0.3 row 5 (b), §8; OQ-8 |
| F9 | checked family = second termination rule; Y1 rationale | §2 (termination rules (1)-(3), owner §0.3 row 7); §7 Y1 (style reads the checked family, base red from `composed_children`) |
| F10 | N2 harness | §7 N2 (descendants via `fire_after_remove` → `NodeIteratorAdjuster::handle`), §12 U-2 (harness question; location), §11 P-6 |
| F11 | receivers not named | §0.3 row 2 → `#11-hand-rolled-sibling-loop-bounds`; row 6 → umbrella file path |
| F12 | `html_fragment.rs:323-324` comment; walkers cite | §5.5 (PR-1 rewrites `html_fragment.rs:323-324`); walkers cite `:164` → `:171` for the coexist comment (§5.5; `:164` stays listed as PR-2's "breadth uses the uncapped" line) |
| F13 | PM 1567 not reflected | §7 Fixtures and Cost (shared fixtures; wall-clock measured, PM decides), §8 ledger with cell names per landing report and slot closure at both, §12 OQ-1-OQ-7 closed with PM numbers, §10 item 9 |
| F14 | recount at base after `tidx` | §5.0, §5.1, §5.3 (measured at `78c34407`, recounted at the code PR's base); §1.1 (PR-2's population grows with `tidx`) |
| F15 | docstring citation | §0.1 row 5, §5.5, §10 item 5 (DOM §1.1 Trees, *child*; `world.len()` bound elidex-defined) |
| F16 | §3 row "§4.13.5 Upgrades" | §3: HTML §4.13.4 The CustomElementRegistry interface (*upgrade particular elements within a document* step 1, `upgrade(root)` step 1) and DOM §4.2.3 *insert* step 7.7 |

One deviation from `step35.md`: F2 says the adopted cells are "killed by M1". At PR-1 they are not, because their sites
read `child_list_uncapped` from `tidx` on and PR-1 leaves that reader alone. They come under M1 only after PR-2's
rename (§7, "Adopted from `tidx`"). Reported to the driver.

Checks on R1 (2026-12-06):
`python3 .claude/skills/elidex-plan-review/preflight.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 0;
K=8, M=41 (R0: K=7, M=29); SPLIT-DEFAULT (answered in §3 by PM 1570 (1), OQ-9); citation verify ok (30 unique). Five
labels are not in its table (CSS 2, CSS Display L4, CSS Positioned Layout L3, CSS Shadow L1, CSSOM), so those rows were
checked by hand with `webref dfn` / `heading`. There are 11 soft grep-pass notes: width figures read as enumeration
claims, the glob in §5.0's script, and `NodeIteratorAdjuster::handle`, which its symbol search misses (the method is at
`traversal/node_iterator.rs:431`).
`python3 .claude/tools/plan-memo-umbrella-check.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 2: not
scanned, which is not the same as clean. No table matches its umbrella schemas (citation / stub / slice / slot). The same
script exits 2 on R0 and on the `tidx` memo, because these per-PR memos have no umbrella rows.

### R0 — draft (2026-12-06, `2350077a`)

Single-PR plan covering the budget, `children` as `collect`, the deletion of `child_list_uncapped` with 23 renames,
and the cells.
