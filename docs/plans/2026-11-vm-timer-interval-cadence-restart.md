# Timer interval cadence restart — umbrella (`#11-vm-timer-interval-cadence-restart`)

**Status**: Rev 2.3, umbrella (PM 1134), plan-review R2 folded (PM 1199), R2's focused re-checks folded (PM 1207),
for the per-PR slice reviews. Not ratified. Lane: VM P4. Slot
owner: VM P4 (registered PM 984; design frame PM 987). Edge-dense (§2: six coupled invariants), so the work is an
umbrella plus two per-PR plans, each reviewed before code (CLAUDE.md "Edge-dense work"; `/elidex-plan-review` "When to
invoke", the base case for a per-PR slice under an approved umbrella):

- **PR-1** — re-arm termination (D-2): `docs/plans/2026-11-vm-timer-rearm-termination.md`.
- **PR-2** — re-arm clock (D-1): `docs/plans/2026-11-vm-timer-rearm-clock.md`.

This umbrella holds what both PRs share and states it once: the defect, the spec basis, the §2 edge-matrix, the two
decisions at umbrella altitude, the split and its order, the shared test rule, the landing obligations, the dates and
the §3 coverage map for the whole program. The per-PR plans refer to these sections and do not restate them.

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
`setInterval(fn, 0)` rests on the 4 ms floor (`MIN_INTERVAL_REPEAT_MS`, `:63-71`), which is a step-6 approximation, not
a termination mechanism (§4 D-2).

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
| P8 | `// Readers:` census comment | ✓ `:258-266` (unchanged by both PRs, §1.1) |
| P9 | the timer fields on `VmInner` | ✓ `vm/mod.rs`: `timer_queue` `:2626`, `current_timer` `:2630` (ungated), `active_timer_ids` `:2641` (doc `:2633-2640`), `start_instant` `:2656` (`engine`-gated); literal in `vm/init.rs:834-838` |
| P10 | the timer GC roots | ✓ `GcRoots` fields `vm/gc/roots.rs:81-85`, `mark_timer_entry` + both loops `:421-436`, `GcRoots` literal `vm/gc/collect.rs:1103-1104` |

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
  the six sites stay in the unit, PR-1 owns `:63`, PM 1199). Neither PR fixes the five; `:63`'s comment PR-1 rewrites
  anyway (§1.1, CS-lane row).
- Rev 1 cited `AbortSignal.timeout`'s `Instant::now()` at `abort_statics.rs:84`; it is `:83` (the file is unchanged
  since `eeef06c6`, so Rev 1's cite was wrong, not stale).
- The nesting slot's Resolution condition (the slot ledger's row `#11-vm-timer-nesting-level-clamp`)
  already contains the termination clause ("re-arm した entry を同じ drain の中で発火させない") and the
  `MIN_INTERVAL_REPEAT_MS` doc pointer. PM 987 moves them to this slot; PM 1134 places the narrowing at PR-1's landing
  (§6).

### §0.3 Revisions

| Rev | Change | Decision |
|---|---|---|
| 1 | First draft at `eeef06c6`, one PR. | PM 987 frame |
| 2 | Umbrella + PR-1 (D-2) / PR-2 (D-1); base re-pinned to `01426656`; plan-review R1 at `5df42aa4` folded (the review record is held by the PM): A2-1 → §2 (e) and PR-1 §4.3; A2-2 → §4 D-2; A3-1 → this split; A3-2/A5-3 → §1 Out and PR-1 §7; A3-3 → §1 Out; A3-4 → PR-2 §5; A4-1 → §0.2; A4-2 / A4-4 → §3; A4-3 → PR-1 §2 / PR-2 §2; A5-1 → removed; A5-2 → §0; A5-4 → §7; A5-5 → §1.1; A5-6 → PR-1 §4.3 / §5; A2-3 → PR-1 §1 / §8. | PM 1134 |
| 2.1 | §3 step-9.8 row and §6: the string-handler defect's receiver is the new slot `#11-vm-timer-string-handler-dynamic-code`. Every cite re-checked at `c1c71c31`: of the cited files only `vm/mod.rs` changed (`:1752`, a 2-for-2 line swap above the timer fields), so all line cites hold and the base stays `01426656`. | PM 1139 |
| 2.2 | Plan-review R2 at `daa83752` folded (record held by the PM): F1 / F5 / F8 → §2 (f) and its pairs, §3 step-4.2 row (both branches), §1 In / Out, §5, §8 (PR-2 widens: start-order `seq` tie-break, incl. `AbortSignal.timeout`'s construction, the program's first `vm/host/` touch); F2 → §1.1 PR-1b row (semantic coupling; PM 1139 (2) re-ruled) and the hand-off line in the PR-A1 memo's §9 item 7; F3 / F14 → §7 (order R-JS-1 → R-JS-2 → R-JS-3 → PR-1 → PR-2); F4 → §3 step-9.8 row; F6 / F16 → §0.2, §1.1 CS-lane row; F9 → §5.1; F10 → §2 (e), §5.1; F12 → §4 D-2; F15 → §6; F17 → §1 Out. Children Rev 1.1 carry F5 / F7 / F9 / F11 / F13 / F17 (PR-1) and F1 / F9 (PR-2). | PM 1199 |
| 2.3 | PR-2 Rev 1.2 (the re-arm `seq` taken at the `rearm_start` read, its cell PR-2 §4.6 and mutant M12; PM 1206) and R2's focused re-checks on `daa83752..d6df0ba4` folded (records held by the PM): A3 IMP-1 → §2 (f) branch (iii), d×f, e×f, the new b×f row, §3 step-4.2 row; A4 MIN → §2 (f) states step 4.2's condition once, in the spec's milliseconds, and d×f / §3 point to it; A5 IMP-1 → §1.1 PR-1b row and §6 (PR-2's three sites under "whichever lands later", no gate of their own; PM 1207); A3 IMP-2 / A5 MIN → §1.1, §6 (the PR-1b-first branch, "the cadence PR" per site set); A5 IMP-2 → §7 (PM 1204 dates); A3 / A5 MINs → §0.3, §1.1, §5, §5.1, §6. Children: PR-1 Rev 1.2, PR-2 Rev 1.3; the PR-A1 memo's §9 item 7 and §0.1. | PM 1206 / PM 1207 |

