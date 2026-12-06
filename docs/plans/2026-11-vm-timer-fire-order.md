# Timer fire order — PR-3 (per-PR plan, cadence umbrella §5)

**Status**: Rev 3.3 (Rev 1: cut out of PR-1 / PR-2 by PM 1212; Rev 2: holds the fire-order invariant (f) itself and
adds only the ordering, PM 1222; Rev 2.1: re-derived on PR-1's drain-local first re-arm and its `TimerKey`, which
replace the generation stamp, PM 1277; the id-wrap slot, PM 1279; Rev 2.2: the D-2 focused re-check at `c7e53641`
folded, accepted by the PM (unnumbered reply 11-29, main-0a) — the step-4.2 / step-4.3 split in §4.0 c×f and (i),
PR-1's new cells in §5.4, the id-wrap qualifier this PR drops (§1, §2), and PM 1286's items PR-1b gates (§1, §4.1,
§9; PM 1284 (1) WITHDRAWN by PM 1286); Rev 2.3: clerical fold of the delta re-check (`535e0d17`) and PM 1288 — the
drop of `TimerEntry::seq` from the items PR-1b gates (§1, §4.1); Rev 2.4: landing shape (S), user decision via
PM 1291 — §4.0 c×f names the stacked landing of PR-1 and PR-2; **Rev 3.0 (structural; PM 1296)**: R1 at `12bc528a`
folded (§0.1) — the re-run starts after the callback's microtasks, not before them, so §4.0's branches and pairs, §4.1
"Placement" and the placement cell are re-derived (the re-arm `seq` is taken between the microtask drain and the task
drain; M12 re-derived, M22 added); the tie cells push in an adversarial order, with M19–M21 and M23 and the
cross-drain cell §5.4; §4.1 gains "Allocation helpers", "Which fires take a `seq`" and "State shape"; §4.0 names the
`long` conversion defect and its receiver; the cells move to a test file of their own (§8); the headline Rev, which
Rev 2.4 left at 2.3, corrected; umbrella §0.3); **Rev 3.1 (PM 1303 / PM 1305)**: the umbrella's full re-review at
`67d6e0ee` folded (§0.2) — the allocation helper widened to `push_timer`, which also reads the deadline, constructs
the entry and pushes it (§4.1; PM 1305); branch (iii)'s open input from the synchronous `unhandledrejection` dispatch
(§4.0, §3; PM 1305); one list of what stays open in step 4.2 (§1 Out); the `// Readers:` comment (§1, §2, §9); the
state-shape reason (§4.1); PM 1206's reason marked superseded (§4.1 "Placement"); the top-level binding of §5.2;
umbrella §0.3); `957db69c` (PR-2 Rev 3.2's sibling edits, no mechanism, cell or mutant change): §5.5 notes that
PR-2 §4.3b forces no tie, §6 names §4.3b beside §4.3 as M2's kill on PR-2's tree, §8 starts from PR-2's ~745;
**Rev 3.2**: PR-3 R2 at `553c4db5` folded (§0.3); **Rev 3.3 (PM 1321 + the focused re-check of
`553c4db5..6c6220cf`)**: §0.4 — `AbortSignal.timeout`'s id named as a defect against the spec with its slot
`#11-abortsignal-timeout-shares-timer-id-space` and its receiver, the cadence slice PR-4 after this PR (§1 Out, §2, §7);
the GC rows made true at base (§2); P0a-1 landed as `c74d6db8`, and `vm/host/abort.rs` named in its coupling (§0).
Not ratified. Lane:
VM P4. Slot: `#11-vm-timer-interval-cadence-restart` (owner VM P4); this PR closes it (umbrella §6). It lands after
PR-1 (`docs/plans/2026-11-vm-timer-rearm-termination.md`) and PR-2 (`docs/plans/2026-11-vm-timer-rearm-clock.md`);
the order PR-1 → PR-2 → PR-3 was ruled by PM 1214 (umbrella §5).

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 4.1). It holds the defect (§0), the
program's other invariants (a)–(e) and their pairs (§2), the order (§5), the shared helper, the forcing technique and
the determinism rule (§5.1), the landing obligations (§6) and the dates (§7). This memo does not restate those.

**This memo holds the fire-order invariant (f)** (PM 1222 Q1; the literal reading of PM 1212 item 1): its statement,
step 4.2's condition, the three branches, (f)'s pairs with the other invariants (§4.0) and the step-4.2 rows of the
coverage map (§3). The umbrella, PR-1 and PR-2 point here. So this plan's R1 reviews (f) as a whole.

**Invariants touched**: (f); (b) cancellation (a cancelled re-arm's unused `seq`), (d) clock (the re-arm `seq` is
taken at PR-2's `rearm_start` read), (e) test expectations; pairs b×f, d×f (closes branch (ii)'s equal-deadline case
on top of PR-2's clock, up to §1 Out's open inputs), e×f. Not (c): the drain's stop is PR-1's and this PR changes no line of it (§4.2); c×f is
stated in §4.0 because it is a pair of (f). a×f does not intersect.

**What this PR adds**: only the ordering — the start-order `seq` with its placement (PM 1199, PM 1206, PM 1296), the
one function that builds every first-schedule entry with it (PM 1305) with the core helper through which
`AbortSignal.timeout` calls it (Rev 3.2), and the heap's key and `Ord` by it. It closes the equal-deadline cases of
branches (ii) and (iii) (up to §1 Out's open inputs). Branch (i) is closed by PR-1's stop (PM 1222).

**Base**: written at `01426656`; the PR's base is `origin/main` after PR-1 and PR-2 landed. Lines below are at
`01426656` and paths are under `crates/script/elidex-js/src/` unless absolute. PR-1's and PR-2's sites are named by
what they are: the heap's key `TimerKey` (NEW) with `TimerEntry::key` (NEW) (PR-1's; `Ord for TimerEntry` delegates to
it), the drain's `first_rearm` local and its stop (PR-1's), the re-arm push, the `rearm_start` read (PR-2's: inside
`drain_timer_fire_checkpoint`, between its microtask drain and its task drain, returned to the drain), the re-arm
decision comment. The implementation re-reads every anchor at its own base.

