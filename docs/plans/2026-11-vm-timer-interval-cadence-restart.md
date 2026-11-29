# Timer interval cadence restart — umbrella (`#11-vm-timer-interval-cadence-restart`)

**Status**: Rev 3.5, umbrella (PM 1134), plan-review R2 folded (PM 1199), R2's focused re-checks folded (PM 1207),
re-sliced into three per-PR plans (PM 1212), re-check #3 and PM 1222 folded (the fire-order invariant is stated in
PR-3), `0c80d35c` (PM 1229's interim note, withdrawn in Rev 3.2), and PR-1's slice review at `0c80d35c` folded
with PM 1277 / PM 1279: D-2's mechanism is a drain-local first re-arm (PM 1277 supersedes PM 1222 Q2), and the bound
of PR-1's tree is withdrawn; the D-2 focused re-check at `c7e53641` folded (accepted by the PM, unnumbered reply
11-29, main-0a; IMP-B ruled by PM 1286, which withdraws PM 1284 (1); §0.3), and the delta re-check at `535e0d17`
folded as a clerical edit, with PM 1288 ruling the drop of `TimerEntry::seq` from the items PR-1b gates (§1.1;
§0.3). **Landing shape (S) stacked, user decision via PM 1291** (§5 "Landing shape"): PR-2's PR is opened on PR-1's
branch, each gets its own full review, and main receives both in one merge.
Next: a slice re-review of PR-1 on the changed mechanism, `/elidex-plan-review` R1 on PR-3 (a full review), and
PR-2's slice review. Not ratified. Lane: VM P4. Slot owner: VM P4 (registered PM 984; design
frame PM 987). Edge-dense (§2 and PR-3 §4.0: six coupled invariants), so the work is an umbrella plus three per-PR
plans, each reviewed before code (CLAUDE.md "Edge-dense work"; `/elidex-plan-review` "When to invoke", the base case
for a per-PR slice under an approved umbrella):

- **PR-1** — re-arm termination (D-2): `docs/plans/2026-11-vm-timer-rearm-termination.md`.
- **PR-2** — re-arm clock (D-1): `docs/plans/2026-11-vm-timer-rearm-clock.md`.
- **PR-3** — fire order (HTML run steps after a timeout, step 4.2; invariant (f)): `docs/plans/2026-11-vm-timer-fire-order.md`.

This umbrella holds what the PRs share and states it once: the defect, the spec basis, the §2 edge-matrix for
invariants (a)–(e), the two decisions at umbrella altitude, the split and its order, the shared test rule, the landing
obligations, the dates and the §3 coverage map for the whole program. The fire-order invariant (f) — its statement,
step 4.2's condition, its branches, its pairs and its coverage rows — is stated once in PR-3 (PR-3 §4.0, §3;
PM 1222 Q1); this umbrella points there. The per-PR plans refer to these sections and do not restate them.

## §0. Context

