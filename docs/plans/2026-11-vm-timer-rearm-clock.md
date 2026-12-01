# Timer re-arm clock — PR-2 (per-PR plan, cadence umbrella §5)

**Status**: Rev 3.3 (plan-review R2 folded, PM 1199; R2's focused re-checks folded, PM 1207; Rev 2.0: the step-4.2
fire order — the start-order `seq`, its cells and mutants — moved to PR-3, PM 1212; Rev 2.1: the in-callback cell
for this PR's own effect on branch (ii) added, PM 1222; Rev 2.2: re-derived on PR-1's drain-local first re-arm,
which replaces the generation stamp of Rev 2.1's base, PM 1277; Rev 2.3: the D-2 focused re-check at `c7e53641`
folded, accepted by the PM (unnumbered reply 11-29, main-0a) — PR-1's new cells §4.7 / §4.8 checked on this tree
(§4.4), and the unit "items PR-1b gates" (PM 1286; §1); the leading "Rev 2.1" of this line, left by Rev 2.2,
corrected; Rev 2.4: clerical fold of the delta re-check (`535e0d17`) and PM 1288 — §8's unit name "items PR-1b gates";
Rev 2.5: landing shape (S), user decision via PM 1291 — this line, §0's base and §8;
**Rev 3.0 (structural; PM 1296)**: the read point is D-1 (A″) — inside `drain_timer_fire_checkpoint`, after the
microtask drain and before the task drain — because the callback's microtasks run inside step 9.7 (umbrella §0.1
P2); §1, §2, §3 and every cell re-derived, the cadence cell split in two (§4.1, §4.1b), M18 added and M4 / M5
re-derived (§5), §7's estimate chain corrected; the headline Rev, which Rev 2.5 left at 2.4, corrected; umbrella
§0.3); **Rev 3.1 (PM 1303 / PM 1305)**: the umbrella's full re-review at `67d6e0ee` folded — the read comment also
names the synchronous `unhandledrejection` dispatch as a defect (§2, §3; PM 1305), the checkpoint's doc drops its
"boa parity" clause for the event loop's implementation-defined task-queue choice (§2), the reactions' cite covers
both forms and follows the slot that survives its re-eval (§2), the step-9.7 row's report (§3), the
`tests_timer.rs:68` cite (§1 item 3, §2), the top-level binding of §4.1b (§4.1b); umbrella §0.3);
**Rev 3.2**: the PR-2 slice review at `6566be27` folded (CRIT 0 / IMP 2 / MIN 9) — why `rearm_start + repeat` cannot
overflow (§1 item 2, §3, §8), the Bound cell §4.3b that pins PR-1 §1.3 "Bound" on this tree (§4, §5 M2, §7, §8),
one ground for the in-drain continuation at its sibling sites and its level-(2) reason (§1 item 3, §2), the state
shape (§1), §4.1b on `with_bound_vm`, the cites of §2 / §3 and §8's landing items; siblings: umbrella §2 c×d, §3
§8.1.4.7 row, §6, PR-1 §1.3 "Bound", PR-3 §5 / §6 / §8); **Rev 3.3**: focused re-check of `957db69c` folded (the
one-ground grep, engine.rs:320-322, the §5.1 list) — §1 item 3's command restricted to the three files with its
exempt lines named and its control re-run (IMP-1), `drain_reactions`' comment joins the rewrite set with §4.13.7
(§1 item 3, §2; MIN-1), umbrella §5.1 lists §4.3b (MIN-2), §8's item; the headline Rev, which Rev 3.2 left at 3.1,
corrected, for
`/elidex-plan-review` as a slice
under the umbrella. Not ratified. Lane: VM P4. Slot:
`#11-vm-timer-interval-cadence-restart` (owner VM P4); the slot stays open after this PR (PR-3 closes it, umbrella
§6). It follows PR-1 (`docs/plans/2026-11-vm-timer-rearm-termination.md`) and precedes PR-3
(`docs/plans/2026-11-vm-timer-fire-order.md`); umbrella §5. **Landing shape (S) stacked** (user decision via
PM 1291; umbrella §5 "Landing shape"): this PR's PR is opened with PR-1's branch as its base and gets its own full
review; main receives PR-1 and this PR in one merge, because this PR's clock is what bounds the lateness PR-1's stop
can cause (PR-1 §1.3 "Bound").

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 4.1). It holds the defect (§0), the
edge-matrix (§2), decision D-1 and its rejected options (§4), the order (§5), the shared helper and determinism rule
(§5.1), the landing obligations (§6) and the dates (§7). This memo carries D-1's mechanism and does not restate those.

**Invariants touched** (umbrella §2): (a) rooting (the read happens while the entry is in `current_timer`), (b)
cancellation (the read precedes the re-check, and a cancel from a task drained after it leaves the value unused), (d) clock, (e) test expectations; pairs a×d, a×e (the #681 cell's
second drain), b×d, d×e. c×d: termination is not changed — it stays structural (PR-1's stop), whatever the time —
but this PR's clock is what bounds the lateness the stop can cause (PR-1 §1.3 "Bound", second bullet: an entry due
when a drain starts is not held behind a re-arm that drain makes), and §4.3b pins that bound. Of the
fire-order pairs (PR-3 §4.0): d×f (this PR's clock is its first half) and e×f (this PR's cells under the `id`
tie-break).

**Fire order (f)** is not this PR's: it is an **open defect against HTML run steps after a timeout, step 4.2**, with
PR-3 as its receiver (PM 1212; PR-3 §4.0, which states the condition and the branches once, PM 1222 Q1). What this
PR's clock does to it, and what it leaves open, is §3's step-4.2 row; the re-arm comment names it (§2); §4.3 pins the
part this PR closes. The heap's tie-break stays ascending `id` in this PR.

**Base**: written at `01426656`; the PR's base is PR-1's branch (stacked, umbrella §5), so "PR-2's base" below is
PR-1's tree. `natives_timer.rs` lines below are
at `01426656`; PR-1's sites are named by what they are (the re-arm push, after which PR-1 updates its `first_rearm` local; the module doc). The implementation
re-reads every anchor at its own base.

## §1. Scope

**In** (in `vm/natives_timer.rs`, except item 3's comment sites and item 4's cells, which name their files):