**File coupling with P0a-1** (PR #817, landed on main as `c74d6db8`, 2026-12-01; umbrella §7): this PR's
implementation base includes it. Of the files this PR touches or cites, `c74d6db8` changes `vm/natives_timer.rs`
(`drain_timers`' return type and its doc, whose id-wrap qualifier this PR drops, §1 item 3), `vm/mod.rs` (the cites of
`pending_timeout_signals`' and `next_timer_id`'s docs shift by 9 lines), `vm/init.rs` (two lines removed above
`next_timer_id: 1`), `vm/tests/mod.rs` (three `mod` lines added; this PR adds a fourth), `vm/natives_promise.rs` (the
`process_pending_rejections` call at the end of `drain_microtasks`, cited in §4.0 (iii), moves from `:292` to `:342`)
and `vm/host/abort.rs` (four lines removed in `run_abort_steps`, above the doc comment §9 cites at `:744`, which is
rev-form at `01426656` only); it also changes files under `vm/gc/`, which §4.1 "Unbind" cites as a directory, with no
line naming a timer field. Measured with `git diff --stat c74d6db8^ c74d6db8 -- crates/script/elidex-js/src/vm/`. It
does not touch `vm/host/abort_statics.rs`. So every line cited here is at `01426656` only, and the implementation
re-reads each at its own base.

**Where the parts came from and went** (PM 1212, PM 1222):

| Was | Is |
|---|---|
| PR-2 Rev 1.3 §1 item 4 (field, counter, gating, width, assignment, `Ord` / `PartialEq`) and "Placement of the re-arm `seq`" | §4.1 |
| PR-2 Rev 1.3 §2 rows: the tie-break comment, `TimerEntry::seq` doc, `VmInner::next_timer_seq` doc | §2 |
| PR-2 Rev 1.3 §4.5 (tie cell), §4.6 (placement cell); M10, M11, M12 | §5.1, §5.2; §6 (same numbers) |
| umbrella Rev 3.0 §2 (f), its pairs (c×f, d×f, e×f, b×f, a×f) and §3's step-4.2 row | §4.0, §3 |
| umbrella Rev 3.0 §1.1 / §2 c×f / §6: what the lifted floor does to the order (re-check #2 A5 MIN-3, MIN-4) | §4.0 c×f |
| this memo Rev 1 §4.2 (the order stop over PR-1's pending list), §5.4 (its cell), M13, M14 | PR-1 §1.1 / §1.3 (the drain's stop at its first re-arm), PR-1 §4.4, PR-1 §5 (M14; Rev 1's M13 has no subject any more, and PR-1 reuses the number) |
| this memo Rev 1 §5.1 (the in-callback cell on a real schedule) and its M2 re-run | PR-2 §4.3 (a strict-milliseconds cell, deterministic on PR-2's tree) |

New in Rev 2: the two-interval tie cell (§5.3). New in Rev 3.0: the cross-drain tie cell (§5.4), the allocation
helpers (§4.1) and the test file (§8).

### §0.1 R1 at `12bc528a` — what Rev 3.0 folds (PM 1296)

The record is held by the PM (`plan-review-pr1-slice-0c80d35c.md`, section "PR-3 R1 at 12bc528a"): CRIT 1 / IMP 3 /
MIN 19; it stopped on PM 1222's terminator (STRUCTURAL). Every finding is folded; none is declined.

| Finding | Disposition |
|---|---|
| A4 CRIT: microtasks queued by R's callback run inside step 9.7, before the re-run | umbrella §0.1 P2 and §4 D-1 (A″); here §4.0 (the branches' instances, d×f, e×f), §4.1 "Placement", §5.2 rebuilt, M12 re-derived, M22 added; PR-1 §4.4 and PR-2 §4.1 / §4.1b / §4.3 |
| A4 IMP: the `long` conversion is missing, so a recorded value can exceed its spec value | as PM 1296 ruled (no new slot, not program scope): §4.0 "The `long` conversion" names the defect and its receiver `#11-webidl-integer-conversion-canonical` |
| A2 IMP-1: the tie cells do not tell the `seq` tie-break from the heap's push order | umbrella §5.1 "Forcing deadlines" (adversarial order); the forcing of §5.1–§5.4; §5.4 run in both push orders; M19, M20, M21 |
| A2 IMP-2: no state-shape paragraph for `seq` / `next_timer_seq` | §4.1 "State shape" |
| A1 MIN: the `vm/host/` write justified as "marshalling-free", which is not on the mandate's list | umbrella §1: the claim is withdrawn, and the helper takes the counter arithmetic out of `vm/host/` |
| A1 MIN: take-then-increment copied at three sites, one in `vm/host/` | adopted, §4.1 "Allocation helpers" (no behaviour change); it adds one item PR-1b gates — three for this PR, seven for the program (umbrella §1.1) |
| A2 MIN: the reversed comparison and the early placement are not recorded as mutants | M23 and M22 (§6) |
| A2 MIN, A3 MIN-3: a reading tie in the first drain of §5.1 / §5.2 | both force R to `early` before the first drain, as §5.3 does |
| A3 MIN-1: `seq` changes the reach of the narrowed bullet (umbrella §1 Out) | §4.2, last paragraph; umbrella §1 Out |
| A3 MIN-2: the id-wrap slot's trigger is consumed with no landing item | umbrella §6 (PR-3's landing); §9 |
| A3 MIN-4, A5 MIN: the headline Rev was not bumped (2.3 for 2.4 here; PR-1 and PR-2 likewise) | the three Status lines |
| A4 MIN: the condition's definition drops "same global and orderingIdentifier" | §4.0 "The condition" |
| A4 MIN: the examples need a nesting-level qualifier | §4.0: the converse example, the residue's examples, branch (i)'s |
| A4 MIN: the id wrap also misses step 3's "greater than zero" | the slot statement is widened in the umbrella only, as PM 1296 scoped it (umbrella §1 Out, §1.1, §6); the helper's doc names both halves (§2) |
| A5 MIN: the PR-A1 memo's §9 item 7 was not swept for (S) | that memo's §9 item 7 and §0.1 |
| A5 MIN: "(deadline, id)" and "`Ord for TimerEntry`" wording after this PR | umbrella §2 a×c, §4 D-2, §8; §9 here |
| A5 MIN: the `tests_timer.rs` estimate chain | PR-1 §7, PR-2 §7 and §8 here; this PR's cells go to a file of their own |
| A5 MIN: §9's controls hold only at `01426656` (PR-1 adds an inherent `impl TimerEntry`; a rev argument changes the output's prefix) | §9: each check runs on a checkout, with its control on this PR's base; the plan-base form is given separately |
| A5 MIN: does a one-shot fire take a `seq`? | §4.1 "Which fires take a `seq`": yes, unused |
| A5 MIN: the slot's close has no grep check and no close text | umbrella §6; §9 |
| A5 MIN: the CS lane's timer unit overlaps textually at the doc of `TimerEntry`'s `args` field | umbrella §1.1, CS-lane row |

### §0.2 The umbrella's full re-review at `67d6e0ee` — what Rev 3.1 folds (PM 1303 / PM 1305)

The record is held by the PM (`plan-review-pr1-slice-0c80d35c.md`, section "Umbrella FULL re-review at 67d6e0ee"):
CRIT 0 / IMP 6 / MIN ~20, not structural. The findings this memo carries (the rest are the umbrella's, its §0.3):

| Finding | Disposition here |
|---|---|
| U-1 (PM 1305): the synchronous `unhandledrejection` dispatch precedes the read | §4.0 (iii) names the open input with its receiver; §3 (iii) row |
| U-2: one list of what stays open in step 4.2 | §1 Out points to umbrella §1 Out's list; §2 re-arm comment row |
| U-5: the `// Readers:` comment goes stale with the new test file | §1 item 3, §2, §9 |
| U-6: the id-wrap slot's Where | `push_timer`'s doc (§2); umbrella §6 |
| Helper widening (PM 1305; A1 MIN): the entry's construction stays in `vm/host/` | §4.1 "Allocation helpers": `push_timer` constructs and pushes; constructions three → two (§4.1 "Assigned", §9); items PR-1b gates still three |
| A1 MIN: §4.1's lens line claimed more than the plan did | true now (§4.1) |
| A2 MIN: the state-shape paragraph gives no reason for the heap's VM-side home | §4.1 "State shape", *ECS* |
| A5 MIN: PM 1206's reason | §4.1 "Placement", §4.0 (iii): the reason superseded by PM 1296, the conclusion stands |
| A4 MIN: the engine-gated cell's binding | §5.2 (top-level, `iframe_depth` 0) |

### §0.3 R2 at `553c4db5` — what Rev 3.2 folds

The record is held by the PM (`plan-review-pr1-slice-0c80d35c.md`, section "PR-3 R2 at 553c4db5" and its aggregate):
CRIT 0 / IMP 1 / MIN 10, not structural, no fire-ordering finding; R1's CRIT and IMPs resolved. Every finding is
folded; none is declined.

| Finding | Disposition |
|---|---|
| A3 IMP: `push_timer` accepts any `Duration`, and the bound that keeps `Instant::now() + delay` from panicking is not its stated precondition | §2 `push_timer` row; §4.1 "Allocation helpers", *Precondition*; §9 "No overflow" |
| A1 MIN, A3 MIN, A5 MIN (1) (`pending_timeout_signals` doc): the pairing's `insert` and the stand-in callback stay in `vm/host/` (driver's seam decision, lens in the record) | the core helper `VmInner::push_abort_timeout` (NEW): §1 item 1, §2, §4.1 (helpers, lens, gating, assigned), §8, §9 (the `vm/host/` check covers `pending_timeout_signals`; one writer of the pairing); umbrella §1, §7. The enum callback that would remove the side map is not taken (the record) |
| A2 MIN: the spec-silent tie-break across orderingIdentifiers cites only level (1) | §2 tie-break row, §3 "different orderingIdentifier" row: level (2), one comparison for the one heap |
| A4 MIN (1): "step 9.7 ends with the microtask checkpoint" omits the report of a throwing handler | §2 `TimerEntry::seq` row, §3 §8.1.4.4 row, §4.0 "Three branches", §4.1 "Placement" (no order change) |
| A4 MIN (2): the `2**31` example has no nesting-level qualifier | §4.0 "The `long` conversion" |
| A4 MIN (3): startTime plus the delay is step 2 and step 3 | §2 `push_timer` row |
| A4 MIN (4): one `heading` / `dfn` command per cited § | §2, the provenance paragraph |
| A5 MIN (1): rows missing for the docs the move falsifies | §1 item 3; §2 rows for `vm/host/abort_statics.rs`'s module doc, the native's doc, the overflow and placeholder comments, `schedule_timer`'s doc, `pending_timeout_signals`' doc, the module doc's "`impl VmInner` block below" |
| A5 MIN (2): `next_timer_id`'s doc says "Monotonically-increasing" | §2 row; §9's id-wrap check covers `vm/mod.rs` |
| A5 MIN (3): the P0a-1 coupling names only `vm/natives_timer.rs` | §0 "File coupling with P0a-1"; umbrella §6 (the site by function name) and §7 |
| A3 note (out of axis): "(R1 A3-2 / A5-3; R2 F17)" in §8 and "(R1 A3-3)" in the umbrella | both are the umbrella's own reviews (plan-review R1 at `5df42aa4`, R2 at `daa83752`; umbrella §0.3 Rev 2 / 2.2): named so in §8 and umbrella §1 Out |

### §0.4 PM 1321 and the focused re-check of `553c4db5..6c6220cf` — what Rev 3.3 folds

**PM 1321** (decision, option (c)): the `AbortSignal.timeout` id-space defect gets the slot
`#11-abortsignal-timeout-shares-timer-id-space` (owner VM P4, registered by the PMO) and a planned cadence slice, PR-4,
after this PR (umbrella §5). The defect against the spec: DOM §3.2 `timeout(milliseconds)` method steps, step 3, runs
HTML §8.7 run steps after a timeout, which takes a fresh timerKey (step 1) and writes only the map of active timers
(step 3); `clearTimeout(id)` removes only from the map of setTimeout and setInterval IDs. At `01426656`
`AbortSignal.timeout` takes its id from `next_timer_id` and enters `active_timer_ids` (`vm/host/abort_statics.rs:75-77`),
so `cancel_timer` (`vm/natives_timer.rs:221-231`) cancels it — a fresh VM running
`const s = AbortSignal.timeout(0); clearTimeout(1);` never aborts `s`. This PR moves those lines into
`push_abort_timeout` and keeps the behaviour (§7); its docs name the defect, its slot and PR-4, and claim no
setTimeout/setInterval id for the abort path. Related slots: `#11-abortsignal-timeout-retention`,
`#11-vm-timer-id-wrap-collision`.

| Finding / ruling | Disposition |
|---|---|
| PM 1321: the abort path's id is no setTimeout/setInterval id | §2 `push_timer` row ("alike" removed), `push_abort_timeout` row, `next_timer_id` row; §1 Out; §4.1 "Where it lives"; §7 |
| re-check MIN-1: the P0a-1 coupling omits `vm/host/abort.rs` (four lines removed above the §9 cite `:744`) | §0 "File coupling with P0a-1" (P0a-1 now landed as `c74d6db8`); umbrella §7 |
| re-check MIN-2: `pending_timeout_signals`' GC contract says "traced in `mark_roots`", false at base; the stand-in's reachability after a cancel unstated | §2 `pending_timeout_signals` row and `push_abort_timeout` row |
| re-check MIN-3: "step 9.7 ends with the microtask checkpoint" in umbrella §4 D-1 | umbrella §4 D-1 (wording only; this memo's sites were folded in Rev 3.2, §0.3 A4 MIN (1)) |

Lens (PM 1321): TODO 先送り禁止 → the defect has a receiver and a scheduled slice; Edge-dense → PR-4's own plan, not a
fifth axis on this PR; One issue, one way / Ideal over pragmatic → fixed inside the program, at the site this PR makes
local (`push_abort_timeout`).

## §1. Scope

**In** (in `vm/natives_timer.rs` unless named):

1. **Start order**: `TimerEntry::seq` (NEW), `VmInner::next_timer_seq` (NEW), the helpers `VmInner::push_timer`
   (builds and pushes every first-schedule entry), `VmInner::take_timer_seq` (NEW) and
   `VmInner::push_abort_timeout` (NEW, `engine` only: `AbortSignal.timeout`'s call of `push_timer` and its
   `pending_timeout_signals` entry, so `vm/host/abort_statics.rs` only marshals; Rev 3.2), the `seq`'s assignment at
   every `TimerEntry` construction, and the heap's key by `seq`: `TimerKey`'s second field and its `Ord` (§4.1). The three items PR-1b
   gates that this PR adds (`VmInner::next_timer_seq`, its init, and the `impl VmInner` block holding the helpers; the
   field `seq` goes with `TimerEntry`'s own gate, PM 1288; `push_abort_timeout` is inside the block under the `engine`
   gate of its own, so it is not one) and their gate rule are in §4.1.
2. **The read point's second value**: `drain_timer_fire_checkpoint` returns the re-arm `seq` with PR-2's `Instant`,
   both taken between its microtask drain and its task drain (§4.1 "Placement").
3. **Doc / comment rewrites** (cite strings in §2): the tie-break comment above the comparison (`:35-37` at
   `01426656`, moved onto `TimerKey`'s `Ord` by PR-1: "`id` is the tiebreaker for FIFO behaviour"); the fire-order
   sentence of the re-arm decision comment, where PR-1 and PR-2 name (f)'s open parts as defects with this PR as
   receiver (it becomes the statement of the order, and names what is left with its receivers); and the id-wrap
   qualifier PR-1 puts on "ends at the first re-arm it made" in `drain_timers`' doc and the stop's comment (PR-1 §1
   item 3, §2): with the key `(deadline, seq)` the keys of live entries are distinct without any assumption on ids
   (§4.1 "The key"), so the clause and its pointer to `#11-vm-timer-id-wrap-collision` go from those two comments. The
   slot stays (cancellation, and step 3's "greater than zero"), and the defect stays named in code at the id's
   allocation, in `push_timer`'s doc (§2). Also the `// Readers:` census comment above the gated `impl VmInner`
   (`:258-266` at `01426656`): it names the test files that read the drain (`tests_timer`,
   `tests_timer_checkpoint_gc`), and this PR's cells add a third, `tests_timer_fire_order`, which goes engine-only
   with the others when PR-1b gates the surface (umbrella §6). And the docs and comments whose text the move of the
   scheduling into `push_timer` / `push_abort_timeout` makes false or ambiguous (§2, one row each; R2 A5 MIN (1),
   (2)): in `vm/host/abort_statics.rs` the module doc (`:12-16`), the native's doc (`:52-57`), the overflow comment
   (`:65-66`) and the placeholder comment (`:70-74`, which moves into `push_abort_timeout`'s doc); in
   `vm/natives_timer.rs` the module doc's "the `impl VmInner` block below" (`:7`) and `schedule_timer`'s doc
   (`:102-105`); in `vm/mod.rs` the docs of `pending_timeout_signals` (`:1362-1369`) and `next_timer_id` (`:2631`).
4. **Cells**: the tie cell, the placement cell, the two-interval tie cell and the cross-drain tie cell (§5), in
   `vm/tests/tests_timer_fire_order.rs` (NEW; §8).

**Out** (here): termination, the drain's stop and their cells (PR-1); the re-arm clock and its cells (PR-2); what
stays open in step 4.2, umbrella §1 Out's one list — the residue (nesting defects (a) / (b),
`#11-vm-timer-nesting-level-clamp`; the `long` conversion, `#11-webidl-integer-conversion-canonical`) and the open
inputs (custom element reactions, `#11-ce-reactions-method-scope-drain`; `unhandledrejection`,
`#11-unhandledrejection-dispatch-target`), whose cases are §4.0 (ii) / (iii); `AbortSignal.timeout`'s id in the
setTimeout/setInterval id space, a defect against DOM `timeout(milliseconds)` step 3 / HTML run steps after a timeout
(`#11-abortsignal-timeout-shares-timer-id-space`), which the cadence slice PR-4 fixes after this PR (PM 1321, §0.4;
this PR moves the lines unchanged into `push_abort_timeout`); everything the umbrella's §1 lists as Out.

## §2. Cite strings per new or rewritten site

| Site | Cite it carries |
|---|---|
| the tie-break comment above `TimerKey`'s `Ord` (`:35-37` at `01426656`) | "HTML §8.7 run steps after a timeout, step 4.2": an invocation waits for the invocations with the same global and orderingIdentifier that started before it with milliseconds ≤ its own (the spec's milliseconds; the comment states the condition and its relation to the recorded deadlines as §4.0 does, not a variant of it) — hence ties break by `seq` (start order), not `id` (a re-armed interval keeps its old id). `AbortSignal.timeout` passes its own orderingIdentifier ("AbortSignal-timeout", DOM §3.2 `timeout(milliseconds)` method steps, step 3), so the spec leaves its order against `setTimeout` / `setInterval` entries free; one tie-break for every entry is conforming (level (1) of the grounds' order, CLAUDE.md "Design philosophy": the spec is silent here) and is the one level (2) picks: one comparison for the one heap, where a tie-break split by orderingIdentifier would put two orders in one `Ord` (One issue, one way; the same argument as §4.1 "Gating") |
| `TimerEntry::seq` doc (NEW) | the start order of the run-steps-after-a-timeout invocation the entry stands for, taken where the invocation starts: in `push_timer` for `schedule_timer` / `AbortSignal.timeout`; for a re-arm, at the `rearm_start` read inside `drain_timer_fire_checkpoint` — after the microtask drain that ends "HTML §8.7 timer initialization steps, step 9.7" (with the checkpoint, or, for a throwing handler, with the report after it, Web IDL invoke a callback function step 13.6.2; `#11-html-report-an-exception`) and before any later task, which is where step 9.11's re-run starts (the read's own comment carries the Web IDL / "clean up after running script" cites, PR-2 §2). No claim that anything pops the heap (the field compiles in `default`, where nothing drains) |
| `VmInner::next_timer_seq` doc (NEW) | no spec cite: the next `TimerEntry::seq`; advanced only by `take_timer_seq`, never reset (not on `Vm::unbind` either) and never reused; true in every configuration it compiles in (the PR-1 §2 rule for a timer field's doc) |
| `VmInner::take_timer_seq` doc (NEW) | no spec cite (VM-defined): returns the counter and advances it; the only reader and writer of `next_timer_seq` |
| `VmInner::push_timer` doc (NEW) | "HTML §8.7 timer initialization steps, step 3" for the id, with the **defect against the spec** the base carries and this PR does not change: the id comes from a wrapping counter, so after 2^32 − 1 schedules it can be 0 (not "greater than zero") or an id still in use; receiver `#11-vm-timer-id-wrap-collision`. The `seq` is the invocation's start order (the row above). The deadline: step 13 starts run steps after a timeout; the deadline is startTime (run steps after a timeout, step 2), read here as `Instant::now()`, plus the delay (step 3), which the caller converted. **Precondition** (VM-defined; R2 A3 IMP): `delay` ≤ `MAX_DELAY_MICROS` microseconds, the bound under which `Instant::now() + delay` cannot overflow and panic (the bound's doc, `:73-79`); `push_timer` does not clamp, and every caller passes a `delay` from `clamp_delay_to_duration` (`:93-100`), which saturates at that bound — `schedule_timer` (`:136`) and, through `push_abort_timeout`, `AbortSignal.timeout` (`vm/host/abort_statics.rs:67`) (§4.1, §9). States that the function is the one place a first schedule's entry is built and pushed: for `setTimeout` / `setInterval`, and for `AbortSignal.timeout` through `push_abort_timeout` (its own orderingIdentifier, DOM §3.2 `timeout(milliseconds)` method steps, step 3). The id it returns is a setTimeout/setInterval id for the first two only: that `AbortSignal.timeout`'s entry takes its id from the same counter and enters `active_timer_ids` is a **defect against** DOM §3.2 `timeout(milliseconds)` step 3 → HTML §8.7 run steps after a timeout (a fresh timerKey, step 1, written only to the map of active timers, step 3; `clearTimeout(id)` removes only from the map of setTimeout and setInterval IDs), so `clearTimeout` can cancel it; slot `#11-abortsignal-timeout-shares-timer-id-space`, fixed by the cadence slice PR-4 (PM 1321) |
| `VmInner::push_abort_timeout` doc (NEW, `#[cfg(feature = "engine")]`) | "DOM §3.2 `timeout(milliseconds)` method steps, step 3": run steps after a timeout given the signal's global and "AbortSignal-timeout" — scheduled through `push_timer` like every first schedule (its precondition on `delay` is this function's too). Its id is taken from `next_timer_id` and enters `active_timer_ids` (as at base, `vm/host/abort_statics.rs:75-77`), so `clearTimeout(id)` (`cancel_timer`, `vm/natives_timer.rs:221-231`) cancels it: a **defect against** that step 3 and HTML §8.7 run steps after a timeout (a fresh timerKey, step 1, entered only into the map of active timers, step 3; `clearTimeout` removes only from the map of setTimeout and setInterval IDs) — slot `#11-abortsignal-timeout-shares-timer-id-space`, fixed by the cadence slice PR-4 (PM 1321). Records the pairing, the timer id → the signal, in `pending_timeout_signals`, which the drain, `clearTimeout` and the GC read; this is the map's only writer. **The stand-in** (VM-defined; the text of `vm/host/abort_statics.rs:70-74`, moved here): the entry's callback slot carries the signal itself, so no native function is allocated for it, and it is never dispatched — the drain looks the id up in `pending_timeout_signals` before it would invoke a callback and takes the internal abort path instead (`:373-377` at `01426656`; a cancelled entry is dropped before that, `:348-359`), so the slot is read only as a GC edge to the signal. **Reachability** (VM-defined): the heap entry's callback slot keeps the signal reachable until the entry pops — `mark_roots` marks every `timer_queue` entry (`vm/gc/roots.rs:431-433` at `01426656`) — including after a `clearTimeout` that cancels it: `cancel_timer` removes the map entry at once, but the cancelled heap entry stays until the drain pops it (relates to `#11-abortsignal-timeout-retention`); while the map holds the id, `keepalive_survivors` keeps the signal as well (the `pending_timeout_signals` row) |
| `vm/host/abort_statics.rs` module doc (`:12-16`) | rewritten (no new cite): the factories compose the signal's allocation, the scheduling of `timeout(ms)` through the core `VmInner::push_abort_timeout`, and the engine-independent "create a dependent abort signal" of `elidex_dom_api::abort`; "timer scheduling" is no longer this file's |
| `native_abort_signal_static_timeout`'s doc (`:52-57`) | rewritten (its DOM §3.2 cite kept): the timer is scheduled by `VmInner::push_abort_timeout`, in place of "managed via `VmInner::pending_timeout_signals`"; on fire the VM aborts the signal without invoking any JS callback (unchanged) |
| the overflow comment above the clamp (`vm/host/abort_statics.rs:65-66`) | rewritten (no spec cite): the shared `clamp_delay_to_duration` is what meets `push_abort_timeout`'s (and `push_timer`'s) precondition, so `AbortSignal.timeout(Number.MAX_VALUE)` cannot overflow the deadline; the sum itself is no longer in this file |
| the placeholder comment (`vm/host/abort_statics.rs:70-74`) | removed with the lines it stood over; its content, the stand-in, is `push_abort_timeout`'s doc (the row above) |
| `vm/natives_timer.rs` module doc, "the `impl VmInner` block below" (`:7`) | rewritten (no new cite): "the drain methods of the gated `impl VmInner` block below (the one under the `// Readers:` comment)" — this PR adds a second, ungated `impl VmInner` block, the helpers' |
| `schedule_timer`'s doc (`:102-105`) | rewritten (no new cite): it converts the handler, the delay and the interval period and schedules through `push_timer`, which allocates the id and the `seq` and builds and pushes the entry ("allocates an id, pushes a `TimerEntry`" is `push_timer`'s now); the `repeat` sentences are kept |
| `VmInner::pending_timeout_signals` doc (`vm/mod.rs:1362-1369`) | rewritten (no spec cite; false at base: the id is not "returned by `schedule_timer`", and the callback slot holds no "sentinel no-op function"): keyed by the timer id `push_abort_timeout` allocates through `push_timer`; the callback slot carries the signal itself, never dispatched, and the drain consults this map before it would invoke the callback; the "PR5a C8 plumbing" tag goes. The GC contract (`:1371-1380`) is also false at base in its first bullet: the values are not "traced in `mark_roots`" (`mark_roots` says so itself, `vm/gc/roots.rs:442-447` at `01426656`) — the signal is kept by `keepalive_survivors` (`vm/gc/keepalive.rs:282`), which `collect_garbage` calls between `mark_roots` and `trace_work_list` (`vm/gc/collect.rs:1231`); the rewrite says so. Its other two bullets (removal on fire / cancel, the sweep's prune) stay |
| `VmInner::next_timer_id` doc (`vm/mod.rs:2631`) | rewritten (no new cite): "Monotonically-increasing IDs returned by `setTimeout` / `setInterval`" is false — the counter wraps, and `AbortSignal.timeout` takes ids from it too (a defect against the spec, `#11-abortsignal-timeout-shares-timer-id-space`, PR-4; the `push_abort_timeout` row). Now: the next timer id, taken and advanced (`wrapping_add`) only by `push_timer`; it wraps after 2^32 − 1 schedules, the defect `push_timer`'s doc names (`#11-vm-timer-id-wrap-collision`) |
| `drain_timer_fire_checkpoint`'s doc and its read comment (as PR-2 left them) | the returned pair: the `seq` is taken with the clock, at the same point and for the same reason (PR-2 §2's cites, unchanged); a fire that does not re-arm leaves it unused |
| `drain_timers`' doc and the stop's comment (as PR-1 left them) | drop the id-wrap qualifier on "ends at the first re-arm it made" (no new spec cite; VM-defined, as PR-1 wrote it): the `seq` key is unique among live entries (§4.1) |
| the re-arm decision comment (as PR-2 left it) | drops PR-1's / PR-2's sentence naming (f)'s open parts as defects with this PR as receiver; keeps their cites (9.9–9.12 with PR-1's cancellation sentence; the held re-arm within its step-4.1 wait); states that a re-arm is ordered from its `seq` and deadline on; names what is left as **defects against the spec**, each with its receiver: "run steps after a timeout, step 4.2" where the recorded values do not preserve the spec's ≤ — from the unconditional floor and the missing nested clamp, `#11-vm-timer-nesting-level-clamp`; from the `timeout` not being converted to a `long`, `#11-webidl-integer-conversion-canonical` — and points to the read comment for the two open inputs (reactions, `unhandledrejection`; PR-2 §2), so the comments name umbrella §1 Out's list once |
| the `// Readers:` comment (`:258-266` at `01426656`) | no spec cite (VM-defined census): adds `tests_timer_fire_order` beside `tests_timer` and `tests_timer_checkpoint_gc` among the test readers that go engine-only with the timer surface |