## §1. Scope (the program)

**In**: the cadence (D-1, PR-2), drain termination for re-arms (D-2, PR-1) and the start-order tie-break of the timer
heap (§2 (f), PR-2), with the doc / comment rewrites that state any of them, the re-derived cells and the new cells.
The file-level lists are in each per-PR plan's §1.

The program is core VM: no engine-independent timer crate exists to route through
(`git grep -l -i 'setInterval\|TimerQueue\|timer_queue' -- crates` hits only `crates/script/elidex-js/src`), so the
Layering mandate has no algorithm to map (R1 A1, FP). One `vm/host/` site is touched, the program's first: PR-2 gives
`AbortSignal.timeout`'s `TimerEntry` construction (`vm/host/abort_statics.rs:75-87`) its `seq` (One issue one way: one
tie-break for every heap entry). That native already reserves the timer id and pushes the entry there; `seq` is one
more field of that core-type construction, marshalling-free, with no algorithm moved into `vm/host/` and no `EcsDom`
call, so the mandate's `host/` limit holds.

**Out**:

- **Nesting level** (steps 4 / 6 / 10 / 11): no `TimerEntry` nesting field; `MIN_INTERVAL_REPEAT_MS`'s value and the
  unconditional interval floor unchanged — `#11-vm-timer-nesting-level-clamp` (§1.1).
- **`#11-vm-timer-oneshot-self-clear-cancelled-leak`**: the one-shot branch (`:456-460`) is adjacent and not edited.
- **Timers created during a drain** (a callback's `setTimeout(g, 0)`) still fire in the same drain when due. Not a
  defect: each fire is its own task, and the spec lets the event loop run a due task after the current one; firing a
  due new timer next is that. Termination is not at risk in the shell: every host caller passes
  `now = Instant::now()` taken at the call (`engine.rs:344`, `vm/worker_thread.rs:227`, `vm/sw_thread.rs:475`), and a
  timer created later in the drain gets `Instant::now() + delay` from a later reading, so it is after `now` unless
  `delay` is 0 and the two readings are equal; a chain of those ends once the clock advances. Only a test's synthetic
  future `now` lets such a chain run inside one drain, and it ends when real time passes `now`. PM 987 scopes the
  structural guarantee to re-arms. No slot (R1 A3-3).
- **Injected clock** (§4 D-1 rejects it). The drain's `AbortSignal.timeout` path (`:362-402`): unchanged (only its
  entry's construction takes a `seq`, above). Id reuse (steps 9.3 / 9.10's uniqueHandle): unchanged.
- **String handlers** (step 9.8): out; §3 row (R1 A4-4).
- **`VmInner` sub-struct** (a `TimerState` grouping): the registered slot `#11-vm-inner-substruct-decomposition`
  (PM 517, owner VM P4, Re-eval-date 2026-12-15). Whether that decomposition is a touch-time split or a design program
  is the owner's open proposal on the slot; this memo makes no claim either way. The per-touch verdicts are PR-1 §7's
  (R1 A3-2 / A5-3; R2 F17).

### §1.1 Split against the related slots (the PM narrows the ledger at landing; no memo here edits the ledger)