1. **Clock read** (D-1 (A″), umbrella §4; PM 1296): `drain_timer_fire_checkpoint` (`:302-309`) reads `Instant::now()`
   between its `drain_microtasks` call (`:303`) and its `engine`-gated part (`drain_tasks`, then `flush_ce_reactions`;
   `:304-308`), and returns that `Instant`. The user-callback path binds it — `let rearm_start =
   self.drain_timer_fire_checkpoint();` at `:428` — on both outcomes of `fire_current_timer`. The
   `AbortSignal.timeout` path (`:397`) re-arms nothing and does not use the value. Without `engine` the second part is
   compiled out and the read is the function's last statement. The function stays the one checkpoint definition for
   both fire paths. The entry stays in `current_timer` through the whole function (#681, PM 981); only the clock is
   read inside it. Why there: the callback's microtasks run inside timer initialization steps, step 9.7, so before
   step 9.11's re-run, and the tasks the function drains next are later tasks (umbrella §0.1 P2), up to two defects at
   base that the read comment names (§2): reactions run after the read, the `unhandledrejection` dispatch before it. Rev 2.5 read right
   after `fire_current_timer`, before the function; that was D-1 (A), rejected in umbrella §4.
2. **Deadline**: the re-arm push uses `rearm_start + repeat` instead of `entry.deadline + repeat`. PR-1's
   `first_rearm` update reads the key of the entry being pushed, and its stop compares keys through `Ord`, so neither
   line changes (PR-1 §1.1 "Only `Ord`").
   **No overflow** (slice review A3 IMP). `Instant + Duration` panics on overflow; the sum cannot overflow, because
   `rearm_start` is a fresh `Instant::now()` and `repeat` ≤ `MAX_DELAY_MICROS` (100 years), the bound whose doc
   covers exactly `Instant::now() + delay` (`:73-79`). Every `repeat` is written by `schedule_timer` as
   `delay.max(4 ms)` (the interval floor, `:152`), with `delay` from `clamp_delay_to_duration`, which saturates at
   `MAX_DELAY_MICROS` (`:81-100`); the re-arm copies it (`Some(repeat)`), and `AbortSignal.timeout` writes `None`.
   Re-runnable at `01426656`: `git grep -n 'repeat:' 01426656 -- crates/script/elidex-js/src
   ':!crates/script/elidex-js/src/vm/tests'` lists five lines — the field (`:30`), `schedule_timer`'s parameter
   (`:109`), its push `repeat: interval_repeat` (`:164`), the re-arm's `repeat: Some(repeat)` (`:452`) and
   `vm/host/abort_statics.rs:85` `repeat: None` — and `git show 01426656:crates/script/elidex-js/src/vm/natives_timer.rs
   | sed -n '73,79p;93,99p;150,153p'` shows the bound, the clamp and the floor. (Tests that force deadlines keep the
   real `repeat`, umbrella §5.1.) The implementation re-runs both at its base; PR-3 moves the push into `push_timer`
   (PR-3 §4.1), which takes the same `interval_repeat`.
3. **Doc / comment rewrites** (cite strings in §2): `drain_timer_fire_checkpoint`'s doc (`:293-301`); `TimerEntry`'s
   `repeat` field doc (`:27-28`, "re-queued with `deadline + d`"); the time phrase of `drain_timers`' doc; PR-1's
   deviation sentence in the re-arm comment, replaced by the spec statement, and that comment's fire-order sentence,
   restated for this PR's tree; and, in `vm/tests/tests_timer.rs`, which this PR adds cells to, the comment of
   `set_timeout_string_delay_is_coerced_via_to_number` (`:68-70`, "WHATWG §8.7 step 2: `timeout` is converted via
   ToNumber"; umbrella §0.2).
   **One ground for the in-drain continuation** (slice review A2 MIN (a); CLAUDE.md "One issue, one way"). The
   checkpoint's doc drops "boa parity" as the ground of the per-fire task / reaction drain (§2); the same behaviour
   is grounded on boa at four sibling sites in the same crate, which take the same wording (§2's checkpoint-doc
   row: a VM-defined in-drain continuation, permitted by "HTML §8.1.7.3 processing model", step 2.1, and kept so a
   later same-tick timer observes the work an earlier fire enqueued) or point to the doc that states it. Comments and
   assertion messages only; no behaviour, assertion or test name changes. At `01426656`:
   - `crates/script/elidex-js/src/engine.rs:152-161` (`settle_tasks_and_reactions`' doc): the clause "boa gets this
     for free by routing event dispatch and timer callbacks through `eval`" is dropped as a ground; the doc keeps why
     the method exists (the VM fires listeners / timers through the call path, so the queued work would otherwise
     wait for a later `eval`) and states the settle on this turn as the same VM-defined continuation, step 2.1;
   - `engine.rs:320-322` (`drain_reactions`' comment, the event-dispatch turn's call of the same method; focused
     re-check of `957db69c`, MIN-1): "boa's `drain_reactions` does exactly this (`drain_queued_events` then CE
     reactions); the VM reaches both via `settle_tasks_and_reactions`" becomes a pointer to the rewritten `:152-161`
     doc — one stated ground for the method, at the method. The same line's "(WHATWG HTML §4.13.6)" is stale (§4.13.6
     is "The customelementregistry attribute"); the rewritten line carries "WHATWG HTML §4.13.7 Custom element
     reactions" (§2's `drain_reactions` row; `webref heading html 4.13.7`). The rest of the comment (`:314-319`,
     `:323-328`) is unchanged;
   - `engine.rs:336-338` (`drain_timers`' comment): "matching boa, which runs each ready timer through `eval`" becomes
     a pointer to `drain_timer_fire_checkpoint`'s doc (the continuation and its reason);
   - `crates/script/elidex-js/src/tests_engine_s1a.rs:146` and `:180` (the two cells' comments, "boa runs each ready
     timer through `eval`"): the cell's purpose is stated as the per-fire checkpoint's reason; the provenance tags
     `Codex PR327 R4` / `Codex PR327 R7 (Ihvwj)` are kept and R4's "(boa parity)" goes; `:173` and `:203` (assertion messages ending "(boa parity)" / "per-timer drain, boa
     parity"): the clause becomes "(per-fire checkpoint)".
   Re-runnable (focused re-check of `957db69c`, IMP-1: Rev 3.2's filter `grep -i -E 'timer|ready|per.fire|per-timer'`
   also matched "already" / "cutover-ready" elsewhere in the crate, so its control was false): restricted to the
   three files the item touches, with the boa lines that are not this item's excluded by their content —

   ```sh
   F='crates/script/elidex-js/src/engine.rs crates/script/elidex-js/src/tests_engine_s1a.rs crates/script/elidex-js/src/vm/natives_timer.rs'
   git grep -n -i boa <rev> -- $F | /usr/bin/grep -v -F -e 'unlike boa' -e 'boa→VM cutover' -e 'boa-vm-cutover-s1-plan'   # (a) this item's lines
   git grep -n -i boa <rev> -- $F | /usr/bin/grep -F -e 'unlike boa' -e 'boa→VM cutover' -e 'boa-vm-cutover-s1-plan'      # (b) the exempt lines
   ```

   Control at `01426656` (run 12-01; unfiltered, the same `git grep` prints 11 lines = (a) 8 + (b) 3): (a) prints
   exactly the eight lines of this item and of `drain_timer_fire_checkpoint`'s doc (§2) —

   ```text
   01426656:crates/script/elidex-js/src/engine.rs:152:    /// boa gets this for free by routing event dispatch and timer callbacks
   01426656:crates/script/elidex-js/src/engine.rs:320:        // (WHATWG HTML §4.13.6) their DOM mutations enqueued. boa's
   01426656:crates/script/elidex-js/src/engine.rs:337:        // reaction drain) **per fired timer** — matching boa, which runs each
   01426656:crates/script/elidex-js/src/tests_engine_s1a.rs:146:    // Codex PR327 R4 (boa parity): boa runs each ready timer through `eval()`,
   01426656:crates/script/elidex-js/src/tests_engine_s1a.rs:173:        "drain_timers must settle same-window tasks the timer callback enqueued (boa parity)"
   01426656:crates/script/elidex-js/src/tests_engine_s1a.rs:180:    // Codex PR327 R7 (Ihvwj): boa runs each ready timer through `eval`, which
   01426656:crates/script/elidex-js/src/tests_engine_s1a.rs:203:        "the 2nd timer must observe the 1st timer's postMessage (per-timer drain, boa parity)"
   01426656:crates/script/elidex-js/src/vm/natives_timer.rs:298:    /// timer observes the work an earlier fire enqueued (boa parity: boa runs
   ```

   and (b) prints the three lines that are not this item's and do not change: `engine.rs:551` ("unlike boa's
   `None`-when-unset", the URL default), `tests_engine_s1a.rs:1` ("S1a (boa→VM cutover)", the module's provenance)
   and `:7` (the path `memory/boa-vm-cutover-s1-plan.md`). On this PR's head: (a) prints nothing — the rewrites carry
   no "boa" (the ground is stated, not attributed) — and (b) prints the same three lines by content (line numbers may
   move), which is the head-side control that the `git grep` still reads these files.
4. **Cells**: the two cadence cells (new), the #681 cell's second drain, the in-callback cell (new) and the Bound
   cell (new) (§4).

This PR adds no item PR-1b gates (umbrella §1.1; PM 1286): `rearm_start` is a local inside the
already gated `impl VmInner` (`:267`).

**State shape** (slice review A2 MIN (c); as umbrella §4 D-2 "State shape" and PR-3 §4.1 *ECS.*): no per-entity state
is introduced — `rearm_start` is a local `Instant` and the checkpoint's return value; no field on an entry or on the
VM, nothing outlives the drain — so no ECS component is in question and the Side-store→component rule has nothing to
judge.

**Out** (here): termination, the drain's stop and their cells (PR-1); the fire order's tie-break — the start-order
`seq` and its cells (PR-3); everything the umbrella's §1 lists as Out.

## §2. Cite strings per new or rewritten site (R1 A4-3)

| Site | Cite it carries |
|---|---|
| the `rearm_start` read (NEW, inside `drain_timer_fire_checkpoint`) | "HTML §8.7 timer initialization steps, step 9.11 re-runs the steps; run steps after a timeout, step 2 takes startTime as the current high resolution time". The comment says where step 9.7 ends and why the read is here: the handler is invoked through "Web IDL §3.12 invoke a callback function", whose step 13.2 runs "HTML §8.1.4.4 clean up after running script", whose step 3 performs a microtask checkpoint when the JavaScript execution context stack is empty (it is, when a timer task's handler returns) — so the callback's microtasks are inside step 9.7 and precede the re-run, and the tasks drained next are later tasks ("HTML §8.1.7.3 processing model", step 2) and follow it. VM-defined, stated as such: this `drain_microtasks` call stands for that checkpoint. A **defect against the spec**, named with its receiver: custom element reactions the callback queued are invoked at `flush_ce_reactions`, after the read, where "HTML §4.13.7 [CEReactions]", steps 3–4 (and, for the backup element queue, a microtask) run them inside step 9.7 — `#11-ce-reactions-method-scope-drain` (or the slot that survives its 12-01 re-eval against `#11-ce-reaction-mutation-observer-ordering`, umbrella §6). A second **defect against the spec**, named with its receiver (PM 1305): `drain_microtasks` ends by dispatching `unhandledrejection` synchronously (`process_pending_rejections`), so a listener runs before the read, where "HTML §8.1.4.7 notify about rejected promises", step 4 (called from "HTML §8.1.7.3 perform a microtask checkpoint", step 4) queues a global task on the DOM manipulation task source — a later task, after the re-run — `#11-unhandledrejection-dispatch-target`. Neither moves the read (umbrella §4 D-1). The clock is the VM's one monotonic `Instant` (umbrella §2 (d)); the entry stays in `current_timer` until the decision (PM 981) |
| `drain_timer_fire_checkpoint`'s doc (`:293-301`) | rewritten per part, keeping "one definition for both fire paths": the microtask drain is the checkpoint of "HTML §8.1.4.4 clean up after running script, step 3" for the fire that just ran; the returned `Instant` is read right after it — the point where an interval's re-run starts (the row above); the task and reaction drains that follow run later tasks: an in-drain continuation of the event loop, VM-defined, which the spec permits because the event loop chooses its next task queue in an implementation-defined manner ("HTML §8.1.7.3 processing model", step 2.1) — the doc's "boa parity" clause (boa ran each timer through `eval`) is dropped, being no ground for it (and so at its sibling sites, §1 item 3). Next to the permission, the doc states why the VM takes it (level (2) of the grounds' order, CLAUDE.md "Design philosophy": the spec permits the continuation and does not require it): the per-fire settle exists so a later same-tick timer observes the work an earlier fire enqueued — the doc's existing sentence, kept — and this PR keeps the continuation unchanged (it only reads the clock inside it). Its existing "(HTML §8.1.7.3)" is kept for the checkpoint each drained task gets |
| `TimerEntry`'s `repeat` field doc (`:27-28`) | the next deadline is the time step 9.7 ended — the callback and the microtasks it queued — (run steps after a timeout, step 2) plus `d` (step 3); no cadence claim of its own |
| the re-arm comment (`:430-443`, as PR-1 left it) | drops PR-1's deviation sentence, and with it the clause that the held re-arm is due through the previous-deadline anchor; keeps PR-1's cites (9.9–9.12, and the cancellation sentence as PR-1 §2 words it) and its statement that the held re-arm is within its new invocation's step-4.1 wait (VM-defined, termination), and points to the `rearm_start` read for the time. Its fire-order sentence stays a **defect against the spec** ("run steps after a timeout, step 4.2"), restated for this tree as PR-3 §4.0 states it (what the clock leaves open: equal deadlines, which `id` decides — in branch (ii), and in branch (iii) against another interval's re-arm with an older `id`) with its receiver, this slot's PR-3 (`docs/plans/2026-11-vm-timer-fire-order.md`) — CLAUDE.md "TODO 先送り禁止": the receiver is named where the deferral is written |
| `drain_timers` doc (`:311-312`, as PR-1 left it) | the time phrase only: "re-armed at the time its callback and the microtasks it queued ended, plus the interval"; no new cite |
| `engine.rs` `drain_reactions`' comment (`:320-322` at `01426656`; §1 item 3) | "WHATWG HTML §4.13.7 Custom element reactions" for the reactions the listeners' DOM mutations enqueued, replacing the stale "§4.13.6" (which is "The customelementregistry attribute"; `webref heading html 4.13.7` / `4.13.6`, run 12-01); the boa clause becomes a pointer to `settle_tasks_and_reactions`' doc (`:152-161`, rewritten per §1 item 3), the one stated ground for the in-turn settle; "WHATWG DOM §2.9 Dispatching events" (`:316`) unchanged (`webref heading dom 2.9`) |
| `vm/tests/tests_timer.rs:68-70` (the string-delay cell's comment) | "Web IDL §3.2.4.5 long → §3.2.4.9 ConvertToInt, step 4: ToNumber" — the conversion is Web IDL's, before timer initialization steps run, not "§8.7 step 2"; with the **defect against the spec** the cell's input does not reach: the VM stops at ToNumber and skips the rest of ConvertToInt (IntegerPart, the modulo-2^32 wrap; PR-3 §4.0 "The `long` conversion"), receiver `#11-webidl-integer-conversion-canonical`. The cell's assertions are unchanged (`'10'` converts to 10 either way) |

Step numbers read with `webref body html timer-initialisation-steps`, `webref body html
run-steps-after-a-timeout`, `webref body html notify-about-rejected-promises`, `webref body webidl
abstract-opdef-converttoint`, `webref body html event-loop-processing-model`, `webref body webidl
invoke-a-callback-function`, `webref body html clean-up-after-running-script`, `webref body html
perform-a-microtask-checkpoint`, `webref body html cereactions`. Section numbers and titles, one command per cited
§ (re-run 12-01 with `.claude/tools/webref`; each prints the title the cite uses): `webref heading html 8.7`
(Timers), `webref heading html 8.1.4.4` (Calling scripts), `webref heading html 8.1.4.7` (Unhandled promise
rejections), `webref heading html 8.1.7.3` (Processing model), `webref heading html 4.13.7` (Custom element
reactions), `webref heading webidl 3.12` (Invoking callback functions), `webref heading webidl 3.2.4.5` (long),
`webref heading webidl 3.2.4.9` (Abstract operations). Which § holds a named algorithm: `webref dfn html 'perform a
microtask checkpoint'` (§8.1.7.3), `webref dfn html 'notify about rejected promises'` (§8.1.4.7), `webref dfn html
'clean up after running script'` (§8.1.4.4); Web IDL's "invoke a callback function" has no `dfn` hit, so its §
comes from `heading webidl 3.12` above.

## §3. Spec coverage map

The umbrella's §3 rows this PR touches (labels and anchors as there).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.7 | handler is a Function; returns, or throws and is reported (Web IDL invoke a callback function, step 13.6.2, after step 13.2's clean-up) | `fire_current_timer` (unchanged) and the checkpoint that closes the step (next two rows); `rearm_start` is read after both, on both outcomes. The throw goes to stderr before the checkpoint, a stand-in for the report and a defect at base (umbrella §3; `#11-html-report-an-exception`) | ✓ (the report: out) | yes |
| Web IDL §3.12 Invoking callback functions | invoke a callback function, step 13.2 | "Clean up after running script with relevant settings", on a normal and on an abrupt completion | the call inside `fire_current_timer` (unchanged); the VM's checkpoint for it is `drain_microtasks` (next row) | ✓ | yes |
| WHATWG HTML §8.1.4.4 Calling scripts | clean up after running script, step 3 | the JavaScript execution context stack is now empty → perform a microtask checkpoint | `drain_microtasks`, the first statement of `drain_timer_fire_checkpoint` (`:303`, unchanged); the read follows it | ✓ | yes |
| WHATWG HTML §8.1.4.7 Unhandled promise rejections | HTML §8.1.7.3 perform a microtask checkpoint, step 4 → (§8.1.4.7) notify about rejected promises, step 4 | `unhandledrejection` fired from a queued global task, after the re-run | not touched: `process_pending_rejections` dispatches at the end of `drain_microtasks`, before the read — a defect against the spec, at base; receiver `#11-unhandledrejection-dispatch-target` (umbrella §3, §4 D-1) | ✗ (out) | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | the re-arm push with deadline `rearm_start + repeat`; no overflow: `rearm_start` is a fresh `Instant::now()` and `repeat` ≤ `MAX_DELAY_MICROS` (§1 item 2, its re-runnable commands) | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 2 | startTime = current high resolution time | `Instant::now()` inside `drain_timer_fire_checkpoint`, between the microtask drain and the task drain, returned and bound as `rearm_start` | ✓ | yes (callback and microtask duration) |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | ordering among same-orderingIdentifier invocations (condition and branches: PR-3 §4.0) | a pointer: the row is PR-3 §3's and its owner is PR-3. Not closed here — an open defect against the spec, receiver PR-3. This PR's effect, as PR-3 §4.0 states per tree: branch (ii) is reduced to the equal-deadline case for a timer U started in the callback or in one of its microtasks (the clock gives `deadline_U ≤ deadline_R`, strictly where the recorded values differ, §4.3; `Ord`, `:38-45`, still breaks a tie by `id`); branch (iii) gains an equal-deadline case against another interval's re-arm with an older `id`; branch (i) stays closed (PR-1's stop) | ✗ (open on equal deadlines; PR-3) | yes |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | no site of its own after a timer task (the queue is empty by then, umbrella §3); the task part of `drain_timer_fire_checkpoint` (unchanged) runs after the read and before the decision | ✓ | yes |
| WHATWG HTML §4.13.7 Custom element reactions | [CEReactions], steps 3–4 | reactions the handler queued run inside step 9.7 | not touched: `flush_ce_reactions` runs after the read (umbrella §4 D-1) — a defect against the spec, at base; receiver `#11-ce-reactions-method-scope-drain` | ✗ (out) | yes |

