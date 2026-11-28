# Timer fire order — PR-3 (per-PR plan, cadence umbrella §5)

**Status**: Rev 1 (cut out of PR-1 / PR-2 by PM 1212; umbrella §0.3 Rev 3.0), for `/elidex-plan-review` R1. Not
ratified. Lane: VM P4. Slot: `#11-vm-timer-interval-cadence-restart` (owner VM P4); this PR closes it (umbrella §6).
It lands after PR-1 (`docs/plans/2026-11-vm-timer-rearm-termination.md`) and PR-2
(`docs/plans/2026-11-vm-timer-rearm-clock.md`); the order PR-1 → PR-2 → PR-3 is the driver's proposal to the PM
(umbrella §5).

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 3.0). It holds the defect (§0), the
edge-matrix (§2) with the program's one statement of the fire-order invariant (f) and of step 4.2's condition, the
order (§5), the shared helper and determinism rule (§5.1), the landing obligations (§6) and the dates (§7). This memo
carries (f)'s mechanism and does not restate those.

**Invariants touched** (umbrella §2): (b) cancellation (a cancelled re-arm's unused `seq`; a lazily cancelled pending
entry in the order stop), (c) termination (the loop condition gains the order stop; the one-fire-per-drain rule is
unchanged), (d) clock (the re-arm `seq` is taken at PR-2's `rearm_start` read), (e) test expectations, (f) fire order;
pairs b×f, c×f (closes branch (i)), d×f (closes branch (ii)'s equal-deadline case on top of PR-2's clock), e×f (the
PR-1 cells under `seq` and the stop, the tie cell, the placement cell, the order-stop cell). a×f does not intersect
(umbrella §2). Branch (iii) is held by the placement of the re-arm `seq`; its residue is the nesting slot's
(umbrella §2 (f) (iii)).

**Base**: written at `01426656`; the PR's base is `origin/main` after PR-1 and PR-2 landed. Lines below are at
`01426656` and paths are under `crates/script/elidex-js/src/` unless absolute. PR-1's and PR-2's sites are named by
what they are: the pending list `VmInner::timer_rearm_pending` (NEW) (PR-1's), the pending-list push, the move after
the loop, the `rearm_start` read (PR-2's, between `fire_current_timer` and `drain_timer_fire_checkpoint`), the re-arm
decision comment. The implementation re-reads every anchor at its own base.

**Where the moved parts were** (PR-2 Rev 1.3 → here; PM 1212):

| Was (PR-2 Rev 1.3) | Is (this memo) |
|---|---|
| §1 item 4 (field, counter, gating, width, assignment, `Ord` / `PartialEq`) and "Placement of the re-arm `seq`" | §4.1 |
| §2 rows: the tie-break comment, `TimerEntry::seq` doc, `VmInner::next_timer_seq` doc | §2 |
| §3 step-4.2 row | §3 |
| §4.4 (in-callback cell), §4.5 (tie cell), §4.6 (placement cell) | §5.1, §5.2, §5.3 |
| M10, M11, M12 | §6 (same numbers) |
| §6's tie-break paragraph; §7's `abort_statics.rs` / `init.rs` / `mod.rs` rows; §8's `next_timer_seq`, construction and `Ord` checks | §7, §8, §9 |

New here: branch (i)'s resolution (§4.2), its cell (§5.4) and mutants M13 / M14.

## §1. Scope

**In** (in `vm/natives_timer.rs` unless named):

1. **Start order**: `TimerEntry::seq` (NEW), `VmInner::next_timer_seq` (NEW), its assignment at every `TimerEntry`
   construction, and `Ord` / `PartialEq` by `seq` (§4.1). The three sites that join L3 PR-1b's timer-surface
   population (the field, the counter, its init) and their gate rule are in §4.1.
2. **Order stop**: the drain loop's readiness test (`:337-343`) also requires the head to be ordered before every
   entry of the pending list (§4.2).
3. **Doc / comment rewrites** (cite strings in §2): the tie-break comment above `Ord` (`:35-37`, "`id` is the
   tiebreaker for FIFO behaviour"); the peek comment at the loop head (`:334-336`); the fire-order sentence of the
   re-arm decision comment, where PR-1 and PR-2 name (f)'s open parts as defects with this PR as receiver (it becomes
   the statement of the order, and names what is left, the nesting residue, with its receiver); `drain_timers`' doc
   (one sentence for the stop).
4. **Cells**: the in-callback cell, the tie cell, the placement cell, the order-stop cell (§5).

The derivation of branch (ii)'s closure is umbrella §2 d×f, under the condition of umbrella §2 (f); it is not restated
here.

**Out** (here): termination and its cells (PR-1); the re-arm clock and its cells (PR-2); the residue of step 4.2 that
comes from recorded values (nesting defects (a) / (b), `#11-vm-timer-nesting-level-clamp`; umbrella §2 (f) (iii));
everything the umbrella's §1 lists as Out.

## §2. Cite strings per new or rewritten site

| Site | Cite it carries |
|---|---|
| the tie-break comment above `Ord` (`:35-37`) | "HTML §8.7 run steps after a timeout, step 4.2": an invocation waits for same-orderingIdentifier invocations that started before it with milliseconds ≤ its own (the spec's milliseconds; the comment states the condition and its relation to the recorded deadlines as umbrella §2 (f) does, not a variant of it) — hence ties break by `seq` (start order), not `id` (a re-armed interval keeps its old id). `AbortSignal.timeout` passes its own orderingIdentifier ("AbortSignal-timeout", DOM `timeout(milliseconds)` method steps, step 3), so the spec leaves its order against `setTimeout` / `setInterval` entries free; one tie-break for every entry is conforming |
| `TimerEntry::seq` doc (NEW) | the start order of the run-steps-after-a-timeout invocation the entry stands for: taken where the invocation starts — at construction for `schedule_timer` / `AbortSignal.timeout`, at the `rearm_start` read for a re-arm ("HTML §8.7 timer initialization steps, step 9.11", which precedes "HTML §8.1.7.3 processing model, step 2.8"); no claim that anything pops the heap (the field compiles in `default`, where nothing drains) |
| `VmInner::next_timer_seq` doc (NEW) | no spec cite: the next `TimerEntry::seq`, never reused; true in every configuration it compiles in (the PR-1 §2 rule for an ungated timer field) |
| the order stop (the loop's readiness test, `:334-343`) | "HTML §8.7 run steps after a timeout, step 4.2" for why the head may not fire before a pending re-arm that `Ord` puts first; "step 4.3" for the extra wait of the entries held with it (lateness only). VM-defined, stated as such: that the drain stops (rather than firing the re-arm) is PR-1's one-fire-per-drain rule |
| the re-arm decision comment (as PR-2 left it) | drops PR-1's / PR-2's sentence naming (f)'s open parts as defects with this PR as receiver; keeps their cites (9.9–9.12, step 4.3); states that a re-arm is ordered from its `seq` and deadline on and that the drain stops at it; names what is left as a **defect against the spec** ("run steps after a timeout, step 4.2": recorded values that do not preserve the spec's ≤) with its receiver `#11-vm-timer-nesting-level-clamp` |
| `drain_timers` doc (as PR-2 left it) | no new cite: a drain fires in `Ord` order and stops at the first entry ordered after a re-arm it made (VM-defined) |

Step numbers read with `webref body html timer-initialisation-steps`, `webref body html run-steps-after-a-timeout`,
`webref body html event-loop-processing-model` and `webref body dom dom-abortsignal-timeout`.

## §3. Spec coverage map

Generated with `.claude/tools/webref coverage-map html 8.7 html 8.1.7.3` (both verified). The umbrella's §3 rows this
PR touches, labels and anchors as there; the umbrella's one step-4.2 row is split by branch here.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 13 | first schedule: run steps after a timeout starts | `schedule_timer`'s construction (`:159`) takes a `seq` beside the id | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → the re-run starts | the re-run's `seq` is taken at the `rearm_start` read (PR-2's), before the checkpoint, and carried to the pending-list push | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | (ii) the other timer started before R's re-run | `Ord` (`:38-45`) by deadline, then `seq`: on PR-2's clock `deadline_U ≤ deadline_R`, and a tie pops U (umbrella §2 d×f) | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | (iii) the other timer started after R's re-run | `Ord` by `seq`, R's taken at the read: a tie pops R (§4.1 "Placement"; §5.3, M12). Residue (recorded values that do not preserve the spec's ≤): nesting defects (a) / (b), out | ✓ (the residue is out, umbrella §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | (i) as (iii), and due in the drain that re-ran R | the order stop: the loop does not fire a head that `Ord` puts after a pending re-arm (§4.2; §5.4, M13) | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | a different orderingIdentifier ("AbortSignal-timeout") | no constraint in the spec; `AbortSignal.timeout`'s construction (`vm/host/abort_statics.rs:81`) takes a `seq` like every entry, and the stop applies to it alike | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.3 | optional further implementation-defined wait | the entries the order stop holds wait for the next drain; lateness only | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | `drain_timer_fire_checkpoint` (unchanged); a timer it creates takes its `seq` after the re-run's | ✓ | yes |

**Breadth**: K=1 spec, M=8 rows. **Split decision**: single PR (a slice under the umbrella).

### §3.1 User-input touch audit

Umbrella §3.1. The delays, the callbacks and what they schedule are page-controlled. The tie-break changes only the
order of entries with equal deadlines. The order stop can hold a timer created during a drain for one drain; it adds
no way to starve: §4.2 "Bound".

## §4. Design

### §4.1 The start-order `seq` (PM 1199 Q1's widening, moved here by PM 1212)

- **Field** `TimerEntry::seq: u64` (NEW), after `id` (`:24`), with no gate of its own, like `id` and `deadline`.
- **Counter** `VmInner::next_timer_seq: u64` (NEW) in `vm/mod.rs`, after `next_timer_id` (`:2632`), with no gate of
  its own, like it; initialised `0` in the `VmInner` literal in `vm/init.rs`, after `next_timer_id: 1` (`:836`).
- **Gating** (PM 1207's rule, applied to this PR's three sites by PM 1212): `seq` and `next_timer_seq` follow the
  timer surface — ungated today, like `next_timer_id`, and under PR-1b's surface gate whenever the heap is (umbrella
  §1.1). Not gated like `repeat`, because the surface is gated as one: `Ord` is compiled wherever the heap is
  (`VmInner::timer_queue`'s `BinaryHeap`, which `schedule_timer` pushes to), so a `seq` gated apart from the heap
  would need a second, `cfg`-split `Ord` that breaks ties by `id` where `seq` is compiled out — two tie-breaks for
  one heap (One issue one way). In `default` nothing pops today, so the order is unobservable there, and compiling
  `seq` with the heap keeps one `Ord`. The three sites (the field, the counter, its init) join L3 PR-1b's
  timer-surface population (umbrella §1.1). Whichever of PR-1b and this PR lands later takes them under the
  PM 616 (3) / 617 gate: if PR-1b is on this PR's base, this PR puts the three sites under PR-1b's surface gate
  itself (checked at landing, umbrella §6); otherwise the PM tells L3 of them at this PR's landing.
- **Width**: one increment per schedule and per re-arm; 2^64 is unreachable (at one per nanosecond, about 584 years),
  so the counter is a plain `+= 1` with no wrap handling (`next_timer_id`'s u32 `wrapping_add` is not copied: a
  wrapped `seq` would invert the order).
- **Assigned** (take the counter, then increment) at every `TimerEntry` construction. The complete list,
  `git grep -n 'TimerEntry {' -- crates` at `01426656` (control: it also hits the struct at `:23` and the trait
  impls `:38`, `:47`, `:52`, `:57`): `schedule_timer` (`:159`, beside the id at `:156-157`); the re-arm (`:448`, PR-1's
  pending-list push: every re-arm takes a new `seq`, the entry's old one is not kept; the value is **taken at the
  `rearm_start` read**, the step-9.11 point where the re-run starts, and carried to the push — "Placement" below);
  `AbortSignal.timeout` (`vm/host/abort_statics.rs:81`, beside its id at `:75-76`). The last is this program's one
  `vm/host/` touch, a marshalling-free construction of a core type (umbrella §1, for the Layering mandate). PR-1's
  move of the pending list into the heap after the loop carries each entry's `seq` unchanged.
- **`Ord`** (`:38-45`): deadline (reversed, as now), then `other.seq.cmp(&self.seq)` in place of the `id`
  comparison. **`PartialEq`** (`:52-56`): `deadline` and `seq`, so `Eq` agrees with `Ord` (`seq` is unique among
  live entries: each construction takes a fresh value and nothing else writes it).

**Placement of the re-arm `seq`** (driver decision 2026-11-28, accepted by PM 1206; inside PM 1199's "at every
re-arm"; umbrella §2 (f) (iii)). R's re-arm `seq` is taken at the `rearm_start` read, together with the clock, and
carried to the pending-list push; the push does not take a second value. Reason (spec first): step 9.11 starts R's
re-run inside the task, before the post-task checkpoint (umbrella §0.1 P2), so a timer V created in that checkpoint
starts after R. Taking the `seq` at the push (after the checkpoint) would give `seq_V < seq_R`, and on a tie V would
pop first although step 4.2 orders R first — a defect against step 4.2. At the read, the clock and the start order
are taken at the one point where the spec's re-run starts (One issue one way), so both the in-callback case and the
checkpoint case hold by construction. The value lives in a local beside `rearm_start` (the entry is still in
`current_timer`, PM 981); if the decision drops the entry (cancelled), the taken value is unused (a gap in `seq` is
harmless: only order matters; umbrella §2 b×f). §5.2's cell and M11 pin the fresh value; §5.3's cell and M12 pin the
placement.

### §4.2 Branch (i): the order stop

**The gap** (umbrella §2 (f) (i); PM 1212 makes this plan its owner). From PR-1 on, a re-arm R made by a drain is in
the pending list until the drain ends, outside the heap's order. A timer T that started after R's re-run and is due in
the same drain is popped from the heap and fires, while R waits. Where R meets step 4.2's condition against T, that is
a defect against step 4.2. It is reachable in the shell on a reading tie (T's `Instant` reading equals the drain's
`now`); the 4 ms floor does not gate it (umbrella §2 (f) (i), per tree).

**Options.**

- **A — the order stop (by construction).** The drain loop fires the head only if it is due **and** `Ord` puts it
  before every entry of the pending list; otherwise the drain ends, as it does on a head that is not due. A drain is
  then a prefix of one order over heap ∪ pending list, cut at the first re-arm the drain itself made. T, ordered after
  R, waits with R and fires after it at the next drain. Nothing new is stored: the test reads PR-1's list with this
  PR's `Ord`.
- **B — a generation stamp in the heap (by construction).** Re-arms go back into the heap carrying the number of the
  drain that made them; the loop ends when the head carries the current drain's number. Same observable order as A.
  It adds a per-entry stamp and a drain counter, and it removes PR-1's pending list with its GC root.
- **C — a named defect.** The wait stays outside the order; the code comment names it as a defect against step 4.2
  with a reason and a receiver.

A narrower form of A (hold only the entries step 4.2 orders after R, by recorded values and start order) is not
listed as an option: it would be a second ordering predicate beside `Ord`, and what it would let through earlier is
only lateness the spec permits either way.

**Lens** (one line per CLAUDE.md design principle; which option it picks or rejects):

| Principle | Reading |
|---|---|
| 至上命題 / 根拠の順位 | (1) the spec decides: step 4.2 is a "wait until", and step 4.3 allows any further wait. A and B conform by construction; C keeps a defect. No ECS-value question arises (the timer state is VM-level, keyed by nothing; umbrella §4 D-2 "State shape"). Rejects C |
| ECS-native first | silent between the options: none adds entity-keyed state or an observer registry. A and B keep the order in one comparison over VM-level state |
| Whole-engine core / compat consistency | silent: timers are core in every option; no compat boundary moves |
| Plugin-first extensibility | silent: no extension point |
| ScriptSession as the sole Script↔ECS boundary | silent: no DOM / ECS read or write |
| Concurrency by ownership and phases | A and B: the drain stays the one writer and becomes a prefix of one order; C: unchanged. No option rejected |
| Security by structure | A and B: the bound on what a page can hold back is structural ("Bound" below); C: no change. No option rejected |
| Ideal over pragmatic | rejects C: a spec-faithful structure exists, and "unobservable while the floor stands" is the reason re-check #2 A3 IMP-1 refused |
| 設計優先 | picks A over B: A adds no state (PR-1's list, this PR's `Ord`); B adds a stamp and a counter and deletes a reviewed root |
| One issue one way | A and B: one order decides both the pops and the stop; C leaves the heap's order plus an unordered wait. Rejects C and the narrower form of A |
| TODO 先送り禁止 | rejects C: the closure is implementable in this PR; a deferral needs a reason it cannot be done |
| Supported-surface testing | A and B are pinned by a deterministic cell and a mutant (§5.4, M13); C has nothing to pin |
| Phase design / 後方互換性 / 1000-line / Edge-dense / html5ever | silent (Edge-dense: every option is reviewed in this per-PR plan) |

Outside the principles, a ruling: PM 1212 item 2 keeps D-2 (the rooted pending list) in PR-1, so B, which removes
it, is not this plan's to choose.

**Result: the principles converge on A.** No principle picks C, and 設計優先 and PM 1212 put A before B. There is no
open question for the PM in this section. One consequence touches text an earlier ruling framed and is therefore
flagged for the PM and for R1: "Consequences" below, first item.

**Mechanism (A).** In `drain_timers` the readiness test (`:337-343`) becomes: the head exists, `head.deadline <= now`,
and for every entry `p` of `timer_rearm_pending` the head is ordered before `p` by `TimerEntry`'s `Ord` (in the heap's
reversed order, `head > p`). The test uses `Ord` itself and compares no field of its own. If it fails, the loop
breaks; the move of the pending list into the heap after the loop is unchanged. Details:

- A pending entry that is not due never stops a due head (its deadline is after `now`, the head's is not), so the test
  needs no due-ness check of its own.
- A lazily cancelled pending entry stops the drain like a live one until the drain ends (umbrella §2 b×f). In the
  spec a cleared timer's run-steps-after-a-timeout invocation still completes (`clearInterval` removes the id; the
  task then aborts at step 9.2), so it still orders the invocations behind it; here it costs the held entries one
  drain, and no special case is written.
- The stop applies before the pop on every path (the cancelled-entry skip and the `AbortSignal.timeout` path too): an
  `AbortSignal.timeout` entry has another orderingIdentifier, so the spec leaves its order free and holding it is
  lateness.
- `next_timer_deadline` is unchanged: after the drain the held entries and the moved re-arms are in the heap, due, so
  the host's next-wake hint is already past and the next drain follows.

**Bound.** In the shell every `Instant` reading taken during a drain is ≥ the drain's `now`
(`engine.rs:344`, `vm/worker_thread.rs:227`, `vm/sw_thread.rs:475` pass `Instant::now()` taken at the call). A re-arm
made by the drain has a deadline ≥ its `rearm_start` ≥ `now` and a `seq` above that of every entry that existed
before its read. An entry that is due when the drain starts has a deadline ≤ `now` and an older `seq`, so `Ord` puts
it before every re-arm the drain makes: it is never held. Only a timer started during the drain, after a re-run, can
be held, and it is held for one drain: at the next drain it is due at the start. While the 4 ms floor stands, a
re-arm's deadline is ≥ `now + 4 ms`, so in the shell no due head is ever ordered after a pending re-arm and the stop
does not act; it acts under a test's `now` ahead of real time (§5.4) and, in the shell, once the nesting slot lifts
the floor (a 0 ms re-arm on a reading tie). Like D-2's termination, it does not rest on the floor.

**Consequences on the umbrella's text** (made in umbrella Rev 3.0):

- Umbrella §1 Out, "Timers created during a drain still fire in the same drain when due" (PM 987 scoped the
  structural guarantee to re-arms): now "… when due and ordered before every re-arm the drain has made". Any closure
  of branch (i) by construction has this consequence, since R cannot fire in the drain that re-armed it; PM 1212
  names closure by construction as a choice. Flagged because that bullet was framed by PM 987.
- Umbrella §4 D-2's rejected "snapshot at drain start": its reason is restated (it would hold back every timer
  created during the drain, also one no re-arm precedes).
- Umbrella §2 c×f, b×f, e×f and §3's step-4.2 / step-4.3 rows.
- What is left for the nesting slot (umbrella §1.1): only the residue from recorded values. When it lifts the floor
  it re-runs §5.4's cell and M13 with the floor lifted (expected: green, and killed).

## §5. Test plan

Files: `vm/tests/tests_timer.rs` (size at this PR's base, after PR-1 and PR-2; §8). The umbrella's §5.1 helper and
rule apply.

Commit order: (1) the four cells against this PR's base — §5.2 and §5.4 red, §5.3 green, §5.1 green unless the run
hits a reading tie; (2) the fix; (3) the doc rewrite. Record each red assertion and each green base run at commit (1)
in the PR body.

### §5.1 End-to-end cell — a timeout created in an interval's callback fires before the re-run (`timeout_created_in_an_interval_callback_fires_before_its_re_run`, NEW; umbrella §2 d×f, branch (ii))

```js
globalThis.seen = [];
globalThis.r = setInterval(function () {
  seen.push('R');
  if (seen.length === 1) globalThis.u = setTimeout(() => { seen.push('U'); }, 10);
}, 10);
```

Before the first drain, spin until `Instant::now() > timer_deadline(r)` (an `Instant` ordering, umbrella §5.1; at most
10 ms), so U's start `t_U` is strictly after R's old deadline `d_old`. Drain at `timer_deadline(r)`: R fires and
creates U. Drain at `max(timer_deadline(u), timer_deadline(r))`, both read after the first drain. Assert
`seen.join(',') === 'R,U,R'` (both due; R's next re-run goes to the pending list, so R fires once in that drain).
Under the fix `deadline_U ≤ deadline_R` (PR-2's clock) and a tie pops U by `seq`, so the order is deterministic.

Why the cell is here and not in PR-2: at this PR's base (PR-2 landed, `id` tie-break) it gives `R,U,R` except on an
equal deadline, where R's older `id` pops first (`R,R,U`); whether the deadlines are equal depends on two `Instant`
readings, so under `id` the cell would break umbrella §2 (e). It is therefore not a red cell: its base run is recorded
as observed. What it pins is d×f as a whole, on a real (not forced) schedule: PR-2's mutant M2 (the deadline back to
`entry.deadline + repeat`), re-run here, gives `deadline_R = d_old + 10 ms < t_U + 10 ms = deadline_U` (strict, by the
spin) and `R,R,U`.

### §5.2 Red cell — equal deadlines pop in start order (`equal_timer_deadlines_pop_in_start_order`, NEW; umbrella §2 e×f, branch (ii))

Exact equality of two deadlines cannot be forced through the JS path (each is an `Instant::now()` reading plus a
delay), so the cell forces it on the heap and keeps everything else real. The script and the first drain are
§5.1's (without the spin). Then, in Rust, take the heap (`std::mem::take(&mut vm.inner.timer_queue)`), assert it holds
exactly the two entries `u` and `r` (by id), let `tie` be the later of their deadlines, and push each back as
`TimerEntry { deadline: tie, ..entry }`, so id, `seq` (when present), callback, `repeat` and args are the real ones.
No JS runs and nothing allocates between the take and the pushes (umbrella §2 a×b's reasoning). Drain at `tie`;
assert `seen.join(',') === 'R,U,R'`. Deterministic on both sides: the deadlines are equal by construction, so only the
tie-break decides. **Red at this PR's base**: `id` breaks the tie, R's id is the older, `R,R,U`. Under the fix U's
`seq` (taken at its `schedule_timer`, inside R's first callback) is below R's (taken at the `rearm_start` read, after
the callback returned; §4.1 "Placement"). The struct-update form compiles at the base (no `seq` field) and after the
fix.

### §5.3 Placement cell (green at base, kills M12) — a timeout created in the post-task checkpoint pops after the re-run on a tie (`timeout_created_in_the_checkpoint_pops_after_the_re_run_on_a_tie`, NEW; umbrella §2 (f) (iii), e×f)

Pins the re-arm `seq`'s placement (§4.1). Script: `setInterval(R, 10)` whose callback pushes `'R'` to `seen` and, on
its first fire only, queues a microtask that calls `setTimeout(V, 10)` (V pushes `'V'`); so V is created in the
post-task checkpoint, after R's re-run started (step 9.11 precedes HTML §8.1.7.3 step 2.8). Drain once at R's own
deadline; then force the tie on the heap exactly as §5.2 does (take, assert the two ids, `tie` = the later deadline,
push back with struct update, no JS or allocation between) and drain at `tie`. Assert `seen.join(',') === 'R,R,V'`
(step 4.2: R's re-run started first and R.ms ≤ V.ms). Deterministic by construction (only the tie-break decides).
Green at this PR's base (`id`: R's is the older); it is the mutant M12 that it kills, so it is a placement cell, not
a red cell, and its base run is recorded as green at commit (1) in the PR body. Both delays are 10 ms, so the spec's
milliseconds and the recorded values agree and the residue (umbrella §2 (f) (iii)) is not in play. In the drain at
`tie` the stop does not hold V: R's next re-arm is ordered after V (its reading is after V's start, and a tie goes to
V's older `seq`).

### §5.4 Red cell — a timer started after a due re-arm waits with it (`timer_started_after_a_due_re_arm_fires_after_it`, NEW; umbrella §2 c×f, branch (i))

```js
globalThis.seen = [];
globalThis.r = setInterval(function () {
  seen.push('R');
  if (seen.length === 1) queueMicrotask(() => {
    globalThis.t = setTimeout(() => { seen.push('T'); }, 10);
  });
}, 10);
```

Let `far = timer_deadline(r) + 1 h`, read before the first drain. Drain at `far`: R fires; its re-run is due
(`rearm_start + 10 ms`, which is below `far` in any run shorter than an hour) and waits in the pending list; T, created in the checkpoint, is due too and
is ordered after R's re-run (`t_T ≥ rearm_start`, equal delays, and on a tie R's `seq`, taken at the read, is the
older). Assert: exactly one result; `seen.join(',') === 'R'`; `timer_deadline(r)` and `timer_deadline(t)` are both
`Some`. Then drain at `max(timer_deadline(r), timer_deadline(t))`, read after the first drain, and assert
`seen.join(',') === 'R,R,T'`: R's re-run pops first, and T is not held behind R's next re-arm (its reading is after
T's start; a tie goes to T's older `seq`). The second drain reads its `now` from the queue, so no assertion depends
on how long the test ran. **Red at this PR's base**: the first drain fires T after R (`R,T`). That T is due at `far`
is a property of the base run (the test took less than 1 h), not of an assertion under the fix, as in PR-2 §4.1.

The equal-deadline case inside the stop is not pinned by a cell: a pending entry exists only during a drain, so its
deadline cannot be forced from Rust as §5.2 does for the heap. It rests on the stop using `Ord` itself (§4.2), which
§9 checks by reading.

### §5.5 Cells whose expectation `seq` or the stop could change

- PR-1 §4.2's three cells: one interval each; `seq` and the stop have nothing to order.
- PR-1 §4.3's GC and cancellation cells (intervals A then B, one drain at the later deadline): A is created, fired
  and re-armed before B fires, so on PR-2's clock `deadline(B) ≤ deadline(A's re-arm)` (B's schedule reading precedes
  A's re-arm reading) and a tie goes to B's older `seq`: B is ordered before the pending re-arm and fires in the same
  drain, as the cells need. The GC cell's second drain keeps its prefix assertion (a tie at `timer_deadline(A)` also
  fires B's re-arm, ordered before A's next one for the same reason). Both cells kill M14.
- PR-2 §4.1 (cadence): one interval and two timers three hours out; nothing is due together. PR-2 §4.2 (#681's cell):
  one interval. Neither depends on `seq` or on the stop.

## §6. Mutation checks (umbrella §5.1 rule)

| # | Mutant | Expected kill |
|---|---|---|
| M10 | tie-break by `id` (`Ord`'s `then_with` back to `other.id.cmp(&self.id)`) | §5.2 (`R,R,U`). §5.1 is not counted: it is red under M10 only on a reading tie |
| M11 | the re-arm push keeps the entry's old `seq` instead of taking a new one | §5.2 (R's original `seq`, from its `schedule_timer`, is below U's: `R,R,U`) |
| M12 | R's re-arm `seq` taken at the pending-list push (after the checkpoint) instead of at the `rearm_start` read | §5.3 (V's `seq`, taken in the checkpoint, is below R's: `R,V,R`) |
| M13 | the order stop removed (the loop fires every due head) | §5.4 (`R,T` after the first drain) |
| M14 | the stop taken whenever the pending list is non-empty (not by `Ord`) | PR-1 §4.3's cells: B does not fire in the drain that re-armed A (the cancellation cell finds A still in `active_timer_ids`; the GC cell's prefix is `A,B` with no third fire) |
| M2 | PR-2's mutant, re-run: deadline `entry.deadline + repeat` | §5.1 (`R,R,U`) |
| M8 | #681's mutant, re-run because the read site and the loop condition change (take the entry from `current_timer` before the checkpoint) | PR-2 §4.2's cell |

A survivor falls under the umbrella §5.1 survivor rule.

## §7. Other suites

`cargo test -p elidex-js --all-features` (no other test schedules an interval; PR-1 §6). The tie-break change does
not reorder entries that are never re-armed: `schedule_timer` and `AbortSignal.timeout` take the id and the `seq`
together, so their orders agree (until `next_timer_id` wraps, which no test reaches); only a re-armed interval, which
keeps its id and takes a new `seq`, can move. The stop does not act on a drain whose `now` is a fresh reading while
the floor stands (§4.2 "Bound"), so the engine-level suites (`tests_engine_s1a.rs`, which drain through
`ScriptEngine::drain_timers`) see no change. Before push: `cargo fmt --all`, `mise run ci`, `/pre-push`.

## §8. 1000-line verdicts (before = PR-1 §7's and PR-2 §7's estimates; after = estimate)

| File | Before (after PR-2) | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | ~523 (496 at `01426656`) | ~545 | under 1000 |
| `vm/tests/tests_timer.rs` | ~405 (287 at `01426656`) | ~535 | under 1000 |
| `vm/host/abort_statics.rs` | 155 | ~158 | under 1000 |
| `vm/init.rs` | ~869 (868 at `01426656`) | +1 | under 1000 |
| `vm/mod.rs` | ~2780 (2774 at `01426656`) | ~+2 | the verdict of PR-1 §7's `vm/mod.rs` row: one field and its doc in the flat `VmInner` field block, beside `next_timer_id`; no seam at this range, no prereq split |

The implementation re-measures at its base.

## §9. Acceptance

- `git grep -n -w next_timer_seq -- crates/script/elidex-js/src`, code lines only (PR-1 §8's filter), lists the field
  (`vm/mod.rs`), its init (`vm/init.rs`), and a take and increment at each of three places: `schedule_timer`,
  `AbortSignal.timeout` (`vm/host/abort_statics.rs`) and, for a re-arm, the `rearm_start` read in `drain_timers` —
  not the pending-list push, which carries the local taken at the read (§4.1 "Placement").
- The three constructions, each with a `seq` field. The grep is restricted to non-test, non-`impl` code:
  `git grep -n 'TimerEntry {' -- crates/script/elidex-js/src ':!crates/script/elidex-js/src/vm/tests' | /usr/bin/grep -v -E '^[^:]+:[0-9]+:[[:space:]]*(pub\(crate\) struct|impl)'`
  lists exactly `schedule_timer`'s push, the pending-list push and `vm/host/abort_statics.rs`'s push (the §5.2 /
  §5.3 struct updates are in `vm/tests/`, excluded by the pathspec). Control at `01426656`: the same pipeline lists
  `vm/natives_timer.rs:159`, `:448` and `vm/host/abort_statics.rs:81`, and without the `grep -v` stage it also lists
  the struct (`:23`) and the four trait impls (`:38`, `:47`, `:52`, `:57`), so the filter drops exactly those.
- `Ord for TimerEntry` compares `deadline`, then `seq`, and no `id`; `PartialEq` compares `deadline` and `seq`.
- The order stop: the loop's readiness test compares the head with the pending entries through `Ord` only (no
  `deadline` or `seq` comparison written at the stop), and the loop still pops only `timer_queue` (PR-1 §8's
  `timer_rearm_pending` list gains exactly one code line, the stop's read).
- §5 cells green; the red records (§5.2, §5.4), the base records of §5.1 and §5.3, and the §6 table in the PR body.
- No code comment in `vm/natives_timer.rs` names this PR as the receiver of an open defect any more (the sentences
  PR-1 and PR-2 wrote are replaced, §1 item 3).
- At landing: umbrella §6's PR-3 items — close the slot; the PR-1b check for the three sites (or the L3 message);
  the nesting slot's cross-reference to §5.4 / M13.