**Base**: `origin/main` at **`01426656`** (#788). Every `file:line` below is at `01426656`. Paths are under
`crates/script/elidex-js/src/` unless absolute. Rev 1 was written at `eeef06c6`; `git diff --stat eeef06c6 01426656`
over the touched files lists only `vm/gc/collect.rs`, `vm/gc/roots.rs` and `vm/mod.rs`, so the `vm/natives_timer.rs`
and test-file cites carry over, and the three shifted files are re-pinned here (R1 A5-2).

**The defect.** `VmInner::drain_timers` (`vm/natives_timer.rs:331-466`) re-arms an interval at
`entry.deadline + repeat` (`:448-454`). HTML's timer initialization steps run the handler at step 9.7 and, if repeat
is true, re-run the steps at step 9.11 (`webref body html timer-initialisation-steps`); the re-run's step 13 calls run
steps after a timeout, whose step 2 takes "startTime" as the current high resolution time
(`webref body html run-steps-after-a-timeout`). So the next fire is due `timeout` after the callback ends. elidex
anchors on the previous deadline instead: `setInterval(f, 10)` with `f` taking 8 ms is due 2 ms after `f` ends, and
a late drain fires an interval several times back to back (catch-up). The re-arm comment (`:441-443`) calls this
cadence a design choice. It is a deviation. A second, coupled fault: the drain's termination for
`setInterval(fn, 0)` rests on the 4 ms floor (`MIN_INTERVAL_REPEAT_MS`, `:63-71`), which is itself a defect against
timer initialization steps, step 6 (nesting defect (b), §1.1), not a termination mechanism (§4 D-2).

### §0.1 Premises re-verified (at `01426656`)

| # | Claim | Result |
|---|---|---|
| P1 | re-arm at `entry.deadline + repeat` | ✓ `vm/natives_timer.rs:450` |
| P2 | spec: step 9.11 re-runs; run steps after a timeout step 2 takes startTime after the callback | ✓ (webref, both bodies). Nuance: 9.11 runs **inside** the task, so before the post-task microtask checkpoint (`webref body html event-loop-processing-model`, step 2.8). elidex re-arms after the checkpoint (PM 981). D-1 places the clock read accordingly |
| P3 | termination today = monotone `deadline + repeat` + the 4 ms floor | ✓ `MIN_INTERVAL_REPEAT_MS` doc `:63-69`, `schedule_timer` comment `:144-149` |
| P4 | three `tests_timer.rs` cells pin catch-up | ✓ `set_interval_re_arms_after_each_fire` `:178-194` (3 fires in one drain, then 4 more in the next), `set_interval_zero_delay_does_not_infinite_loop` `:196-223` (bounded count, `<= 10`), `clear_interval_stops_repetition` `:225-239` (two fires in one 100 ms drain) |
| P5 | #681 invariant: entry in `current_timer` through the checkpoint; both install sites `debug_assert!` | ✓ install `:416-420`, take `:429`; AbortSignal path assert `:379-383` |
| P6 | #681 cell drains at the entry's own deadline, then `+ 10 ms` | ✓ `vm/tests/tests_timer_checkpoint_gc.rs:55-72` |
| P7 | `schedule_timer` uses `Instant::now()` for the initial deadline | ✓ `:161`. Also `AbortSignal.timeout` (`vm/host/abort_statics.rs:83`), a third site of the same clock |
| P8 | `// Readers:` census comment | ✓ `:258-266` (unchanged by every PR, §1.1) |
| P9 | the timer fields on `VmInner` | ✓ `vm/mod.rs`: `timer_queue` `:2626`, `current_timer` `:2630` (ungated), `active_timer_ids` `:2641` (doc `:2633-2640`), `start_instant` `:2656` (`engine`-gated); literal in `vm/init.rs:834-838` |
| P10 | the timer GC roots | ✓ `GcRoots` fields `vm/gc/roots.rs:81-85`, `mark_timer_entry` + both loops `:421-436`, `GcRoots` literal `vm/gc/collect.rs:1103-1104` (unchanged by every PR: no root is added, §2 (a)) |

### §0.2 Premise errors and drift found

- `MIN_INTERVAL_REPEAT_MS`'s doc (`:63`) says "WHATWG §8.7 step 11 approximation". The 4 ms clamp is step **6**
  (step 11 sets the task's nesting level). Fixed by PR-1's rewrite of that doc (PR-1 §1).
- Five more wrong `§8.7 step N` cites in `vm/natives_timer.rs` (R1 A4-1; checked against
  `webref body html timer-initialisation-steps`): `:31` "step 13.2" (the args are passed at step 9.7); `:84` "step 2"
  (negative → 0 is step 5); `:113` "step 1" (a string handler runs at step 9.8; step 1 is the Trusted Types / CSP
  check); `:127` "step 2 converts timeout via ToNumber" (the conversion is Web IDL's, before the algorithm runs — the
  note after step 15); `:470` "step 13.1" (thisArg is step 2, used at step 9.7). PM 984 routed the six `§8.7 step N`
  cites of this file to the CS cite-sweep lane. Receiver: the CS lane's timer unit, recorded in its SSoT
  (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/codex-lanes/cs/ssot.md:114`, held outside the repo: five of
  the six sites stay in the unit, PR-1 owns `:63`, PM 1199). No PR of the program fixes the five; `:63`'s comment PR-1 rewrites
  anyway (§1.1, CS-lane row).
- Rev 1 cited `AbortSignal.timeout`'s `Instant::now()` at `abort_statics.rs:84`; it is `:83` (the file is unchanged
  since `eeef06c6`, so Rev 1's cite was wrong, not stale).
- The nesting slot's Resolution condition (the slot ledger's row `#11-vm-timer-nesting-level-clamp`)
  already contains the termination clause ("re-arm した entry を同じ drain の中で発火させない") and the
  `MIN_INTERVAL_REPEAT_MS` doc pointer. PM 987 moves them to this slot; PM 1134 places the narrowing at PR-1's landing,
  which under (S) is the stacked landing of PR-1 and PR-2 (PM 1291; §5, §6).

### §0.3 Revisions

| Rev | Change | Decision |
|---|---|---|
| 1 | First draft at `eeef06c6`, one PR. | PM 987 frame |
| 2 | Umbrella + PR-1 (D-2) / PR-2 (D-1); base re-pinned to `01426656`; plan-review R1 at `5df42aa4` folded (the review record is held by the PM): A2-1 → §2 (e) and PR-1 §4.3; A2-2 → §4 D-2; A3-1 → this split; A3-2/A5-3 → §1 Out and PR-1 §7; A3-3 → §1 Out; A3-4 → PR-2 §5; A4-1 → §0.2; A4-2 / A4-4 → §3; A4-3 → PR-1 §2 / PR-2 §2; A5-1 → removed; A5-2 → §0; A5-4 → §7; A5-5 → §1.1; A5-6 → PR-1 §4.3 / §5; A2-3 → PR-1 §1 / §8. | PM 1134 |
| 2.1 | §3 step-9.8 row and §6: the string-handler defect's receiver is the new slot `#11-vm-timer-string-handler-dynamic-code`. Every cite re-checked at `c1c71c31`: of the cited files only `vm/mod.rs` changed (`:1752`, a 2-for-2 line swap above the timer fields), so all line cites hold and the base stays `01426656`. | PM 1139 |
| 2.2 | Plan-review R2 at `daa83752` folded (record held by the PM): F1 / F5 / F8 → §2 (f) and its pairs, §3 step-4.2 row (both branches), §1 In / Out, §5, §8 (PR-2 widens: start-order `seq` tie-break, incl. `AbortSignal.timeout`'s construction, the program's first `vm/host/` touch); F2 → §1.1 PR-1b row (semantic coupling; PM 1139 (2) re-ruled) and the hand-off line in the PR-A1 memo's §9 item 7; F3 / F14 → §7 (order R-JS-1 → R-JS-2 → R-JS-3 → PR-1 → PR-2); F4 → §3 step-9.8 row; F6 / F16 → §0.2, §1.1 CS-lane row; F9 → §5.1; F10 → §2 (e), §5.1; F12 → §4 D-2; F15 → §6; F17 → §1 Out. Children Rev 1.1 carry F5 / F7 / F9 / F11 / F13 / F17 (PR-1) and F1 / F9 (PR-2). | PM 1199 |
| 2.3 | PR-2 Rev 1.2 (the re-arm `seq` taken at the `rearm_start` read, its cell PR-2 §4.6 and mutant M12; PM 1206) and R2's focused re-checks on `daa83752..d6df0ba4` folded (records held by the PM): A3 IMP-1 → §2 (f) branch (iii), d×f, e×f, the new b×f row, §3 step-4.2 row; A4 MIN → §2 (f) states step 4.2's condition once, in the spec's milliseconds, and d×f / §3 point to it; A5 IMP-1 → §1.1 PR-1b row and §6 (PR-2's three sites under "whichever lands later", no gate of their own; PM 1207); A3 IMP-2 / A5 MIN → §1.1, §6 (the PR-1b-first branch, "the cadence PR" per site set); A5 IMP-2 → §7 (PM 1204 dates); A3 / A5 MINs → §0.3, §1.1, §5, §5.1, §6. Children: PR-1 Rev 1.2, PR-2 Rev 1.3; the PR-A1 memo's §9 item 7 and §0.1. | PM 1206 / PM 1207 |
| 3.0 | Re-slice (PM 1212): the step-4.2 fire order leaves PR-1 / PR-2 for its own per-PR plan, PR-3 (`docs/plans/2026-11-vm-timer-fire-order.md`, Rev 1). PR-3 holds (f)'s mechanism: the `seq` tie-break with PM 1206's placement, PR-2 Rev 1.3's cells §4.4–§4.6 and mutants M10–M12, the PM 1199 Q1 widening, PM 1207's gate rule for the three `seq` sites, and branch (i) with its resolution (the order stop, PR-3 §4.2; it narrows §1 Out's bullet on timers created during a drain). PR-1 and PR-2 cite (f) as an open defect with PR-3 as receiver. Order PR-1 → PR-2 → PR-3 (the driver's proposal in this revision; ruled by PM 1214, §5); the slot closes at PR-3's landing (§6). Re-check #2 on `d6df0ba4..14a7d324` folded (records held by the PM): A3 IMP-1 → §2 (f) (i) (reachable in the shell on a reading tie, stated per tree; owner PR-3), c×f, §1.1, §3, §6; A3 MIN-1 / MIN-2 / MIN-3 → §2 (f) (the case split is re-arm vs first schedule; the residue's two sources; the branches defined by start order); A3 MIN-4 → §1.1, §6 (L3: 5 at PR-1's landing, PR-3's 3 at PR-3's); A3 MIN-5 → PR-2 §8; A5 MIN-1 / MIN-2 → §7 and the Status line; A5 MIN-3 / MIN-4 → §1.1, §2 c×f, §6; A5 MIN-5 → PR-3 §1 and §5.3. New in this revision, from re-deriving (f) per tree: the equal-deadline cases PR-2's clock leaves under the `id` tie-break (§2 (f) (ii), (iii)). Children: PR-1 Rev 2.0, PR-2 Rev 2.0, PR-3 Rev 1; the PR-A1 memo's §9 item 7 and §0.1. | PM 1212 |
| 3.1 | PM 1222 and re-check #3 on `14a7d324..73b66e5a` folded (records held by the PM). **Q1** (A5 IMP-1): invariant (f)'s statement, its pairs, §3's step-4.2 row and the two ordering MINs of re-check #2 (A5 MIN-3 / MIN-4) move to PR-3 (PR-3 §4.0, §3); this memo keeps pointers. **Q2** (A3 IMP-1, MIN-5): D-2's mechanism is the generation stamp, in PR-1 — no `timer_rearm_pending`, no new GC root, no move after the loop; the drain ends at a head carrying its own number, an O(1) test. It supersedes PM 987 / PM 1134 for the mechanism (the guarantee is unchanged) and PM 1220's acceptance of the order stop; branch (i) is closed in PR-1, and PR-3 adds only the ordering. §1, §1.1, §2, §3, §4 D-2, §5, §6, §8 re-derived. **Q3** (A5 IMP-2): §6 PR-1 landing, the ledger row's scope. Other folds: the PR-3 order is PM 1214's (Status, §5, §7); A3 MIN-1 → §5 and PR-2 §0; A3 MIN-2 / MIN-3 / MIN-6 → PR-3 §4.0, §5, §6; A3 MIN-4, A5 MIN-1 → PR-3 §4.0 c×f, §1.1, §6, PR-1 §4.4; A5 MIN-2 → PR-1 §1.1; §7's re-check gate (PM 1207) and PM 1222's process. PR-1b counts: PR-1 three (was five), PR-3 three (§1.1). New: PR-2's in-callback cell (PR-2 §4.3); the forcing technique (§5.1). Children: PR-1 Rev 3.0, PR-2 Rev 2.1, PR-3 Rev 2; the PR-A1 memo's §9 item 7 and §0.1. | PM 1222 |
| 3.2 | PR-1's slice review at `0c80d35c` folded (record held by the PM), with PM 1277 and PM 1279. **IMP-2**: D-2's mechanism is a drain-local first re-arm, compared through the heap's own `Ord` (PR-1 §1.1); the generation stamp of Rev 3.1 joins the rejected options (§4 D-2). PM 1277 supersedes PM 1222 Q2 for the mechanism; the guarantee and the stop's behaviour are unchanged. PR-1 adds no timer-surface site and touches neither `vm/mod.rs`, `vm/init.rs` nor `vm/host/abort_statics.rs`; L3's count is 3, PR-3's (§1.1, §6, §7). **IMP-1**: PM 1229's reading 2 (the note of `0c80d35c`) is withdrawn — on PR-1's tree alone lateness is unbounded; the bound's text is a marked placeholder (§3.1, PR-1 §1.3) and the landing shape is pending, with four rejected shapes recorded (§5 "Landing shape"). **IMP-3**: the held re-arm is within its own step-4.1 wait (VM-defined, termination); step 4.3 covers only the due entries ordered after it (§3, PR-1 §1.3 / §2 / §3). **IMP-4**: the 4 ms floor is named a defect against timer initialization steps, step 6 — nesting defects (a) / (b), PR-3 §4.0's names — in the three memos that state the floor (this one, PR-1, PR-3; PR-2 does not state it) (§0, §1.1, §4 D-2; the word "all four" corrected in Rev 3.3). New: the pre-existing id-wrap defect and its slot `#11-vm-timer-id-wrap-collision` (PM 1279; §1 Out, §1.1). MINs folded in PR-1 (its §1, §3, §5, §8). Children: PR-1 Rev 4.0, PR-2 Rev 2.2, PR-3 Rev 2.1; the PR-A1 memo's §9 item 7 and §0.1. | PM 1277 / PM 1279 |
| 3.3 | The D-2 focused re-check at `c7e53641` folded (record held by the PM: `plan-review-pr1-slice-0c80d35c.md`, section "D-2 focused re-check at c7e53641"), accepted by the PM (unnumbered reply 11-29, main-0a). **IMP-1**: PR-1 §4.7, §4.6 with the repeats swapped, and its mutant M15 (the update replaces without comparing); M13 behaves as the fix there, so both cells stay. **IMP-A**: the waits behind a held re-arm are split — an entry that started before the re-run (or after it, with no step-4.2 relation) waits by its own step 4.3; an entry that started after the re-run and against which the re-run meets the step-4.2 condition waits by step 4.2 until the re-run completes (branch (i)), and only the time past that completion is its own step 4.3 (§3 step-4.3 row; PR-1 §1.3, §2, §3; PR-3 §4.0 c×f). **IMP-B** (PM 1286): "a gate on `TimerEntry` and its trait impls takes them with it" was false in Rust — a `#[cfg]` on `struct TimerEntry` removes neither the separate `TimerKey` nor its impls (dead in `default`), and the inherent `impl TimerEntry { fn key }` stops compiling once the type is gated out; PR-1b gates them as items of their own. The bare count is replaced by named items per PR (§1.1, §6): PR-1's four, PR-3's two; `TimerEntry::seq` leaves the list (PM 1288; the reason is §1.1's). PM 1284 (1)'s reading (they were no site) is WITHDRAWN by PM 1286. **MINs**: PR-1 §5 `>=` is its own mutant M17 (the "≡ M1" argument was circular); M6 defined (no stop, re-arms in a drain-local `Vec`); the update's form fixed in PR-1 §1.1 and M9 re-derived on it; M16 (the update before the cancellation re-check) and its cell PR-1 §4.8; PR-1 §8's O(1) reading check covers the stop's callees; §8's drift grep aligned with PR-1 §8; the stop's "ends at the first re-arm" carries the id-wrap condition (PR-1 §1, §2; PR-3 drops it); "never held from PR-2 on" qualified (while the floor stands, or from PR-3 on; §3.1, PR-1 §1.3); Rev 3.2's "all four memos" corrected. The landing-shape placeholder is unchanged (pending the user). Children: PR-1 Rev 4.1, PR-2 Rev 2.3, PR-3 Rev 2.2; the PR-A1 memo's §9 item 7 and §0.1. | unnumbered PM reply 11-29 (main-0a) / PM 1286 |
| 3.4 | Clerical fold of the delta re-check (`535e0d17`) and PM 1288; no mechanism, cell, mutant or count changes. **PM 1288** rules the drop of `TimerEntry::seq` from the items PR-1b gates (PM 1286 (2) allowed it with a stated reason). Its premise is now stated once, in §1.1's row: `seq` is never gated apart from `Ord` and the heap (PR-3 §4.1), and a field carries no `#[cfg]` of its own that PR-1b would place, so it goes with `TimerEntry`'s gate; it replaces "PR-1b must gate `TimerEntry` whole (the heap's element type goes with the heap)", and Rev 3.3's row, §6, PR-3 §1 / §4.1 and the PR-A1 memo's §9 item 7 and §0.1 point to it. §4 D-2's pending-list bullet states which step orders the entries behind a re-arm (step 4.2 where the re-run meets the condition against them, step 4.3 otherwise; PR-1 §1.3). The older unit "site" gives way to "items PR-1b gates" in the live lines of §6 and PR-2 §8 (the history rows keep the unit they were written in). PR-1 §1.3's third bullet drops a parenthetical (the wait behind entries fired before R precedes R's completion, so it is still the step-4.2 wait); PR-1 §8 names `impl PartialOrd for TimerKey` among the definitions the reader opens, with its mechanical form and the O(1) pipeline's acceptance both marked to run at the implementation head. Children: PR-1 Rev 4.2, PR-2 Rev 2.4, PR-3 Rev 2.3; the PR-A1 memo's §9 item 7 and §0.1. | PM 1288 |
| 3.5 | Landing shape (S), user decision via PM 1291. The IMP-1 placeholder is replaced by the bound itself, stated once in PR-1 §1.3 "Bound" (unbounded on PR-1's tree alone, a regression from base; in spec terms still step-4.3 lateness, the defect being the lost bound), to which §3, §3.1 and §5 point. §5 "Landing shape" states the requirement (one merge carries PR-1 and PR-2 into main; PR-1 is never merged to main alone), PR-1's PR cut from `origin/main`, PR-2's PR opened on PR-1's branch with its own full review, and leaves the merge mechanic to be decided at landing with the PM; (A) one PR joins the list as not chosen (PM 1291), (B) back-to-back stays rejected (PM 1277). The landing-dependent sentences are un-suspended: §0.2, §1 Out, §1.1 (nesting row, PR-1b row), §2, §6 (one stacked-landing entry carrying PR-1's and PR-2's items), §7 (cut order and dates), and the Status line. Children: PR-1 Rev 4.3, PR-2 Rev 2.5, PR-3 Rev 2.4 (§4.0 c×f only). | PM 1291 (user decision) |

## §1. Scope (the program)

**In**: the cadence (D-1, PR-2), drain termination for re-arms with the drain's stop (D-2, PR-1) and the fire order
of the timer heap (invariant (f), PR-3 §4.0: the start-order tie-break), with the doc / comment rewrites that state
any of them, the re-derived cells and the new cells. The file-level lists are in each per-PR plan's §1.

The program is core VM: no engine-independent timer crate exists to route through
(`git grep -l -i 'setInterval\|TimerQueue\|timer_queue' -- crates` hits only `crates/script/elidex-js/src`), so the
Layering mandate has no algorithm to map (R1 A1, FP). One `vm/host/` site is touched, by PR-3 only:
`AbortSignal.timeout`'s `TimerEntry` construction (`vm/host/abort_statics.rs:75-87`) takes its `seq` (One issue one
way: every heap entry carries the same fields). That native already reserves the timer id and pushes the entry
there; the `seq` is one more field of that core-type construction, marshalling-free, with no algorithm moved into
`vm/host/` and no `EcsDom` call, so the mandate's `host/` limit holds. PR-1 touches no `vm/host/` file (PM 1277).

**Out**:

- **Nesting level** (steps 4 / 6 / 10 / 11): no `TimerEntry` nesting field; `MIN_INTERVAL_REPEAT_MS`'s value and the
  unconditional interval floor unchanged — `#11-vm-timer-nesting-level-clamp` (§1.1).
- **`#11-vm-timer-oneshot-self-clear-cancelled-leak`**: the one-shot branch (`:456-460`) is adjacent and not edited.
- **Timers created during a drain** (a callback's `setTimeout(g, 0)`) still fire in the same drain when due — from
  PR-1 on, when due and ordered before every re-arm the drain has made (the drain ends at the first re-arm it made,
  PR-1 §1.3; a timer ordered after one waits with it — for how long is PR-1 §1.3 "Bound": PR-1's tree never reaches
  main alone (§5), and from PR-2 on it is one drain). Not a defect: each fire is its own task,
  and the spec lets the event loop run a due task after the current one; firing a due new timer next is that.
  Termination is not at risk in the shell: every host caller passes
  `now = Instant::now()` taken at the call (`engine.rs:344`, `vm/worker_thread.rs:227`, `vm/sw_thread.rs:475`), and a
  timer created later in the drain gets `Instant::now() + delay` from a later reading, so it is after `now` unless
  `delay` is 0 and the two readings are equal; a chain of those ends once the clock advances. Only a test's synthetic
  future `now` lets such a chain run inside one drain, and it ends when real time passes `now`. PM 987 scopes the
  structural guarantee to re-arms, and the stop adds no guarantee for these chains: it only keeps them behind
  the re-arms that precede them. That narrowing changes a bullet PM 987 framed; PM 1220 accepted it on the condition
  that the review treats it as such a change, and since PM 1222 it is PR-1's stop that effects it: PR-1's slice
  review carries the condition (PR-1 §0) and the stacked landing of PR-1 and PR-2 carries the narrowing (§5, §6).
  No slot (R1 A3-3).
- **Injected clock** (§4 D-1 rejects it). The drain's `AbortSignal.timeout` path (`:362-402`): unchanged (only its
  entry's construction takes a `seq`, PR-3; the stop is part of the peek that precedes its pop as it precedes any
  other). Id reuse (steps 9.3 / 9.10's uniqueHandle): unchanged.
- **Id wrap** (pre-existing, adjacent; PM 1277 condition 6, PM 1279): `next_timer_id` wraps (`wrapping_add`,
  `:156-157` and `vm/host/abort_statics.rs:75-76`) with no check that the id is free. HTML timer initialization
  steps, step 3 asks for an id that "does not already exist in global's map of setTimeout and setInterval IDs"
  (`webref body html timer-initialisation-steps`), so after 2^32 schedules an id still in use can be handed out
  again: a defect against step 3, at base. It breaks cancellation (two live entries answer to one id) and the
  distinctness of the heap's `(deadline, id)` key, on which PR-1's "the drain ends exactly at its own first re-arm"
  rests (termination does not; PR-1 §1.1). Not fixed by this program. Receiver: the registered slot
  `#11-vm-timer-id-wrap-collision` (owner VM P4; PM 1279).
- **String handlers** (step 9.8): out; §3 row (R1 A4-4).
- **`VmInner` sub-struct** (a `TimerState` grouping): the registered slot `#11-vm-inner-substruct-decomposition`
  (PM 517, owner VM P4, Re-eval-date 2026-12-15). Whether that decomposition is a touch-time split or a design program
  is the owner's open proposal on the slot; this memo makes no claim either way. The per-touch verdict is PR-3 §8's:
  PR-3 is the only cadence PR that touches `vm/mod.rs` (R1 A3-2 / A5-3; R2 F17).

### §1.1 Split against the related slots (the PM narrows the ledger at landing; no memo here edits the ledger)

| Slot / work | Owns after this program |
|---|---|
| this slot | cadence (step 9.11 + run steps after a timeout step 2; PR-2); drain termination for re-arms (structural, D-2: the drain's stop at the first re-arm it made, held in a local of the drain, which also closes the fire order's branch (i); PR-1); the fire order (run steps after a timeout step 4.2, PR-3 §4.0; PR-3): the start-order tie-break that closes the equal-deadline cases of branches (ii) and (iii), with branch (iii)'s placement (the re-arm `seq` taken at the `rearm_start` read); the `MIN_INTERVAL_REPEAT_MS` doc pointer (PR-1) |
| `#11-vm-timer-nesting-level-clamp` (narrowed at the stacked landing of PR-1 and PR-2, PM 1134 / PM 1291; its cross-reference gains the stop's cell at that same landing) | the timer nesting level as entry state and steps 4 / 6 / 10 / 11, for setTimeout and setInterval alike. Its two defects against timer initialization steps, step 6 — the names are PR-3 §4.0's, used by the three memos that state the floor (this one, PR-1, PR-3): **nesting defect (a)**, no clamp on a first schedule (`setTimeout`, or `setInterval`'s first run) at nesting level > 5; **nesting defect (b)**, the unconditional 4 ms floor on every re-arm (`MIN_INTERVAL_REPEAT_MS`). Its Resolution's termination clause and doc-pointer clause are discharged by PR-1. Its cross-reference (keep #681's invariant and `tests_timer_checkpoint_gc`) stands as it is: PR-1 adds no root (§2 a×c). Of step 4.2 it owns only the residue (PR-3 §4.0 (iii)): recorded values that do not preserve the spec's ≤, from its defects (a) and (b). Branch (i) is not its: PR-1's stop closes it (PM 1222). What lifting the floor changes for the order, when it may happen and what the nesting slot then owes are stated once, in PR-3 §4.0 c×f; in short: the stop it needs is on main from the stacked landing of PR-1 and PR-2 (§5), so lifting the floor is not ordered against PR-3 |
| `#11-vm-timer-oneshot-self-clear-cancelled-leak` | unchanged; separate PR |
| L3 brand-check PR-1b (timer surface engine-only) | PR-1b's ruled population: "gating the whole timer surface (the globals, the heap and its `VmInner` fields) out of `default`" — PM 616 (3) / 617, recorded in `docs/plans/2026-11-elidex-js-default-row-pra1.md` §2.1, with that memo's hand-offs to L3 in its §9 item 7 (`VmInner::timer_queue`'s doc, `vm/globals.rs:100-110`). The coupling is **semantic**: this program adds to that population items PR-1b gates — the unit of every count here: an item (a Rust item, a field or an initialiser) that PR-1b's surface gate must name and act on with a `#[cfg]` of its own (PM 1286). Per PR: **PR-1's four**, all in `crates/script/elidex-js/src/vm/natives_timer.rs` — `struct TimerKey` (NEW; its derived `Clone`, `Copy`, `PartialEq`, `Eq` go with the struct's own gate), `impl Ord for TimerKey` (NEW), `impl PartialOrd for TimerKey` (NEW), and the inherent `impl TimerEntry` block holding `fn key` (NEW) (PR-1 §1.1). In Rust a `#[cfg]` on `struct TimerEntry` removes neither the separate struct `TimerKey` nor its impls — they would survive, dead in `default` — and the inherent `impl TimerEntry { fn key }` stops compiling once the type is gated out, so PR-1b gates them as items of their own (PM 1286; PM 1284 (1)'s reading, that they were part of the entry type's definition and no site, is WITHDRAWN by PM 1286). PR-1's termination state is a local of the drain, inside the gated `impl VmInner` (PM 1277): no field, no counter, no init. **PR-2's none** (`rearm_start` is a local inside the same `impl`). **PR-3's two** — `VmInner::next_timer_seq` (NEW, `crates/script/elidex-js/src/vm/mod.rs`) and its init in the `VmInner` literal (`crates/script/elidex-js/src/vm/init.rs`). Six in all. `TimerEntry::seq` (NEW, PR-3) is not one (PM 1288; PM 1286 (2) allowed the drop with a stated reason): `seq` is never gated apart from `Ord` and the heap (PR-3 §4.1), and a field carries no `#[cfg]` of its own that PR-1b would place, so it goes with `TimerEntry`'s gate and PR-1b takes no act on it (Rev 3.2 counted it, as it counted three PR-3 sites). Not items either, for the same reason one level up: the lines inside the timer code that read or write them — `schedule_timer`'s `seq` field line and its `next_timer_seq` take / increment, which PR-1b's surface gate takes with `schedule_timer` whole (the globals' scheduler, pushing to the heap the gate removes), as it takes the `next_timer_id` take / increment beside them (`vm/natives_timer.rs:156-157`), which A1-10 does not list either; the drain's lines (the `first_rearm` local, its update, the stop, the re-arm's `seq`), inside the already gated `impl VmInner` (`vm/natives_timer.rs:267`); and `AbortSignal.timeout`'s `seq` (`vm/host/abort_statics.rs`), whose file is outside `default` already (`#![cfg(feature = "engine")]`, `:18`). The items have no gate of their own until PR-1b (ungated, like `TimerEntry`, its trait impls and `next_timer_id`, which read or sit beside them). For each PR's items, whichever of PR-1b and that PR lands later takes them under the PM 616 (3) / 617 gate (PM 1207's rule, applied to PR-3's items by PM 1212 and to PR-1's by PM 1286): if PR-1b is on the PR's base, the PR gates its items itself (PR-1 §1.1, PR-3 §4.1; checked at its landing, §6); otherwise the PM tells L3 at that PR's landing the named items (§6; for PR-1, the stacked landing of PR-1 and PR-2, whose base is the one that counts, §5). The PR-A1 memo's §9 item 7 carries the same list. PM 1199 re-ruled PM 1139 (2): Rev 2.1's reading (no `cfg` gate added, so a textual rebase only, R1 A5-5) is withdrawn. The nesting slot's Coupling clause ("順は PR-1b の後 (PR-A1 の暫定の gate が畳まれた後)") is not inherited by the clauses PR-1 takes over: PM 1199 orders the cadence PRs against PR-1b by "whichever lands later", not after it |
| `#11-vm-timer-id-wrap-collision` (registered, owner VM P4; PM 1279) | the id-wrap defect against timer initialization steps, step 3 (§1 Out): an id handed out while still in use. Pre-existing and not changed by any PR of this program; PR-1 states which of its claims holds only up to it (PR-1 §1.1), and PR-3's `seq` key does not depend on ids |
| CS cite-sweep lane, timer unit | the six `§8.7 step N` cites of `vm/natives_timer.rs` routed by PM 984 (§0.2). `:63` leaves the unit's population (six → five): PR-1 rewrites that doc. The CS lane keeps `:31`, `:84`, `:113`, `:127`, `:470`. PR-1 also appends the string-handler receiver to the `:113-117` comment (PR-1 §1 item 3) without touching its step cite, so that overlap is textual. PM 1199 told the CS lane; its SSoT records it (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/codex-lanes/cs/ssot.md:114`) |

## §2. Coupled invariants (edge-dense enumeration; the one statement for (a)–(e))

- **(a) Rooting** — every `TimerEntry` whose callback / args may be used later is reachable from a GC root at every
  allocation: `timer_queue` and `current_timer` (#681: from install through the checkpoint to the decision). A re-arm
  goes from `current_timer` straight back to `timer_queue` (PR-1), so the program adds no root.
- **(b) Cancellation** — `active_timer_ids` is the authoritative live set over `timer_queue` ∪ `current_timer`; a
  cancel during the callback (spec 9.9) or its checkpoint (spec: the next task's 9.2–9.3) is honoured by the one
  folded re-check at the decision point; a cancel of an entry already re-armed is honoured at its pop in a later
  drain (`:348-361`).
- **(c) Termination** — one drain fires each interval at most once: a re-arm goes back to the heap, the drain keeps
  the key of the first re-arm it made in a local, and the loop ends when the head does not pop strictly before that
  key, an O(1) test through the heap's own `Ord` (PR-1 §1.1; PM 1277).
- **(d) Clock** — one monotonic clock (`Instant`) for initial deadlines (`schedule_timer`, `AbortSignal.timeout`),
  re-armed deadlines (PR-2), and `performance.now()`'s origin (`VmInner::start_instant`, `vm/mod.rs:2656`).
- **(e) Test expectations** — every timer assertion is deterministic: deadlines are read from `timer_queue`, wall time
  only appears as monotonic brackets (`Instant` ordering), never as an elapsed-time bound, and no assertion counts or
  sequences fires of an entry whose deadline can coincide with another entry's in a way that depends on whether that
  other entry is also due in the same drain (two `Instant::now()` readings can be equal, so a drain at A's deadline
  may or may not also fire B). The relative order of coinciding entries is fixed by the tie-break (PR-3 §4.0), so an
  assertion may rely on it (R1 A2-1; R2 F10).
- **(f) Fire order** — HTML run steps after a timeout, step 4.2. A pointer: the statement, the condition, the three
  branches and (f)'s pairs (c×f, d×f, e×f, b×f; a×f does not intersect) are PR-3 §4.0 (PM 1222 Q1). PR-1 and PR-2
  cite (f) as an open defect with PR-3 as the receiver, each for the part its tree leaves open.

Intersections among (a)–(e) (owner PR in brackets):

| Pair | Intersection |
|---|---|
| a × b | [PR-1] the decision takes the entry out of `current_timer` and immediately either drops it (cancelled) or pushes it to `timer_queue`; no JS runs and nothing allocates between the take and the push (as at base) |
| a × c | [PR-1] a re-arm is in `timer_queue`, already a root (`vm/gc/roots.rs:431-433`), while **later** fires of the same drain run JS and may collect; the drain's local holds a key (a deadline and an id), no `ObjectId`, and needs no rooting. Termination that set re-arms aside in a drain-local `Vec` would be a #681-class use-after-free (PR-1's M6) |
| a × d | [PR-2] the clock read is a plain `Instant` taken while the entry is still in `current_timer`; it does not move the entry (PM 981's order is kept) |
| a × e | [PR-1 / PR-2] #681's cell keeps its first drain. Its second drain at `first + 10 ms` is exactly the re-armed deadline under PR-1 (time unchanged), so PR-1 keeps it; under PR-2 it would be wall-clock dependent, so PR-2 reads it from `timer_queue` |
| b × c | [PR-1] a re-arm cancelled by a later fire of the same drain: `cancel_timer` finds the id in `active_timer_ids` and moves it to `cancelled_timers`; the entry stays in the heap and is skipped at its pop in a later drain — the existing lazy-cancel path, no new branch. If it is the drain's first re-arm and the head, it ends that drain like a live re-arm (PR-1 §1.1) |
| b × d | [PR-2] the clock is read before the re-check even if the callback cancels itself; the value is then unused (no observable effect) |
| b × e | [PR-1] the re-derived `clear_interval_stops_repetition` drains once per fire and asserts that after the clearing fire no entry with the id is in `timer_queue` and the id is in neither set |
| c × d | [PR-1, holds under PR-2] termination does not depend on the clock: a re-armed deadline `<= now` (the test's `now` ahead of real time, a late drain on PR-1's clock, or `repeat = 0` if the nesting slot later lifts the floor) does not pop strictly before the drain's first re-arm, is not popped by that drain, and fires at a later one |
| c × e | [PR-1] the re-derived interval cells assert exactly one fire per drain per interval, with the drain's `now` well past the re-armed deadline (red at base); the cells that need a second timer to fire in the same drain force its deadline before the re-arm's (PR-1 §4.3; §5.1) |
| d × e | [PR-2] the cadence cell brackets `rearm_start` between two deadlines `schedule_timer` itself recorded, so its assertions follow from `Instant`'s monotonicity alone |

Also: **`next_timer_deadline`** (`:285-291`) reads only `timer_queue`, and every re-arm is in `timer_queue` from its
push on. So the next-wake hint sees every re-armed entry, with no change to that function; after a drain that ended
at a due re-arm the hint is already past. Only the content shell reads the hint: the worker and service-worker loops
wait a fixed 16 ms between drains (`vm/worker_thread.rs:214`, `vm/sw_thread.rs:235-240`). What follows for the
entries a drain leaves due is PR-1 §1.3 "Bound" (the reason for §5's landing shape).

## §3. Spec coverage map

Generated with `.claude/tools/webref coverage-map html 8.7 html 8.1.7.3` (both verified; anchors
`#timer-initialisation-steps`, `#run-steps-after-a-timeout`, `#event-loop-processing-model`). Steps as webref prints
them. The Touch column names the PR; each per-PR plan's §3 holds its subset.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.7 | handler is a Function; returns or throws ("report") | `fire_current_timer` (unchanged); PR-2 reads `rearm_start` after it on both outcomes | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.8 | handler is a string | not supported: `schedule_timer` throws a TypeError (`:112-120`), a defect against the spec (steps 9.8.5–9.8.6 create and run the classic script; step 1 is the Trusted Types / CSP gate). Out of this program; unchanged. String compilation is dynamic code: its split is `docs/design/ja/14-script-engines-webapi.md` §14.1.1 (the strict half core, the sloppy half the LegacySemantics plugin), and step 1 adds the Trusted Types / CSP gate. Receiver: `#11-vm-timer-string-handler-dynamic-code` (PM 1139, owner VM P4; the strict-source handler is the core defect, the sloppy half goes to LegacySemantics). This program does not fix it | ✗ (out) | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.9–9.10 | id cleared during the handler | folded re-check at the decision (`:445`); PR-1's not-cancelled branch pushes to `timer_queue` and updates the drain's first-re-arm local | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.2–9.3 (next task) | id cleared during the post-task checkpoint, or by a later fire of the same drain after the re-arm | the same folded re-check; for an entry already re-armed, the pop-time skip (`:348-361`) in a later drain | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | PR-1: the re-arm push, whose key goes into the drain's first-re-arm local, id kept in `active_timer_ids`; PR-2: deadline `rearm_start + repeat`; PR-3: the re-run's `seq` (NEW) taken at the `rearm_start` read | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 13 | first schedule: run steps after a timeout starts | `schedule_timer`'s construction (`:159`); PR-3: it takes a `seq` (NEW) beside the id. (PR-1 changes no construction) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.12 | repeat false → remove the id | one-shot branch (`:456-460`), not edited | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 5–6 | timeout < 0 → 0; nestingLevel > 5 and timeout < 4 → 4 | not touched: `clamp_delay_to_duration`, `MIN_INTERVAL_REPEAT_MS` (PR-1: doc only, naming nesting defect (b) as a defect against step 6) — nesting slot | ✗ (out, §1.1) | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 4, 10–11 | nesting level read / incremented / recorded | not touched — nesting slot | ✗ (out, §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 2 | startTime = current high resolution time | PR-2: `rearm_start = Instant::now()` (D-1) | ✓ | yes (callback duration) |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | wait for same-orderingIdentifier invocations that started before this one with milliseconds ≤ this one's | a pointer: the row, split by branch, is PR-3 §3's, and the condition and the branches are PR-3 §4.0 (PM 1222 Q1). Owner **PR-3** (the tie-break); branch (i) is closed by PR-1's stop. Until PR-3 the equal-deadline cases are an open defect against the spec, named in code by PR-1 and PR-2 with PR-3 as receiver | ✓ (PR-3 §3; the residue is nesting defects (a) / (b), out, §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.1 | wait until milliseconds have passed | PR-1: the re-arm a drain holds (D-2) is a new invocation (step 9.11 → step 13 → step 2) whose wait of `repeat` has not elapsed at the drain's `now`; holding it is VM-defined (termination) and lies within that wait. It is due at `now` only through the step-2 deviation (`entry.deadline + repeat`), which PR-2 removes | ✓ from PR-2 | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.3 | optional further implementation-defined wait | PR-1: the due entries ordered after a held re-arm wait with it (the stop; PR-1 §1.3 "Which wait is which"). An entry that started before the re-run, or after it with no step-4.2 relation to it, waits by its own step 4.3 — lateness, never earliness. An entry that started after the re-run and against which the re-run meets the step-4.2 condition (milliseconds ≤ its own) waits by its step 4.2 until the re-run completes — the order the stop gives (branch (i); the step-4.2 row) — and only its wait past that completion is its own step 4.3. Not the re-arm's own hold (the step-4.1 row). How long: PR-1 §1.3 "Bound" (§3.1) | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | `drain_timer_fire_checkpoint` (unchanged); the entry stays rooted through it (#681, kept by PR-1); PR-2 reads `rearm_start` before it | ✓ | yes |

**Breadth**: K=1 spec, M=14 rows. **Split decision**: by the spec breadth alone, single PR (K<4, M<20); the split into
PR-1 / PR-2 / PR-3 comes from the §2 edge density (PM 1134, PM 1212), not from breadth.

### §3.1 User-input touch audit

- `setInterval(callback, delay, ...args)`: callback, its duration, `delay` and args are page-controlled. New exposure:
  none — the re-armed deadline is later than or equal to base's whenever the drain is on time, and catch-up bursts
  disappear (one fire per drain), so a page can no longer make one drain run `window / repeat` callbacks. PR-1's
  stop is an O(1) test on the heap's head, so its cost does not grow with the number of timers a page creates (the
  stop only: `next_timer_deadline` scans the heap before each drain the content shell plans, as at base; PR-1
  §3.1). It can hold an entry behind a re-arm. On PR-1's tree alone that lateness has no bound (Rev 3.1's "cannot
  starve one" was false there), so that tree never reaches main alone: PR-1 §1.3 "Bound" is the one statement, and
  §5 "Landing shape" (S) the landing that follows from it. From PR-2 on, while the 4 ms floor stands, or from PR-3
  on, an entry due at a drain's start is never held (PR-1 §1.3 "Bound", second bullet: once the floor is lifted,
  PR-2's tree can hold one on a reading tie with a 0 ms re-arm at `now` and a newer `id`). PR-3's
  tie-break changes only the order of entries with equal deadlines; a page-chosen delay cannot reorder others.
- Adjacent pre-existing: timers created during a drain (§1 Out) can still chain inside one drain until the clock
  passes `now`; exposure unchanged.

## §4. Design decisions (umbrella altitude; mechanism in the per-PR plans)

### D-1 Clock: `Instant::now()` read right after the callback (PR-2)

Options: (A) `Instant::now()` at the step-9.11 position (after `fire_current_timer`, before the checkpoint);
(A′) `Instant::now()` at the decision point, after the checkpoint; (B) the drain's `now` argument; (C) an injected VM
clock.

- **(A) chosen** (PM confirmed 11-23). Spec: run steps after a timeout step 2 reads the time inside the re-run, which
  step 9.11 performs after the handler and before the event loop's step 2.8 checkpoint. One issue one way: the same
  `Instant::now()` as the initial deadline (`:161`) and `AbortSignal.timeout` (`abort_statics.rs:83`), and the same
  clock as `start_instant`. No new abstraction (設計優先). It does not re-arm before the checkpoint (PM 981): only the
  read moves; the entry stays in `current_timer` until the decision.
- **(A′)** is also conforming (the extra checkpoint time is a step 4.3 lateness). Rejected because it adds the
  checkpoint's duration to every period, which the spec does not; PR-2's mutant M5 shows its cell distinguishes them.
- **(B) rejected.** The drain's `now` is taken before every callback of the drain (spec: after this one), and in
  tests it is a synthetic future instant, so re-armed deadlines would mix two clocks (`schedule_timer` real, re-arm
  synthetic) — two ways for one quantity.
- **(C) rejected.** It would replace three `Instant::now()` sites and `start_instant`'s consumers to serve tests
  that are already deterministic without it (§5.1). An abstraction for a need that does not exist.

### D-2 Termination: the drain's first re-arm, in a local (PR-1; PM 1277)

**A change to a ratified decision, twice.** PM 987's frame and PM 1134's split ratified D-2 as a rooted pending list
moved into the heap after the loop. PM 1222 Q2 replaced the list with a generation stamp in the heap. PM 1277
supersedes PM 1222 Q2 for the mechanism (PR-1's slice review, IMP-2). The guarantee is unchanged throughout: one
drain fires each interval at most once, whatever the clock or the floor says. So is the stop's behaviour since
PM 1222: the drain ends at the first re-arm it made. PR-1's slice re-review treats the change as a ratified-surface
change (PR-1 §0).

- A re-arm goes straight back to `timer_queue`. The drain keeps, in a local, the key of the re-arm that pops before
  every other re-arm it has pushed, and its loop ends when the head does not pop strictly before that key. Both the
  update and the stop compare through the heap's own `Ord` (a `TimerKey` the entry's `Ord` delegates to), so PR-2's
  deadline and PR-3's tie-break change no line of either. The mechanism — the key, the update, the stop, why the
  head that ends a drain is that drain's own re-arm, and what that rests on — is PR-1 §1.1 / §1.2.
- **State shape** (R1 A2-2; R2 F12): none that outlives the drain. No field on an entry, no field on the VM, no
  initialiser; the local holds a deadline and an id, no `ObjectId`. No per-entity state is introduced, so no ECS
  component is in question and the Side-store→component rule has nothing to judge. There is no unbind interaction
  (PM 1222's unbind condition is moot; PR-1 §1.2).
- **What the stop also decides.** The re-arm stays inside the heap's one order, so the drain is a prefix of that
  order, cut at the first re-arm it made. That closes the fire order's branch (i) in PR-1 (PR-3 §4.0 (i)) and
  narrows §1 Out's bullet on timers created during a drain.
- **O(1).** The stop reads the peeked head and the local; the update is one comparison per re-arm. PR-1 §8 checks
  mechanically, with a control, that the drain's body iterates nothing.
- Rejected:
  - **the generation stamp** (D-2 in Rev 3.1; PM 1222 Q2): a per-entry field `rearmed_by_drain` and a per-VM counter
    `timer_drain_count`, the drain ending at a head that carries its own number. Same behaviour as the local.
    Rejected by PM 1277 because it adds persistent per-entry and per-VM state, a `vm/host/` write site
    (`AbortSignal.timeout`'s initialiser), three PR-1b sites with interim gates, and a no-reset rule across
    `Vm::unbind`, all for a fact that is local to one drain (設計優先: no new state where a local does; One issue one
    way: the heap's `Ord` already says which re-arm comes first);
  - the rooted pending list (D-2 up to Rev 3.0). It holds re-arms outside the heap's order, which opens branch (i);
    closing it on the list needs a scan of the list at every pop, quadratic in a page-controlled number of re-arms
    (re-check #3 A3 MIN-5; PM 1222 rejects the refined scan for that reason), and it adds a root and a move that a
    re-arm kept in the heap does not need. Rev 2 – 3.0 rejected keeping re-arms in the heap because "the loop would
    have to pop and set aside" the entries behind a re-arm at the head; that was wrong (re-check #3 A3 IMP-1): those
    entries are ordered after the re-arm and wait with it, which step 4.2 asks for where the re-run meets the
    condition against them, and step 4.3 allows otherwise (PR-1 §1.3);
  - a local `Vec` of re-arms (unrooted, §2 a×c);
  - snapshotting all ready entries at drain start (it would hold back every timer created during the drain, also one
    that no re-arm precedes — out of scope, §1; the stop holds back only those ordered after a re-arm).
- **`MIN_INTERVAL_REPEAT_MS` stays** (value and use unchanged). It is nesting defect (b), a defect against timer
  initialization steps, step 6 (§1.1), and no termination mechanism: its doc drops the termination claim, names the
  defect and points to `#11-vm-timer-nesting-level-clamp`, which owns it and may remove the unconditional floor
  without reintroducing a hang (PR-1's mutant M7 pins that).

### Fire order (PR-3)

No decision at umbrella altitude. The invariant and its mechanism — the start-order `seq` with its placement
(PM 1199, PM 1206) — are PR-3 §4.

## §5. Split and order

**PR-1 → PR-2, fixed as the order of the work** (PM 1134). PR-1 implements D-2 with the re-arm time left at
`deadline + repeat`; PR-2 then changes only the time. The two reach main together, in one merge ("Landing shape"
below; PM 1291). Reason: with D-1 first, re-armed deadlines would follow the real clock while the existing catch-up cells
still re-fire within one drain up to a synthetic `now`, so how many fires a drain sees would depend on wall time — the
tests would be wall-clock dependent between the two PRs. With D-2 first, every interval cell becomes "one fire per
drain", which does not depend on where the re-arm time comes from, so PR-2 changes no cell's count.

**→ PR-3, fixed** (PM 1214). Reason: PR-3's closure of branch (ii) (PR-3 §4.0 d×f) rests on PR-2's `rearm_start`
(D-1), and the re-arm `seq`'s placement is that read (PM 1206). So PR-3's base needs PR-2, and PR-2's needs PR-1.
The whole chain runs after R-JS-3 (PM 1204, §7).

- **PR-1** (`docs/plans/2026-11-vm-timer-rearm-termination.md`): invariants (a), (b), (c), (e); pairs a×b, a×c,
  a×e (keeps the #681 cell), b×c, b×e, c×d, c×e; of (f)'s pairs (PR-3 §4.0), c×f (its stop closes branch (i)), b×f
  (the lazy-cancel skip, as at base; a cancelled re-arm at the head) and e×f (its cells' order under `id`). Names
  (f)'s branch (ii) as an open defect, receiver PR-3. Owns the heap's key, the drain's first-re-arm local and the
  stop, the three catch-up cells, the GC and cancellation guards, the two two-interval cells, the self-clearing
  cell, the stop cell, the
  termination doc rewrites and the `MIN_INTERVAL_REPEAT_MS` doc.
- **PR-2** (`docs/plans/2026-11-vm-timer-rearm-clock.md`): invariants (a), (b), (d), (e); pairs a×d, a×e
  (re-derives the #681 cell's second drain), b×d, d×e; c×d is checked to still hold; of (f)'s pairs, d×f (its clock
  is the first half: it reduces branch (ii) to the equal deadline) and e×f (its cells' order under `id`). Names (f)
  as an open defect, receiver PR-3. Owns the clock read, the cadence cell, the in-callback cell and the cadence doc
  rewrites.
- **PR-3** (`docs/plans/2026-11-vm-timer-fire-order.md`): invariant (f) and its statement; (b), (d), (e); pairs b×f
  (the unused `seq` of a cancelled re-arm), d×f (closes branch (ii)), e×f (PR-1's and PR-2's cells under `seq`, the
  tie cell, the placement cell, which holds branch (iii), and the two-interval tie cell). Owns the start-order `seq`
  and its tie-break, those three cells and the fire-order doc rewrites. It changes no line of the drain's stop.

PR-2's base contains PR-1, and PR-3's contains both. PR-1 is cut from `origin/main`; PR-2's PR has PR-1's branch as
its base ("Landing shape" below); PR-3 is cut from `origin/main` after the stacked landing has put PR-1 and PR-2 on
it. (Rev 3.1's "each is cut from `origin/main` after its predecessor landed" now holds for PR-3 only.)

### Landing shape of PR-1 and PR-2 — (S) stacked (user decision via PM 1291)

**Why the shape matters**: on PR-1's tree alone the lateness behind a held re-arm has no bound, a regression from
base; PR-1 §1.3 "Bound" is the one statement (slice review IMP-1; PM 1277). PR-2's clock bounds it (PR-1 §1.3 "Bound", second bullet).

**Requirement**: main receives PR-1 and PR-2 in one merge; PR-1 is never merged to main alone. So main goes from
base directly to PR-2's tree.

- **PR-1's PR** is cut from `origin/main` (§7) and gets its own full review (its per-PR plan review as §7 lists).
- **PR-2's PR** is opened with PR-1's branch as its base and gets its own full review (its per-PR plan review as §7
  lists); its review range is its base, PR-1's branch, so each review sees only its own PR's change.
- **One merge** after both reviews carries both into main — the stacked landing, to which §6's obligations for PR-1
  and PR-2 attach. **The mechanic is decided at landing with the PM** (for instance PR-2 retargeted to main after
  PR-1 is reviewed, then one squash merge); whatever it is, it meets the requirement above.

Not chosen or rejected, recorded so they do not return:

- **(A) one PR** (PR-1 and PR-2 as a single PR): not chosen by the user (PM 1291). (S) keeps each PR's separate full
  review, which the repo's rule for edge-dense work asks for (CLAUDE.md "Edge-dense work"), and still never puts
  PR-1's tree on main;
- **(B) back-to-back landing** (PR-1 on main, PR-2 right after): rejected — the regression would sit on main between
  the two (PM 1277);
- **PR-2 first**: the catch-up cells would be wall-clock dependent between the two PRs (PM 1134, the paragraph
  above);
- **a host-hint prerequisite** that makes the worker and service-worker loops read `next_timer_deadline`: the bound
  would still depend on the drain period being below the repeat (PM 1277);
- **option G — the re-arm anchored on the drain's `now`** in PR-1 (`max(entry.deadline + repeat, now)` or
  `now + repeat`): it reinstates D-1's rejected clock (B). With a synthetic future `now` (tests) the re-arm lands on
  the synthetic instant while a timer T started in the drain is on the real clock, so T orders before the re-arm
  and branch (i) reopens; with the real clock it is D-1's (A) / (A′), which is PR-2 itself (PM 1277).


### §5.1 Shared test helper and determinism rule

- Helper `timer_deadline(vm, id) -> Option<Instant>` (NEW, PR-1; `pub(super)` in `vm/tests/tests_timer.rs`, used by both
  timer test files and by every PR's cells): the deadline of the `timer_queue` entry with that id, lazily-cancelled entries included. Ids come
  from `setInterval` / `setTimeout` return values stored in globals.
- Rule (invariant (e), every PR): no assertion reads elapsed wall time. Cells read deadlines from `timer_queue` by id
  and compare them with deadlines `schedule_timer` recorded. Comparisons add durations on both sides
  (`a + D >= b + R`), never subtract from an `Instant` (an `Instant - 3 h` can underflow on a recently booted host).
  A spin until `Instant::now()` passes a recorded deadline is an `Instant` ordering, not an elapsed-time bound. No
  assertion depends on whether an entry whose deadline can coincide with another's is also due in the drain; the
  order of coinciding entries is the tie-break's (§2 (e), (f)).
- **Forcing deadlines** (PR-1 §4.3, PR-3 §5; the one statement of the technique): where a cell needs two entries at
  one deadline, or in an order two `schedule_timer` readings cannot guarantee, it sets the deadlines on the heap and
  keeps everything else real. In Rust: `std::mem::take(&mut vm.inner.timer_queue)`, assert the heap holds exactly the
  expected entries (by id), and push each back as `TimerEntry { deadline: <forced>, ..entry }`, so id, callback,
  `repeat`, args and (from PR-3) `seq` are the real ones. No JS runs and nothing allocates between the
  take and the pushes (§2 a×b's reasoning), so the entries are never unrooted across a collection. A forced value is
  a recorded deadline, a reading taken before the script, or one of those plus a duration.
- Mutation runs: each mutant once, locally, results in the PR body, at most 2 cargo runs in parallel. A mutant's
  expected kill is named as the first assertion it fails.
- **Survivor rule** (every PR; R1 A3-4, R2 F9): a mutant that survives a cell expected to kill it means the cell
  proves something else. Fix the cell (for a padding-separated mutant, enlarge the padding on that mutant's side) and
  re-run, at most two fixes per mutant, recording every run in the PR body. If it still survives, stop and report to
  the PM with all runs. A survivor is never accepted. The mirror case: a mutant a plan marks "must survive" that is
  killed means the cell depends on what the mutant removes (for PR-1's M7, the 4 ms floor). It falls under the same
  cap: fix the cell, at most two fixes, every run in the PR body; if the mutant is still killed, stop and report to
  the PM with all runs. Such a kill is never accepted either.

## §6. Landing obligations

- **The stacked landing (PR-1 + PR-2)** (for the PM; §5 "Landing shape", PM 1291): the one merge that puts PR-1's
  and PR-2's changes on main. PR-1's items and PR-2's are told at that one landing:
  - Narrow `#11-vm-timer-nesting-level-clamp` per §1.1: drop the termination and doc-pointer clauses from its
    Resolution; its (b) now reads "the unconditional floor", no longer "the termination substitute"; add step 4.2 to
    its cross-reference as §1.1's row states it (the residue of PR-3 §4.0 (iii) is its, from its defects (a) and
    (b); branch (i) is closed by PR-1's stop), with what PR-3 §4.0 c×f states for lifting the floor: it may be
    lifted from this landing on, and the nesting slot then re-runs PR-1 §4.4's cell with M1 and M6 as a regression
    check and adds the 0 ms variant PR-1 §4.4 specifies. In the same edit, rewrite that row's 受け側
    (PM 1098 (6)) clause: drop its "cadence の着地の時に" trigger and the narrowing sentence including its 受け入れ条件
    (drain の終了の構造、test の決定性) (this narrowing discharges it; PM 1134 placed it at PR-1's landing, which is
    this one under (S)), and
    re-point the receiver from the branch memo to the landed
    `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` on main.
  - This slot's own ledger row (PM 1222 Q3; re-check #3 A5 IMP-2): its Defect names the cadence only. The PM appends
    the scope this program gives the slot — drain termination and the fire order (§1.1's row) — and records that
    the slot closes at PR-3's landing. This slot stays open after the stacked landing (the fire order remains; PR-3
    is its receiver) — PR-2's slot item, told here too.
  - §1 Out's bullet on timers created during a drain is narrowed by PR-1's stop; the narrowing lands here
    (PM 1220's condition is carried by PR-1's slice review, §1).
  - PR-1b (§1.1; PM 1286): PR-1's four items PR-1b gates, all in `crates/script/elidex-js/src/vm/natives_timer.rs` —
    `struct TimerKey`, `impl Ord for TimerKey`, `impl PartialOrd for TimerKey`, the inherent `impl TimerEntry`
    block holding `fn key`. If PR-1b is on the base the stacked landing is made on, check that the four are under
    PR-1b's surface gate (PR-1 gates them itself); if PR-1b has not landed, tell L3 the four by name, with the Rust
    fact that a `#[cfg]` on `struct TimerEntry` removes none of them. PR-2 adds no item PR-1b gates (§1.1), so
    there is no PR-1b / L3 action for it. PR-3's two items are told at PR-3's landing.
- **PR-3's landing**: close this slot. It closes here and not at the stacked landing because the slot owns the fire order
  (§1.1's row) and because PR-1's and PR-2's code comments name this slot's PR-3 as the receiver of step 4.2's open
  defect: a receiver stays open while a deferral points at it (CLAUDE.md "TODO 先送り禁止"), and PR-3 is the PR
  that removes those sentences (PR-3 §9). PR-1b check (§1.1; PM 1207's rule, applied to PR-3 by PM 1212): if PR-1b
  is on PR-3's base, check that PR-3's two items (`VmInner::next_timer_seq` in `vm/mod.rs`, its init in the
  `VmInner` literal in `vm/init.rs`) are under PR-1b's surface gate (PR-3 gates them itself); if PR-1b has not
  landed, tell L3 that PR-1b's set grows by those two items (and that `TimerEntry::seq` is not one, PM 1288,
  §1.1). No edit of the nesting slot's row at
  this landing: its cross-reference to the stop's cell was added at the stacked landing.
- The step-9.8 string-handler defect (§3) is not this program's: its receiver is
  `#11-vm-timer-string-handler-dynamic-code` (PM 1139). No landing of this program edits that slot.
- PR bodies: each PR's red/green records and mutation table (its plan's test and mutation sections); PR-1's body
  also carries §0.2's CS-lane routing (the CS lane already holds it, PM 1199; no landing action).

## §7. Dates and order

- Plan-review R1 ran 11-26 (at `5df42aa4`), R2 on 11-28 (at `daa83752`, folded in Rev 2.2), R2's focused re-checks
  on 11-28 (on `daa83752..d6df0ba4`, folded in Rev 2.3; re-check #2 on `d6df0ba4..14a7d324`, folded in Rev 3.0 with
  PM 1212's re-slice; re-check #3 on `14a7d324..73b66e5a`, folded in Rev 3.1 with PM 1222). PM 1207's gate — a fold
  is re-checked before the slice reviews — is closed for this fold by PM 1222: no further re-check of the umbrella.
  PR-1's slice review ran 11-29 at `0c80d35c` (record held by the PM; folded in Rev 3.2 with PM 1277 / PM 1279).
  Next: a slice re-review of PR-1, which treats the D-2 change as a ratified-surface change (PR-1 §0);
  `/elidex-plan-review` R1 on PR-3, a full review whose scope includes invariant (f) (PR-3 §4.0); and PR-2's slice
  review. The landing shape was ruled (S) by the user (PM 1291, §5).
- **Order in the VM P4 lane (single driver; PM 1199, PM 1204)**: R-JS-1 → R-JS-2 → R-JS-3 → PR-1 → PR-2 → PR-3
  (PR-3's position after PR-2: PM 1214, §5). The cadence plan work (this fold and the reviews above) runs in R-JS's
  waits; no cadence implementation runs before R-JS-3 lands.
- **Dates (PM 1204)**: P0a-1 lands 12-03, R-JS-1 12-05, R-JS-2 12-07, R-JS-3 12-10. These dates supersede the table
  in the R-JS memo's §8 (`docs/plans/2026-11-vm-native-construct-r-js.md`) until that memo is re-dated; the pointer
  to that memo stands only for what R-JS-1 … R-JS-3 are and for its §8 rules (a) and (b). R-JS-1 is cut on P0a-1's
  landing (rule (a)); each later R-JS child is cut the day its predecessor lands (rule (b)). PR-1 is cut from
  `origin/main` the day R-JS-3 lands; PR-2's PR is opened on PR-1's branch (stacked, §5), so it waits for no
  landing; PR-3 is cut from `origin/main` the day the stacked landing of PR-1 and PR-2 is made (§5). Their landing
  dates are not set here. Any move of these dates (R-JS-3 past 12-10 included) goes to the PM in one line before acting on
  it — PM 1204 (message to the lane, 2026-11-28).
- File coupling with R-JS: none beyond rebasing onto it. Each cadence PR is cut after R-JS-3 lands, so it re-reads its
  anchors on R-JS's code. R-JS lists `vm/gc/roots.rs` among its touched files (R-JS §5) and touches neither
  `vm/gc/collect.rs` nor `VmInner`'s field list (R-JS §1.3.1); no cadence PR touches `vm/gc/roots.rs` or
  `vm/gc/collect.rs` any more (PR-1 adds no root). PR-1 touches `vm/natives_timer.rs`, the two timer test files and,
  for a comment / doc line each, `engine.rs` and `crates/script/elidex-script-session/src/engine.rs` (PR-1 §1); it
  touches neither `vm/mod.rs`, `vm/init.rs` nor `vm/host/abort_statics.rs` (PM 1277). PR-2 touches `vm/natives_timer.rs` and the two timer test files. PR-3
  touches `vm/natives_timer.rs`, `vm/tests/tests_timer.rs`, `vm/mod.rs` and `vm/init.rs` (the `next_timer_seq` field
  and init) and `vm/host/abort_statics.rs` (the `seq` at `AbortSignal.timeout`'s construction).
- `#11-vm-timer-nesting-level-clamp` Re-eval-date 2026-11-30: the re-eval records that the narrowing is still to be
  made (it happens at the stacked landing of PR-1 and PR-2, after R-JS-3's 12-10, §6).

## §8. Program acceptance (after PR-3)

- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 0 hits (control: 1 hit,
  `vm/natives_timer.rs:450`, at `01426656`; after PR-1 still 1 hit, at the re-arm push; 0 from PR-2 on).
- `/usr/bin/grep -n -i 'infinite\|wedge\|drift\|monotonic .deadline' crates/script/elidex-js/src/vm/natives_timer.rs`
  → 0 hits: no statement of the clamp as termination or of the old cadence (the pattern of PR-1 §8; control at
  `01426656`: `:66`, `:145`, `:442`, `:443`, re-run for Rev 3.3; all four go in PR-1).
- The drain's stop compares the heap's head with the drain's first-re-arm local through the heap's `Ord`, an O(1)
  test; the body of `drain_timers` iterates nothing, and no field or root was added for it (PR-1 §8's checks).
- `Ord for TimerEntry` breaks deadline ties by `seq` only (no `id` comparison) and every `TimerEntry` construction
  takes a `seq` (PR-3 §9).
- No code comment in `vm/natives_timer.rs` names an open step-4.2 defect with this slot as receiver; the one it
  names is the residue, with the nesting slot (PR-3 §9).
- Each PR's own acceptance (PR-1 §8, PR-2 §8, PR-3 §9) green; the `// Readers:` comment unchanged.