**Breadth**: K=2 specs (HTML, Web IDL), M=9 rows. **Split decision**: single PR (a slice under the umbrella).

### §3.1 User-input touch audit

Umbrella §3.1. The callback's duration now delays its next fire (spec); no new exposure.

## §4. Test plan

Files: `vm/tests/tests_timer.rs`, `vm/tests/tests_timer_checkpoint_gc.rs` (sizes at PR-2's base, after PR-1; §7).
The umbrella's §5.1 helper and rule apply.

Commit order: (1) the two cadence cells, the in-callback cell, the Bound cell and the #681 cell's re-derived drain
against PR-2's base (red where marked: §4.1, §4.1b, §4.3, §4.3b), (2) the fix, (3) the doc rewrite (with §1 item 3's
sibling comments). Record each red assertion at commit (1) in the PR body.

### §4.1 Red cell — the cadence restarts after the callback's microtasks (`interval_re_arm_deadline_is_taken_after_the_callbacks_microtasks`, NEW, `tests_timer.rs`; umbrella §2 d×e)

```js
globalThis.iv = setInterval(function () {
  queueMicrotask(() => {
    for (let i = 0; i < 1000; i++) ({});                   // padding before the recorded call
    globalThis.mt = setTimeout(() => {}, 10800000);        // 3 h, last statement of the microtask
  });
}, 3600000);                                               // 1 h interval
```