Step numbers read with `webref body html timer-initialisation-steps`, `webref body html run-steps-after-a-timeout`,
`webref body html event-loop-processing-model`, `webref body html clean-up-after-running-script`, `webref body webidl
invoke-a-callback-function`, `webref body html notify-about-rejected-promises` and `webref body dom
dom-abortsignal-timeout`. Section numbers and titles, one command per cited § (re-run 12-01 with
`.claude/tools/webref`; each prints the title the cite uses): `webref heading html 8.7` (Timers), `webref heading
html 8.1.4.4` (Calling scripts), `webref heading html 8.1.4.7` (Unhandled promise rejections), `webref heading html
8.1.7.3` (Processing model), `webref heading webidl 3.2.4.5` (long), `webref heading webidl 3.2.4.9` (Abstract
operations), `webref heading webidl 3.12` (Invoking callback functions), `webref heading dom 3.2` (Interface
AbortSignal). Which § holds an algorithm this memo cites by name: `webref dfn dom 'timeout(milliseconds)'` (DOM §3.2),
`webref dfn html 'perform a microtask checkpoint'` (HTML §8.1.7.3), `webref dfn html 'clean up after running script'`
(§8.1.4.4), `webref dfn html 'notify about rejected promises'` (§8.1.4.7), `webref dfn html 'run steps after a
timeout'` and `webref dfn html 'timer initialization steps'` (both §8.7); Web IDL's "invoke a callback function" has
no `dfn` hit, so its § comes from `heading webidl 3.12` above (PR-2 §2).

## §3. Spec coverage map

