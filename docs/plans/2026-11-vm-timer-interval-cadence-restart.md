# Timer interval cadence restart — umbrella (`#11-vm-timer-interval-cadence-restart`)

**Status**: Rev 4.1, umbrella (PM 1134), plan-review R2 folded (PM 1199), R2's focused re-checks folded (PM 1207),
re-sliced into three per-PR plans (PM 1212), re-check #3 and PM 1222 folded (the fire-order invariant is stated in
PR-3), `0c80d35c` (PM 1229's interim note, withdrawn in Rev 3.2), and PR-1's slice review at `0c80d35c` folded
with PM 1277 / PM 1279: D-2's mechanism is a drain-local first re-arm (PM 1277 supersedes PM 1222 Q2), and the bound
of PR-1's tree is withdrawn; the D-2 focused re-check at `c7e53641` folded (accepted by the PM, unnumbered reply
11-29, main-0a; IMP-B ruled by PM 1286, which withdraws PM 1284 (1); §0.3), and the delta re-check at `535e0d17`
folded as a clerical edit, with PM 1288 ruling the drop of `TimerEntry::seq` from the items PR-1b gates (§1.1;
§0.3). **Landing shape (S) stacked, user decision via PM 1291** (§5 "Landing shape"): PR-2's PR is opened on PR-1's
branch, each gets its own full review, and main receives both in one merge.
**Rev 4.0 (structural; PM 1296)**: PR-3's R1 at `12bc528a` found the clock premise wrong — the microtasks a timer's
callback queues run inside timer initialization steps, step 9.7, before step 9.11's re-run — so §0.1 P2, §3 and D-1
are re-derived (the read point is (A″): after the microtask drain, before the task drain), and R1's other findings are
folded (§0.3).
**Rev 4.1 (PM 1303 / PM 1305)**: the umbrella's full re-review at `67d6e0ee` folded (§0.3) — the VM's synchronous
`unhandledrejection` dispatch named as a second defect beside the reaction timing (§0.1 P2, §3, §4 D-1, §6), one
list of what stays open in step 4.2 (§1 Out), and PR-3's helper widened to construct and push the heap entry (§1).
`957db69c` (PR-2 Rev 3.2's sibling edits, no mechanism change): §2 c×d and §5 "Landing shape" point to PR-2 §4.3b,
§3's §8.1.4.7 row names the checkpoint step's own section, §6's rejection-consequence item reads as a landing check;
PR-2 Rev 3.3: §5.1 "Forcing deadlines" lists PR-2 §4.3b among its users; unnumbered, keyed to the PR-1 §4.4 focused re-check commit: §5.1 "Forcing deadlines" also lists PR-1 §4.4 (it forces R and X to `early`), no mechanism change;
unnumbered, keyed to the PR-3 Rev 3.2 commit (PR-3 R2 at `553c4db5` folded, PR-3 §0.3): §1 names PR-3's core helper
`VmInner::push_abort_timeout` (NEW), through which `AbortSignal.timeout` schedules and records its pairing, so no drain state
stays in `vm/host/`; §1 Out names which review its "R1" / "R2" findings are; §1.1's PR-1b row says the helper is not
an item PR-1b gates (still three for PR-3, seven in all); §6 cites the rejection dispatch by function name and the
PR-1b check's block with the helper; §7 names every file P0a-1 (#817) shares with PR-3.
Unnumbered, keyed to the commit of PR-3 Rev 3.3 (PM 1321, PM 1322, the focused re-check of `553c4db5..6c6220cf`):
**PM 1321** adds the slice PR-4 after PR-3 — `AbortSignal.timeout`'s entry out of the setTimeout/setInterval id space,
receiver of `#11-abortsignal-timeout-shares-timer-id-space` (the list below, §1 Out, §1.1, §5, §6, §7); **PM 1322**
fixes the stacked-landing mechanics (§5 "Landing shape"); re-check MIN-1 → §7 names `vm/host/abort.rs`; MIN-3 → §4
D-1 (the report after a throwing handler; wording only, (A″) not reopened); P0a-1 landed as `c74d6db8` (§7).
Next, in PM 1296's order (§7): the umbrella's full re-review (done; this fold) → PR-2's slice review → PR-1's §4.4
focused re-check → `/elidex-plan-review` R2 on PR-3. Not ratified. Lane: VM P4. Slot
owner: VM P4 (registered PM 984; design
frame PM 987). Edge-dense (§2 and PR-3 §4.0: six coupled invariants), so the work is an umbrella plus per-PR
plans (three written, PR-4's to come, PM 1321), each reviewed before code (CLAUDE.md "Edge-dense work"; `/elidex-plan-review` "When to invoke", the base case
for a per-PR slice under an approved umbrella):

- **PR-1** — re-arm termination (D-2): `docs/plans/2026-11-vm-timer-rearm-termination.md`.
- **PR-2** — re-arm clock (D-1): `docs/plans/2026-11-vm-timer-rearm-clock.md`.
- **PR-3** — fire order (HTML run steps after a timeout, step 4.2; invariant (f)): `docs/plans/2026-11-vm-timer-fire-order.md`.
- **PR-4** — `AbortSignal.timeout`'s own key, out of the setTimeout/setInterval id space (PM 1321; §5): its per-PR plan
  is not written yet.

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
(`webref body html run-steps-after-a-timeout`). So the next fire is due `timeout` after step 9.7 ends — after the
callback and the microtasks it queued (§0.1 P2). elidex anchors on the previous deadline instead: `setInterval(f, 10)`
with `f` taking 8 ms is due 2 ms after `f` ends, and
a late drain fires an interval several times back to back (catch-up). The re-arm comment (`:441-443`) calls this
cadence a design choice. It is a deviation. A second, coupled fault: the drain's termination for
`setInterval(fn, 0)` rests on the 4 ms floor (`MIN_INTERVAL_REPEAT_MS`, `:63-71`), which is itself a defect against
timer initialization steps, step 6 (nesting defect (b), §1.1), not a termination mechanism (§4 D-2).

### §0.1 Premises re-verified (at `01426656`)

| # | Claim | Result |
|---|---|---|
| P1 | re-arm at `entry.deadline + repeat` | ✓ `vm/natives_timer.rs:450` |
| P2 | spec: step 9.11 re-runs; run steps after a timeout step 2 takes startTime after step 9.7 | ✓ (webref: `body html timer-initialisation-steps`, `body html run-steps-after-a-timeout`, `body webidl invoke-a-callback-function`, `body html clean-up-after-running-script`, `body html perform-a-microtask-checkpoint`). **Where step 9.7 ends** (re-derived in Rev 4.0, PM 1296; Rev 1 – 3.5 had it wrong, saying the re-run precedes the callback's microtasks): step 9.7 invokes the handler through Web IDL "invoke a callback function", whose step 13.2 runs HTML "clean up after running script", whose step 3 performs a microtask checkpoint when the JavaScript execution context stack is empty — which it is when a timer task's handler returns. So the microtasks the callback queued run **inside** step 9.7, before steps 9.9–9.11, and a timer one of them creates starts **before** R's re-run. What starts after the re-run is what later tasks create: the event loop runs them after this task (`webref body html event-loop-processing-model`, step 2), and its own step-2.8 checkpoint after the timer task finds the microtask queue already empty (steps 9.9–9.12 queue nothing). In the VM the callback's microtasks are drained by `drain_microtasks`, the first statement of `drain_timer_fire_checkpoint` (`vm/natives_timer.rs:302-309`); what that function drains next is `drain_tasks`, then `flush_ce_reactions` (`engine` only). D-1 places the clock read between `drain_microtasks` and `drain_tasks` (§4 D-1 (A″)). **The VM's split at the read is the spec's except for two defects, both at base** (Rev 4.1, PM 1305), so "what precedes the read is step 9.7 and what follows it is later tasks" holds up to them: (1) `drain_microtasks` ends with `process_pending_rejections` (`vm/natives_promise.rs:292`), which dispatches `unhandledrejection` synchronously, **before** the read, while the spec's checkpoint, step 4, calls notify about rejected promises, whose step 4 queues a global task on the DOM manipulation task source to fire it — a later task, after R's re-run (`webref body html perform-a-microtask-checkpoint`, `body html notify-about-rejected-promises`); receiver `#11-unhandledrejection-dispatch-target`, its timing facet (PM 1305); (2) custom element reactions the callback queued run at `flush_ce_reactions`, **after** the read, while the spec runs them inside step 9.7; receiver `#11-ce-reactions-method-scope-drain` (§4 D-1). Running the drained tasks inside the timer drain at all is VM-defined: the event loop chooses its next task queue in an implementation-defined manner (`webref body html event-loop-processing-model`, step 2.1), and the drain continues with the window's tasks (PR-2 §2, the checkpoint's doc) |
| P3 | termination today = monotone `deadline + repeat` + the 4 ms floor | ✓ `MIN_INTERVAL_REPEAT_MS` doc `:63-69`, `schedule_timer` comment `:144-149` |
| P4 | three `tests_timer.rs` cells pin catch-up | ✓ `set_interval_re_arms_after_each_fire` `:178-194` (3 fires in one drain, then 4 more in the next), `set_interval_zero_delay_does_not_infinite_loop` `:196-223` (bounded count, `<= 10`), `clear_interval_stops_repetition` `:225-239` (two fires in one 100 ms drain) |
| P5 | #681 invariant: entry in `current_timer` through the checkpoint; both install sites `debug_assert!` | ✓ install `:416-420`, take `:429`; AbortSignal path assert `:379-383` |
| P6 | #681 cell drains at the entry's own deadline, then `+ 10 ms` | ✓ `vm/tests/tests_timer_checkpoint_gc.rs:55-72` |
| P7 | `schedule_timer` uses `Instant::now()` for the initial deadline | ✓ `:161`. Also `AbortSignal.timeout` (`vm/host/abort_statics.rs:83`), a third site of the same clock |
| P8 | `// Readers:` census comment | ✓ `:258-266`. Unchanged by PR-1 and PR-2; PR-3 adds its new test file `vm/tests/tests_timer_fire_order.rs` to it (PR-3 §1 item 3; Rev 4.1, U-5) |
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
  (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/codex-lanes/cs/ssot.md`, held outside the repo, the "Next
  unit" entry: five of the six sites stay in the unit, PR-1 owns `:63`, PM 1199). No PR of the program fixes the
  five; `:63`'s comment PR-1 rewrites anyway (§1.1, CS-lane row).
- A seventh wrong step cite, in a test file: `vm/tests/tests_timer.rs:68` says "WHATWG §8.7 step 2: `timeout` is
  converted via ToNumber". The ToNumber is Web IDL's — the `long` conversion, ConvertToInt step 4 (Web IDL §3.2.4.9;
  `webref body webidl abstract-opdef-converttoint`) — and the VM stops there (PR-3 §4.0 "The `long` conversion").
  Outside the CS unit (that unit is `vm/natives_timer.rs`'s). PR-2, which adds cells to that file, rewrites the
  comment and names the missing rest of the conversion as the defect, receiver
  `#11-webidl-integer-conversion-canonical` (PR-2 §1 item 3, §2).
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
| 4.0 | **Structural: the clock premise re-derived** (PM 1296; PR-3 R1 at `12bc528a`, record held by the PM: `plan-review-pr1-slice-0c80d35c.md`, section "PR-3 R1 at 12bc528a"; A4 CRIT). §0.1 P2 was wrong: the microtasks a timer's callback queues run inside timer initialization steps, step 9.7 (Web IDL invoke a callback function, step 13.2 → HTML clean up after running script, step 3), so before step 9.11's re-run. **D-1 is (A″)**: `rearm_start` is read inside `drain_timer_fire_checkpoint`, after `drain_microtasks` and before `drain_tasks`; PM 1296 supersedes the PM's 11-23 confirmation of D-1 (A) on the read point only (the confirmation is unnumbered; program shape PM 987; PM 1303 (4) corrects the number this row gave it until Rev 4.1); (A) and (A′) are both rejected on step-4.2 grounds; `flush_ce_reactions` stays after the read, the VM's reaction timing being named a defect with `#11-ce-reactions-method-scope-drain` as receiver (§4 D-1). Re-derived with it: §0, §0.1 P2, §2 (b), §3 (the step-9.7, 9.9–9.10, 9.2–9.3 and 2.8 rows; three rows added), §5, §6, §7, §8; PR-2 (the read, its cite, the cadence cell split in two, the in-callback cell, M4 / M5 and the new M18); PR-1 (the stop cell rebuilt as a real branch (i) instance; the re-arm comment's cancellation cite); PR-3 (§4.0's branch instances and pairs, §4.1 "Placement", the placement cell rebuilt, M12 re-derived, M22). **R1's other findings folded**: A2 IMP-1 → §5.1 "Forcing deadlines" (the adversarial re-push for tie cells), PR-3's M19–M21 and M23 and its new cell §5.4; A2 IMP-2 → PR-3 §4.1 "State shape"; A4 IMP (PM 1296: no new slot, not program scope) → PR-3 §4.0 names the `long` conversion defect with `#11-webidl-integer-conversion-canonical` (owner L3) as receiver; the 19 MINs → PR-3 §0.1 (the disposition of each), and here: §1 (the `vm/host/` paragraph), §1 Out (the id-wrap bullet also names step 3's "greater than zero"; the narrowed bullet's reach under `seq`), §1.1 (PR-3's items are three, with the allocation helper's `impl` block: seven in all; the CS lane's second textual overlap), §2 a×c / §4 D-2 / §8 (the key's wording after PR-3), §6 (the id-wrap slot's re-point, the slot-close check and text, the two receivers told at the stacked landing). Children: PR-1 Rev 4.4, PR-2 Rev 3.0, PR-3 Rev 3.0; the PR-A1 memo's §9 item 7 and §0.1. | PM 1296 |
| 4.1 | The umbrella's full re-review at `67d6e0ee` folded (record held by the PM: `plan-review-pr1-slice-0c80d35c.md`, section "Umbrella FULL re-review at 67d6e0ee"; CRIT 0 / IMP 6 / MIN ~20, not structural), with PM 1303 and PM 1305. **U-1** (PM 1305): `drain_microtasks` dispatches `unhandledrejection` synchronously before the (A″) read, where the spec queues a global task (perform a microtask checkpoint, step 4 → notify about rejected promises, step 4); named as a defect wherever the reaction defect is — §0.1 P2 restated, §3 (a row added), §4 D-1 (the read point does not move, for the reaction defect's reason), §6, PR-3's close text; PR-2 §2 / §3; PR-3 §4.0 (iii) and §3 — receiver `#11-unhandledrejection-dispatch-target`, its timing facet. **U-2**: one list of what stays open in step 4.2 — nesting defects (a) / (b), the `long` conversion, and the two open inputs (reactions, `unhandledrejection`) — in §1 Out (a bullet added), §3's step-4.2 row, §5's PR-2 bullet, §8, PR-1 §1.3, PR-3 §1 Out. **U-3** (PM 1303 (4)): the number given to the 11-23 confirmation of D-1 (A) removed (§4 D-1, the Rev 4.0 row). **U-4**: Status and §7 carry PM 1296's review order. **U-5**: PR-3 updates the `// Readers:` comment (§0.1 P8, §8) and §6 tells L3 of the new test file. **U-6**: the id-wrap slot's trigger and Where re-pointed at the stacked landing and at PR-3's (§6). **Helper widened** (PM 1305): PR-3's `VmInner::push_timer` (was `reserve_timer`) also reads the deadline, constructs the entry and pushes it, so `AbortSignal.timeout` keeps only its delay and its `pending_timeout_signals` entry (§1; PR-3 §4.1); constructions three → two; PR-3's items PR-1b gates stay three (the block's content changes). MINs: §1.1 (the count of seven credited to PM 1303 (1); the CS SSoT entry named, not a line), §0.2 (`tests_timer.rs:68`, routed to PR-2), §1 Out (PM 1220's condition met by PR-3 R1 A3), §2 b×d and d×e, §3 (the step-9.7 row's "report"; the step-2.8 row's VM-defined label), §4 D-1 (the [CEReactions] step wording), §5 (option G: premise and PM 1279 (1); PM 1206's reason superseded), §6 (the CE item covers both forms; the Web IDL append removed, already in the ledger, PM 1296), §7 (P0a-1's change to `vm/natives_timer.rs`). Children: PR-1 Rev 4.5 (§1.3's residue sentence), PR-2 Rev 3.1, PR-3 Rev 3.1; the PR-A1 memo's §9 item 7 and §0.1. | PM 1303 / PM 1305 |

## §1. Scope (the program)

**In**: the cadence (D-1, PR-2), drain termination for re-arms with the drain's stop (D-2, PR-1) and the fire order
of the timer heap (invariant (f), PR-3 §4.0: the start-order tie-break), with the doc / comment rewrites that state
any of them, the re-derived cells and the new cells. The file-level lists are in each per-PR plan's §1. After PR-3,
the slice PR-4 (PM 1321; §5) fixes `#11-abortsignal-timeout-shares-timer-id-space` (§1 Out); its scope is §5's
paragraph and its file list will be its own plan's.

The program is core VM: no engine-independent timer crate exists to route through (`git grep -l -i
'setInterval\|TimerQueue\|timer_queue' -- crates` hits only `crates/script/elidex-js/src`), so the Layering mandate
has no algorithm to map (R1 A1, FP). One `vm/host/` site is touched, by PR-3 only: `AbortSignal.timeout`
(`vm/host/abort_statics.rs:75-87`). At base that native allocates the id (`:75-77`), reads the clock, constructs the
heap entry and pushes it (`:79-87`) — scheduling, which is not on the mandate's list for `host/` (prototype install,
brand check, marshalling): a pre-existing Layering deviation (PR-3 R1 A1; the umbrella re-review's A1). PR-3 removes
it (PM 1305; PR-3 R2, Rev 3.2): the core function `VmInner::push_timer` (NEW; PR-3 §4.1) allocates the id and the
`seq`, reads the deadline, constructs the entry and pushes it, and both first-schedule sites reach it —
`schedule_timer` directly, `AbortSignal.timeout` through the core `VmInner::push_abort_timeout` (NEW, `engine` only;
PR-3 §4.1), which also records the timer → signal pairing in `pending_timeout_signals` (the map the drain,
`clearTimeout` and the GC read) and whose doc states the stand-in callback (the signal, never dispatched). The native
keeps only marshalling — converting `ms` to a `Duration` through the shared `clamp_delay_to_duration` — and the
signal's creation, and calls `push_abort_timeout`. So, outside `vm/tests/`, the heap, its allocators and the pairing
are written only in `vm/natives_timer.rs`; no algorithm moves into `vm/host/` and no
`EcsDom` call is added (One issue one way: one function builds every first-schedule entry). PR-1 touches no
`vm/host/` file (PM 1277).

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
  The condition's literal text is already met: PR-3's R1 at `12bc528a` reviewed the narrowing as a change to that
  bullet (its A3: "PM 1220 narrowing consistent (PR-1 owns it)"; the record named in §0.3's Rev 4.0 row).
  From PR-3 on "ordered before" is by `seq` on an equal deadline, which changes the bullet's reach in one case: a
  timer started before a re-run (in the callback or one of its microtasks) whose deadline ties the re-arm's is ordered
  before it and fires in that drain, where `id` held it behind the re-arm (PR-3 §4.2). The bullet needs no slot (this
  umbrella's plan-review R1 at `5df42aa4`, A3-3; §0.3 Rev 2).
- **Injected clock** (§4 D-1 rejects it). The drain's `AbortSignal.timeout` path (`:362-402`): unchanged (only its
  entry's construction moves into `push_timer`, reached through `push_abort_timeout`, and takes a `seq` there, PR-3; the stop is part of the peek that
  precedes its pop as it precedes any other). Id reuse (steps 9.3 / 9.10's uniqueHandle): unchanged.
- **What stays open in step 4.2** (HTML run steps after a timeout, step 4.2; the one list, Rev 4.1 — §3's step-4.2
  row, §5, §8, PR-1 §1.3 and PR-3 §1 Out point here; the cases are PR-3 §4.0's). The **residue**, recorded values
  that do not preserve the spec's ≤: nesting defects (a) / (b) (`#11-vm-timer-nesting-level-clamp`), and the
  `timeout` not converted to a `long` (`#11-webidl-integer-conversion-canonical`). The **open inputs**, timers whose
  recorded start is on the wrong side of an interval's re-run: one created by a custom element reaction the callback
  queued (`#11-ce-reactions-method-scope-drain`; branch (ii)), and one created by an `unhandledrejection` listener
  that the callback or its microtasks led to (`#11-unhandledrejection-dispatch-target`; branch (iii)). All four are defects at
  base, none is this program's to fix, and each receiver is told at the stacked landing or holds it already (§6).
- **Id wrap** (pre-existing, adjacent; PM 1277 condition 6, PM 1279): `next_timer_id` wraps (`wrapping_add`,
  `:156-157` and `vm/host/abort_statics.rs:75-76`) with no check on the value it hands out. HTML timer initialization
  steps, step 3 asks for an id "that is greater than zero and does not already exist in global's map of setTimeout and
  setInterval IDs" (`webref body html timer-initialisation-steps`). The counter starts at 1 (`vm/init.rs:836`), so
  after 2^32 − 1 schedules it hands out 0, which is not greater than zero, and from then on ids that can still be in
  use: a defect against both halves of step 3, at base. A reused id breaks cancellation (two live entries answer to
  one id) and, until PR-3, the distinctness of the heap's `(deadline, id)` key, on which PR-1's "the drain ends
  exactly at its own first re-arm" rests (termination does not; PR-1 §1.1). From PR-3 on the key is `(deadline, seq)`
  and does not depend on ids (PR-3 §4.1). Not fixed by this program. Receiver: the registered slot
  `#11-vm-timer-id-wrap-collision` (owner VM P4; PM 1279); what the PM re-points on its row at the stacked landing
  and at PR-3's landing is in §6.
- **`AbortSignal.timeout` in the setTimeout/setInterval id space** (pre-existing; PM 1321): its id comes from
  `next_timer_id` and enters `active_timer_ids` (`vm/host/abort_statics.rs:75-77`), so `clearTimeout(id)`
  (`cancel_timer`, `vm/natives_timer.rs:221-231`) cancels it — a defect against DOM `timeout(milliseconds)` step 3 →
  HTML run steps after a timeout (a fresh timerKey, step 1, written only to the map of active timers, step 3), with
  `clearTimeout` removing only from the map of setTimeout and setInterval IDs. Out of PR-1 – PR-3 (PR-3 moves the lines
  unchanged into `push_abort_timeout` and its docs name the defect, PR-3 §2); receiver the slot
  `#11-abortsignal-timeout-shares-timer-id-space` (owner VM P4) and the slice PR-4 (§5).
- **String handlers** (step 9.8): out; §3 row (R1 A4-4).
- **`VmInner` sub-struct** (a `TimerState` grouping): the registered slot `#11-vm-inner-substruct-decomposition`
  (PM 517, owner VM P4, Re-eval-date 2026-12-15). Whether that decomposition is a touch-time split or a design program
  is the owner's open proposal on the slot; this memo makes no claim either way. The per-touch verdict is PR-3 §8's:
  PR-3 is the only cadence PR that touches `vm/mod.rs` (this umbrella's plan-review R1 at `5df42aa4`, A3-2 / A5-3,
  and its R2 at `daa83752`, F17; §0.3 Rev 2 / 2.2).

### §1.1 Split against the related slots (the PM narrows the ledger at landing; no memo here edits the ledger)

| Slot / work | Owns after this program |
|---|---|
| this slot | cadence (step 9.11 + run steps after a timeout step 2; PR-2); drain termination for re-arms (structural, D-2: the drain's stop at the first re-arm it made, held in a local of the drain, which also closes the fire order's branch (i); PR-1); the fire order (run steps after a timeout step 4.2, PR-3 §4.0; PR-3): the start-order tie-break that closes the equal-deadline cases of branches (ii) and (iii) (up to §1 Out's open inputs), with branch (iii)'s placement (the re-arm `seq` taken at the `rearm_start` read); the `MIN_INTERVAL_REPEAT_MS` doc pointer (PR-1) |
| `#11-vm-timer-nesting-level-clamp` (narrowed at the stacked landing of PR-1 and PR-2, PM 1134 / PM 1291; its cross-reference gains the stop's cell at that same landing) | the timer nesting level as entry state and steps 4 / 6 / 10 / 11, for setTimeout and setInterval alike. Its two defects against timer initialization steps, step 6 — the names are PR-3 §4.0's, used by the three memos that state the floor (this one, PR-1, PR-3): **nesting defect (a)**, no clamp on a first schedule (`setTimeout`, or `setInterval`'s first run) at nesting level > 5; **nesting defect (b)**, the unconditional 4 ms floor on every re-arm (`MIN_INTERVAL_REPEAT_MS`). Its Resolution's termination clause and doc-pointer clause are discharged by PR-1. Its cross-reference (keep #681's invariant and `tests_timer_checkpoint_gc`) stands as it is: PR-1 adds no root (§2 a×c). Of step 4.2 it owns only its part of the residue (PR-3 §4.0 (iii); §1 Out's list): recorded values that do not preserve the spec's ≤, from its defects (a) and (b). Branch (i) is not its: PR-1's stop closes it (PM 1222). What lifting the floor changes for the order, when it may happen and what the nesting slot then owes are stated once, in PR-3 §4.0 c×f; in short: the stop it needs is on main from the stacked landing of PR-1 and PR-2 (§5), so lifting the floor is not ordered against PR-3 |
| `#11-vm-timer-oneshot-self-clear-cancelled-leak` | unchanged; separate PR |
| L3 brand-check PR-1b (timer surface engine-only) | PR-1b's ruled population: "gating the whole timer surface (the globals, the heap and its `VmInner` fields) out of `default`" — PM 616 (3) / 617, recorded in `docs/plans/2026-11-elidex-js-default-row-pra1.md` §2.1, with that memo's hand-offs to L3 in its §9 item 7 (`VmInner::timer_queue`'s doc, `vm/globals.rs:100-110`). The coupling is **semantic**: this program adds to that population items PR-1b gates — the unit of every count here: an item (a Rust item, a field or an initialiser) that PR-1b's surface gate must name and act on with a `#[cfg]` of its own (PM 1286). Per PR: **PR-1's four**, all in `crates/script/elidex-js/src/vm/natives_timer.rs` — `struct TimerKey` (NEW; its derived `Clone`, `Copy`, `PartialEq`, `Eq` go with the struct's own gate), `impl Ord for TimerKey` (NEW), `impl PartialOrd for TimerKey` (NEW), and the inherent `impl TimerEntry` block holding `fn key` (NEW) (PR-1 §1.1). In Rust a `#[cfg]` on `struct TimerEntry` removes neither the separate struct `TimerKey` nor its impls — they would survive, dead in `default` — and the inherent `impl TimerEntry { fn key }` stops compiling once the type is gated out, so PR-1b gates them as items of their own (PM 1286; PM 1284 (1)'s reading, that they were part of the entry type's definition and no site, is WITHDRAWN by PM 1286). PR-1's termination state is a local of the drain, inside the gated `impl VmInner` (PM 1277): no field, no counter, no init. **PR-2's none** (`rearm_start` is a local inside the same `impl`). **PR-3's three** — `VmInner::next_timer_seq` (NEW, `crates/script/elidex-js/src/vm/mod.rs`), its init in the `VmInner` literal (`crates/script/elidex-js/src/vm/init.rs`), and the inherent `impl VmInner` block (NEW, `crates/script/elidex-js/src/vm/natives_timer.rs`) that holds the helpers `push_timer` and `take_timer_seq` (PR-3 §4.1; the block reads the counter, so once the field is gated it does not compile ungated — the Rust fact of PR-1's `impl TimerEntry` block; Rev 3.5 counted two, before the helper, R1 A1 MIN; Rev 4.1 widens the helper from `reserve_timer` to `push_timer`, PM 1305, which changes the block's content and not the count; so does PR-3 Rev 3.2's `push_abort_timeout` in the same block, which is not an item PR-1b gates: it carries the `engine` gate of the `pending_timeout_signals` map it writes, so it is outside `default` already and PR-1b's surface gate takes no act on it, as on `AbortSignal.timeout`'s file below). Seven in all (PM 1303 (1); the count of six under PM 1288 is superseded on the count, its ruling on `TimerEntry::seq` stands). `TimerEntry::seq` (NEW, PR-3) is not one (PM 1288; PM 1286 (2) allowed the drop with a stated reason): `seq` is never gated apart from `Ord` and the heap (PR-3 §4.1), and a field carries no `#[cfg]` of its own that PR-1b would place, so it goes with `TimerEntry`'s gate and PR-1b takes no act on it (Rev 3.2 counted it, as it counted three PR-3 sites). Not items either, for the same reason one level up: the lines inside the timer code that read or write them — `schedule_timer`'s call of `push_timer`, which PR-1b's surface gate takes with `schedule_timer` whole (the globals' scheduler, pushing to the heap the gate removes), as it takes at base the `next_timer_id` take / increment and the construction that the helper replaces (`vm/natives_timer.rs:156-166`), which A1-10 does not list either; the drain's lines (the `first_rearm` local, its update, the stop, and the checkpoint's `rearm_start` read and `seq` take), inside the already gated `impl VmInner` (`vm/natives_timer.rs:267`); and `AbortSignal.timeout`'s call of `push_abort_timeout` (`vm/host/abort_statics.rs`), whose file is outside `default` already (`#![cfg(feature = "engine")]`, `:18`). The items have no gate of their own until PR-1b (ungated, like `TimerEntry`, its trait impls and `next_timer_id`, which read or sit beside them). For each PR's items, whichever of PR-1b and that PR lands later takes them under the PM 616 (3) / 617 gate (PM 1207's rule, applied to PR-3's items by PM 1212 and to PR-1's by PM 1286): if PR-1b is on the PR's base, the PR gates its items itself (PR-1 §1.1, PR-3 §4.1; checked at its landing, §6); otherwise the PM tells L3 at that PR's landing the named items (§6; for PR-1, the stacked landing of PR-1 and PR-2, whose base is the one that counts, §5). The PR-A1 memo's §9 item 7 carries the same list. PM 1199 re-ruled PM 1139 (2): Rev 2.1's reading (no `cfg` gate added, so a textual rebase only, R1 A5-5) is withdrawn. The nesting slot's Coupling clause ("順は PR-1b の後 (PR-A1 の暫定の gate が畳まれた後)") is not inherited by the clauses PR-1 takes over: PM 1199 orders the cadence PRs against PR-1b by "whichever lands later", not after it |
| `#11-vm-timer-id-wrap-collision` (registered, owner VM P4; PM 1279) | the id-wrap defect against timer initialization steps, step 3 (§1 Out): an id handed out while still in use, and the id 0, which is not "greater than zero". Pre-existing and not changed by any PR of this program; PR-1 states which of its claims holds only up to it (PR-1 §1.1), and PR-3's `seq` key does not depend on ids; the PM re-points the row at the stacked landing (its trigger) and at PR-3's landing (its Where, `VmInner::push_timer`) (§6) |
| `#11-abortsignal-timeout-shares-timer-id-space` (owner VM P4; PM 1321) | `AbortSignal.timeout`'s id in the setTimeout/setInterval id space (§1 Out). Fixed by PR-4 (§5), not by PR-1 – PR-3; PR-3 names it in `push_timer`'s and `push_abort_timeout`'s docs. Related: `#11-abortsignal-timeout-retention`, `#11-vm-timer-id-wrap-collision` |
| CS cite-sweep lane, timer unit | the six `§8.7 step N` cites of `vm/natives_timer.rs` routed by PM 984 (§0.2). `:63` leaves the unit's population (six → five): PR-1 rewrites that doc. The CS lane keeps `:31`, `:84`, `:113`, `:127`, `:470`. PR-1 also appends the string-handler receiver to the `:113-117` comment (PR-1 §1 item 3) without touching its step cite, so that overlap is textual. PR-3 adds `TimerEntry::seq` (NEW) to the struct whose `args` doc (`:31`) carries another of the CS lane's cites; it does not touch that line, so that overlap is textual too (a rebase for whichever lands second; R1 A5 MIN). PM 1199 told the CS lane; its SSoT records it (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/codex-lanes/cs/ssot.md`, the "Next unit" entry) |

## §2. Coupled invariants (edge-dense enumeration; the one statement for (a)–(e))

- **(a) Rooting** — every `TimerEntry` whose callback / args may be used later is reachable from a GC root at every
  allocation: `timer_queue` and `current_timer` (#681: from install through the checkpoint to the decision). A re-arm
  goes from `current_timer` straight back to `timer_queue` (PR-1), so the program adds no root.
- **(b) Cancellation** — `active_timer_ids` is the authoritative live set over `timer_queue` ∪ `current_timer`; a
  cancel during the callback or one of its microtasks (spec: steps 9.9–9.10 — the microtask checkpoint is inside step
  9.7, §0.1 P2) or from a task the per-fire checkpoint drains afterwards (spec: after the step-9.11 re-run, honoured
  at the next task's steps 9.2–9.3) is honoured by the one folded re-check at the decision point; a cancel of an entry
  already re-armed is honoured at its pop in a later drain (`:348-361`).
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
| a × c | [PR-1] a re-arm is in `timer_queue`, already a root (`vm/gc/roots.rs:431-433`), while **later** fires of the same drain run JS and may collect; the drain's local holds a key (a deadline and an id; a deadline and a `seq` from PR-3 on), no `ObjectId`, and needs no rooting. Termination that set re-arms aside in a drain-local `Vec` would be a #681-class use-after-free (PR-1's M6) |
| a × d | [PR-2] the clock read is a plain `Instant` taken while the entry is still in `current_timer`; it does not move the entry (PM 981's order is kept) |
| a × e | [PR-1 / PR-2] #681's cell keeps its first drain. Its second drain at `first + 10 ms` is exactly the re-armed deadline under PR-1 (time unchanged), so PR-1 keeps it; under PR-2 it would be wall-clock dependent, so PR-2 reads it from `timer_queue` |
| b × c | [PR-1] a re-arm cancelled by a later fire of the same drain: `cancel_timer` finds the id in `active_timer_ids` and moves it to `cancelled_timers`; the entry stays in the heap and is skipped at its pop in a later drain — the existing lazy-cancel path, no new branch. If it is the drain's first re-arm and the head, it ends that drain like a live re-arm (PR-1 §1.1) |
| b × d | [PR-2] the clock is read before the re-check even if the callback cancels itself, and a task drained after the read can also cancel; either way the value is then unused and the outcome is the re-check's (no observable effect) |
| b × e | [PR-1] the re-derived `clear_interval_stops_repetition` drains once per fire and asserts that after the clearing fire no entry with the id is in `timer_queue` and the id is in neither set |
| c × d | [PR-1, holds under PR-2] termination does not depend on the clock: a re-armed deadline `<= now` (the test's `now` ahead of real time, a late drain on PR-1's clock, or `repeat = 0` if the nesting slot later lifts the floor) does not pop strictly before the drain's first re-arm, is not popped by that drain, and fires at a later one. [PR-2] What the clock gives the stop — an entry due when a drain starts is not held behind a re-arm that drain makes (PR-1 §1.3 "Bound", second bullet) — is pinned by PR-2 §4.3b, on a drain at a real reading with the interval lagging it by more than its repeat |
| c × e | [PR-1] the re-derived interval cells assert exactly one fire per drain per interval, with the drain's `now` well past the re-armed deadline (red at base); the cells that need a second timer to fire in the same drain force its deadline before the re-arm's (PR-1 §4.3; §5.1) |
| d × e | [PR-2] two cadence cells bracket `rearm_start`, each bound a deadline `schedule_timer` recorded or one reading of the test: the lower bound is `m`, the microtask's timer (PR-2 §4.1); the upper bounds are `after`, the reading after the drain (PR-2 §4.1), and `k`, the drained task's timer (PR-2 §4.1b). So their assertions follow from `Instant`'s monotonicity alone |

Also: **`next_timer_deadline`** (`:285-291`) reads only `timer_queue`, and every re-arm is in `timer_queue` from its
push on. So the next-wake hint sees every re-armed entry, with no change to that function; after a drain that ended
at a due re-arm the hint is already past. Only the content shell reads the hint: the worker and service-worker loops
wait a fixed 16 ms between drains (`vm/worker_thread.rs:214`, `vm/sw_thread.rs:235-240`). What follows for the
entries a drain leaves due is PR-1 §1.3 "Bound" (the reason for §5's landing shape).

## §3. Spec coverage map

Generated with `.claude/tools/webref coverage-map html 8.7 html 8.1.7.3` (both verified; anchors
`#timer-initialisation-steps`, `#run-steps-after-a-timeout`, `#event-loop-processing-model`). Steps as webref prints
them. The Web IDL §3.12, HTML §8.1.4.4 and HTML §4.13.7 rows were added by hand in Rev 4.0 (section titles by `webref
dfn`, steps by `webref body webidl invoke-a-callback-function`, `body html clean-up-after-running-script`, `body html
cereactions`, `body html custom-element-reactions-stack`); the HTML §8.1.4.7 row in Rev 4.1 (`webref dfn html "notify
about rejected promises"`, `body html perform-a-microtask-checkpoint`, `body html notify-about-rejected-promises`). The Touch column names the PR; each per-PR plan's §3 holds
its subset.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.7 | handler is a Function; returns, or throws and is reported ("report": Web IDL invoke a callback function, step 13.6.2, "Report an exception", after the clean-up of step 13.2) | `fire_current_timer` (unchanged) and, for the checkpoint that closes the step (the next two rows), `drain_microtasks` at the head of `drain_timer_fire_checkpoint`; PR-2 reads `rearm_start` after both, on both outcomes. The throw is not reported: the drain writes the error to stderr (`eprintln!`, `:423`) before the checkpoint, where the spec reports after it — a stand-in and a defect against the spec at base, not changed by this program; receiver `#11-html-report-an-exception` | ✓ (the report: out) | yes |
| Web IDL §3.12 Invoking callback functions | invoke a callback function, step 13.2 | "Clean up after running script with relevant settings", on a normal and on an abrupt completion | the call inside `fire_current_timer` (unchanged). The VM runs no clean-up step of its own at that return; the checkpoint the step leads to is `drain_microtasks` (next row) | ✓ | yes |
| WHATWG HTML §8.1.4.4 Calling scripts | clean up after running script, step 3 | the JavaScript execution context stack is now empty → perform a microtask checkpoint (the case when a timer task's handler returns) | `drain_microtasks`, the first statement of `drain_timer_fire_checkpoint` (`:303`, unchanged); PR-2 reads `rearm_start` right after it (D-1 (A″)) | ✓ | yes |
| WHATWG HTML §8.1.4.7 Unhandled promise rejections | HTML §8.1.7.3 perform a microtask checkpoint, step 4 → (§8.1.4.7) notify about rejected promises, step 4 | the rejected promises the callback or its microtasks left unhandled: queue a global task (DOM manipulation task source) that fires `unhandledrejection` — a later task, after the re-run | not touched: `process_pending_rejections` at the end of `drain_microtasks` (`vm/natives_promise.rs:292`) dispatches synchronously, before the read — a defect against notify about rejected promises, step 4, at base. A timer such a listener creates records a start before R's re-run where the spec has it after (branch (iii), §1 Out; PR-3 §4.0). The read point does not move (§4 D-1). Receiver `#11-unhandledrejection-dispatch-target`, its timing facet (PM 1305) | ✗ (out) | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.8 | handler is a string | not supported: `schedule_timer` throws a TypeError (`:112-120`), a defect against the spec (steps 9.8.5–9.8.6 create and run the classic script; step 1 is the Trusted Types / CSP gate). Out of this program; unchanged. String compilation is dynamic code: its split is `docs/design/ja/14-script-engines-webapi.md` §14.1.1 (the strict half core, the sloppy half the LegacySemantics plugin), and step 1 adds the Trusted Types / CSP gate. Receiver: `#11-vm-timer-string-handler-dynamic-code` (PM 1139, owner VM P4; the strict-source handler is the core defect, the sloppy half goes to LegacySemantics). This program does not fix it | ✗ (out) | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.9–9.10 | id cleared during the handler or by a microtask it queued (both inside step 9.7) | folded re-check at the decision (`:445`); PR-1's not-cancelled branch pushes to `timer_queue` and updates the drain's first-re-arm local | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.2–9.3 (next task) | id cleared after the re-run started: by a task the per-fire checkpoint drains (`drain_tasks`), or by a later fire of the same drain after the re-arm | the first: the same folded re-check (the entry is still in `current_timer`; same observable result, no further fire). The second, for an entry already re-armed: the pop-time skip (`:348-361`) in a later drain | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | PR-1: the re-arm push, whose key goes into the drain's first-re-arm local, id kept in `active_timer_ids`; PR-2: deadline `rearm_start + repeat`; PR-3: the re-run's `seq` (NEW) taken at the `rearm_start` read | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 13 | first schedule: run steps after a timeout starts | `schedule_timer`'s construction (`:159`); PR-3: the construction moves into `push_timer` (NEW), which takes a `seq` beside the id, for `schedule_timer` and `AbortSignal.timeout` alike. (PR-1 changes no construction) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.12 | repeat false → remove the id | one-shot branch (`:456-460`), not edited | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 5–6 | timeout < 0 → 0; nestingLevel > 5 and timeout < 4 → 4 | not touched: `clamp_delay_to_duration`, `MIN_INTERVAL_REPEAT_MS` (PR-1: doc only, naming nesting defect (b) as a defect against step 6) — nesting slot | ✗ (out, §1.1) | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 4, 10–11 | nesting level read / incremented / recorded | not touched — nesting slot | ✗ (out, §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 2 | startTime = current high resolution time | PR-2: `rearm_start = Instant::now()` (D-1) | ✓ | yes (callback duration) |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | wait for same-orderingIdentifier invocations that started before this one with milliseconds ≤ this one's | a pointer: the row, split by branch, is PR-3 §3's, and the condition and the branches are PR-3 §4.0 (PM 1222 Q1). Owner **PR-3** (the tie-break); branch (i) is closed by PR-1's stop. Until PR-3 the equal-deadline cases are an open defect against the spec, named in code by PR-1 and PR-2 with PR-3 as receiver | ✓ (PR-3 §3; what stays open — the residue and the two open inputs — is §1 Out's list, out) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.1 | wait until milliseconds have passed | PR-1: the re-arm a drain holds (D-2) is a new invocation (step 9.11 → step 13 → step 2) whose wait of `repeat` has not elapsed at the drain's `now`; holding it is VM-defined (termination) and lies within that wait. It is due at `now` only through the step-2 deviation (`entry.deadline + repeat`), which PR-2 removes | ✓ from PR-2 | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.3 | optional further implementation-defined wait | PR-1: the due entries ordered after a held re-arm wait with it (the stop; PR-1 §1.3 "Which wait is which"). An entry that started before the re-run, or after it with no step-4.2 relation to it, waits by its own step 4.3 — lateness, never earliness. An entry that started after the re-run and against which the re-run meets the step-4.2 condition (milliseconds ≤ its own) waits by its step 4.2 until the re-run completes — the order the stop gives (branch (i); the step-4.2 row) — and only its wait past that completion is its own step 4.3. Not the re-arm's own hold (the step-4.1 row). How long: PR-1 §1.3 "Bound" (§3.1) | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | after a timer task the microtask queue is already empty (step 9.7's checkpoint drained it; steps 9.9–9.12 queue nothing), so it has no VM site of its own there. The rest of `drain_timer_fire_checkpoint` (`drain_tasks`, then `flush_ce_reactions`; `engine` only, unchanged) runs later tasks, each followed by its own checkpoint inside `drain_tasks` — an in-drain continuation of the event loop that is VM-defined (step 2.1 leaves the choice of the next task queue to the implementation; PR-2 §2, the checkpoint's doc). The entry stays rooted through the whole function (#681, kept by PR-1); PR-2's read precedes this part | ✓ | yes |
| WHATWG HTML §4.13.7 Custom element reactions | [CEReactions], steps 3–4; enqueue an element on the appropriate element queue, step 2.4 | reactions the handler queued run before the [CEReactions] construct returns (steps 3–4, ahead of step 6's return), or from a microtask (the backup element queue): inside step 9.7 either way | not touched: the VM invokes them at `flush_ce_reactions`, after `drain_tasks` (`:306-307`) — a defect against the spec, at base. A timer such a reaction creates records a start after the re-run (§4 D-1). Receiver `#11-ce-reactions-method-scope-drain` (L3) | ✗ (out) | yes |

**Breadth**: K=2 specs (HTML, Web IDL), M=18 rows. **Split decision**: by the spec breadth alone, single PR (K<4,
M<20); the split into PR-1 / PR-2 / PR-3 comes from the §2 edge density (PM 1134, PM 1212), not from breadth.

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

### D-1 Clock: `Instant::now()` read after the callback's microtasks, before any later task (PR-2; PM 1296)

**A change to a confirmed decision.** Up to Rev 3.5 this section chose (A) — the read right after
`fire_current_timer`, before the per-fire checkpoint — and recorded it as "PM confirmed 11-23". Its premise, that
step 9.11 runs before the microtasks the callback queued, was wrong (§0.1 P2; PR-3 R1, A4 CRIT). **The PM's 11-23
confirmation of D-1 (A) (unnumbered; program shape PM 987) is superseded on the read point by PM 1296; PM 1303 (4)
corrects the cite** (Rev 4.0 gave that confirmation a decision number). The rest of D-1
stands: the clock (`Instant::now()`, the VM's one monotonic clock), the rejection of (B) and (C), and PM 981's order
(the entry stays in `current_timer`; only a read moves). (A) and (A′) are re-assessed below against the corrected
premise.

Options, by where `Instant::now()` is read: (A) at `fire_current_timer`'s return, before the per-fire checkpoint; (A″)
inside the checkpoint, after its microtask drain and before its task drain; (A′) at the decision point, after the
whole checkpoint; (B) not read: the drain's `now` argument; (C) an injected VM clock.

- **(A″) chosen** (PM 1296). `rearm_start` is read inside `drain_timer_fire_checkpoint` (`:302-309`), after
  `drain_microtasks` and before `drain_tasks`, and the function returns it. Spec: run steps after a timeout step 2
  reads the time inside the re-run, which step 9.11 performs after step 9.7; step 9.7 ends with the microtask
  checkpoint of "clean up after running script" (or, for a throwing handler, with the report after it, Web IDL invoke
  a callback function step 13.6.2), and no later task runs before step 9.11 (§0.1 P2). `drain_microtasks`
  is that checkpoint in the VM and `drain_tasks` runs later tasks, so the read is where the spec's re-run starts:
  between the checkpoint that closes step 9.7 (or, for a throwing handler, the report after it, Web IDL invoke a
  callback function step 13.6.2) and the first later task. Two defects at base move work across that
  point, and neither moves the read (the two bullets below): reactions the spec runs inside step 9.7 run after it,
  and an `unhandledrejection` dispatch the spec runs in a later task runs before it. PR-3's re-arm `seq` is taken at
  the same point (PR-3 §4.1 "Placement"). The entry is still in `current_timer` at the read and stays there through
  the rest of the function, until the decision (PM 981; #681): the read is inside the checkpoint, the re-arm is not.
  One issue one way: the same `Instant::now()` as the initial deadline (`:161`) and `AbortSignal.timeout`
  (`abort_statics.rs:83`), and the same clock as `start_instant`. No new abstraction (設計優先): the function gains a
  return value and stays the one checkpoint definition for both fire paths; the `AbortSignal.timeout` path, which
  re-arms nothing, ignores the value (PR-2 §1).
- **Custom element reactions: `flush_ce_reactions` stays after the read** (decided in the same pass, PM 1296). The
  spec fixes where they run. A reaction queued by R's callback runs inside step 9.7 in both of its forms: before the
  [CEReactions] construct that queued it returns (HTML §4.13.7 Custom element reactions, [CEReactions] steps 3–4,
  ahead of step 6: the element queue is popped and "Invoke custom element reactions in queue" runs before step 6
  returns the construct's value; `webref body html cereactions`), or, when the reactions stack is empty, from a microtask ("enqueue an
  element on the appropriate element queue", step 2.4, queues a microtask that invokes the reactions in the backup
  element queue; `webref body html custom-element-reactions-stack`), which step 9.7's checkpoint runs. Either way it
  precedes step 9.11, and a timer it creates starts before R's re-run. The VM does not run reactions there: it
  collects them in one queue and invokes them at `flush_ce_reactions` (`vm/host/custom_elements/flush.rs:39`), which
  every checkpoint site calls after `drain_tasks` (`vm/interpreter.rs:44-55`, `engine.rs:164-165`,
  `vm/natives_timer.rs:306-307`). That is a defect against [CEReactions] steps 3–4, at base and not a timer defect;
  its receiver is `#11-ce-reactions-method-scope-drain` (L3's slot for the method-scope drain of reactions; §6). At
  that call the queue also holds the reactions the drained tasks queued, which the spec does run after the re-run. So
  the read is placed by the microtask drain and not by the reaction flush: once reactions run where the spec runs them
  — during the callback, or as a microtask — they precede the read with no change to this program. A flush moved or
  added before the read in this one function is rejected: it would give the timer checkpoint a shape the other two
  sites do not have, for a defect whose root is the reactions' drain point (設計優先: no reactive fix at a symptom site;
  One issue one way: one checkpoint shape, one place where reactions are drained). Until the receiver lands, a timer
  created by a reaction that R's callback queued records a start after R's re-run where the spec has it before, so
  step 4.2's branch (ii) stays open for that input (PR-3 §4.0 (ii)).
- **`unhandledrejection`: the read point does not move either** (PM 1305). `drain_microtasks` ends with
  `process_pending_rejections` (`vm/natives_promise.rs:292`), which fires `unhandledrejection` at once, so a listener
  runs before the read. The spec's checkpoint, step 4, calls notify about rejected promises, whose step 4 queues a
  global task on the DOM manipulation task source to fire the event (`webref body html
  notify-about-rejected-promises`): the listener is a later task, after R's re-run. That is a defect against notify
  about rejected promises, step 4, at base and not a timer defect; receiver `#11-unhandledrejection-dispatch-target`,
  its timing facet (PM 1305; §6). A read moved before `process_pending_rejections`, inside `drain_microtasks`, is
  rejected for the reactions' reason: it would give the timer path a microtask checkpoint split in two that no other
  checkpoint site has, for a defect whose root is the dispatch's queueing (設計優先; One issue one way). Once the
  dispatch is queued as a task, the listener runs in `drain_tasks`, after the read, with no change to this program.
  Until then a timer such a listener creates records a start before R's re-run where the spec has it after, so
  branch (iii) stays open for that input (PR-3 §4.0 (iii)).
- **(A) rejected** (it was the choice up to Rev 3.5). Its read precedes the microtask drain. A timer U created by one
  of the callback's microtasks then records a start after `rearm_start`, although the spec starts U before the re-run:
  where U.ms ≤ R.ms, step 4.2 orders U first, and (A) can record `deadline_U > deadline_R` — the branch (ii) defect
  the clock is there to close (PR-3 §4.0 d×f). It also leaves the microtasks' duration out of the period, which the
  spec includes. PR-2's M18 pins the distinction (PR-2 §4.1).
- **(A′) rejected, now for the order and not for lateness.** Rev 3.5 called it conforming (the extra time a step-4.3
  lateness). Its read follows `drain_tasks`. A timer V created by a drained task starts after R's re-run in the spec,
  but under (A′) before the read: where R.ms ≤ V.ms step 4.2 orders R first, and (A′) can record `deadline_V <
  deadline_R` — a defect in branch (iii), not lateness. It also adds the drained tasks' duration to every period,
  which the spec does not. PR-2's M5 pins the distinction (PR-2 §4.1b).
- **(B) rejected.** The drain's `now` is taken before every callback of the drain (spec: after this one), and in tests
  it is a synthetic future instant, so re-armed deadlines would mix two clocks (`schedule_timer` real, re-arm
  synthetic) — two ways for one quantity.
- **(C) rejected.** It would replace three `Instant::now()` sites and `start_instant`'s consumers to serve tests that
  are already deterministic without it (§5.1). An abstraction for a need that does not exist.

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
  initialiser; the local holds a deadline and an id (a `seq` from PR-3 on), no `ObjectId`. No per-entity state is introduced, so no ECS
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
(D-1), and the re-arm `seq`'s placement is that read (PM 1206's conclusion; its reason — that the re-run starts
before the callback's microtasks — is superseded by PM 1296, which moved the read; PR-3 §4.1 "Placement"). So PR-3's
base needs PR-2, and PR-2's needs PR-1.

**→ PR-4** (PM 1321, option (c)): after PR-3, the edge PR-3 → PR-4. PR-3 makes the abort path's scheduling local to
one core site (`VmInner::push_abort_timeout`, PR-3 §4.1); PR-4 fixes the defect there.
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
  as an open defect, receiver PR-3, and, at its read, the two open inputs of §1 Out's step-4.2 list that its read
  point makes visible (reactions, `unhandledrejection`), each with its receiver; the residue of that list stays
  named where PR-3 names it. Owns the clock read (D-1 (A″)), the two cadence cells, the in-callback cell and the cadence doc
  rewrites.
- **PR-3** (`docs/plans/2026-11-vm-timer-fire-order.md`): invariant (f) and its statement; (b), (d), (e); pairs b×f
  (the unused `seq` of a fire that does not re-arm), d×f (closes branch (ii)), e×f (PR-1's and PR-2's cells under
  `seq`; the tie cell, the placement cell, which holds branches (ii) and (iii) on one tie, the two-interval tie cell
  and the cross-drain tie cell). Owns the start-order `seq`, its allocation helper and its tie-break, those four cells
  and the fire-order doc rewrites. It changes no line of the drain's stop.
- **PR-4** (per-PR plan not written yet; PM 1321): the fix of `#11-abortsignal-timeout-shares-timer-id-space`
  (§1 Out). `AbortSignal.timeout`'s heap entry gets its own key, outside `active_timer_ids` and the
  setTimeout/setInterval id space, so `clearTimeout` / `clearInterval` cannot reach it (DOM `timeout(milliseconds)`
  step 3 → HTML run steps after a timeout steps 1 and 3; `clearTimeout(id)` removes only from the map of setTimeout
  and setInterval IDs); the readers of that entry — the drain and `cancel_timer` — are updated with it. It has its own
  per-PR plan and its own `/elidex-plan-review` before code, and its own cancel × abort cells. Lens (PM 1321): TODO
  先送り禁止 → the defect has a receiver and a scheduled slice; Edge-dense work → its own plan, not a fifth axis on
  PR-3; One issue, one way / Ideal over pragmatic → fixed inside the program, at the site PR-3 makes local.

PR-2's base contains PR-1, and PR-3's contains both. PR-1 is cut from `origin/main`; PR-2's PR has PR-1's branch as
its base ("Landing shape" below); PR-3 is cut from `origin/main` after the stacked landing has put PR-1 and PR-2 on
it. (Rev 3.1's "each is cut from `origin/main` after its predecessor landed" now holds for PR-3 and PR-4 only:
PR-4 is cut from `origin/main` after PR-3 landed.)

### Landing shape of PR-1 and PR-2 — (S) stacked (user decision via PM 1291)

**Why the shape matters**: on PR-1's tree alone the lateness behind a held re-arm has no bound, a regression from
base; PR-1 §1.3 "Bound" is the one statement (slice review IMP-1; PM 1277). PR-2's clock bounds it (PR-1 §1.3 "Bound", second bullet; pinned by PR-2 §4.3b).

**Requirement**: main receives PR-1 and PR-2 in one merge; PR-1 is never merged to main alone. So main goes from
base directly to PR-2's tree.

- **PR-1's PR** is cut from `origin/main` (§7) and gets its own full review (its per-PR plan review as §7 lists).
- **PR-2's PR** is opened with PR-1's branch as its base and gets its own full review (its per-PR plan review as §7
  lists); its review range is its base, PR-1's branch, so each review sees only its own PR's change.
- **One merge** after both reviews carries both into main — the stacked landing, to which §6's obligations for PR-1
  and PR-2 attach.

**Mechanics (PM 1322, decision)**:

1. PR-1's PR is opened against main, PR-2's against PR-1's branch; each gets its own full `/pre-push` gate and its
   own `@codex review` on its own head (the review base is the PR's `baseRefName`).
2. When both are clean, PR-2 is merged into PR-1's branch with a merge commit (not a squash, not a rebase), on the
   PM's "merge at head <PR-2 sha>".
3. PR-1's head is then that merge commit. Read `git show --remerge-diff <merge>`: empty → the gates stand; non-empty
   → the PM decides a re-gate. CI runs on the new head, and one `@codex review` on that exact head.
4. The PM's §4 on PR-1 at that head, then "merge at head <sha>": PR-1 is squash-merged into main as one commit, so
   main never holds PR-1 alone (the worker regression of PR-1's tree, PM 1277; "Why the shape matters" above).
5. No retarget of PR-2 to main, no `--auto`. PR-3 then opens against main.

Lens (PM 1322): One issue, one way → one landing commit for the pair; Supported-surface testing → no window in which
PR-1 alone regresses workers.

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
  and branch (i) reopens; with the real clock it would do PR-2's change in PR-1, and on a different read point from
  PR-2's (A″) (PM 1296), the drain's `now` being taken before every callback of the drain. Rejected by PM 1279 (1).


### §5.1 Shared test helper and determinism rule

- Helper `timer_deadline(vm, id) -> Option<Instant>` (NEW, PR-1; `pub(super)` in `vm/tests/tests_timer.rs`, used by
  every timer test file — PR-3 adds a third, PR-3 §8 — and by every PR's cells): the deadline of the `timer_queue` entry with that id, lazily-cancelled entries included. Ids come
  from `setInterval` / `setTimeout` return values stored in globals.
- Rule (invariant (e), every PR): no assertion reads elapsed wall time. Cells read deadlines from `timer_queue` by id
  and compare them with deadlines `schedule_timer` recorded. Comparisons add durations on both sides
  (`a + D >= b + R`), never subtract from an `Instant` (an `Instant - 3 h` can underflow on a recently booted host).
  A spin until `Instant::now()` passes a recorded deadline is an `Instant` ordering, not an elapsed-time bound. No
  assertion depends on whether an entry whose deadline can coincide with another's is also due in the drain; the
  order of coinciding entries is the tie-break's (§2 (e), (f)).
- **Forcing deadlines** (PR-1 §4.3, PR-1 §4.4, PR-2 §4.3b, PR-3 §5; the one statement of the technique): where a cell needs two entries at
  one deadline, or in an order two `schedule_timer` readings cannot guarantee, it sets the deadlines on the heap and
  keeps everything else real. In Rust: `std::mem::take(&mut vm.inner.timer_queue)`, assert the heap holds exactly the
  expected entries (by id), and push each back as `TimerEntry { deadline: <forced>, ..entry }`, so id, callback,
  `repeat`, args and (from PR-3) `seq` are the real ones. No JS runs and nothing allocates between the
  take and the pushes (§2 a×b's reasoning), so the entries are never unrooted across a collection. A forced value is
  a recorded deadline, a reading taken before the script, or one of those plus a duration. **Tie cells push in an
  adversarial order** (PR-3 §5; R1 A2 IMP-1): where a cell forces a tie to pin the tie-break, the entry the fix
  expects to pop later is pushed first. `BinaryHeap::push` sifts a new element up only past strictly smaller ones, so
  among entries whose keys compare equal the earlier-pushed one stays above and pops first; a tie-break that is
  missing or constant (PR-3's M19, M20) therefore pops a forced tie in push order, and the adversarial order makes
  that the wrong order. Pushed in the expected order, such a mutant would pass the cell. This is std's behaviour, not
  a documented guarantee, so PR-3 §5.4 also runs its two-entry tie in both push orders: a tie-break that cannot tell
  the two entries apart must then fail one of the two runs, whatever the heap does with equal keys. For the other
  tie cells the mutant runs confirm the adversarial order, and a survivor falls under the survivor rule below.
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
    (PM 1220's condition is carried by PR-1's slice review, and its literal text was met by PR-3 R1's A3, §1 Out).
  - PR-1b (§1.1; PM 1286): PR-1's four items PR-1b gates, all in `crates/script/elidex-js/src/vm/natives_timer.rs` —
    `struct TimerKey`, `impl Ord for TimerKey`, `impl PartialOrd for TimerKey`, the inherent `impl TimerEntry`
    block holding `fn key`. If PR-1b is on the base the stacked landing is made on, check that the four are under
    PR-1b's surface gate (PR-1 gates them itself); if PR-1b has not landed, tell L3 the four by name, with the Rust
    fact that a `#[cfg]` on `struct TimerEntry` removes none of them. PR-2 adds no item PR-1b gates (§1.1), so
    there is no PR-1b / L3 action for it. PR-3's three items are told at PR-3's landing.
  - `#11-ce-reactions-method-scope-drain` (L3; §4 D-1): PR-2's read point makes the VM's reaction timing visible
    to timers — a timer created by a custom element reaction that an interval's callback queued records a start
    after the re-run. The PM confirms that slot's row and appends this consequence with its site
    (`flush_ce_reactions` in `drain_timer_fire_checkpoint`, called after `drain_tasks`), covering both forms the
    spec runs inside step 9.7 — the [CEReactions] element queue (steps 3–4) and the backup element queue (a
    microtask, "enqueue an element on the appropriate element queue", step 2.4) — with the constraint for whoever
    fixes it: **any reaction drain standing for step 9.7 must precede the `rearm_start` read**. The slot's scope is
    the method-scope drain; the backup-queue form may sit with the merge candidate
    `#11-ce-reaction-mutation-observer-ordering` (Re-eval 12-01). The append goes to whichever of the two slot IDs
    survives that re-eval (the cites in PR-2 §2 / §3 and PR-3 §4.0 follow it). No memo here edits the ledger.
  - `#11-unhandledrejection-dispatch-target` (PM 1305; §4 D-1): its timing facet. PR-2's read point makes the
    synchronous dispatch visible to timers — a timer created by an `unhandledrejection` listener that an interval's
    callback led to records a start before the re-run, where the spec's task has it after. The consequence is already
    appended to the slot's ledger row (2026-11-29, PM 1305); at this landing the PM checks the row carries it with its site (the `process_pending_rejections` call at the end of
    `drain_microtasks` in `vm/natives_promise.rs` — `:292` at `01426656`, `:342` after P0a-1, §7 — before the read) and the constraint: the dispatch queued as a global task (notify
    about rejected promises, step 4) runs after the read with no change to the timer code.
  - `#11-vm-timer-id-wrap-collision` (U-6): its Trigger names the next change to timer scheduling, the cadence
    PR-1 / PR-2, so it fires here. Record that the stacked landing does not fix the defect (PR-1 and PR-2 allocate
    no id), and re-point the trigger to PR-3's landing, which moves the allocation (below).
- **PR-3's landing**: close this slot. It closes here and not at the stacked landing because the slot owns the fire
  order (§1.1's row) and because PR-1's and PR-2's code comments name this slot's PR-3 as the receiver of step 4.2's
  open defect: a receiver stays open while a deferral points at it (CLAUDE.md "TODO 先送り禁止"), and PR-3 is the PR that
  removes those sentences (PR-3 §9).
  - **Close check and close text** (R1 A5 MIN; PR-3 §9 runs the check on its head): `git grep -n
    'vm-timer-interval-cadence-restart' <head> -- crates` → 0 hits, so no code names this slot as a receiver any more.
    Control on PR-3's base (the tree of the stacked landing): the same command lists at least the re-arm decision
    comment in `crates/script/elidex-js/src/vm/natives_timer.rs`, where PR-1 and PR-2 name this slot's PR-3. Text for
    the row: "Closed by cadence PR-3 (#<PR>, <sha>): the cadence (PR-2), drain termination (PR-1) and the fire order
    (PR-3) are on main. What remains is not this slot's and has its receivers: the step-4.2 residue of nesting defects
    (a) / (b) → `#11-vm-timer-nesting-level-clamp`; the `timeout` conversion →
    `#11-webidl-integer-conversion-canonical`; timers created by custom element reactions →
    `#11-ce-reactions-method-scope-drain`; timers created by an `unhandledrejection` listener →
    `#11-unhandledrejection-dispatch-target`; id reuse → `#11-vm-timer-id-wrap-collision`; `AbortSignal.timeout`'s
    id in the setTimeout/setInterval id space → `#11-abortsignal-timeout-shares-timer-id-space` (cadence PR-4)." (The
    PM fills in the PR number and the sha, and the reactions' slot ID that survives its 12-01 re-eval, above.)
  - PR-1b check (§1.1; PM 1207's rule, applied to PR-3 by PM 1212): if PR-1b is on PR-3's base, check that PR-3's
    three items (`VmInner::next_timer_seq` in `vm/mod.rs`, its init in the `VmInner` literal in `vm/init.rs`, and the
    `impl VmInner` block in `vm/natives_timer.rs` that holds `push_timer`, `take_timer_seq` and the `engine`-gated
    `push_abort_timeout`, which is no item of its own) are under PR-1b's
    surface gate (PR-3 gates them itself); if PR-1b has not landed, tell L3 that PR-1b's set grows by those three
    items (and that `TimerEntry::seq` is not one, PM 1288, §1.1). The same message (or the same check) carries PR-3's
    test file: `vm/tests/tests_timer_fire_order.rs` (NEW) and its `mod` line in `vm/tests/mod.rs` join PR-1b's
    census of timer test files that go engine-only with the surface, beside `tests_timer` and
    `tests_timer_checkpoint_gc` (the `// Readers:` comment PR-3 updates names it; precedent: #681's landing told L3
    of `tests_timer_checkpoint_gc.rs`).
  - `#11-vm-timer-id-wrap-collision` (R1 A3 MIN-2; U-6): record that PR-3 does not fix the defect, and update its
    Where to `VmInner::push_timer` (PR-3 §4.1), the one place the id is allocated from PR-3 on, whose doc names the
    defect (PR-3 §2). PR-3 removes what this program's text hung on it — PR-1's "ends exactly at its first re-arm"
    held only up to the id-wrap defect, and the `seq` key removes that (PR-3 §1 item 3) — so the row keeps
    cancellation (two live entries answering to one id) and adds step 3's "greater than zero" half (§1 Out). Its
    trigger, which the stacked landing pointed at this landing, is consumed here, and the PM sets the next one; the
    cadence PR that follows, PR-4 (§5), takes `AbortSignal.timeout` out of the id space and does not fix the wrap.
  - No edit of the nesting slot's row at this landing: its cross-reference to the stop's cell was added at the stacked
    landing.
- **PR-4's landing** (PM 1321): its obligations are its own per-PR plan's, toward
  `#11-abortsignal-timeout-shares-timer-id-space`; this slot is already closed then (PR-4 is not among its receivers,
  the close text above names the other slot).
- The step-9.8 string-handler defect (§3) is not this program's: its receiver is
  `#11-vm-timer-string-handler-dynamic-code` (PM 1139). No landing of this program edits that slot.
- PR bodies: each PR's red/green records and mutation table (its plan's test and mutation sections); PR-1's body
  also carries §0.2's CS-lane routing (the CS lane already holds it, PM 1199; no landing action).

## §7. Dates and order

- Plan-review R1 ran 11-26 (at `5df42aa4`), R2 on 11-28 (at `daa83752`, folded in Rev 2.2), R2's focused re-checks
  on 11-28 (on `daa83752..d6df0ba4`, folded in Rev 2.3; re-check #2 on `d6df0ba4..14a7d324`, folded in Rev 3.0 with
  PM 1212's re-slice; re-check #3 on `14a7d324..73b66e5a`, folded in Rev 3.1 with PM 1222). PM 1207's gate — a fold
  is re-checked before the slice reviews — is closed for this fold by PM 1222: no further re-check of the umbrella.
  PR-1's slice review ran 11-29 at `0c80d35c` (record held by the PM; folded in Rev 3.2 with PM 1277 / PM 1279). The
  landing shape was ruled (S) by the user (PM 1291, §5). `/elidex-plan-review` R1 on PR-3 ran 11-29 at `12bc528a`
  (CRIT 1 / IMP 3 / MIN 19; it stopped on PM 1222's terminator, STRUCTURAL) and is folded in Rev 4.0 with PM 1296.
  The umbrella's full re-review ran 11-29 at `67d6e0ee` (CRIT 0 / IMP 6, ordering IMPs 2, below PM 1222's
  terminator) and is folded in Rev 4.1 with PM 1303 / PM 1305. **Order from here (PM 1296)**: (1) the umbrella's
  full re-review — done, this fold; (2) PR-2's slice review, on the changed read point; (3) PR-1's §4.4 focused
  re-check (the rebuilt stop cell; the review treats the D-2 change as a ratified-surface change, PR-1 §0); (4) R2 on
  PR-3, a full review whose scope includes invariant (f) (PR-3 §4.0), the re-derived premise (§0.1 P2, §4 D-1) and the
  widened helper (PR-3 §4.1).
- **Order in the VM P4 lane (single driver; PM 1199, PM 1204)**: R-JS-1 → R-JS-2 → R-JS-3 → PR-1 → PR-2 → PR-3
  → PR-4 (PR-3's position after PR-2: PM 1214; PR-4's after PR-3: PM 1321; §5). The cadence plan work (this fold and the reviews above) runs in R-JS's
  waits; no cadence implementation runs before R-JS-3 lands.
- **Dates (PM 1204)**: P0a-1 landed 12-01 as `c74d6db8` (PR #817; planned for 12-03), R-JS-1 12-05, R-JS-2 12-07, R-JS-3 12-10. These dates supersede the table
  in the R-JS memo's §8 (`docs/plans/2026-11-vm-native-construct-r-js.md`) until that memo is re-dated; the pointer
  to that memo stands only for what R-JS-1 … R-JS-3 are and for its §8 rules (a) and (b). R-JS-1 is cut on P0a-1's
  landing (rule (a)); each later R-JS child is cut the day its predecessor lands (rule (b)). PR-1 is cut from
  `origin/main` the day R-JS-3 lands; PR-2's PR is opened on PR-1's branch (stacked, §5), so it waits for no
  landing; PR-3 is cut from `origin/main` the day the stacked landing of PR-1 and PR-2 is made (§5). Their landing
  dates are not set here. PR-4's plan, plan-review, cut and landing dates: TBD by the PM (PM 1321 sets none). Any move of these dates (R-JS-3 past 12-10 included) goes to the PM in one line before acting on
  it — PM 1204 (message to the lane, 2026-11-28).
- File coupling with P0a-1 (PR #817, landed on main as `c74d6db8`, 2026-12-01; each cadence PR's base includes
  it): it changes `vm/natives_timer.rs` — `drain_timers` returns `Vec<Result<(), String>>`, and the user-callback fire
  site formats the error with `VmInner::exception_text` before writing it (read at `566232da`, that branch's head on
  11-29: `drain_timers` at `:334`, the fire site `:425-426`) — and the doc lines it adds shift this memo's cites of
  that file. Of the other files the cadence PRs touch or cite, it also changes (`git diff --stat c74d6db8^ c74d6db8 --
  crates/script/elidex-js/src/vm/`): `vm/mod.rs` (the field docs PR-3 rewrites shift by 9 lines), `vm/init.rs` (two
  lines removed above `next_timer_id: 1`), `vm/tests/mod.rs` (three `mod` lines added, beside which PR-3 adds its own),
  `vm/natives_promise.rs` (the `process_pending_rejections` call in `drain_microtasks`, cited in §0.1, §3, §4 D-1 and
  §6, moves from `:292` to `:342`) and `vm/host/abort.rs` (four lines removed in `run_abort_steps`, above the doc
  comment PR-3 §9 cites at `:744`), and files under `vm/gc/` with no line naming a timer field; not
  `vm/host/abort_statics.rs` (PR-3 §0). So every line cited here is at `01426656` only, and each cadence PR re-reads
  its anchors at its own base.
- File coupling with R-JS: none beyond rebasing onto it. Each cadence PR is cut after R-JS-3 lands, so it re-reads its
  anchors on R-JS's code. R-JS lists `vm/gc/roots.rs` among its touched files (R-JS §5) and touches neither
  `vm/gc/collect.rs` nor `VmInner`'s field list (R-JS §1.3.1); no cadence PR touches `vm/gc/roots.rs` or
  `vm/gc/collect.rs` any more (PR-1 adds no root). PR-1 touches `vm/natives_timer.rs`, the two timer test files and,
  for a comment / doc line each, `engine.rs` and `crates/script/elidex-script-session/src/engine.rs` (PR-1 §1); it
  touches neither `vm/mod.rs`, `vm/init.rs` nor `vm/host/abort_statics.rs` (PM 1277). PR-2 touches `vm/natives_timer.rs` and the two timer test files. PR-3
  touches `vm/natives_timer.rs`, `vm/mod.rs` and `vm/init.rs` (the `next_timer_seq` field and init),
  `vm/host/abort_statics.rs` (`AbortSignal.timeout` calls the core `push_abort_timeout` in place of its id
  arithmetic, its `pending_timeout_signals` entry and its construction), and for its cells the new `vm/tests/tests_timer_fire_order.rs` with its `mod` line in
  `vm/tests/mod.rs`; it does not touch `vm/tests/tests_timer.rs` (PR-3 §8).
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
- `TimerKey`'s `Ord`, to which `Ord for TimerEntry` delegates since PR-1, breaks deadline ties by `seq` only (no `id`
  comparison), and every `TimerEntry` construction takes a `seq` (PR-3 §9).
- `rearm_start` and the re-arm `seq` are taken inside `drain_timer_fire_checkpoint`, between `drain_microtasks` and
  `drain_tasks` (PR-2 §8, PR-3 §9).
- No code comment in `vm/natives_timer.rs` names an open step-4.2 defect with this slot as receiver; what they name
  is §1 Out's step-4.2 list, each item with its own receiver (PR-3 §2's re-arm comment for the residue; PR-2 §2's
  read comment for the two open inputs) (PR-3 §9).
- PR-4's acceptance is its own per-PR plan's (§5; PM 1321), not this section's.
- Each PR's own acceptance (PR-1 §8, PR-2 §8, PR-3 §9) green; the `// Readers:` comment changed by PR-3 only, which
  adds `tests_timer_fire_order` to it (PR-3 §9).