Drain once at the interval's own deadline (`timer_deadline(iv)`), and read `after = Instant::now()` as the next
statement of the test. Let `R = 1 h`, `D = 3 h`, `d = timer_deadline(iv)` after the drain and `m = timer_deadline(mt)`
(not due: it is `>= d_old + 2 h`). Assert:

1. `d + D >= m + R` — `rearm_start` is not before the microtask's `setTimeout` call (lower bracket): the timer the
   microtask created started before the re-run (umbrella §0.1 P2).
2. `d <= after + R` — `rearm_start` is not after the drain returned (upper bracket).
3. exactly one result returned; the interval is still in `active_timer_ids`.

Both brackets follow from `Instant` monotonicity under D-1 (A″) (non-strict, so equal readings pass). **Red at PR-2's
base** on (2): the base (PR-1) gives `d = d_old + R` with `d_old` the scheduling reading plus `R`, so (2) holds only
if the test reached `after` 1 h after scheduling; it fails whenever the test takes less than 1 h. That 1 h figure is a
property of the base run, not of an assertion under the fix. (1) holds at the base for the same reason. The padding
sits on the mutants' side of the lower bracket (between the points where M4 and M18 read and the microtask's recorded
call), so it separates them from the fix without entering any assertion (§5).

The cell does not depend on the tie-break (PM 1212's check): its two entries are never due together (the timeout is
three hours out), and its assertions compare recorded deadlines and one reading, not a fire order. It runs in every
configuration the timer tests run in (no host binding).