Generated with `.claude/tools/webref coverage-map html 8.7 html 8.1.7.3` (both verified); the §8.1.4.4 row was added
by hand in Rev 3.0 (`webref dfn html "clean up after running script"`, `webref body html
clean-up-after-running-script`). Labels and anchors as in the umbrella's §3. The step-4.2 rows are this memo's (the
umbrella's §3 points here); they are split by branch.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 13 | first schedule: run steps after a timeout starts | `schedule_timer` calls `push_timer` (in place of its construction, `:156-166`), which allocates the id and the `seq`, reads the deadline and pushes | ✓ | yes |
| WHATWG HTML §8.1.4.4 Calling scripts | clean up after running script, step 3 | the microtask checkpoint of step 9.7 (its last act, or, for a throwing handler, followed by the report, Web IDL invoke a callback function step 13.6.2) | `drain_microtasks` in `drain_timer_fire_checkpoint` (unchanged): a timer one of the callback's microtasks creates takes its `seq` there, before the re-run's | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → the re-run starts | the re-run's `seq` is taken at the `rearm_start` read (PR-2's): inside `drain_timer_fire_checkpoint`, after the microtask drain and before the task drain; it is returned with the clock and carried to the re-arm push | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | (ii) the other timer started before R's re-run | the heap's `Ord` (`:38-45` at `01426656`; `TimerKey`'s since PR-1) by deadline, then `seq`: on PR-2's clock `deadline_U ≤ deadline_R`, and a tie pops U (§4.0 d×f; §5.1, §5.2, §5.4; M10, M11, M22). Before this PR: a defect at base and under PR-1; under PR-2 open on the equal deadline. Residue, out: a `timeout` recorded above its `long` value (`#11-webidl-integer-conversion-canonical`). Open input, out: a timer created by a custom element reaction (`#11-ce-reactions-method-scope-drain`) | ✓ (the residue and the open input are out, umbrella §1 Out, §4.0) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | (iii) the other timer started after R's re-run | `Ord` by `seq`, R's taken at the read: a tie pops R (§4.1 "Placement"; §5.2, M12; against another interval's re-arm, §5.3). Before this PR: held at base and under PR-1; under PR-2 open on an equal deadline against an older-`id` re-arm. Residue (recorded values that do not preserve the spec's ≤): nesting defects (a) / (b) and the `long` conversion, out. Open input, out: a V created by an `unhandledrejection` listener, which the VM dispatches before the read and the spec in a later task (`#11-unhandledrejection-dispatch-target`; §4.0 (iii)) | ✓ (the residue and the open input are out, umbrella §1 Out, §4.0) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | (i) as (iii), and due in the drain that re-ran R | closed by PR-1's stop (PR-1 §1.3; PR-1 §4.4, M6): the drain ends at R's re-arm when it is the head. This PR changes no line of the stop or of the `first_rearm` update: both compare `TimerKey`s through its `Ord`, so from this PR on the tie that picks the head, and the first re-arm, is decided by `seq` (§4.2) | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | a different orderingIdentifier ("AbortSignal-timeout") | no constraint in the spec (level (1) silent); level (2) picks one comparison for the one heap, so these entries take the same `seq` tie-break (One issue, one way; §4.1 "Gating", §2 tie-break row). `AbortSignal.timeout` calls `push_abort_timeout` (in place of its id arithmetic, its map entry and its construction, `vm/host/abort_statics.rs:75-87`), which calls `push_timer` like every first schedule | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | step 2 (a later task) | a task that runs after the timer task | `drain_tasks` in `drain_timer_fire_checkpoint` (unchanged): a timer such a task creates takes its `seq` after the re-run's | ✓ | yes |

**Breadth**: K=1 spec, M=8 rows. **Split decision**: single PR (a slice under the umbrella).

### §3.1 User-input touch audit

Umbrella §3.1. The delays, the callbacks and what they schedule are page-controlled. The tie-break changes only the
order of entries with equal deadlines; a page-chosen delay cannot reorder others.

## §4. Design

### §4.0 The fire-order invariant (f) (the program's one statement; PM 1222 Q1)

**(f) Fire order** — HTML run steps after a timeout, step 4.2: an invocation waits for the invocations with the same
global and orderingIdentifier that started before it and whose milliseconds are ≤ its own
(`webref body html run-steps-after-a-timeout`). Its mechanism is this PR's (§4.1). PR-1 and PR-2 each leave part of
it open, as named per branch below, and cite it as an open defect against step 4.2 with this PR as the receiver
(PM 1212).

**The condition, stated once for the program** (the other sites point here): for two invocations X and Y of run steps
after a timeout with the same global and the same orderingIdentifier, X *meets the condition against* Y when X started
before Y and the spec's `X.ms ≤ Y.ms`; step 4.2 then orders X first. Invocations with different orderingIdentifiers
are not related by it (`AbortSignal.timeout` against `setTimeout` / `setInterval`, §3). The milliseconds compared are
the spec's, each invocation's `timeout` after timer initialization steps 5–6 (`webref body html
timer-initialisation-steps`). The VM's recorded values differ from them by the kind of invocation, not by the API. A
**re-arm** (an interval's re-run, step 9.11) records `repeat`, which is `max(timeout, 4 ms)`: the unconditional floor
(nesting defect (b), umbrella §1.1) applies to `repeat` only (`:144-152`). A **first schedule** (`setTimeout`, or
`setInterval`'s first run: `schedule_timer`'s `delay`, `:161`) records the unclamped `timeout` (defect (a): step 6's
clamp is missing), so its recorded value is ≤ its spec value. Hence, for a re-arm R and any invocation X, the spec's
`X.ms ≤ R.ms` implies recorded `X ≤ R`: X's `timeout` ≤ spec X ≤ spec R ≤ `max(R's timeout, 4 ms)`, which is what R
records; a recorded value is monotone in its `timeout` (`clamp_delay_to_duration`, `:93-100`); and the floor raises a
re-arm X only to the 4 ms that R records at least. This is the direction branch (ii)'s closure uses. The converse
fails (`setInterval(f, 2)` against `setTimeout(g, 3)`, both at a timer nesting level ≤ 5, where step 6 clamps neither:
recorded 4 > 3, spec 2 < 3). Where the spec's milliseconds do not meet the condition, step 4.2 orders nothing and
either order conforms.

**The `long` conversion** (R1 A4 IMP; PM 1296: not a new slot and not this program's scope). The chain above takes
"X's `timeout`" to be the spec's. In the spec it is the IDL `long` the method receives — `long setTimeout(TimerHandler
handler, optional long timeout = 0, any... arguments)`, and the same for `setInterval` (`webref idl html
WindowOrWorkerGlobalScope`) — converted before the algorithm runs by Web IDL §3.2.4.5 long, step 1, `ConvertToInt(V,
32, "signed")` (`webref body webidl js-long`), whose steps 8–11 return +0 for NaN and ±∞, take IntegerPart, reduce
modulo 2^32 and wrap into the signed range (Web IDL §3.2.4.9 Abstract operations; `webref body webidl
abstract-opdef-converttoint`). `schedule_timer` does not convert: it records `ToNumber(timeout)` through
`clamp_delay_to_duration` (`:127-136`, `:93-100`), which keeps the fraction and saturates. So a fractional `timeout`
(`10.9`: spec 10, recorded 10.9 ms) or one outside the `long` range (`2**32 + 5`: spec 5; `2**31`: spec −2^31, then 0
by step 5, and 4 by step 6 when the timer nesting level is > 5; both recorded at their full value) is recorded **above** its spec value. Then "recorded X ≤ spec X" fails
for a first schedule X, the chain fails with it, and branch (ii) stays open for that input under every PR of this
program: for `setInterval(f, 10)` whose callback calls `setTimeout(g, 10.9)`, the spec's 10 ≤ 10 orders g first, while
the VM records 10.9 > 10 and can fire f's re-run first. On R's side the same missing conversion records R above its
spec value, which adds to branch (iii)'s residue (`setInterval(f, 10.9)` against a later `setTimeout(g, 10)`: spec 10
≤ 10, recorded 10.9 > 10). A defect against Web IDL's `long` conversion, at base. Receiver:
`#11-webidl-integer-conversion-canonical` (existing; owner L3). Until that slot lands, a fractional or out-of-range
`timeout` is recorded above its spec value and (ii) stays open for that input.

**The order the VM fires in**: the heap pops by deadline, then by the tie-break (`Ord`, `:38-45`) — ascending `id`
at base, under PR-1 and under PR-2; the start-order `TimerEntry::seq` (NEW) under this PR. From PR-1 on, a drain
ends at the first re-arm it made, when that is the head (PR-1 §1.1), so a drain is a prefix of that one order and
nothing is held outside it.

**Three branches** reach step 4.2. Each is defined by when the other timer started relative to R's re-run, R being an
interval. The re-run starts at step 9.11: after step 9.7, which ends with the microtask checkpoint of the handler's
clean-up (or, for a throwing handler, with the report after it, Web IDL invoke a callback function step 13.6.2; `#11-html-report-an-exception`), and before any later task (umbrella §0.1 P2; up to Rev 2.4 this memo had that checkpoint after the re-run).
So what R's callback and its microtasks create started before the re-run, and what later tasks create started after
it. The instance named with each branch is its reachable example, not its definition.

- **(ii) started before R's re-run** — a timer U that meets the condition against R: step 4.2 orders U first.
  Instances: U created inside R's callback, or in a microtask that callback queued; also a timer that existed before R
  fired (a script's `setTimeout`; §5.4). A defect at base and under PR-1, which ordinary page code reaches (d×f).
  Under PR-2 the re-arm clock gives `deadline_U ≤ deadline_R`; what stays open is the equal deadline (equal recorded
  values and equal readings), where `id` puts R first whenever U was created after R was. Closed by this PR's `seq`.
  Two inputs stay open under every PR, each a defect with its own receiver: a `timeout` recorded above its `long`
  value ("The `long` conversion" above), and a U created by a custom element reaction that R's callback queued — the
  spec runs that reaction inside step 9.7, the VM after the read (umbrella §4 D-1;
  `#11-ce-reactions-method-scope-drain`).
- **(iii) started after R's re-run** — a timer V against which R meets the condition: step 4.2 orders R first.
  Instances: V created by a later task — in the VM, a task the per-fire checkpoint drains after R's microtasks
  (`drain_tasks`: the `message` listener of a `postMessage` R's callback made), or the callback of another timer that
  fires after R, in the same drain or a later one. Held at base and under PR-1 wherever the recorded values preserve
  the condition (R's deadline is anchored on its old one, which in the shell precedes V's start; an equal deadline
  goes to R's older `id`, or, against another interval's re-arm, to the one that popped first, whose re-run also
  started first). **Under PR-2 one equal-deadline case opens**: V = the re-arm of another interval S whose `id` is
  older than R's, re-run after R's with an equal reading and an equal recorded repeat; `id` pops S first although R's
  re-run started first (cell: §5.3). Under this PR it holds by construction (up to the open input below) because the re-arm's `seq` is taken at the
  `rearm_start` read (PM 1206's conclusion; its reason is superseded and the read point is PM 1296's, §4.1
  "Placement"), where the re-run starts: after the microtask drain and
  before the task drain. Taken later — at the push, after the task drain — it would put a task-created V first on a
  tie (M12). Taken earlier — before the microtask drain — it would put R before a microtask-created U on a tie, which
  breaks branch (ii) (M22). §5.2 guards both on one tie. **Residue**: where the recorded values do not preserve the
  condition (recorded R > recorded V while the spec's `R.ms ≤ V.ms`), V's deadline can precede R's and V fires first,
  at base as under every PR. The nesting slot receives two of its sources (umbrella §1.1): defect (b) on R's side
  (`setInterval(f, 2)` in its first five re-runs, then `setTimeout(g, 3)` from a later task at a timer nesting level ≤
  5: spec 2 ≤ 3, recorded 4 > 3), and defect (a) on V's side (R = `setInterval(f, 4)`; V a `setTimeout(g, 0)` first
  scheduled at nesting level > 5, whose spec value is 4 and recorded value 0). The third source is the `long`
  conversion on R's side, with its own receiver (above). **One input stays open under every PR** (PM 1305), as the
  reactions do in (ii): a V created by an `unhandledrejection` listener. R's callback, or a microtask it queued,
  rejects a promise with no handler; the spec's microtask checkpoint (HTML §8.1.7.3 perform a microtask checkpoint), step 4, calls notify about rejected promises (§8.1.4.7),
  whose step 4 queues a global task to fire the event (`webref body html notify-about-rejected-promises`), so the
  listener runs after R's re-run and V started after it. The VM fires the event at the end of `drain_microtasks`
  (`process_pending_rejections`, `vm/natives_promise.rs:292`), before the read: V's `seq` and start reading are
  below R's, so with R.ms ≤ V.ms V's deadline can still precede R's (by up to the time from V's start to the read)
  and a tie goes to V: V can fire first although step 4.2 orders R first. A defect against notify about rejected promises, step 4, at base; receiver
  `#11-unhandledrejection-dispatch-target`, its timing facet (umbrella §4 D-1: the read point does not move).
- **(i) (iii)'s due-in-the-same-drain subcase** (c×f) — T started after R's re-run, in the drain that re-ran R, and is
  due in that drain: T created by the callback of another timer that fires later in that drain (PR-1 §4.4's cell), or
  by a task R's checkpoint drains. R cannot fire in the drain that re-ran it (termination, umbrella §2 (c)); where R
  meets the condition against T, T must then not fire in it either. Per tree:
  - **base**: absent. Nothing waits: a due re-arm is back in the heap and fires in the same drain, in heap order (the
    catch-up PR-1 removes).
  - **PR-1**: closed by construction. R's re-arm is in the heap and the drain does not fire a re-arm it made; where
    `Ord` puts it before T the drain ends at it and T waits with it — by T's own step 4.2 until R's re-run completes,
    where R meets the condition against T; only T's wait past that completion is its step 4.3 (PR-1 §1.3). `Ord` puts
    R first wherever the recorded deadlines do, and a tie goes to R's older `id`: T, a first schedule made after R's
    re-run, has the newer one (until `next_timer_id` wraps, `:157`: the id-wrap defect,
    `#11-vm-timer-id-wrap-collision`, umbrella §1 Out). If T is itself a re-arm made by the drain, it does not fire in
    it either; the order of the two in the next drain is (iii).
  - **PR-2**: the same, on the re-arm clock (`deadline_R = rearm_start + repeat ≤` T's start plus T's recorded value
    wherever recorded R ≤ recorded T; T starts after R's read).
  - **this PR**: the same; the tie that picks the head is decided by `seq`, R's taken at the read, so it no longer
    rests on the order in which ids were allocated (§4.2).
  - What fires T before R on every tree is the residue: R = `setInterval(f, 0)` records 4 ms, T = `setTimeout(g, 0)`
    records 0 ms (spec 0 for both while the timer nesting level is ≤ 5) and is due on a reading tie (its `Instant`
    reading equals the drain's `now`; every reading taken during a drain is ≥ `now`), while R by its recorded value is
    not due. That is defect (b), the nesting slot's, not a wait this program introduces. (PR-1 Rev 2.0's pending list
    did introduce one — a due R held outside the heap while T fired; PM 1222 replaced the list.)

**(f)'s pairs with the other invariants** (owner PR in brackets; the pairs among (a)–(e) are umbrella §2):

| Pair | Intersection |
|---|---|
| c × f | [PR-1] branch (i): the drain's stop is a cut in the one order, so termination holds nothing outside it. (c) and (f) are kept by the same test (the head against the drain's first re-arm). The re-arm's own hold is VM-defined (termination) and lies within its new invocation's step-4.1 wait. The due entries behind it divide (PR-1 §1.3 "Which wait is which"): one that started before R's re-run, or after it with no step-4.2 relation to it, waits by its own step 4.3 (lateness); one that started after R's re-run and against which R meets the condition waits by its own step 4.2 until R's re-run completes — that is branch (i)'s order, which the stop gives — and only its wait past that completion is its own step 4.3. **When the nesting slot lifts the floor** (re-check #2 A5 MIN-3 / MIN-4; re-check #3 A3 MIN-4, A5 MIN-1): a 0 ms re-arm can then be due in the drain that made it, in the shell, on a reading tie, and the stop is what holds its order — R's deadline is its start reading, a later-started T's is a later or equal one, and a tie goes to R. The stop is on main from the stacked landing of PR-1 and PR-2 (umbrella §5; PR-1 never reaches main alone), the landing that narrows the nesting slot (umbrella §6), so lifting the floor needs no order against this PR. The nesting slot's obligations: re-run PR-1 §4.4's cell with M1 and M6 — a regression check only, since its 10 ms delays never meet the floor — and add the 0 ms variant PR-1 §4.4 specifies, with both outcomes (green, `'R,X'`; `'R,X,T'` under M6). The equal-deadline cases of (ii) and (iii) are open until this PR with the floor or without it |
| d × f | [PR-2's clock, this PR's tie-break] branch (ii) (condition: above): U = a timer created inside interval R's callback, or in a microtask that callback queued, at `t_U`, meeting the condition against R, so step 4.2 orders U first. At base and under PR-1, R's deadline is `entry.deadline + repeat`, so R fires first whenever that is below U's deadline `t_U` + U's recorded delay (for equal recorded values: whenever the callback runs after R's own deadline, which ordinary page code reaches), and on an equal deadline too (R's older `id` wins). Under PR-2: `t_U ≤ rearm_start` (monotonic `Instant`; the read follows the callback and the drain of its microtasks) ∧ recorded U ≤ recorded R (implied by the condition, for a `timeout` recorded at its `long` value) ⇒ `deadline_U ≤ rearm_start + repeat = deadline_R`, strictly where recorded U < recorded R (PR-2 §4.3 pins that, for the callback and for the microtask); on an equal deadline `id` still decides, open until this PR. Under this PR, on a tie `seq_U < seq_R` (U's `seq` is taken in `push_timer`, inside step 9.7; R's at the `rearm_start` read, after the microtask drain), so U pops first |
| e × f | [PR-1 / PR-2 / this PR] PR-1's forced cells (PR-1 §4.3) rely on A popping before B at an equal forced deadline: A is created before B, so the tie-break puts A first under `id` (PR-1, PR-2) and under `seq` (this PR); B's deadline is strictly before A's re-arm, so no tie decides whether B fires. PR-1's stop cell (PR-1 §4.4) relies on R popping before X at their forced deadline (R is created first: the older `id` and `seq`) and on R's re-arm popping before T: strictly, or on a tie by `id` (PR-1, PR-2) and by `seq` (this PR), both of which put R first. PR-2's in-callback cell uses strictly different milliseconds against the re-run, so no tie decides there (PR-2 §4.3). No cell of PR-1 or PR-2 asserts an order that depends on whether two deadlines are equal under `id` (umbrella §2 (e)). This PR's cells force equal deadlines, pushed in an adversarial order (umbrella §5.1), to pin the `seq` order (§5.1, branch (ii) in the callback; §5.4, branch (ii) across drains; §5.3, branch (iii) against another interval's re-arm) and the re-arm `seq`'s placement (§5.2, branches (ii) and (iii) on one tie) |
| b × f | [PR-1 / this PR] benign, stated so the pair is enumerated: a lazily cancelled entry is skipped at its own pop without reordering the others (PR-1, as at base). A lazily cancelled re-arm that is the drain's first re-arm and the head ends the drain like a live one (PR-1 §1.1): in the spec a cleared timer's run-steps-after-a-timeout invocation still completes (`clearInterval` removes the id; the task then aborts at step 9.2), so it still orders those behind it; here it costs the held entries one drain. Under this PR every JS-executing fire takes a `seq` at the read point, and a fire that makes no re-arm — a one-shot, an `AbortSignal.timeout` fire, an interval the decision drops — leaves it unused (§4.1 "Which fires take a `seq`"). A gap in `seq` reorders nothing: `Ord` compares the `seq`s of live entries only relatively, and no live entry's `seq` changes |

a × f does not intersect: the `current_timer` slot carries an entry without changing `(deadline, id)` or, under this
PR, `(deadline, seq)`, and the re-arm `seq` is a local beside `rearm_start` — both returned by `drain_timer_fire_checkpoint` — while the entry stays in
`current_timer`.

### §4.1 The start-order `seq` (PM 1199 Q1's widening, moved here by PM 1212)

- **Field** `TimerEntry::seq: u64` (NEW), after `id` (`:24`), with no gate of its own, like `id` and `deadline`.
- **Counter** `VmInner::next_timer_seq: u64` (NEW) in `vm/mod.rs`, after `next_timer_id` (`:2632`), with no gate of
  its own, like it; initialised `0` in the `VmInner` literal in `vm/init.rs`, after `next_timer_id: 1` (`:836`).
- **Allocation helpers** (NEW; R1 A1 MIN, adopted; widened by PM 1305 in Rev 3.1; the third function by R2, Rev 3.2):
  one inherent `impl VmInner` block in `vm/natives_timer.rs`, among the scheduling primitives, ungated like
  `schedule_timer`, with three functions.
  - `fn take_timer_seq(&mut self) -> u64` returns `next_timer_seq` and adds 1 to it. It is the only code that reads or
    writes the counter.
  - `fn push_timer(&mut self, delay: Duration, callback: ObjectId, #[cfg(any(test, feature = "engine"))]
    repeat: Option<Duration>, args: Vec<JsValue>) -> u32` builds and pushes a first schedule's entry. In this order:
    take `next_timer_id`, advance it with `wrapping_add(1)`, insert the id into `active_timer_ids` (as both sites do
    at base, `:156-158`; `vm/host/abort_statics.rs:75-77`); call `take_timer_seq`; read `Instant::now()` and push
    `TimerEntry { id, seq, deadline: now + delay, callback, #[cfg(any(test, feature = "engine"))] repeat, args }` to `timer_queue`; return the id. The
    `repeat` parameter carries the field's own gate (Rust allows `#[cfg]` on a parameter), so the signature compiles
    in every configuration the struct does. Private to the module: both callers are in `vm/natives_timer.rs`
    (`schedule_timer` and `push_abort_timeout`), so no `vm/host/` code can build a heap entry.
    *Precondition* (R2 A3 IMP; the precedent is PR-2 §1 item 2 "No overflow"): `delay` ≤ `MAX_DELAY_MICROS`
    microseconds (100 years), the bound whose doc covers exactly `Instant::now() + delay` (`:73-79`); `Instant +
    Duration` panics on overflow, and below the bound the sum cannot overflow. `push_timer` does not clamp: each
    caller's `delay` is the result of `clamp_delay_to_duration` (`:93-100`), which saturates at the bound —
    `schedule_timer`'s (`:136`), and `AbortSignal.timeout`'s (`vm/host/abort_statics.rs:67`), which
    `push_abort_timeout` passes on unchanged. The doc states the precondition and the two callers; §9 "No overflow"
    re-checks that every call passes a clamped `delay`. (The re-arm push does not call `push_timer`; its sum is PR-2
    §1 item 2's.)
  - `#[cfg(feature = "engine")] pub(super) fn push_abort_timeout(&mut self, delay: Duration, signal_id: ObjectId)`
    schedules `AbortSignal.timeout`'s timer and records its pairing: `let id = self.push_timer(delay, signal_id, None,
    Vec::new());` then `self.pending_timeout_signals.insert(id, signal_id);`. It is the map's only writer (§9). The
    signal is the entry's callback — the stand-in its doc states (§2): the slot is never dispatched, because the
    drain removes the id from `pending_timeout_signals` before it would invoke a callback and aborts the signal
    instead (`:373-377` at `01426656`; a cancelled entry is dropped first, `:348-359`), and `clearTimeout` and the GC
    read the map too (`:228-231`; `vm/gc/`). Its gate is the map's (`vm/mod.rs:1381`): the function writes the map,
    so it compiles only where the map exists. It returns nothing: the native returns the signal, and the id lives in
    the map. `pub(super)`, the visibility `clamp_delay_to_duration` has for the same caller.

  `schedule_timer` keeps its conversion and its `interval_repeat` (`:127-152`) and replaces `:156-166` by `let id =
  ctx.vm.push_timer(delay, func, interval_repeat, positional);`, the `interval_repeat` argument under the same
  gate — the form `native_set_timeout` already uses to pass `repeat` to `schedule_timer` at base (`:176-181`).
  `push_abort_timeout` is `engine`-only, so its call of `push_timer` always has the parameter.
  `AbortSignal.timeout` keeps what is marshalling — `ms` through `ToNumber` and `clamp_delay_to_duration` to a
  `Duration` — and the signal's creation (`create_abort_signal`), and replaces `:70-87` (the placeholder comment, the
  id arithmetic, the map entry and the construction) by `ctx.vm.push_abort_timeout(delay, signal_id);`.
  **No observable change.** The id, the `seq` and the
  deadline reading are taken in the order the base takes the id and the reading (and the `seq` between them); no JS
  runs between any two of the statements, and nothing allocates on the GC heap there (neither helper takes a
  `NativeContext`; their pushes and inserts are Rust allocations), so no collection can see the entry or the signal
  half-recorded.
  The one move is `AbortSignal.timeout`'s `pending_timeout_signals.insert`, from before the push to after it: no
  code runs between the push and the insert (the structures are read by the drain, by `clearTimeout`, by the GC and
  by `next_timer_deadline`, none of which runs inside this native's body), so the order is unobservable. The ids, wrap included, are the same sequence as at base. The file's `use
  super::VmInner;` (`:14-15`) is gated `any(test, feature = "engine")` at base; the block compiles wherever
  `schedule_timer` does, so the import loses that gate.

  Lens: One issue one way — one function builds every first-schedule entry (its id, its start order, its deadline,
  its push), where the plan up to Rev 3.0 had take-then-increment written at three sites and the construction at two,
  one of each in `vm/host/`; and one file writes the timer drain's state, the pairing included; Layering mandate —
  `vm/host/abort_statics.rs` then holds marshalling (the `ms` conversion) and the signal's creation, and calls one
  core function for the scheduling and the pairing, which the drain, `clearTimeout` and the GC read, so the
  pre-existing deviation (scheduling in `host/`, umbrella §1) is removed with no drain state left in `host/`;
  設計優先 — functions on the owner of the heap, its two counters and the map, no new type (the callback slot keeps
  its type; an enum callback that would remove the side map is not taken, the R2 record's disposition); ECS-native —
  neutral, no per-entity state. No principle picks the copies.
- **Gating** (PM 1207's rule, applied to this PR's sites by PM 1212; the unit "items PR-1b gates", PM 1286): `seq`,
  `next_timer_seq` and the helpers follow the timer surface — ungated today, like `next_timer_id`, and under PR-1b's
  surface gate whenever the heap is (umbrella §1.1). Not gated like `repeat`, which only the drain reads: `seq` is
  read by `Ord`, and `Ord` is compiled wherever the heap is (`VmInner::timer_queue`'s `BinaryHeap`, which
  `schedule_timer` pushes to), so a `seq` gated apart from the heap would need a second, `cfg`-split `Ord` that breaks
  ties by `id` where `seq` is compiled out — two tie-breaks for one heap (One issue one way). In `default` nothing
  pops today, so the order is unobservable there, and compiling `seq` with the heap keeps one `Ord`. The items PR-1b
  gates that this PR adds are three: `VmInner::next_timer_seq` (`crates/script/elidex-js/src/vm/mod.rs`), its init in
  the `VmInner` literal (`crates/script/elidex-js/src/vm/init.rs`), and the `impl VmInner` block holding
  `push_timer`, `take_timer_seq` and `push_abort_timeout` (`crates/script/elidex-js/src/vm/natives_timer.rs`; Rev
  3.1's widening changes what the block holds, not the count, PM 1305, and so does Rev 3.2's `push_abort_timeout`,
  which is not an item PR-1b gates: it carries the `engine` gate of the map it writes, `vm/mod.rs:1381`, so it is
  outside `default` already and PR-1b's surface gate, which makes the timer surface engine-only, has no act to take
  on it — the reason `AbortSignal.timeout`'s file needs none, umbrella §1.1); each needs a `#[cfg]` of
  its own (the block reads the counter, so it does not compile once the field is gated out — the Rust fact PM 1286
  ruled on for PR-1's `impl TimerEntry` block). `TimerEntry::seq` is not an item (PM 1288; the reason is umbrella
  §1.1's, resting on this paragraph's argument above that `seq` is never gated apart from `Ord` and the heap) (Rev 2.1
  counted it among three "sites"; Rev 2.4 counted two items, before the helpers). The program's list, PR-1's four
  included, is umbrella §1.1's (PM 1286). Whichever of PR-1b and this PR lands later takes the three under the PM 616
  (3) / 617 gate: if PR-1b is on this PR's base, this PR puts them under PR-1b's surface gate itself (and `seq` sits
  inside the already gated struct; checked at landing, umbrella §6); otherwise the PM tells L3 of them at this PR's
  landing.
- **Width**: one increment per schedule and per JS-executing fire; 2^64 is unreachable (at one per nanosecond, about
  584 years), so the counter is a plain `+= 1` with no wrap handling (`next_timer_id`'s u32 `wrapping_add` is not
  copied: a wrapped `seq` would invert the order).
- **Assigned** at every `TimerEntry` construction. At `01426656` there are three, `git grep -n 'TimerEntry {' --
  crates` (control: it also hits the struct at `:23` and the trait impls `:38`, `:47`, `:52`, `:57`):
  `schedule_timer` (`:159`), `AbortSignal.timeout` (`vm/host/abort_statics.rs:81`) and the re-arm (`:448`). From this
  PR on there are two: the first two become one, inside `push_timer` (which `schedule_timer` calls directly and
  `AbortSignal.timeout` through `push_abort_timeout`), which takes the `seq` from `take_timer_seq`; and
  the re-arm: every re-arm takes a new `seq`, the entry's old one is not kept, and the value is the one
  `drain_timer_fire_checkpoint` took at the `rearm_start` read ("Placement" below).
- **Which fires take a `seq`** (R1 A5 MIN). `drain_timer_fire_checkpoint` calls `take_timer_seq` at its read point on
  every call, so every JS-executing fire takes one. An interval's fire uses it for its re-arm. A one-shot fire, an
  `AbortSignal.timeout` fire and an interval fire whose re-arm the decision drops (cancelled) leave it unused. It is
  unconditional because the function is the one checkpoint for both fire paths, and because the read point precedes
  the decision: whether a re-arm follows is not settled there (a drained task can still clear the interval). An unused
  value is a gap, and a gap reorders nothing (§4.0 b×f).
- **The key** (PR-1's `TimerKey`, to which `Ord` and `PartialEq` for `TimerEntry` delegate; `:38-45`, `:52-56` at
  `01426656`): its second field becomes `seq` in place of `id`, `TimerEntry::key` fills it from `self.seq`, and its
  `Ord` compares deadline (reversed, as now), then `other.seq.cmp(&self.seq)`. Equality is then `deadline` and `seq`,
  so `Eq` agrees with `Ord`. `seq` is unique among live entries (each construction takes a fresh value from
  `take_timer_seq`, nothing else writes it, and the counter does not wrap), so from this PR on the keys of live
  entries are distinct without any assumption on ids: PR-1's "the head that ends a drain is that drain's own first
  re-arm" no longer holds only up to the id-wrap defect (PR-1 §1.1 "Distinct keys"; that defect itself, and what it
  does to cancellation, stays with `#11-vm-timer-id-wrap-collision`). `TimerEntry`'s own `Ord` / `PartialEq` impls,
  the `first_rearm` update and the stop are not edited: they go through the key.
- **State shape** (R1 A2 IMP-2). `seq` is state of one invocation and `next_timer_seq` state of the VM, and both
  persist — unlike PR-1's `first_rearm`, which a local of the drain holds.
  - *Why not a local.* The start order relates invocations made in different drains and outside any drain: a script's
    `setTimeout`, a re-arm made by an earlier drain. It has to outlive a drain. A drain-local counter is M21, and §5.4
    kills it.
  - *Why not derived.* Not from `id`: a re-arm keeps its id (step 9.11 passes it as previousId) while its invocation
    is new — the defect this PR closes. Not from the deadline: two invocations can share one, which is the case the
    tie-break exists for.
  - *Where it lives.* On the entry, the invocation's record in the heap, beside `id` and `deadline`; the counter on
    `VmInner`, beside `next_timer_id`, the VM's other timer allocator. The VM keeps one timer heap and one id counter
    (`timer_queue`, `next_timer_id`), and the start order is counted over the same population. (That
    `AbortSignal.timeout` shares the id counter is the defect `#11-abortsignal-timeout-shares-timer-id-space`,
    which PR-4 fixes, PM 1321.)
  - *ECS.* Neither is keyed by an entity nor holds one. No per-entity state is introduced, so no ECS component is in
    question and the Side-store→component rule has nothing to judge (as umbrella §4 D-2 says of PR-1's local). Why
    the heap itself is VM state and no component: its entries hold the callback's and the args' VM `ObjectId`s,
    per-VM identity handles — the rule's exception (a) (CLAUDE.md "Side-store→component 判定ルール"); and the spec's
    timer state is per global (its map of setTimeout and setInterval IDs), with one global per VM today, so the VM
    is where one global's timers live.
  - *Rooting.* A `u64`: nothing to root.
  - *Unbind.* `Vm::unbind` does not touch timer state: `git grep -n -E
    'next_timer_id|timer_queue|active_timer_ids|cancelled_timers' 01426656 -- crates/script/elidex-js/src
    ':!crates/script/elidex-js/src/vm/tests'` lists, outside `vm/natives_timer.rs` and `vm/host/abort_statics.rs`,
    only the declarations (`vm/mod.rs`), the initialisers (`vm/init.rs`) and the GC roots (`vm/gc/`). So entries
    survive an unbind with their `seq`, and the counter is never reset, there or anywhere: a reset would hand new
    invocations values below those of live entries (M21's inversion). No reset site is written, and §9 checks that the
    counter has one writer.

**Placement of the re-arm `seq`** (driver decision 2026-11-28, accepted by PM 1206, inside PM 1199's "at every
re-arm"; the read point re-derived by PM 1296; §4.0 (ii), (iii)). PM 1206's conclusion stands — the re-arm `seq` is
taken at the `rearm_start` read; its reason, that the read was where the re-run starts with the callback's
microtasks after it, is superseded by PM 1296, whose read point is the one below. R's re-arm `seq` is taken inside
`drain_timer_fire_checkpoint`, with the clock: after `drain_microtasks` and before `drain_tasks`. From this PR on the
function returns both (`(Instant, u64)`); the user-callback path binds them, and the re-arm push carries the `seq` and
takes no second value. Reason (spec first): step 9.11 starts R's re-run after step 9.7, which ends with the
microtask checkpoint (or, for a throwing handler, with the report after it, Web IDL invoke a callback function step 13.6.2; `#11-html-report-an-exception`), and before any later task (umbrella §0.1 P2). So a timer U created by one of the callback's
microtasks starts before R's re-run, and a timer V created by a drained task starts after it. Taken before the
microtask drain — Rev 2.4's point, the old `rearm_start` read — the `seq` would give `seq_R < seq_U`, and on a tie R
would pop first although step 4.2 orders U first. Taken at the push, after the task drain, it would give `seq_V <
seq_R`, and on a tie V would pop first although step 4.2 orders R first. Between the two drains, the clock and the
start order are taken at the one point where the spec's re-run starts (One issue one way), so branches (ii) and (iii)
hold by construction — up to the two open inputs (§4.0: a reaction the spec runs inside step 9.7 runs after this
point, and an `unhandledrejection` listener the spec runs in a later task runs before it; umbrella §4 D-1). The value lives in a local beside `rearm_start` (the entry is still in `current_timer`, PM 981).
§5.1's cell and M11 pin the fresh value; §5.2's cell, with M12 and M22, pins the placement on both sides.

### §4.2 Branch (i): closed in PR-1; what this PR changes

**Record.** Rev 1 of this memo closed branch (i) with an order stop over PR-1's pending list (its option A; PM 1220
accepted it) and set aside the generation stamp (its option B), reading PM 1212 item 2 as keeping the pending list
in PR-1. Re-check #3 put that reading to the PM and found the stop's scan of the list at every pop quadratic in a
page-controlled number of re-arms (A3 IMP-1, MIN-5). PM 1222 ruled: PM 1212 item 2 keeps termination PR-1's concern
and does not fix its mechanism; the mechanism is the stamp, in PR-1; PM 1220's acceptance of the order stop is
superseded; a refined form of the scan is rejected (O(N²) under a page-controlled N). The stop is now PR-1's, and it
is O(1) (PR-1 §1.1). PM 1277 then replaced the stamp, as the stop's mechanism, with a local of the drain that holds
its first re-arm's key (umbrella §4 D-2 lists the stamp as rejected); the stop's behaviour did not change.

**No stop change here.** The stop compares the head's key with the drain's first re-arm's, and the update keeps the
re-arm that pops first; both go through `TimerKey`'s `Ord` and name no field (PM 1277 condition 1). This PR changes
the key's second field and its `Ord`, and no line of the readiness test or of the update (§9). The drain ends at the
first re-arm it made in `Ord` order — the semantics Rev 1's option A had — so nothing of the stop is left for this
PR.

**What remains of branch (i) for this PR** is the tie-break that decides whether a re-arm or a timer started after
it is the head on an equal deadline. Under `id` that already puts the re-arm first against a first schedule
(§4.0 (i), PR-1), so this PR changes no outcome there; what it changes is the ground: the head is picked by start
order itself, not by id allocation order, which agrees with it only until `next_timer_id` wraps. Between two re-arms
with an equal deadline neither fires in the drain that made them, and their order in the next drain is branch
(iii)'s equal-deadline case, which §5.3 pins.

**One outcome does change through the stop** (R1 A3 MIN-1), in branch (ii): a timer U started before R's re-run whose
deadline ties R's re-arm is, under `seq`, ordered before the re-arm, so it is the head and fires in the drain that
re-ran R; under `id` the re-arm was the head and the drain ended there, with U behind it. That is the order step 4.2
asks for. It is the one change `seq` makes to the reach of umbrella §1 Out's narrowed bullet ("when due and ordered
before every re-arm the drain has made"), and the umbrella states it there.

## §5. Test plan

File: `vm/tests/tests_timer_fire_order.rs` (NEW; §8), registered in `vm/tests/mod.rs` beside `tests_timer`
(`:181-182`). It uses `timer_deadline` from `tests_timer.rs` (`pub(super)`, umbrella §5.1). The umbrella's §5.1
forcing technique and rule apply.

**Forcing a tie, for every cell below** (umbrella §5.1 "Forcing deadlines"): take the heap, assert it holds exactly
the named entries (by id), let `tie` be the latest of their deadlines, and push each back with `deadline: tie`, **in
the reverse of the order the fix pops them** (the adversarial order). Id, `seq` (when present), callback, `repeat` and
args are the real ones. The struct-update form compiles at the base (no `seq` field) and after the fix. Each cell also
forces the deadlines of its first drain from `early`, a reading taken before the script, and drains at the forced
instant (`early`; `early + 1 ms` in §5.3): a timer created during that drain has a deadline of a later-or-equal
reading plus 10 ms, strictly after the drain's `now`, so it is never due in the first drain and no reading tie decides
what the heap holds afterwards (R1 A2 MIN, A3 MIN-3).

Commit order: (1) the four cells against this PR's base, all red; (2) the fix; (3) the doc rewrite. Record each red
assertion at commit (1) in the PR body.

Each cell has one assertion on `seen` after its last drain (§5.2 has one more, on the heap's contents); a mutant's
kill is the `seen` assertion, with the string the mutant produces.

### §5.1 Red cell — equal deadlines pop in start order (`equal_timer_deadlines_pop_in_start_order`, NEW; §4.0 e×f, branch (ii) in the callback)

```js
globalThis.seen = [];
globalThis.r = setInterval(function () {
  seen.push('R');
  if (seen.length === 1) globalThis.u = setTimeout(() => { seen.push('U'); }, 10);
}, 10);
```

Exact equality of two deadlines cannot be reached through the JS path (each is an `Instant::now()` reading plus a
delay), so the cell forces it on the heap and keeps everything else real. Force R to `early` and drain at `early`: R
fires and creates U. Force the tie between `u` and `r`, pushing R's re-arm first and U second. Drain at `tie`; assert
`seen.join(',') === 'R,U,R'`: U pops first, then R (re-armed by the first drain, an ordinary entry for this one), and
the drain ends at R's new re-arm (its deadline is a later reading plus 10 ms, so not before `tie`). Deterministic: the
deadlines are equal by construction, so only the tie-break decides. **Red at this PR's base**: `id` breaks the tie,
R's id is the older, and `seen` begins `R,R`. Under the fix U's `seq` (taken in `push_timer`, inside R's first
callback) is below R's (taken at the `rearm_start` read, after the callback and its microtask drain; §4.1
"Placement").

### §5.2 Red cell, placement — a microtask's timeout pops before the re-run and a later task's after it, on one tie (`re_arm_pops_between_a_microtask_timer_and_a_task_timer_on_a_tie`, NEW, `#[cfg(feature = "engine")]`; §4.0 (ii), (iii), e×f)

Pins the re-arm `seq`'s placement from both sides (§4.1). Rev 2.4's cell had only a microtask-created V and asserted
`R,R,V` — the order step 4.2 forbids, since such a V starts before R's re-run with V.ms ≤ R.ms (R1 A4 CRIT). The cell
needs a task, so it is `engine`-gated and binds the VM as PR-2 §4.1b does, at top level (`iframe_depth` 0, a fresh
bound VM's, where `postMessage` delivers to the window's own queue; PR-2 §4.1b).

```js
globalThis.seen = [];
window.addEventListener('message', function () {
  globalThis.v = setTimeout(() => { seen.push('V'); }, 10);   // a later task: starts after R's re-run
});
globalThis.r = setInterval(function () {
  seen.push('R');
  if (seen.length === 1) {
    window.postMessage(0, '*');
    queueMicrotask(() => {
      globalThis.u = setTimeout(() => { seen.push('U'); }, 10); // a microtask: starts before R's re-run
    });
  }
}, 10);
```

Force R to `early` and drain at `early`: R fires; the checkpoint drains the microtask (U is created), the read takes
R's re-arm `seq`, and `drain_tasks` delivers the message (V is created). Assert the heap holds exactly `u`, `r` and
`v` (this also pins that the task ran inside the drain). Force the three-way tie, pushing V, then R's re-arm, then U.
Drain at `tie`; assert `seen.join(',') === 'R,U,R,V'`. By step 4.2: U started before R's re-run and U.ms ≤ R.ms, so U
first; R's re-run started before V and R.ms ≤ V.ms, so R before V. All three delays are 10 ms, so the spec's
milliseconds and the recorded values agree and neither the residue nor the `long` conversion is in play. Deterministic
under the fix: `seq_U < seq_R < seq_V`; after R fires, its next re-arm is at a later reading plus 10 ms, not before
`tie`, and a tie there goes to V's older `seq`, so V is the next head and fires; the drain ends at R's new re-arm.

**Red at this PR's base**: `id` breaks the tie, the ids were allocated in the order r, u, v, and `seen` begins `R,R`.

### §5.3 Red cell — two intervals' re-arms pop in the order their re-runs started (`equal_re_arm_deadlines_pop_in_re_run_order`, NEW; §4.0 (iii), the case PR-2 opens; re-check #3 A3 MIN-3)

Intervals S then R (10 ms each), each pushing its letter to `seen`; S is created first, so its `id` is the older. Read
`early = Instant::now()` before the script. Force the first order (umbrella §5.1 "Forcing deadlines"): push R back
with `deadline: early` and S with `deadline: early + 1 ms`. Drain at `early + 1 ms`: R fires first and is re-armed at
`rearm_start + 10 ms`, strictly after S's forced deadline (`rearm_start ≥ early`), so S is the next head and fires;
the drain ends at a re-arm. R's re-run started before S's. Then force the tie between the two re-arms, pushing S's
first and R's second, and drain at `tie`. Assert `seen.join(',') === 'R,S,R,S'`: R's re-arm pops first, then S's; R's
next re-arm is at or after `tie`, and a tie there goes to S's older `seq`. **Red at this PR's base**: `id` pops S
first, and `seen` begins `R,S,S`.

It is the only cell that is red at base for the equal-deadline case PR-2's clock opens (Supported-surface testing: the
defect this PR closes has a red-to-green record on each branch it closes).

### §5.4 Red cell — a timeout started before the drain pops before the re-arm on a tie (`timeout_started_before_the_drain_pops_before_the_re_arm_on_a_tie`, NEW; §4.0 (ii) across drains; R1 A2 IMP-1)

The other cells tie entries whose `seq`s were all taken inside one drain. This one ties a `seq` taken by the script
with one taken by a drain, so it sees a counter that does not persist across drains (M21), and it is run in both push
orders, so it sees a tie-break that cannot tell the entries apart whatever the heap does with equal keys (M19, M20).

```js
globalThis.seen = [];
globalThis.r = setInterval(function () { seen.push('R'); }, 10);
globalThis.w = setTimeout(function () { seen.push('W'); }, 10);
```

Force R to `early` and W to `early + 1 ms`, and drain at `early`: R fires and is re-armed; W is not due. W started
before R's re-run and W.ms ≤ R.ms, so step 4.2 orders W before the re-run. Force the tie between `w` and `r` and drain
at `tie`; assert `seen.join(',') === 'R,W,R'`. The cell body is a function of the push order and the test calls it
twice, on a fresh VM each time: once pushing R's re-arm first (the adversarial order) and once pushing W first. Under
the fix both give `R,W,R` (`seq_W`, taken by the script, is below the re-arm's). **Red at this PR's base**, in both
orders: `id` pops R first, and `seen` begins `R,R`.

Why both orders: with a tie-break that makes the two keys compare equal, the heap runs the same comparisons and the
same moves in both calls, so the entry it pops first is the first-pushed one in both calls or the second-pushed one in
both. The two calls push in opposite orders, so one of them pops R's re-arm first and fails. That holds whatever std's
`BinaryHeap` does with equal keys; the adversarial order alone (§5.1–§5.3) relies on std keeping the earlier-pushed
entry on top (umbrella §5.1).

### §5.5 Cells whose expectation `seq` could change

- PR-1 §4.2's three cells: one interval each; nothing to order.
- PR-1 §4.3's GC and cancellation cells (A then B, both forced to `early`): A is created first, so its `seq` is the
  older and it pops first; B's deadline is strictly before A's re-arm. The GC cell's second drain keeps its prefix
  assertion (A's re-arm `seq`, taken during A's fire, is below B's).
- PR-1 §4.6's two-interval cell (A 20 ms then B 10 ms, both forced to `early`): A is created first and pops first on
  the forced tie under `seq` as under `id`; its assertions (two results, `A,B`) do not depend on which re-arm pops
  first.
- PR-1 §4.7's mirror cell (A 10 ms then B 20 ms, both forced to `early`): A pops first on the forced tie (older
  `seq`); on PR-2's clock A's re-arm is strictly before B's (`rearm_start_B ≥ rearm_start_A` and 10 ms < 20 ms), so no
  tie decides which re-arm is `first_rearm`; two results, `A,B`, unchanged.
- PR-1 §4.8's self-clearing cell: nothing is re-armed and the forced deadlines differ; nothing to order.
- PR-1 §4.4's stop cell (R then X, both forced to `early`; X's callback creates T): R pops first on the forced tie
  (created first: the older `seq`), X is strictly before R's re-arm, and R's re-arm deadline is ≤ T's, a tie going to
  R: its `seq` is taken in R's own checkpoint, before X fires and creates T. That holds wherever in R's checkpoint the
  `seq` is taken, so neither M12 nor M22 changes this cell.
- PR-2 §4.1 and §4.1b (cadence): one interval and a timer three hours out; nothing is due together. PR-2 §4.2 (#681's
  cell): one interval. PR-2 §4.3 (the in-callback cell): U and W are strictly before the re-run, and a tie between U
  and W goes to U, created first, under `seq` as under `id`. PR-2 §4.3b (the Bound cell): B's forced deadline is
  strictly between A's forced one and A's re-arm; nothing ties.

## §6. Mutation checks (umbrella §5.1 rule)

| # | Mutant | Expected kill (the cell's assertion; the string the mutant gives) |
|---|---|---|
| M10 | tie-break by `id` (`TimerEntry::key` fills the key's second field from the entry's `id` instead of its `seq`) | §5.1 (begins `R,R`); §5.2 (begins `R,R`); §5.3 (begins `R,S,S`); §5.4 (begins `R,R`) |
| M11 | the re-arm push keeps the entry's old `seq` instead of the one taken at the read | §5.1 (R's original `seq`, from its `push_timer`, is below U's: begins `R,R`); §5.2 (begins `R,R`); §5.3 (S's original `seq` is below R's: begins `R,S,S`); §5.4 (begins `R,R`) |
| M12 | the re-arm `seq` taken late: at the re-arm push, after the whole checkpoint (so after the task drain), instead of between the microtask drain and the task drain | §5.2 (`seq_U < seq_V < seq_R`: `R,U,V,R`) |
| M22 | the re-arm `seq` taken early: at `fire_current_timer`'s return, before the microtask drain (the placement up to Rev 2.4) | §5.2 (`seq_R < seq_U < seq_V`: begins `R,R`) |
| M19 | the tie-break deleted: `TimerKey`'s `Ord` compares the deadline only | §5.4, in one of its two push orders (begins `R,R`). Also, given std's push order (umbrella §5.1): §5.1 (begins `R,R`), §5.2 (begins `R,V`), §5.3 (begins `R,S,S`) |
| M20 | the counter never advanced: `take_timer_seq` returns `next_timer_seq` without adding to it, so every `seq` is 0 | as M19 |
| M21 | the counter does not persist across drains: the re-arm `seq` comes from a drain-local counter that starts at 0, or `next_timer_seq` is reset at `drain_timers`' entry | §5.4, in both push orders (the re-arm's `seq` is 0, below W's 1: begins `R,R`) |
| M23 | the `seq` comparison reversed (`self.seq.cmp(&other.seq)`: the newer invocation pops first) | §5.1 (begins `R,R`); §5.2 (begins `R,V`); §5.3 (begins `R,S,S`); §5.4 (begins `R,R`) |
| M8 | #681's mutant, re-run because the checkpoint's return value changes (take the entry from `current_timer` before the checkpoint) | PR-2 §4.2's cell |

**Derivations** (each cell's second drain, at the forced `tie`; X′ is X's re-arm).

- **M12** — §5.2: U takes its `seq` in the microtask, V in the task, and R′ at the push, last. The tie pops U, V, R′:
  `R,U,V,R`. §5.1, §5.3 and §5.4 create nothing in a task, so the late `seq` keeps their order.
- **M22** — §5.2: R′ takes its `seq` before the microtask runs, so it is the oldest of the three; the tie pops R′,
  then U, then V: `R,R,U,V`. §5.1's U is created in the callback, before either placement, so that cell does not see
  it.
- **M21** — §5.4: the script gives R `seq` 0 and W `seq` 1. In the drain the re-arm takes 0 again (the local counter's
  first value, or the reset counter's). On the tie R′ (0) pops before W (1) in either push order: `R,R,W`. §5.1–§5.3
  do not kill both forms: where the counter is reset at the drain's entry, every `seq` they tie is taken after that
  reset, inside the one first drain, and still in order; hence §5.4.
- **M19, M20** — the tied keys compare equal. §5.4's two calls push in opposite orders and the heap cannot tell the
  entries apart, so it pops R′ first in one of them (§5.4, "Why both orders"): `R,R,W` there. In §5.1–§5.3 the kill
  rests on std popping equal keys in push order, which the adversarial order turns into the wrong order.
- **M23** — the newest `seq` pops first: §5.1 R′ before U; §5.2 V before R′ and U (begins `R,V`); §5.3 S′ before R′;
  §5.4 R′ before W.

M2 is not re-run here: PR-2 §4.3 and §4.3b kill it deterministically on PR-2's own tree. M9, M13–M17 (the first-re-arm rule,
its update and the stop) are PR-1's (PR-1 §5); PR-1 §4.6 and §4.7, on which M9, M13 and M15 are killed, assert one
fire per interval and no order between the two re-arms, so `seq` does not change them. M4, M5 and M18 (the clock's
read point) are PR-2's; M12 and M22 are their counterparts for the `seq` taken at the same point. A survivor falls
under the umbrella §5.1 survivor rule.

## §7. Other suites

`cargo test -p elidex-js --all-features` (no other test schedules an interval; PR-1 §6). The tie-break change does not
reorder entries that are never re-armed: `push_timer` allocates a first schedule's id and `seq` together, for
`schedule_timer` and for `AbortSignal.timeout` (through `push_abort_timeout`), so their orders agree (until `next_timer_id` wraps, which no test reaches); only a re-armed
interval, which keeps its id and takes a new `seq`, can move. `AbortSignal.timeout`'s existing tests (`vm/tests/tests_abort_statics.rs`) cover its call of
`push_abort_timeout` (its ids, its deadline and its `pending_timeout_signals` entry are as at base; its id staying in
the setTimeout/setInterval id space is the defect PR-4 fixes, `#11-abortsignal-timeout-shares-timer-id-space`). Before push: `cargo fmt --all`,
`mise run ci`, `/pre-push`.

## §8. 1000-line verdicts (before = PR-2 §7's estimates; after = estimate)

| File | Before (after PR-2) | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | ~545 (496 at `01426656`) | ~615 (`push_abort_timeout` with its doc, ~+25) | under 1000 |
| `vm/tests/tests_timer.rs` | ~745 (287 at `01426656`) | ~745 | not touched: this PR's four cells would take it to about 975, so they go to a file of their own, which is a cohesion seam and not a line-count cut — the fire-order cells share the tie forcing and nothing else in that file uses it (CLAUDE.md "1000-line debt = touch-time split"; Rev 2.4 put them in `tests_timer.rs` on an estimate of ~535, R1 A5 MIN) |
| `vm/tests/tests_timer_fire_order.rs` | — (NEW) | ~260 | under 1000 |
| `vm/tests/mod.rs` | 217 (at `01426656`) | +1 | under 1000 (one `mod` line) |
| `vm/host/abort_statics.rs` | 155 (at `01426656`; PR-1 and PR-2 do not touch it) | ~138 (`:70-87` become one call) | under 1000 |
| `vm/init.rs` | 868 (at `01426656`) | +1 | under 1000 |
| `vm/mod.rs` | 2774 (at `01426656`) | ~+2 | VM P4's verdict for this touch — the program's only touch of the file (PR-1's `vm/mod.rs` touch went with the stamp, PM 1277; Rev 2 took this verdict from PR-1 §7): one field and its doc in the flat `VmInner` field block, beside `next_timer_id`, and two doc rewrites in the same block (`pending_timeout_signals`, `next_timer_id`; §2), about line-neutral; a flat declaration list has no seam at this range, so no prereq split for this touch. The file's decomposition is the registered slot `#11-vm-inner-substruct-decomposition` (PM 517, owner VM P4, Re-eval-date 2026-12-15); whether it is a touch-time split or a design program is the owner's open proposal on that slot, and this verdict makes no claim either way (the umbrella's plan-review R1 at `5df42aa4`, A3-2 / A5-3, and its R2 at `daa83752`, F17; umbrella §0.3 Rev 2 / 2.2) |

The implementation re-measures at its base.

## §9. Acceptance

Every check below runs in the PR's worktree, on `<head>` checked out, with no rev argument (with one, `git grep`
prefixes each line with the rev and the filters' `^[^:]+:[0-9]+:` anchor no longer matches). Each control runs the
same way on this PR's base, the tree of the stacked landing, which has PR-1's `TimerKey` and inherent `impl
TimerEntry` block. Where a control at the plan base `01426656` is also given, it uses a rev argument and the anchor
widened by one field (`^[^:]+:[^:]+:[0-9]+:`); those were run for this revision. `S` is `crates/script/elidex-js/src`
and `T` is `':!crates/script/elidex-js/src/vm/tests'`.

- **One writer of the counter.** `git grep -n -w next_timer_seq -- S T | /usr/bin/grep -v -E
  '^[^:]+:[0-9]+:[[:space:]]*//'` (code lines only) lists the field (`vm/mod.rs`), its init (`vm/init.rs`), and the
  lines of `take_timer_seq` in `vm/natives_timer.rs` — nothing in `schedule_timer`, in `drain_timers`, in
  `drain_timer_fire_checkpoint` or in `vm/host/`, and no assignment outside `take_timer_seq` (no reset). Control for
  the filter at `01426656`: `git grep -n -w current_timer 01426656 -- S/vm/mod.rs | /usr/bin/grep -v -E
  '^[^:]+:[^:]+:[0-9]+:[[:space:]]*//'` keeps the `:2630` field line and drops the doc lines.
- **One allocator.** `git grep -n -w take_timer_seq -- S T | /usr/bin/grep -v -E '^[^:]+:[0-9]+:[[:space:]]*//'` lists its definition and two calls: in `push_timer` and
  in `drain_timer_fire_checkpoint`. `git grep -n -w push_timer -- S T | /usr/bin/grep -v -E '^[^:]+:[0-9]+:[[:space:]]*//'` lists its definition and two calls,
  both in `vm/natives_timer.rs`: in `schedule_timer` and in `push_abort_timeout`. `git grep -n -w push_abort_timeout
  -- S T | /usr/bin/grep -v -E '^[^:]+:[0-9]+:[[:space:]]*//'` lists its definition and one call, in
  `vm/host/abort_statics.rs`. `git grep -n -w next_timer_id -- S T | /usr/bin/grep -v -E
  '^[^:]+:[0-9]+:[[:space:]]*//'` lists the field, its init and the lines of `push_timer`. Control at `01426656`
  (rev form): the `next_timer_id` command lists `vm/natives_timer.rs:156`, `:157`, `vm/host/abort_statics.rs:75`, `:76`,
  `vm/init.rs:836` and `vm/mod.rs:2632` — the two copies the helper replaces.
- **No drain state in `vm/host/`** (R2 A1 MIN). `git grep -n -E
  'timer_queue|active_timer_ids|next_timer_id|pending_timeout_signals|push_timer' -- S/vm/host | /usr/bin/grep -v -E
  '^[^:]+:[0-9]+:[[:space:]]*//'` → 0 hits: the host writes neither the heap, its allocators nor the pairing, and
  does not build an entry (code lines only — doc comments may name the map, as `vm/host/abort.rs`'s does). Control on
  this PR's base: `vm/host/abort_statics.rs`'s lines. Control at `01426656` (rev form, the anchor widened): five lines,
  `vm/host/abort_statics.rs:75`, `:76`, `:77`, `:78` (the `pending_timeout_signals.insert`) and `:80` (`.timer_queue`);
  unfiltered, eight (also the doc / comment lines `vm/host/abort.rs:744`, `vm/host/abort_statics.rs:55`, `:72`).
- **One writer of the pairing.** `git grep -n -F 'pending_timeout_signals.insert' -- S T | /usr/bin/grep -v -E
  '^[^:]+:[0-9]+:[[:space:]]*//'` lists one line, in `push_abort_timeout`. Control at `01426656` (rev form): one line,
  `vm/host/abort_statics.rs:78`.
- **No overflow in `Instant::now() + delay`** (§4.1, *Precondition*; R2 A3 IMP). `git grep -n -E
  'clamp_delay_to_duration|push_timer|push_abort_timeout' -- S T | /usr/bin/grep -v -E '^[^:]+:[0-9]+:[[:space:]]*//'`
  lists the clamp's definition, `push_timer`'s and `push_abort_timeout`'s definitions, `push_abort_timeout`'s call of
  `push_timer` (it passes its own `delay` on), and in each of `schedule_timer` and `AbortSignal.timeout` a `let delay =
  clamp_delay_to_duration(…)` line before that function's one call (`push_timer`, `push_abort_timeout`); reading each
  of those two functions shows no other assignment to `delay` between the two lines. With the constructions check
  below (no `TimerEntry` built outside `push_timer` and the re-arm), every `Instant::now() + delay` takes a clamped
  `delay`. Control at `01426656` (rev form, the anchor widened): three lines — `vm/natives_timer.rs:93` (the clamp),
  `:136` (`schedule_timer`'s) and `vm/host/abort_statics.rs:67` — the clamps of the two sites whose own sums
  (`:161`, `vm/host/abort_statics.rs:83`) `push_timer` replaces.
- **The placement.** `git show <head>:S/vm/natives_timer.rs | sed -n '/fn drain_timer_fire_checkpoint/,/^    }$/p' |
  /usr/bin/grep -v -E '^[[:space:]]*//' | /usr/bin/grep -o -E
  'drain_microtasks|Instant::now|take_timer_seq|drain_tasks|flush_ce_reactions'` prints `drain_microtasks`, then
  `Instant::now` and `take_timer_seq` (in either order), then `drain_tasks`, then `flush_ce_reactions`. Control on
  this PR's base: the same without `take_timer_seq` (PR-2 §8).
- **The two constructions, each with a `seq` field.** `git grep -n 'TimerEntry {' -- S T | /usr/bin/grep -v -E
  '^[^:]+:[0-9]+:[[:space:]]*(pub\(crate\) struct|impl)'` lists exactly `push_timer`'s push and the re-arm push —
  none in `schedule_timer` and none in `vm/host/` (the §5 struct updates are in `vm/tests/`, excluded by the
  pathspec). Control on this PR's base: three — `schedule_timer`'s push, the re-arm push and
  `vm/host/abort_statics.rs`'s push — and without the `grep -v` stage also the struct, its four trait impls and PR-1's
  inherent `impl TimerEntry {`, so the filter drops exactly those six. At `01426656` (rev form):
  `vm/natives_timer.rs:159`, `:448` and `vm/host/abort_statics.rs:81`; unfiltered, eight lines — those three, the
  struct (`:23`) and the four trait impls (`:38`, `:47`, `:52`, `:57`).
- `TimerKey` holds `deadline` and `seq` and no `id`, and its `Ord` compares `deadline`, then `seq`; `Ord` and
  `PartialEq` for `TimerEntry` still only delegate to the key (PR-1 §8's "One comparison" check stays at 0 and 0).
- The drain's readiness test (PR-1's stop) and the `first_rearm` update are unchanged by this PR: the PR's diff
  changes no code line of either (the stop's comment loses only the id-wrap clause, §1 item 3).
- The id-wrap defect is named at the allocation: `/usr/bin/grep -n 'id-wrap-collision'
  crates/script/elidex-js/src/vm/natives_timer.rs crates/script/elidex-js/src/vm/mod.rs` lists `push_timer`'s doc
  and `VmInner::next_timer_id`'s doc, which points to it (§2; R2 A5 MIN (2)), and neither `drain_timers`' doc nor the
  stop's comment (control on this PR's base: those two are listed, PR-1 §2, and no other line). At `01426656` (rev
  form) `git grep -n 'id-wrap-collision' 01426656 -- crates/script/elidex-js/src/vm/natives_timer.rs
  crates/script/elidex-js/src/vm/mod.rs` prints nothing (PR-1 adds the first two); the same form with `-c -F
  '#11-'` prints `vm/mod.rs:32` and `vm/natives_timer.rs:1`, so the pathspec reads both files' slot cites.
- **The `// Readers:` comment names the new file.** `/usr/bin/grep -n -B2 -A12 '^// Readers:'
  crates/script/elidex-js/src/vm/natives_timer.rs | /usr/bin/grep -c tests_timer_fire_order` → at least 1. Control on
  this PR's base: 0 (the same command with `tests_timer_checkpoint_gc` → at least 1, so the window covers the
  comment).
- §5 cells green; the red records (§5.1–§5.4, §5.4 in both push orders) and the §6 table in the PR body.
- **The slot can close** (umbrella §6's close check): `git grep -n 'vm-timer-interval-cadence-restart' -- crates` → 0
  hits; no code comment names this slot, or this PR, as the receiver of an open defect any more (the sentences PR-1
  and PR-2 wrote are replaced, §1 item 3). Control on this PR's base: at least the re-arm decision comment in
  `vm/natives_timer.rs`.
- At landing: umbrella §6's PR-3 items — close the slot with the close text; the PR-1b check for the three items and
  the new test file (or the L3 message); the re-point of `#11-vm-timer-id-wrap-collision`'s row (its Where to
  `VmInner::push_timer`).