| Slot / work | Owns after this program |
|---|---|
| this slot | cadence (step 9.11 + run steps after a timeout step 2; PR-2); drain termination for re-arms (structural, D-2; PR-1); the start-order tie-break (run steps after a timeout step 4.2's in-callback branch, §2 (f); PR-2); the `MIN_INTERVAL_REPEAT_MS` doc pointer (PR-1) |
| `#11-vm-timer-nesting-level-clamp` (narrowed at PR-1's landing, PM 1134) | the timer nesting level as entry state and steps 4 / 6 / 10 / 11, for setTimeout and setInterval alike: (a) setTimeout's missing clamp, (b) setInterval's unconditional floor from the first re-arm. Its Resolution's termination clause and doc-pointer clause are discharged by PR-1. Its cross-reference (keep #681's invariant and `tests_timer_checkpoint_gc`) now also covers PR-1's pending-list root (§2 a×c). It re-checks the §3 step-4.2 row if it lifts the floor |
| `#11-vm-timer-oneshot-self-clear-cancelled-leak` | unchanged; separate PR |
| L3 brand-check PR-1b (timer surface engine-only) | PR-1b's ruled population: "gating the whole timer surface (the globals, the heap and its `VmInner` fields) out of `default`" — PM 616 (3) / 617, recorded in `docs/plans/2026-11-elidex-js-default-row-pra1.md` §2.1, with that memo's hand-offs to L3 in its §9 item 7 (`VmInner::timer_queue`'s doc, `vm/globals.rs:100-110`). The coupling is **semantic**: this program adds timer-surface sites to that population — PR-1's five (the `VmInner::timer_rearm_pending` (NEW) field, its init in the `VmInner` literal, the `GcRoots::timer_rearm_pending` field, its line in the `GcRoots` literal, its mark loop) and PR-2's three (the `TimerEntry::seq` (NEW) field, the `VmInner::next_timer_seq` (NEW) counter, its init in the `VmInner` literal). What is not a site of its own: the lines inside the timer code that reads them — `schedule_timer`'s `seq` field line and its `next_timer_seq` take / increment, which PR-1b's surface gate takes with `schedule_timer` whole (the globals' scheduler, pushing to the heap the gate removes), as it takes the `next_timer_id` take / increment beside them (`vm/natives_timer.rs:156-157`), which A1-10 does not list either; the drain's lines (the pending-list push and take, the re-arm's `seq`), inside the already gated `impl VmInner` (`vm/natives_timer.rs:267`); and `AbortSignal.timeout`'s `seq` (`vm/host/abort_statics.rs`), whose file is outside `default` already (`#![cfg(feature = "engine")]`, `:18`). None of the eight has a gate of its own: each follows the timer surface — ungated today, like `next_timer_id`, and under PR-1b's gate whenever the heap is (PM 1207 for PR-2's three). Whichever of PR-1b and the cadence PR that adds them lands later takes them under the PM 616 (3) / 617 gate: PR-1 for its five (PM 1199), PR-2 for its three (PM 1207). If PR-1b is on a cadence PR's base, that PR gates its sites itself (PR-1 §1, PR-2 §1; checked at its landing, §6). If PR-1 lands before PR-1b, the PM tells L3 that PR-1b's set grows by 5 + 3 = 8 sites (§6); the PR-A1 memo's §9 item 7 carries the same hand-off line. PM 1199 re-ruled PM 1139 (2): Rev 2.1's reading (no `cfg` gate added, so a textual rebase only, R1 A5-5) is withdrawn. The nesting slot's Coupling clause ("順は PR-1b の後 (PR-A1 の暫定の gate が畳まれた後)") is not inherited by the clauses PR-1 takes over: PM 1199 orders the cadence PRs against PR-1b by "whichever lands later", not after it |
| CS cite-sweep lane, timer unit | the six `§8.7 step N` cites of `vm/natives_timer.rs` routed by PM 984 (§0.2). `:63` leaves the unit's population (six → five): PR-1 rewrites that doc. The CS lane keeps `:31`, `:84`, `:113`, `:127`, `:470`. PR-1 also appends the string-handler receiver to the `:113-117` comment (PR-1 §1 item 4) without touching its step cite, so that overlap is textual. PM 1199 told the CS lane; its SSoT records it (`/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/codex-lanes/cs/ssot.md:114`) |

## §2. Coupled invariants (edge-dense enumeration; the one statement for the program)

- **(a) Rooting** — every `TimerEntry` whose callback / args may be used later is reachable from a GC root at every
  allocation: `timer_queue`, `current_timer` (#681: from install through the checkpoint to the decision), and
  `timer_rearm_pending` (NEW, PR-1).
- **(b) Cancellation** — `active_timer_ids` is the authoritative live set over `timer_queue` ∪ `current_timer` ∪
  `timer_rearm_pending`; a cancel during the callback (spec 9.9) or its checkpoint (spec: the next task's 9.2–9.3) is
  honoured by the one folded re-check at the decision point; a cancel of an entry already re-armed is honoured at
  the next drain's pop (`:348-361`).
- **(c) Termination** — one drain fires each interval at most once: re-arms go to the pending list, the loop pops only
  `timer_queue`, the list is moved into the heap after the loop (PR-1).
- **(d) Clock** — one monotonic clock (`Instant`) for initial deadlines (`schedule_timer`, `AbortSignal.timeout`),
  re-armed deadlines (PR-2), and `performance.now()`'s origin (`VmInner::start_instant`, `vm/mod.rs:2656`).
- **(e) Test expectations** — every timer assertion is deterministic: deadlines are read from `timer_queue`, wall time
  only appears as monotonic brackets (`Instant` ordering), never as an elapsed-time bound, and no assertion counts or
  sequences fires of an entry whose deadline can coincide with another entry's in a way that depends on whether that
  other entry is also due in the same drain (two `Instant::now()` readings can be equal, so a drain at A's deadline
  may or may not also fire B). The relative order of coinciding entries is fixed by the tie-break (f), so an
  assertion may rely on it (R1 A2-1; R2 F10).
- **(f) Fire order** — HTML run steps after a timeout, step 4.2: an invocation waits for the invocations with the same
  global and orderingIdentifier that started before it and whose milliseconds are ≤ its own
  (`webref body html run-steps-after-a-timeout`). **The condition, stated once for the program** (the other sites
  point here): the milliseconds compared are the spec's, each invocation's `timeout` after timer initialization steps
  5–6 (`webref body html timer-initialisation-steps`). The VM's recorded values differ from them: an interval's
  `repeat` is `max(timeout, 4 ms)` from its first fire, the unconditional floor (nesting defect (b), §1.1), and a
  setTimeout's delay is unclamped (defect (a)), so a recorded interval value is `max(spec ms, 4 ms)` and a recorded
  setTimeout value is ≤ its spec ms. Hence, for an interval R, spec `U.ms ≤ R.ms` implies recorded `U ≤ R` (U a
  setTimeout: recorded U ≤ spec U ≤ spec R ≤ recorded R; U an interval: `max(·, 4 ms)` is monotone), which is the
  direction branch (ii)'s closure uses. The converse fails (`setInterval(f, 2)` against `setTimeout(g, 3)`: recorded
  4 > 3, spec 2 < 3); where the spec's milliseconds do not meet the condition, step 4.2 orders nothing and either
  order conforms. The heap pops by deadline, then by the tie-break (`Ord`, `:38-45`): ascending `id` at base and
  under PR-1; the start-order `TimerEntry::seq` (NEW) under PR-2. Three branches reach step 4.2 (§3 row):
  - **(i)** the pending wait PR-1 introduces (c×f): a due re-arm R waits for the next drain, so a timer T created
    later in the same drain and due in it fires first. A defect against step 4.2. Its "unreachable in the shell"
    rests on defect (b), not on the spec's milliseconds: T is due only with recorded 0 ms and a reading equal to
    `now`, and the floor keeps R's recorded value at ≥ 4 ms, above T's; in the spec's milliseconds an R of
    `setInterval(f, 0)` has 0 and step 4.2 orders it before T. The nesting slot re-checks the branch when it lifts
    the floor (§1.1).
  - **(ii)** a timer U created inside interval R's callback and meeting the condition against R (d×f): U started
    before R's re-run (step 9.11 runs after the handler), so step 4.2 orders U first. A defect at base and under
    PR-1, closed by PR-2.
  - **(iii)** a timer V created in R's post-task checkpoint (HTML §8.1.7.3 step 2.8, after step 9.11 started R's
    re-run) with R meeting the condition against V (spec R.ms ≤ V.ms): step 4.2 orders R first. At base and under
    PR-1 R is first (its deadline is anchored on its old one, which in the shell precedes V's start, and a tie goes to
    R's older `id`). Under PR-2 this holds only because the re-arm's `seq` is taken at the `rearm_start` read
    (PM 1206), before the checkpoint; taken at the push it would be the defect that M12 pins (guard: PR-2 §4.6 and
    M12). Where the floor lifts R's recorded value above a setTimeout V's while the spec's meet the condition
    (`setInterval(f, 2)`, then `setTimeout(g, 3)` in the checkpoint), V's deadline can precede R's and V fires
    first, at base as under either PR: that residue is defect (b)'s, the nesting slot's, re-checked with branch (i).

Intersections (owner PR in brackets):

| Pair | Intersection |
|---|---|
| a × b | [PR-1] the decision takes the entry out of `current_timer` and immediately either drops it (cancelled) or pushes it to the pending list; no JS runs and nothing allocates between the take and the push |
| a × c | [PR-1] the pending list holds callbacks while **later** fires of the same drain run JS and may collect, so it must be a GC root (`GcRoots::timer_rearm_pending` (NEW)); a local `Vec` would be a #681-class use-after-free |
| a × d | [PR-2] the clock read is a plain `Instant` taken while the entry is still in `current_timer`; it does not move the entry (PM 981's order is kept) |
| a × e | [PR-1 / PR-2] #681's cell keeps its first drain. Its second drain at `first + 10 ms` is exactly the re-armed deadline under PR-1 (time unchanged), so PR-1 keeps it; under PR-2 it would be wall-clock dependent, so PR-2 reads it from `timer_queue` |
| b × c | [PR-1] an entry in the pending list cancelled by a later fire: `cancel_timer` finds the id in `active_timer_ids`, moves it to `cancelled_timers`; the entry is pushed to the heap after the loop and skipped at the next pop — the existing lazy-cancel path, no new branch |
| b × d | [PR-2] the clock is read before the re-check even if the callback cancels itself; the value is then unused (no observable effect) |
| b × e | [PR-1] the re-derived `clear_interval_stops_repetition` drains once per fire and asserts that after the clearing fire no entry with the id is in `timer_queue` and the id is in neither set |
| c × d | [PR-1, holds under PR-2] termination does not depend on the clock: a re-armed deadline `<= now` (the test's `now` ahead of real time, or `repeat = 0` if the nesting slot later lifts the floor) waits in the pending list and fires at the next drain |
| c × e | [PR-1] the re-derived interval cells assert exactly one fire per drain per interval, with the drain's `now` well past the re-armed deadline (red at base) |
| d × e | [PR-2] the cadence cell brackets `rearm_start` between two deadlines `schedule_timer` itself recorded, so its assertions follow from `Instant`'s monotonicity alone |
| c × f | [PR-1] branch (i): a due re-arm R waits in the pending list for the next drain, so a timer T created later in the same drain and due in it fires before R. A defect against step 4.2, unreachable in the shell while the 4 ms floor stands (§3 row); the nesting slot re-checks it if it lifts the floor (§1.1). PR-1's code comment names it as a defect (PR-1 §2) |
| d × f | [PR-2] branch (ii) (condition: (f)): U = a timer created inside interval R's callback at `t_U`, meeting (f)'s condition against R, so step 4.2 orders U first ((f) (ii)). At base and under PR-1, R's deadline is `entry.deadline + repeat`, so R fires first whenever that is below U's deadline `t_U` + U's recorded delay (for equal recorded values: whenever the callback runs after R's own deadline, which ordinary page code reaches), and on an equal deadline too (R's older `id` wins). Under PR-2: `t_U ≤ rearm_start` (monotonic `Instant`, the read is after the callback) ∧ recorded U ≤ recorded R (implied by the condition, (f)) ⇒ `deadline_U ≤ rearm_start + repeat = deadline_R`, and on a tie `seq_U < seq_R` (U's `seq` is taken at its `schedule_timer`, inside the callback; R's at its re-arm, taken at the `rearm_start` read, after the callback returned), so U pops first |
| e × f | [PR-1 / PR-2] the prefix and cancellation cells (PR-1 §4.3) rely on A firing before B when their deadlines coincide: A is created (and re-armed) before B, so the tie-break puts A first under both `id` (PR-1) and `seq` (PR-2). PR-2's tie cell (PR-2 §4.5, branch (ii)) and checkpoint placement cell (PR-2 §4.6, branch (iii)) force equal deadlines to pin the `seq` order and the re-arm `seq`'s placement |
| b × f | [PR-1 / PR-2] benign, stated so the pair is enumerated: a lazily cancelled entry is skipped at its own pop without reordering the others (PR-1, as at base); under PR-2 a cancel between the `rearm_start` read and the decision drops the entry and leaves the `seq` taken at the read unused, and a gap in `seq` reorders nothing (`Ord` compares the `seq`s of live entries only relatively, and no live entry's `seq` changes) |

a × f does not intersect: the move after the loop and the `current_timer` slot carry entries without changing
`(deadline, seq)`.

Also: **`next_timer_deadline`** (`:285-291`) reads only `timer_queue`. The pending list is empty whenever control is
outside `drain_timers` (moved at the loop's end; `debug_assert!` empty at entry, beside the `current_timer` asserts'
non-re-entrancy statement), and the host cannot call the `&self` method during the `&mut self` drain. So the host's
next-wake hint sees every re-armed entry, with no change to that function (PR-1).

## §3. Spec coverage map

Generated with `.claude/tools/webref coverage-map html 8.7 html 8.1.7.3` (both verified; anchors
`#timer-initialisation-steps`, `#run-steps-after-a-timeout`, `#event-loop-processing-model`). Steps as webref prints
them. The Touch column names the PR; each per-PR plan's §3 holds its subset.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.7 | handler is a Function; returns or throws ("report") | `fire_current_timer` (unchanged); PR-2 reads `rearm_start` after it on both outcomes | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.8 | handler is a string | not supported: `schedule_timer` throws a TypeError (`:112-120`), a defect against the spec (steps 9.8.5–9.8.6 create and run the classic script; step 1 is the Trusted Types / CSP gate). Out of this program; unchanged. String compilation is dynamic code: its split is `docs/design/ja/14-script-engines-webapi.md` §14.1.1 (the strict half core, the sloppy half the LegacySemantics plugin), and step 1 adds the Trusted Types / CSP gate. Receiver: `#11-vm-timer-string-handler-dynamic-code` (PM 1139, owner VM P4; the strict-source handler is the core defect, the sloppy half goes to LegacySemantics). This program does not fix it | ✗ (out) | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.9–9.10 | id cleared during the handler | folded re-check at the decision (`:445`); PR-1's decision pushes to the pending list | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.2–9.3 (next task) | id cleared during the post-task checkpoint, or by a later fire of the same drain after the re-arm | the same folded re-check; for an entry in the pending list (PR-1), the pop-time skip (`:348-361`) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | PR-1: push to `timer_rearm_pending` (NEW), id kept in `active_timer_ids`; PR-2: deadline `rearm_start + repeat` | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.12 | repeat false → remove the id | one-shot branch (`:456-460`), not edited | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 5–6 | timeout < 0 → 0; nestingLevel > 5 and timeout < 4 → 4 | not touched: `clamp_delay_to_duration`, `MIN_INTERVAL_REPEAT_MS` (PR-1: doc only) — nesting slot | ✗ (out, §1.1) | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 4, 10–11 | nesting level read / incremented / recorded | not touched — nesting slot | ✗ (out, §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 2 | startTime = current high resolution time | PR-2: `rearm_start = Instant::now()` (D-1) | ✓ | yes (callback duration) |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | wait for same-orderingIdentifier invocations that started before this one with milliseconds ≤ this one's (the spec's milliseconds; the condition and its relation to the VM's recorded values are §2 (f)) | heap order (deadline, then the tie-break `Ord`, `:38-45`: ascending `id`; PR-2: start-order `seq` (NEW)). Three branches (§2 (f)). **(i) The pending wait (PR-1, §2 c×f)**: a due pending re-arm R waits for the next drain, so a timer T created later in the same drain and due in it fires before R — a defect against the spec. In the shell T is due only with recorded 0 ms and a reading equal to `now` (`t_T >= now`), and the floor keeps R's recorded value above T's, so the branch is unreachable in the shell only by defect (b), not by the spec's milliseconds (§2 (f) (i)); a synthetic test `now` reaches it. The nesting slot re-checks it when it lifts the floor (§1.1) (R1 A4-2). **(ii) The in-callback branch (§2 d×f)**: a timer U created inside interval R's callback and meeting the condition against R started before R's re-run, so step 4.2 orders U first; at base and under PR-1 R's deadline `entry.deadline + repeat` can be below U's (on an equal deadline R's older `id` wins), so R fires first — a defect against the spec reachable by ordinary page code. PR-2 closes it (the re-arm clock makes `deadline_U ≤ deadline_R`, and `seq` orders a tie). **(iii) The checkpoint branch (§2 (f) (iii))**: a timer V created in R's post-task checkpoint, with R meeting the condition against V, started after R's re-run, so step 4.2 orders R first. Held at base and under PR-1 (R's older `id` on a tie); under PR-2 held by the re-arm `seq` taken at the `rearm_start` read (PM 1206; guard PR-2 §4.6, M12). The floor's residue in this branch (§2 (f) (iii)) is defect (b)'s | ✓ (three branches; the floor's part is defect (b), out, §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.3 | optional further implementation-defined wait | PR-1: a due re-arm waits for the next drain (D-2); lateness only, never earliness | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | `drain_timer_fire_checkpoint` (unchanged); the entry stays rooted through it (PR-1 keeps #681); PR-2 reads `rearm_start` before it | ✓ | yes |

**Breadth**: K=1 spec, M=12 rows. **Split decision**: by the spec breadth alone, single PR (K<4, M<20); the split into
PR-1 / PR-2 comes from the §2 edge density (PM 1134), not from breadth.

### §3.1 User-input touch audit

- `setInterval(callback, delay, ...args)`: callback, its duration, `delay` and args are page-controlled. New exposure:
  none — the re-armed deadline is later than or equal to base's whenever the drain is on time, and catch-up bursts
  disappear (one fire per drain), so a page can no longer make one drain run `window / repeat` callbacks. PR-2's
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

### D-2 Termination: rooted pending list, moved after the loop (PR-1)

- A re-armed entry goes to `VmInner::timer_rearm_pending: Vec<TimerEntry>` (NEW), a GC root, instead of the heap; the
  loop pops only `timer_queue`; after the loop the list is moved into `timer_queue`. An entry re-armed by a drain is
  never fired by that drain, whatever the clock or the floor says.
- **State shape** (R1 A2-2; R2 F12): VM-level state holding per-VM `ObjectId`s (callback, args), beside `timer_queue`
  and `current_timer`. It is outside the Side-store→component rule's domain: the rule governs entity-keyed per-entity
  state, and this list is keyed by nothing (per-global = per-VM; HTML's map of active timers is per-global, not
  per-entity). No per-entity state is introduced, so no ECS component is in question, and no exception of that rule is
  invoked.
- Rejected: a local `Vec` (unrooted, §2 a×c); a per-entry generation stamp in the heap (the head may be a fresh
  re-arm with older ready entries behind it, so the loop would have to pop and set aside — the same list);
  snapshotting all ready entries at drain start (also changes when timers created during the drain fire — out of
  scope, §1).
- **`MIN_INTERVAL_REPEAT_MS` stays** as the step-6 approximation (value and use unchanged); its doc drops the
  termination claim and points to `#11-vm-timer-nesting-level-clamp`, which owns its semantics and may remove the
  unconditional floor without reintroducing a hang (PR-1's mutant M7 pins that).

## §5. Split and order

**PR-1 → PR-2, fixed** (PM 1134). PR-1 lands D-2 with the re-arm time left at `deadline + repeat`; PR-2 then changes
only the time. Reason: with D-1 first, re-armed deadlines would follow the real clock while the existing catch-up cells
still re-fire within one drain up to a synthetic `now`, so how many fires a drain sees would depend on wall time — the
tests would be wall-clock dependent between the two PRs. With D-2 first, every interval cell becomes "one fire per
drain", which does not depend on where the re-arm time comes from, so PR-2 changes no cell's count.

- **PR-1** (`docs/plans/2026-11-vm-timer-rearm-termination.md`): invariants (a), (b), (c), (e), (f); pairs a×b, a×c,
  a×e (keeps the #681 cell), b×c, b×e, b×f (the lazy-cancel skip), c×d, c×e, c×f (names branch (i) as a defect),
  e×f (the cells' order under `id`). Owns the pending list and its root, the three catch-up cells, the pending-list GC and cancellation cells, the
  termination doc rewrites and the `MIN_INTERVAL_REPEAT_MS` doc.
- **PR-2** (`docs/plans/2026-11-vm-timer-rearm-clock.md`): invariants (a), (b), (d), (e), (f); pairs a×d, a×e
  (re-derives the #681 cell's second drain), b×d, b×f (the unused `seq` of a cancelled re-arm), d×e, d×f (closes
  branch (ii)), e×f (the same cells under `seq`, the tie cell and the checkpoint placement cell, which holds branch
  (iii)); c×d and c×f are checked to still hold. Owns the clock read, the start-order `seq` and its tie-break, the
  cadence, in-callback-order and tie cells, the checkpoint placement cell (PR-2 §4.6), and the cadence doc rewrites.

Each is cut from `origin/main` after its predecessor landed (PR-2's base contains PR-1).

### §5.1 Shared test helper and determinism rule

- Helper `timer_deadline(vm, id) -> Option<Instant>` (NEW, PR-1; `pub(super)` in `vm/tests/tests_timer.rs`, used by both
  timer test files): the deadline of the `timer_queue` entry with that id, lazily-cancelled entries included. Ids come
  from `setInterval` / `setTimeout` return values stored in globals.
- Rule (invariant (e), both PRs): no assertion reads elapsed wall time. Cells read deadlines from `timer_queue` by id
  and compare them with deadlines `schedule_timer` recorded. Comparisons add durations on both sides
  (`a + D >= b + R`), never subtract from an `Instant` (an `Instant - 3 h` can underflow on a recently booted host).
  A spin until `Instant::now()` passes a recorded deadline is an `Instant` ordering, not an elapsed-time bound. No
  assertion depends on whether an entry whose deadline can coincide with another's is also due in the drain; the
  order of coinciding entries is the tie-break's (§2 (e), (f)).
- Mutation runs: each mutant once, locally, results in the PR body, at most 2 cargo runs in parallel.
- **Survivor rule** (both PRs; R1 A3-4, R2 F9): a mutant that survives a cell expected to kill it means the cell
  proves something else. Fix the cell (for a padding-separated mutant, enlarge the padding on that mutant's side) and
  re-run, at most two fixes per mutant, recording every run in the PR body. If it still survives, stop and report to
  the PM with all runs. A survivor is never accepted. The mirror case: a mutant a plan marks "must survive" that is
  killed means the cell depends on what the mutant removes (for PR-1's M7, the 4 ms floor). It falls under the same
  cap: fix the cell, at most two fixes, every run in the PR body; if the mutant is still killed, stop and report to
  the PM with all runs. Such a kill is never accepted either.

## §6. Landing obligations

- **PR-1's landing** (for the PM): narrow `#11-vm-timer-nesting-level-clamp` per §1.1 (drop the termination and
  doc-pointer clauses from its Resolution; its (b) now reads "the unconditional floor", no longer "the termination
  substitute"; add the §3 step-4.2 re-check to its cross-reference: branch (i) and branch (iii)'s floor residue,
  §2 (f)). In the same edit, rewrite that row's 受け側 (PM 1098 (6)) clause: drop its "cadence の着地の時に" trigger and
  the narrowing sentence including its 受け入れ条件 (drain の終了の構造、test の決定性) (this narrowing discharges it;
  PM 1134 placed it at PR-1's landing), and re-point the receiver from the branch memo to the landed
  `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` on main. PR-1b check (§1.1; PM 616 (3) / 617, PM 1199 /
  1207): if PR-1b is on PR-1's base, check that PR-1's five sites are under PR-1b's surface gate; if PR-1b has not
  landed, tell L3 that PR-1b's set grows by the 5 + 3 = 8 sites §1.1's PR-1b row lists (PR-1's and PR-2's). This slot
  stays open (cadence remains).
- **PR-2's landing**: close this slot. PR-1b check (§1.1; PM 1207): if PR-1b is on PR-2's base, check that PR-2's
  three sites are under PR-1b's surface gate; otherwise L3 already holds them from PR-1's landing.
- The step-9.8 string-handler defect (§3) is not this program's: its receiver is
  `#11-vm-timer-string-handler-dynamic-code` (PM 1139). Neither landing edits that slot.
- PR bodies: each PR's red/green records and mutation table (its plan's §4–§5); PR-1's body also carries §0.2's
  CS-lane routing (the CS lane already holds it, PM 1199; no landing action).

## §7. Dates and order

- Plan-review R1 ran 11-26 (at `5df42aa4`), R2 on 11-28 (at `daa83752`, folded in Rev 2.2), R2's focused re-checks
  on 11-28 (on `daa83752..d6df0ba4`, folded in Rev 2.3). Next: PR-1's and PR-2's per-PR reviews (as slices under the
  umbrella).
- **Order in the VM P4 lane (single driver; PM 1199)**: R-JS-1 → R-JS-2 → R-JS-3 → PR-1 → PR-2. The cadence plan
  work (this fold, R2's focused re-checks and the two slice reviews) runs in R-JS's waits; no cadence implementation
  runs before R-JS-3 lands.
- **Dates (PM 1204)**: P0a-1 lands 12-03, R-JS-1 12-05, R-JS-2 12-07, R-JS-3 12-10 (R-JS:
  `docs/plans/2026-11-vm-native-construct-r-js.md`). PR-1 is cut from `origin/main` the day R-JS-3 lands and PR-2 the
  day PR-1 lands (§5); their landing dates are not set here. Under PM 1204, any move of these dates (R-JS-3 past 12-10
  included) goes to the PM in one line before acting on it.
- File coupling with R-JS: none beyond rebasing onto it. Each cadence PR is cut after R-JS-3 lands, so it re-reads its
  anchors on R-JS's code: R-JS lists `vm/gc/roots.rs` among its touched files (R-JS §5) and touches neither
  `vm/gc/collect.rs` nor `VmInner`'s field list (R-JS §1.3.1); PR-1 touches only `vm/gc/roots.rs`'s timer block (h).
  PR-2 touches `vm/natives_timer.rs`, the two timer test files, `vm/mod.rs` and `vm/init.rs` (the `next_timer_seq`
  field and init) and `vm/host/abort_statics.rs` (the `seq` at `AbortSignal.timeout`'s construction).
- `#11-vm-timer-nesting-level-clamp` Re-eval-date 2026-11-30: the re-eval records that the narrowing is pending (it
  happens at PR-1's landing, after R-JS-3's 12-10, §6).

## §8. Program acceptance (after PR-2)

- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 0 hits (control: 1 hit,
  `vm/natives_timer.rs:450`, at `01426656`; after PR-1 still 1 hit, at the pending-list push).
- `/usr/bin/grep -n -i 'infinite\|wedge\|cannot drift\|monotonic .deadline' crates/script/elidex-js/src/vm/natives_timer.rs`
  → no statement of the clamp as termination or of the old cadence (control at `01426656`: hits at `:66`, `:145`,
  `:442`; all three go in PR-1).
- `Ord for TimerEntry` breaks deadline ties by `seq` only (no `id` comparison), and every `TimerEntry` construction
  takes a `seq` (PR-2 §8).
- Each PR's own acceptance (its plan's §8) green; the `// Readers:` comment unchanged.