### §4.1b Red cell — and before any task the checkpoint drains (`interval_re_arm_deadline_is_taken_before_the_tasks_its_checkpoint_drains`, NEW, `tests_timer.rs`, `#[cfg(feature = "engine")]`; umbrella §2 d×e, §4 D-1 (A′))

The upper bracket that separates (A″) from (A′) needs a reading taken between the read and the end of the checkpoint,
and only a drained task can take one. Tasks exist only with `engine` and a bound VM, so this cell is gated and binds
the VM through `test_helpers::with_bound_vm` (`crates/script/elidex-js/src/vm/test_helpers.rs:146` at `01426656`;
slice review A3 MIN): the helper makes a fresh `Vm::new`, `SessionCore::new` and `EcsDom::new` with
`create_document_root`, hands them to the cell's `setup` closure, which calls `bind_vm(vm, session, dom, doc)` in an
`unsafe` block and nothing else (the form `vm/tests/tests_document_wrapper.rs:49-56` uses, minus its page), and runs
the cell's body with a guard that unbinds on drop, a red assertion's unwind included. The steps are those of
`setup_bound_vm!` (`vm/tests/tests_post_message.rs:42-54`), whose manual `vm.unbind()` a panicking assertion skips;
no copy of that macro is written. The binding is top-level: the helper's VM is a fresh `Vm::new`, so it
has `iframe_depth` 0, and `postMessage` delivers to the window's own queue only there (at a depth above 0 it routes
to the parent, `crates/script/elidex-js/src/tests_engine_s6a.rs:455`); the cell asserts nothing at another depth.

```js
window.addEventListener('message', function () {
  globalThis.tk = setTimeout(() => {}, 10800000);          // 3 h, first statement of the task's listener
  for (let i = 0; i < 1000; i++) ({});                     // padding after the recorded call
});
globalThis.iv = setInterval(function () {
  window.postMessage(0, '*');                              // a task; the per-fire checkpoint drains it
}, 3600000);                                               // 1 h interval
```

Drain once at `timer_deadline(iv)`. With `R`, `D`, `d` as in §4.1 and `k = timer_deadline(tk)`, assert:

1. `timer_deadline(tk)` is `Some` — the `message` task ran inside the drain (`drain_tasks` in the per-fire
   checkpoint); without it the cell would prove nothing.
2. `d + D <= k + R` — `rearm_start` is not after the task's `setTimeout` call: the timer a later task created started
   after the re-run.
3. exactly one result returned.

Under D-1 (A″) the read precedes `drain_tasks`, so (2) follows from monotonicity (non-strict). **Red at PR-2's base**
on (2): `d = d_old + R` is about 1 h after `k`'s reading plus `R`. The padding sits on M5's side (between the task's
recorded call and the point where M5 reads). The `postMessage` delivery inside a timer's checkpoint is the base's
behaviour (the comment at `:392-396` relies on it for the `AbortSignal.timeout` path, and
`nested_post_message_is_picked_up_by_outer_drain`, `vm/tests/tests_integration_pr5b.rs:157`, shows the same-window
delivery); (1) pins it for this cell.

### §4.2 #681's cell (umbrella §2 a×e)

`interval_callback_and_args_survive_per_fire_checkpoint_gc` keeps its first drain (`first`, the entry's own
deadline) and its assertions. Its second drain becomes `drain_timers(timer_deadline(id))`, read after the first drain:
under D-1 the re-armed deadline is `rearm_start + 10 ms`, and `first + 10 ms` reaches it only if the first fire's
callback and its microtask ended within 10 ms of `first` — a wall-clock dependency. It must stay red on #681's mutant (take the
entry before the checkpoint): re-run M8. The cell schedules one interval and nothing else, so it does not depend on
the tie-break either.

### §4.3 Red cell — shorter timeouts created in an interval's callback and in its microtask fire before the re-run (`timeouts_created_in_an_interval_callback_and_its_microtask_fire_before_its_re_run`, NEW, `tests_timer.rs`; PR-3 §4.0 d×f, branch (ii))

This PR's own effect on branch (ii): its clock puts a timer that started inside step 9.7 — in the callback, or in a
microtask the callback queued — before the re-run. With strictly different milliseconds no tie arises against the
re-run, so the cell is deterministic on this PR's tree, under the `id` tie-break.

```js
globalThis.seen = [];
globalThis.r = setInterval(function () {
  seen.push('R');
  if (seen.length === 1) {
    globalThis.u = setTimeout(() => { seen.push('U'); }, 5);
    queueMicrotask(() => { globalThis.w = setTimeout(() => { seen.push('W'); }, 5); });
  }
}, 10);
```

Before the first drain, spin until `Instant::now() > timer_deadline(r) + 5 ms` (an `Instant` ordering, umbrella §5.1;
at most 15 ms), so U's start `t_U` is more than 5 ms after R's old deadline `d_old`. Drain at `timer_deadline(r)`: R
fires and creates U, and its microtask creates W at `t_W ≥ t_U`; neither is due in that drain (both deadlines are
after `d_old + 10 ms`). Drain at the latest of `timer_deadline(u)`, `timer_deadline(w)` and `timer_deadline(r)`, all
read after the first drain. Assert `seen.join(',') === 'R,U,W,R'`. Under the fix `t_U ≤ t_W ≤ rearm_start` (the read
follows the microtask drain), so `deadline_U ≤ deadline_W = t_W + 5 ms < rearm_start + 10 ms = deadline_R`, strictly
(5 < 10): U and W pop before R, U before W (an equal deadline goes to U, created first: the older `id`, and the older
`seq` under PR-3), and the drain ends at R's new re-arm (PR-1's stop). U and W each meet step 4.2's condition against
R (started before R's re-run, 5 ≤ 10), and all recorded values equal the spec's.

**Red at PR-2's base**: the base (PR-1) gives `deadline_R = d_old + 10 ms < t_U + 5 ms = deadline_U` (strict, by the
spin), so R pops first and `seen` begins `R,R`.

W is the instance the corrected premise is about. It is not counted as M18's kill: under M18 (the read before the
microtask drain) W pops before R only while the microtask ran within 5 ms of the read, which depends on elapsed time;
§4.1 kills M18 on recorded deadlines.

The equal-milliseconds case (U or W against R, all 10 ms) is not asserted here: on this PR's tree it is the order
above except on an equal deadline, which `id` gives to R, and whether the deadlines are equal depends on two `Instant`
readings (umbrella §2 (e)). That case is PR-3's (PR-3 §5.1 and §5.2, on forced ties).

### §4.3b Red cell — an entry due when the drain starts is not held behind a lagging interval's re-arm (`an_entry_due_at_the_drains_start_is_not_held_behind_an_interval_re_arm`, NEW, `tests_timer.rs`; umbrella §2 c×d; PR-1 §1.3 "Bound")

This PR's clock is what bounds the lateness PR-1's stop can cause, and that bound is the stated reason for landing
shape (S) (umbrella §5 "Landing shape"). This cell pins it on the tree that lands (slice review A5 IMP; it closes the
A3 MIN of the PR-1 slice record that PR-2 pinned no "an entry due at drain start is never held"). The regime it
stands for is the worker / service-worker loop's (PR-1 §1.3 "Bound", first bullet): the drain runs at a real reading
of the clock, and the interval's recorded deadline lags that reading by more than its repeat (drain period > repeat).
No other cell drains in that regime: the §4.4 cells drain at a synthetic `now` ahead of real time, and §4.3 kills an
M2-shaped change only incidentally.

```js
globalThis.seen = [];
globalThis.a = setInterval(function () { seen.push('A'); }, 10);   // 10 ms repeat, above the 4 ms floor
globalThis.b = setTimeout(function () { seen.push('B'); }, 15);    // delay unused: its deadline is forced
```

Read `early = Instant::now()` before the script and force A to `early` and B to `early + 15 ms` (umbrella §5.1
"Forcing deadlines": a reading taken before the script, and that reading plus a duration; id, callback, `repeat` and
args stay the real ones). Then spin, binding the reading that ends the spin as the drain's `now`:
`let now = loop { let t = Instant::now(); if t > early + 15 ms { break t; } };` (an `Instant` ordering, umbrella
§5.1; at most about 15 ms), and call `drain_timers(now)` as the next statement. Assert:

1. exactly two results;
2. `seen.join(',') === 'A,B'`;
3. `timer_deadline(b)` is `None` and `timer_deadline(a)` is `Some` (B fired as a one-shot; A is re-armed).

**Under the fix.** A (at `early`) pops first and fires. Its re-arm is at `rearm_start + 10 ms`, and `rearm_start`,
read inside A's checkpoint after `now` was read, is ≥ `now` by monotonicity, so the re-arm is ≥ `now + 10 ms` >
`early + 25 ms` > `early + 15 ms`: B pops strictly before the drain's first re-arm and is due (`early + 15 ms < now`),
so B fires; the next head is A's re-arm, and the drain ends at it (by the stop; it is not due either). Two results,
`A,B`.

**Red at PR-2's base** on (1): PR-1's re-arm is at `entry.deadline + repeat = early + 10 ms`, strictly before B's
`early + 15 ms`, so A's re-arm is the head after A's fire; it is the drain's first re-arm, and the stop ends the drain
at it although B was due when the drain started (one result, `seen` is `A`). That is PR-1 §1.3 "Bound"'s held entry,
in one drain.

**Why deterministic.** Every fact the cell uses is an ordering of recorded values and readings: the forced deadlines
differ by a fixed 15 ms; the spin guarantees `now > early + 15 ms`; the fix's re-arm is bounded below by
monotonicity (`rearm_start ≥ now`) and the base's re-arm is a forced value plus `repeat`. No assertion reads elapsed
time, and no two deadlines the cell orders can coincide (umbrella §2 (e)): B is 5 ms after the base's re-arm and at
least 10 ms before the fix's. Forcing is needed because two `schedule_timer` readings cannot put A's base re-arm
before B: with real deadlines `t_A + 10 ms` and `t_B + 15 ms`, the base re-arm `t_A + 20 ms` is before B only if more
than 5 ms passed between the two calls. It runs in every configuration the timer tests run in (no host binding) and
does not depend on the tie-break.

### §4.4 Cells whose expectation the new time could change

- PR-1 §4.2's three cells read each deadline from the queue after the previous drain, so their counts do not depend
  on the re-arm time; they run unchanged.
- PR-1 §4.3's GC and cancellation cells force A and B to one deadline `early`. On this PR's clock A's re-arm is at
  `rearm_start + 10 ms` with `rearm_start ≥ early`, strictly after B's deadline, so B fires in the same drain as on
  PR-1's clock. The GC cell's second drain keeps its prefix assertion: A's re-arm reading is not after B's, so
  `deadline(A) ≤ deadline(B)`, and a tie pops A, the older `id` (PR-3 §4.0 e×f).
- PR-1 §4.6's two-interval cell (A 20 ms, B 10 ms, both forced to `early`): A's re-arm is at
  `rearm_start + 20 ms`, strictly after B's forced deadline, so B fires in the same drain; each interval fires once
  and the drain ends at whichever re-arm pops first (by the stop if it is due at `early + 35 ms`, by its deadline
  if not). Its assertions (two results, `A,B`) hold unchanged. PR-1's mutants M9 and M13 are derived on PR-1's tree
  and are not re-run here.
- PR-1 §4.7's mirror cell (A 10 ms, B 20 ms, both forced to `early`): A's re-arm is at `rearm_start_A + 10 ms`,
  strictly after B's forced deadline, so B fires; B's re-arm is at `rearm_start_B + 20 ms` with
  `rearm_start_B ≥ rearm_start_A`, strictly after A's, so A's re-arm is `first_rearm` and the drain ends at it (by
  the stop if it is due at `early + 35 ms`, by its deadline if not). Its assertions (two results, `A,B`, both in the
  queue) hold unchanged; M15 is derived on PR-1's tree and is not re-run here.
- PR-1 §4.8's self-clearing cell: nothing is re-armed, so the new time is not read; its assertions hold unchanged.
- PR-1 §4.4's stop cell (R and X forced to `early`; X's callback creates T): R's re-arm is at `rearm_start + 10 ms`,
  strictly after X's forced deadline, so X fires next; T starts in X's callback, after R's read, so R's re-arm is not
  after T's deadline, and a tie goes to R's older `id`. The drain ends at R's re-arm (by the stop if it is due at
  `far`, by its deadline if not). Its assertions (two results, `R,X`, then `R,X,R`) hold unchanged.
- Only the #681 cell's second drain hard-codes a re-armed deadline (§4.2):
  `git grep -n 'Duration::from_millis' -- crates/script/elidex-js/src/vm/tests/tests_timer_checkpoint_gc.rs` at
  `01426656` → `:72` only.

No cell of this PR asserts an order that depends on whether two deadlines are equal (the `id` tie-break), which
umbrella §2 (e) forbids asserting. The equal-deadline cells are PR-3's (PR-3 §5.1–§5.4).

## §5. Mutation checks (umbrella §5.1 rule)

| # | Mutant | Expected kill (first failing assertion) |
|---|---|---|
| M2 | deadline `entry.deadline + repeat` (PR-2's base) | §4.1 (2); §4.1b (2); §4.3 (`seen` begins `R,R`); §4.3b (1) (one result: the drain ends at A's re-arm at `early + 10 ms`, before B) |
| M3 | deadline `now + repeat` (the drain argument) | §4.1 (2) (`now = d_old`, about 1 h after `after`); §4.1b (2); §4.3 (`now = d_old` there too: begins `R,R`) |
| M4 | `Instant::now()` read before `fire_current_timer` | §4.1 (1) |
| M18 | `Instant::now()` read at `fire_current_timer`'s return, before `drain_timer_fire_checkpoint` — the read point up to Rev 2.5 (umbrella D-1 (A)) | §4.1 (1) |
| M5 | `Instant::now()` read after the whole checkpoint, at the decision (umbrella D-1 (A′)): in the function, after `drain_tasks` / `flush_ce_reactions` | §4.1b (2) |
| M8 | #681's mutant (take the entry from `current_timer` before the checkpoint) | §4.2 cell |

**Derivations.** `t_x` is the reading `schedule_timer` took for timer `x`; `d = rearm_start + R` under each mutant's
own `rearm_start`.

- **M4, M18** — §4.1: the mutant's read precedes the microtask, whose padding runs before its `setTimeout` call, so
  `rearm_start < t_mt` strictly once the padding spans a clock tick; then `d + D = rearm_start + R + D < t_mt + D + R
  = m + R`, and (1) fails. (2) holds under both. §4.1b does not see them (its task is later still).
- **M5** — §4.1b: the mutant's read follows the `message` task, whose padding runs after its `setTimeout` call, so
  `rearm_start > t_tk` strictly; then `d + D > k + R`, and (2) fails. §4.1 does not see it: with no task queued, the
  read after an empty `drain_tasks` is still not before `t_mt` and not after `after`.
- **M2, M3** — as the red-at-base argument of each cell. §4.3b is M2's kill in the regime PR-1 §1.3 "Bound" is about
  (the drain's `now` a real reading, the interval lagging it by more than its repeat). M3 survives §4.3b by design:
  its re-arm `now + 10 ms` is also after B, so B fires; §4.3b pins the bound, which M3 also keeps, not the read
  point. M4, M18 and M5 survive it too (each mutant's reading is taken during the drain, so ≥ `now`); their kills
  are §4.1 / §4.1b.

M10–M12 and M19–M23 are PR-3's (PR-3 §6). §4.3 is not counted against M4, M18 or M5: under M4 and M18 its order
depends on how long the callback and the microtask ran, and M5 leaves it green.

M4, M18 and M5 are killed only by a strict `Instant` difference across the padding; the fix passes either way, because
the brackets are non-strict. A survivor falls under the umbrella §5.1 survivor rule; for these three the cell's fix is
to enlarge the padding on that mutant's side, and a survivor is never accepted as a property of the clock.

## §6. Other suites

`cargo test -p elidex-js --all-features` (no other test schedules an interval; PR-1 §6). Before push:
`cargo fmt --all`, `mise run ci`, `/pre-push`.

## §7. 1000-line verdicts (before = PR-1 §7's estimates; after = estimate)

| File | Before (after PR-1) | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | ~530 (496 at `01426656`) | ~545 | under 1000 |
| `vm/tests/tests_timer.rs` | ~600 (287 at `01426656`) | ~745 | under 1000 |
| `vm/tests/tests_timer_checkpoint_gc.rs` | ~135 (78 at `01426656`) | ~137 | under 1000 |

The chain is one estimate, stated once per PR and carried forward (R1 A5 MIN: Rev 2.5 had `tests_timer.rs` at ~465
here against ~535 in PR-1 §7): PR-1 §7 gives ~600 after PR-1; this PR adds §4.1, §4.1b, §4.3 and §4.3b (about 145
lines, the bound setup included; Rev 3.2's §4.3b adds about 25 to Rev 3.1's ~720); PR-3 §8 starts from ~745 and puts
its cells in a file of their own. The implementation
re-measures at its base.

## §8. Acceptance

- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 0 hits (umbrella §8; 1 hit at PR-2's base).
- `git grep -n -w rearm_start -- crates/script/elidex-js/src` lists the binding at the user-callback call of
  `drain_timer_fire_checkpoint` and the re-arm push (and the comments that name it).
- The read is inside the checkpoint, between its two parts. With `F` =
  `crates/script/elidex-js/src/vm/natives_timer.rs`: `git show <head>:F | sed -n '/fn drain_timer_fire_checkpoint/,/^
  }$/p' | /usr/bin/grep -v -E '^[[:space:]]*//' | /usr/bin/grep -o -E
  'drain_microtasks|Instant::now|drain_tasks|flush_ce_reactions'` prints the four names in that order. Control at
  `01426656`: the same pipeline prints `drain_microtasks`, `drain_tasks`, `flush_ce_reactions` and no `Instant::now`.
- `Ord for TimerEntry` (`:38-45`) and `PartialEq` are unchanged by this PR (the tie-break is PR-3's), and the re-arm
  comment names the open step-4.2 defect with PR-3 as its receiver (§2).
- No overflow in `rearm_start + repeat` (§1 item 2): `git grep -n 'repeat:' <head> -- crates/script/elidex-js/src
  ':!crates/script/elidex-js/src/vm/tests'` lists the same five lines as at `01426656` (the field, `schedule_timer`'s
  parameter, `repeat: interval_repeat`, the re-arm's `repeat: Some(repeat)`, `abort_statics.rs`'s `repeat: None`) —
  no new writer of `repeat` — and `interval_repeat` is still `delay.max(…MIN_INTERVAL_REPEAT_MS…)` of a
  `clamp_delay_to_duration` result.
- One ground for the in-drain continuation (§1 item 3): on `<head>`, command (a) there prints nothing and command (b)
  prints the three exempt lines (`unlike boa's`, `boa→VM cutover`, `boa-vm-cutover-s1-plan`); at `01426656` (a)
  prints its eight lines and (b) the same three (the control).
- The Bound cell (§4.3b) is green on this PR's head, and red on (1) at PR-2's base (PR-1's tree); M2 fails it on (1).
  It pins PR-1 §1.3 "Bound", second bullet, the stated reason for landing shape (S).
- §4 cells green; the red records (§4.1, §4.1b, §4.3, §4.3b) and the §5 table in the PR body.
- At the stacked landing (PR-1 + this PR, umbrella §5), umbrella §6's items that concern this PR — four of its own
  and one shared with PR-1: (1) this slot's own row — the slot stays open after the stacked landing (PR-3 closes it);
  (2) PR-1b — this PR adds no item PR-1b gates, so there is no PR-1b / L3 action for it; (3)
  `#11-ce-reactions-method-scope-drain` — the PM appends the consequence of this PR's read point, with its site and
  the constraint that any reaction drain standing for step 9.7 precedes the `rearm_start` read (to whichever slot ID
  survives its 12-01 re-eval); (4) `#11-unhandledrejection-dispatch-target`, the timing facet — already appended to
  the ledger row (2026-11-29, PM 1305), so at the landing the PM only checks the row carries it; (5, shared)
  `#11-vm-timer-id-wrap-collision` — its trigger fires at this landing; record that PR-1 and PR-2 allocate no id and
  re-point the trigger to PR-3's landing.
