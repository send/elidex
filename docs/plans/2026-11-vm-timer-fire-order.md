# Timer fire order — PR-3 (per-PR plan, cadence umbrella §5)

**Status**: Rev 2.3 (Rev 1: cut out of PR-1 / PR-2 by PM 1212; Rev 2: holds the fire-order invariant (f) itself and
adds only the ordering, PM 1222; Rev 2.1: re-derived on PR-1's drain-local first re-arm and its `TimerKey`, which
replace the generation stamp, PM 1277; the id-wrap slot, PM 1279; Rev 2.2: the D-2 focused re-check at `c7e53641`
folded, accepted by the PM (unnumbered reply 11-29, main-0a) — the step-4.2 / step-4.3 split in §4.0 c×f and (i),
PR-1's new cells in §5.4, the id-wrap qualifier this PR drops (§1, §2), and PM 1286's items PR-1b gates (§1, §4.1,
§9; PM 1284 (1) WITHDRAWN by PM 1286); Rev 2.3: clerical fold of the delta re-check (`535e0d17`) and PM 1288 — the
drop of `TimerEntry::seq` from the items PR-1b gates (§1, §4.1); Rev 2.4: landing shape (S), user decision via
PM 1291 — §4.0 c×f names the stacked landing of PR-1 and PR-2; umbrella §0.3), for `/elidex-plan-review` R1 (a
full review). Not ratified. Lane:
VM P4. Slot: `#11-vm-timer-interval-cadence-restart` (owner VM P4); this PR closes it (umbrella §6). It lands after
PR-1 (`docs/plans/2026-11-vm-timer-rearm-termination.md`) and PR-2 (`docs/plans/2026-11-vm-timer-rearm-clock.md`);
the order PR-1 → PR-2 → PR-3 was ruled by PM 1214 (umbrella §5).

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 3.5). It holds the defect (§0), the
program's other invariants (a)–(e) and their pairs (§2), the order (§5), the shared helper, the forcing technique and
the determinism rule (§5.1), the landing obligations (§6) and the dates (§7). This memo does not restate those.

**This memo holds the fire-order invariant (f)** (PM 1222 Q1; the literal reading of PM 1212 item 1): its statement,
step 4.2's condition, the three branches, (f)'s pairs with the other invariants (§4.0) and the step-4.2 rows of the
coverage map (§3). The umbrella, PR-1 and PR-2 point here. So this plan's R1 reviews (f) as a whole.

**Invariants touched**: (f); (b) cancellation (a cancelled re-arm's unused `seq`), (d) clock (the re-arm `seq` is
taken at PR-2's `rearm_start` read), (e) test expectations; pairs b×f, d×f (closes branch (ii)'s equal-deadline case
on top of PR-2's clock), e×f. Not (c): the drain's stop is PR-1's and this PR changes no line of it (§4.2); c×f is
stated in §4.0 because it is a pair of (f). a×f does not intersect.

**What this PR adds**: only the ordering — the start-order `seq` with its placement (PM 1199, PM 1206), and the
heap's key and `Ord` by it. It closes the equal-deadline cases of branches (ii) and (iii). Branch (i) is closed by PR-1's stop (PM 1222).

**Base**: written at `01426656`; the PR's base is `origin/main` after PR-1 and PR-2 landed. Lines below are at
`01426656` and paths are under `crates/script/elidex-js/src/` unless absolute. PR-1's and PR-2's sites are named by
what they are: the heap's key `TimerKey` (NEW) with `TimerEntry::key` (NEW) (PR-1's; `Ord for TimerEntry` delegates to it), the
drain's `first_rearm` local and its stop (PR-1's), the re-arm push, the
`rearm_start` read (PR-2's, between `fire_current_timer` and `drain_timer_fire_checkpoint`), the re-arm decision
comment. The implementation re-reads every anchor at its own base.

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

New in Rev 2: the two-interval tie cell (§5.3).

## §1. Scope

**In** (in `vm/natives_timer.rs` unless named):

1. **Start order**: `TimerEntry::seq` (NEW), `VmInner::next_timer_seq` (NEW), its assignment at every `TimerEntry`
   construction, and the heap's key by `seq`: `TimerKey`'s second field and its `Ord` (§4.1). The two items PR-1b gates that this PR adds
   (`VmInner::next_timer_seq` and its init; the field `seq` goes with `TimerEntry`'s own gate, PM 1288) and their
   gate rule are in §4.1.
2. **Doc / comment rewrites** (cite strings in §2): the tie-break comment above the comparison (`:35-37` at
   `01426656`, moved onto `TimerKey`'s `Ord` by PR-1: "`id` is the tiebreaker for FIFO behaviour"); the fire-order sentence of the re-arm decision comment, where PR-1 and PR-2 name
   (f)'s open parts as defects with this PR as receiver (it becomes the statement of the order, and names what is
   left, the nesting residue, with its receiver); and the id-wrap qualifier PR-1 puts on "ends at the first re-arm it
   made" in `drain_timers`' doc and the stop's comment (PR-1 §1 item 3, §2): with the key `(deadline, seq)` the keys
   of live entries are distinct without any assumption on ids (§4.1 "The key"), so the clause and its pointer to
   `#11-vm-timer-id-wrap-collision` go from those two comments (the slot itself stays, for cancellation).
3. **Cells**: the tie cell, the placement cell, the two-interval tie cell (§5).

**Out** (here): termination, the drain's stop and their cells (PR-1); the re-arm clock and its cells (PR-2); the
residue of step 4.2 that comes from recorded values (nesting defects (a) / (b), `#11-vm-timer-nesting-level-clamp`;
§4.0 (iii)); everything the umbrella's §1 lists as Out.

## §2. Cite strings per new or rewritten site

| Site | Cite it carries |
|---|---|
| the tie-break comment above `TimerKey`'s `Ord` (`:35-37` at `01426656`) | "HTML §8.7 run steps after a timeout, step 4.2": an invocation waits for same-orderingIdentifier invocations that started before it with milliseconds ≤ its own (the spec's milliseconds; the comment states the condition and its relation to the recorded deadlines as §4.0 does, not a variant of it) — hence ties break by `seq` (start order), not `id` (a re-armed interval keeps its old id). `AbortSignal.timeout` passes its own orderingIdentifier ("AbortSignal-timeout", DOM `timeout(milliseconds)` method steps, step 3), so the spec leaves its order against `setTimeout` / `setInterval` entries free; one tie-break for every entry is conforming |
| `TimerEntry::seq` doc (NEW) | the start order of the run-steps-after-a-timeout invocation the entry stands for: taken where the invocation starts — at construction for `schedule_timer` / `AbortSignal.timeout`, at the `rearm_start` read for a re-arm ("HTML §8.7 timer initialization steps, step 9.11", which precedes "HTML §8.1.7.3 processing model, step 2.8"); no claim that anything pops the heap (the field compiles in `default`, where nothing drains) |
| `VmInner::next_timer_seq` doc (NEW) | no spec cite: the next `TimerEntry::seq`, never reused; true in every configuration it compiles in (the PR-1 §2 rule for a timer field's doc) |
| `drain_timers`' doc and the stop's comment (as PR-1 left them) | drop the id-wrap qualifier on "ends at the first re-arm it made" (no new spec cite; VM-defined, as PR-1 wrote it): the `seq` key is unique among live entries (§4.1) |
| the re-arm decision comment (as PR-2 left it) | drops PR-1's / PR-2's sentence naming (f)'s open parts as defects with this PR as receiver; keeps their cites (9.9–9.12; the held re-arm within its step-4.1 wait); states that a re-arm is ordered from its `seq` and deadline on; names what is left as a **defect against the spec** ("run steps after a timeout, step 4.2": recorded values that do not preserve the spec's ≤) with its receiver `#11-vm-timer-nesting-level-clamp` |

Step numbers read with `webref body html timer-initialisation-steps`, `webref body html run-steps-after-a-timeout`,
`webref body html event-loop-processing-model` and `webref body dom dom-abortsignal-timeout`.

## §3. Spec coverage map

Generated with `.claude/tools/webref coverage-map html 8.7 html 8.1.7.3` (both verified). Labels and anchors as in the
umbrella's §3. The step-4.2 rows are this memo's (the umbrella's §3 points here); they are split by branch.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, step 13 | first schedule: run steps after a timeout starts | `schedule_timer`'s construction (`:159`) takes a `seq` beside the id | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → the re-run starts | the re-run's `seq` is taken at the `rearm_start` read (PR-2's), before the checkpoint, and carried to the re-arm push | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | (ii) the other timer started before R's re-run | the heap's `Ord` (`:38-45` at `01426656`; `TimerKey`'s since PR-1) by deadline, then `seq`: on PR-2's clock `deadline_U ≤ deadline_R`, and a tie pops U (§4.0 d×f; §5.1, M10, M11). Before this PR: a defect at base and under PR-1; under PR-2 open on the equal deadline | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | (iii) the other timer started after R's re-run | `Ord` by `seq`, R's taken at the read: a tie pops R (§4.1 "Placement"; §5.2, M12; against another interval's re-arm, §5.3). Before this PR: held at base and under PR-1; under PR-2 open on an equal deadline against an older-`id` re-arm. Residue (recorded values that do not preserve the spec's ≤): nesting defects (a) / (b), out | ✓ (the residue is out, umbrella §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | (i) as (iii), and due in the drain that re-ran R | closed by PR-1's stop (PR-1 §1.3; PR-1 §4.4, M6): the drain ends at R's re-arm when it is the head. This PR changes no line of the stop or of the `first_rearm` update: both compare `TimerKey`s through its `Ord`, so from this PR on the tie that picks the head, and the first re-arm, is decided by `seq` (§4.2) | ✓ | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | a different orderingIdentifier ("AbortSignal-timeout") | no constraint in the spec; `AbortSignal.timeout`'s construction (`vm/host/abort_statics.rs:81`) takes a `seq` like every entry | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | `drain_timer_fire_checkpoint` (unchanged); a timer it creates takes its `seq` after the re-run's | ✓ | yes |

**Breadth**: K=1 spec, M=7 rows. **Split decision**: single PR (a slice under the umbrella).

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

**The condition, stated once for the program** (the other sites point here): X *meets the condition against* Y when
X started before Y and the spec's `X.ms ≤ Y.ms`; step 4.2 then orders X first. The milliseconds compared are the
spec's, each invocation's `timeout` after timer initialization steps 5–6
(`webref body html timer-initialisation-steps`). The VM's recorded values differ from them by the kind of
invocation, not by the API. A **re-arm** (an interval's re-run, step 9.11) records `repeat`, which is
`max(timeout, 4 ms)`: the unconditional floor (nesting defect (b), umbrella §1.1) applies to `repeat` only
(`:144-152`). A **first schedule** (`setTimeout`, or `setInterval`'s first run: `schedule_timer`'s `delay`, `:161`)
records the unclamped `timeout` (defect (a): step 6's clamp is missing), so its recorded value is ≤ its spec value.
Hence, for a re-arm R and any invocation X, the spec's `X.ms ≤ R.ms` implies recorded `X ≤ R`: X's `timeout` ≤
spec X ≤ spec R ≤ `max(R's timeout, 4 ms)`, which is what R records; a recorded value is monotone in its `timeout`
(`clamp_delay_to_duration`, `:93-100`); and the floor raises a re-arm X only to the 4 ms that R records at least.
This is the direction branch (ii)'s closure uses. The converse fails (`setInterval(f, 2)` against
`setTimeout(g, 3)`: recorded 4 > 3, spec 2 < 3). Where the spec's milliseconds do not meet the condition, step 4.2
orders nothing and either order conforms.

**The order the VM fires in**: the heap pops by deadline, then by the tie-break (`Ord`, `:38-45`) — ascending `id`
at base, under PR-1 and under PR-2; the start-order `TimerEntry::seq` (NEW) under this PR. From PR-1 on, a drain
ends at the first re-arm it made, when that is the head (PR-1 §1.1), so a drain is a prefix of that one order and
nothing is held outside it.

**Three branches** reach step 4.2. Each is defined by when the other timer started relative to R's re-run, R being
an interval (the re-run starts at step 9.11: after the handler, before the post-task checkpoint, umbrella §0.1 P2);
the instance named with each is its reachable example, not its definition.

- **(ii) started before R's re-run** — a timer U that meets the condition against R: step 4.2 orders U first.
  Instance: U created inside R's callback. A defect at base and under PR-1, which ordinary page code reaches (d×f).
  Under PR-2 the re-arm clock gives `deadline_U ≤ deadline_R`; what stays open is the equal deadline (equal
  recorded values and equal readings), where `id` puts R first whenever U was created after R was. Closed by
  this PR's `seq`.
- **(iii) started after R's re-run** — a timer V against which R meets the condition: step 4.2 orders R first.
  Instance: V created in R's post-task checkpoint (HTML §8.1.7.3 step 2.8). Held at base and under PR-1 wherever
  the recorded values preserve the condition (R's deadline is anchored on its old one, which in the shell precedes
  V's start; an equal deadline goes to R's older `id`, or, against another interval's re-arm, to the one that
  popped first, whose re-run also started first). **Under PR-2 one equal-deadline case opens**: V = the re-arm of
  another interval S whose `id` is older than R's, re-run after R's with an equal reading and an equal recorded
  repeat; `id` pops S first although R's re-run started first (cell: §5.3). Under this PR it holds by construction
  because the re-arm's `seq` is taken at the `rearm_start` read (PM 1206), where the re-run starts, before the
  checkpoint; taken at the push it would put a checkpoint-created V first on a tie (guard: §5.2 and M12).
  **Residue**: where the recorded values do not preserve the condition (recorded R > recorded V while the spec's
  `R.ms ≤ V.ms`), V's deadline can precede R's and V fires first, at base as under every PR. It has two sources
  and one receiver, the nesting slot (umbrella §1.1): defect (b) on R's side (`setInterval(f, 2)`, then
  `setTimeout(g, 3)` in the checkpoint: recorded 4 > 3), or defect (a) on V's side (R = `setInterval(f, 4)`; V a
  `setTimeout(g, 0)` first scheduled at nesting level > 5, whose spec value is 4 and recorded value 0).
- **(i) (iii)'s due-in-the-same-drain subcase** (c×f) — T started after R's re-run, in the drain that re-ran R, and
  is due in that drain. R cannot fire in the drain that re-ran it (termination, umbrella §2 (c)); where R meets the
  condition against T, T must then not fire in it either. Per tree:
  - **base**: absent. Nothing waits: a due re-arm is back in the heap and fires in the same drain, in heap order
    (the catch-up PR-1 removes).
  - **PR-1**: closed by construction. R's re-arm is in the heap and the drain does not fire a re-arm it made;
    where `Ord` puts it before T the drain ends at it and T waits with it — by T's own step 4.2 until R's re-run
    completes, where R meets the condition against T; only T's wait past that completion is its step 4.3 (PR-1 §1.3). `Ord` puts R first wherever
    the recorded deadlines do, and a tie goes to R's older `id`: T, a first schedule made after R's re-run, has the
    newer one (until `next_timer_id` wraps, `:157`: the id-wrap defect, `#11-vm-timer-id-wrap-collision`, umbrella
    §1 Out). If T is itself a re-arm made by the drain, it does not fire in it either; the order of the two in the
    next drain is (iii).
  - **PR-2**: the same, on the re-arm clock (`deadline_R = rearm_start + repeat ≤` T's start plus T's recorded
    value wherever recorded R ≤ recorded T).
  - **this PR**: the same; the tie that picks the head is decided by `seq`, R's taken at the read, so it no longer
    rests on the order in which ids were allocated (§4.2).
  - What fires T before R on every tree is the residue: R = `setInterval(f, 0)` records 4 ms, T = `setTimeout(g, 0)`
    records 0 ms and is due on a reading tie (its `Instant` reading equals the drain's `now`; every reading taken
    during a drain is ≥ `now`), while R by its recorded value is not due. That is defect (b), the nesting slot's,
    not a wait this program introduces. (PR-1 Rev 2.0's pending list did introduce one — a due R held outside the heap
    while T fired; PM 1222 replaced the list.)

**(f)'s pairs with the other invariants** (owner PR in brackets; the pairs among (a)–(e) are umbrella §2):

| Pair | Intersection |
|---|---|
| c × f | [PR-1] branch (i): the drain's stop is a cut in the one order, so termination holds nothing outside it. (c) and (f) are kept by the same test (the head against the drain's first re-arm). The re-arm's own hold is VM-defined (termination) and lies within its new invocation's step-4.1 wait. The due entries behind it divide (PR-1 §1.3 "Which wait is which"): one that started before R's re-run, or after it with no step-4.2 relation to it, waits by its own step 4.3 (lateness); one that started after R's re-run and against which R meets the condition waits by its own step 4.2 until R's re-run completes — that is branch (i)'s order, which the stop gives — and only its wait past that completion is its own step 4.3. **When the nesting slot lifts the floor** (re-check #2 A5 MIN-3 / MIN-4; re-check #3 A3 MIN-4, A5 MIN-1): a 0 ms re-arm can then be due in the drain that made it, in the shell, on a reading tie, and the stop is what holds its order — R's deadline is its start reading, a later-started T's is a later or equal one, and a tie goes to R. The stop is on main from the stacked landing of PR-1 and PR-2 (umbrella §5; PR-1 never reaches main alone), the landing that narrows the nesting slot (umbrella §6), so lifting the floor needs no order against this PR. The nesting slot's obligations: re-run PR-1 §4.4's cell with M1 and M6 — a regression check only, since its 10 ms delays never meet the floor — and add the 0 ms variant PR-1 §4.4 specifies, with both outcomes (green; `'R,T'` under M6). The equal-deadline cases of (ii) and (iii) are open until this PR with the floor or without it |
| d × f | [PR-2's clock, this PR's tie-break] branch (ii) (condition: above): U = a timer created inside interval R's callback at `t_U`, meeting the condition against R, so step 4.2 orders U first. At base and under PR-1, R's deadline is `entry.deadline + repeat`, so R fires first whenever that is below U's deadline `t_U` + U's recorded delay (for equal recorded values: whenever the callback runs after R's own deadline, which ordinary page code reaches), and on an equal deadline too (R's older `id` wins). Under PR-2: `t_U ≤ rearm_start` (monotonic `Instant`, the read is after the callback) ∧ recorded U ≤ recorded R (implied by the condition) ⇒ `deadline_U ≤ rearm_start + repeat = deadline_R`, strictly where recorded U < recorded R (PR-2 §4.3 pins that); on an equal deadline `id` still decides, open until this PR. Under this PR, on a tie `seq_U < seq_R` (U's `seq` is taken at its `schedule_timer`, inside the callback; R's at its re-arm, taken at the `rearm_start` read, after the callback returned), so U pops first |
| e × f | [PR-1 / PR-2 / this PR] PR-1's forced cells (PR-1 §4.3) rely on A popping before B at an equal forced deadline: A is created before B, so the tie-break puts A first under `id` (PR-1, PR-2) and under `seq` (this PR); B's deadline is strictly before A's re-arm, so no tie decides whether B fires. PR-1's stop cell (PR-1 §4.4) relies on R's re-arm popping before T: strictly on PR-1's clock, and on a tie under PR-2's by `id` and under this PR by `seq`, both of which put R first. PR-2's in-callback cell uses strictly different milliseconds, so no tie arises (PR-2 §4.3). No cell of PR-1 or PR-2 asserts an order that depends on whether two deadlines are equal under `id` (umbrella §2 (e)). This PR's cells force equal deadlines to pin the `seq` order (§5.1, branch (ii); §5.3, branch (iii) against another interval's re-arm) and the re-arm `seq`'s placement (§5.2, branch (iii)) |
| b × f | [PR-1 / this PR] benign, stated so the pair is enumerated: a lazily cancelled entry is skipped at its own pop without reordering the others (PR-1, as at base). A lazily cancelled re-arm that is the drain's first re-arm and the head ends the drain like a live one (PR-1 §1.1): in the spec a cleared timer's run-steps-after-a-timeout invocation still completes (`clearInterval` removes the id; the task then aborts at step 9.2), so it still orders those behind it; here it costs the held entries one drain. Under this PR a cancel between the `rearm_start` read and the decision drops the entry and leaves the `seq` taken at the read unused, and a gap in `seq` reorders nothing (`Ord` compares the `seq`s of live entries only relatively, and no live entry's `seq` changes) |

a × f does not intersect: the `current_timer` slot carries an entry without changing `(deadline, id)` or, under this
PR, `(deadline, seq)`, and the re-arm `seq` is a local beside `rearm_start` while the entry stays in
`current_timer`.

### §4.1 The start-order `seq` (PM 1199 Q1's widening, moved here by PM 1212)

- **Field** `TimerEntry::seq: u64` (NEW), after `id` (`:24`), with no gate of its own, like `id` and `deadline`.
- **Counter** `VmInner::next_timer_seq: u64` (NEW) in `vm/mod.rs`, after `next_timer_id` (`:2632`), with no gate of
  its own, like it; initialised `0` in the `VmInner` literal in `vm/init.rs`, after `next_timer_id: 1` (`:836`).
- **Gating** (PM 1207's rule, applied to this PR's sites by PM 1212; the unit "items PR-1b gates", PM 1286): `seq` and `next_timer_seq` follow the
  timer surface — ungated today, like `next_timer_id`, and under PR-1b's surface gate whenever the heap is (umbrella
  §1.1). Not gated like `repeat`, which only the drain reads: `seq` is read by `Ord`, and `Ord` is
  compiled wherever the heap is (`VmInner::timer_queue`'s `BinaryHeap`, which `schedule_timer` pushes to), so a `seq`
  gated apart from the heap would need a second, `cfg`-split `Ord` that breaks ties by `id` where `seq` is compiled
  out — two tie-breaks for one heap (One issue one way). In `default` nothing pops today, so the order is
  unobservable there, and compiling `seq` with the heap keeps one `Ord`. The items PR-1b gates that this PR adds
  are two: `VmInner::next_timer_seq` (`crates/script/elidex-js/src/vm/mod.rs`) and its init in the `VmInner`
  literal (`crates/script/elidex-js/src/vm/init.rs`); each needs a `#[cfg]` of its own. `TimerEntry::seq` is not an
  item (PM 1288; the reason is umbrella §1.1's, resting on this paragraph's argument above that `seq` is never
  gated apart from `Ord` and the heap) (Rev 2.1 counted it among three "sites"). The
  program's list, PR-1's four included, is umbrella §1.1's (PM 1286). Whichever of PR-1b and this PR lands later takes
  the two under the PM 616 (3) / 617 gate: if PR-1b is on this PR's base, this PR puts them under PR-1b's surface
  gate itself (and `seq` sits inside the already gated struct; checked at landing, umbrella §6); otherwise the PM
  tells L3 of them at this PR's landing.
- **Width**: one increment per schedule and per re-arm; 2^64 is unreachable (at one per nanosecond, about 584 years),
  so the counter is a plain `+= 1` with no wrap handling (`next_timer_id`'s u32 `wrapping_add` is not copied: a
  wrapped `seq` would invert the order).
- **Assigned** (take the counter, then increment) at every `TimerEntry` construction. The complete list,
  `git grep -n 'TimerEntry {' -- crates` at `01426656` (control: it also hits the struct at `:23` and the trait
  impls `:38`, `:47`, `:52`, `:57`): `schedule_timer` (`:159`, beside the id at `:156-157`); the re-arm (`:448`:
  every re-arm takes a new `seq`, the entry's old one is not kept; the value is **taken at the `rearm_start` read**,
  the step-9.11 point where the re-run starts, and carried to the push — "Placement" below);
  `AbortSignal.timeout` (`vm/host/abort_statics.rs:81`, beside its id at `:75-76`). The last is in `vm/host/`, a
  marshalling-free construction of a core type (umbrella §1, for the Layering mandate).
- **The key** (PR-1's `TimerKey`, to which `Ord` and `PartialEq` for `TimerEntry` delegate; `:38-45`, `:52-56` at
  `01426656`): its second field becomes `seq` in place of `id`, `TimerEntry::key` fills it from `self.seq`, and its
  `Ord` compares deadline (reversed, as now), then `other.seq.cmp(&self.seq)`. Equality is then `deadline` and
  `seq`, so `Eq` agrees with `Ord`. `seq` is unique among live entries (each construction takes a fresh value,
  nothing else writes it, and the counter does not wrap), so from this PR on the keys of live entries are distinct
  without any assumption on ids: PR-1's "the head that ends a drain is that drain's own first re-arm" no longer
  holds only up to the id-wrap defect (PR-1 §1.1 "Distinct keys"; that defect itself, and what it does to
  cancellation, stays with `#11-vm-timer-id-wrap-collision`). `TimerEntry`'s own `Ord` / `PartialEq` impls, the
  `first_rearm` update and the stop are not edited: they go through the key.

**Placement of the re-arm `seq`** (driver decision 2026-11-28, accepted by PM 1206; inside PM 1199's "at every
re-arm"; §4.0 (iii)). R's re-arm `seq` is taken at the `rearm_start` read, together with the clock, and carried to
the re-arm push; the push does not take a second value. Reason (spec first): step 9.11 starts R's re-run inside the
task, before the post-task checkpoint (umbrella §0.1 P2), so a timer V created in that checkpoint starts after R.
Taking the `seq` at the push (after the checkpoint) would give `seq_V < seq_R`, and on a tie V would pop first
although step 4.2 orders R first — a defect against step 4.2. At the read, the clock and the start order are taken at
the one point where the spec's re-run starts (One issue one way), so both the in-callback case and the checkpoint
case hold by construction. The value lives in a local beside `rearm_start` (the entry is still in `current_timer`,
PM 981); if the decision drops the entry (cancelled), the taken value is unused (a gap in `seq` is harmless: only
order matters; §4.0 b×f). §5.1's cell and M11 pin the fresh value; §5.2's cell and M12 pin the placement.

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

## §5. Test plan

Files: `vm/tests/tests_timer.rs` (size at this PR's base, after PR-1 and PR-2; §8). The umbrella's §5.1 helper,
forcing technique and rule apply.

Commit order: (1) the three cells against this PR's base — §5.1 and §5.3 red, §5.2 recorded as observed; (2) the
fix; (3) the doc rewrite. Record each red assertion and §5.2's base run at commit (1) in the PR body.

Each cell has one assertion on `seen` after its last drain; a mutant's kill is that assertion, with the string the
mutant produces.

### §5.1 Red cell — equal deadlines pop in start order (`equal_timer_deadlines_pop_in_start_order`, NEW; §4.0 e×f, branch (ii))

```js
globalThis.seen = [];
globalThis.r = setInterval(function () {
  seen.push('R');
  if (seen.length === 1) globalThis.u = setTimeout(() => { seen.push('U'); }, 10);
}, 10);
```

Exact equality of two deadlines cannot be reached through the JS path (each is an `Instant::now()` reading plus a
delay), so the cell forces it on the heap and keeps everything else real. Drain at `timer_deadline(r)`: R fires and
creates U. Then force the tie (umbrella §5.1 "Forcing deadlines"): take the heap, assert it holds exactly the two
entries `u` and `r` (by id), let `tie` be the later of their deadlines, and push each back with `deadline: tie`, so
id, `seq` (when present), callback, `repeat` and args are the real ones. Drain at `tie`; assert
`seen.join(',') === 'R,U,R'`: U pops first, then R (re-armed by the first drain, an ordinary entry for this one), and
the drain ends at R's new re-arm. Deterministic: the deadlines are equal by construction, so only the tie-break decides. **Red at this PR's
base**: `id` breaks the tie, R's id is the older, and `seen` begins `R,R`. Under the fix U's `seq` (taken at its
`schedule_timer`, inside R's first callback) is below R's (taken at the `rearm_start` read, after the callback
returned; §4.1 "Placement"). The struct-update form compiles at the base (no `seq` field) and after the fix.

### §5.2 Placement cell (kills M12) — a timeout created in the post-task checkpoint pops after the re-run on a tie (`timeout_created_in_the_checkpoint_pops_after_the_re_run_on_a_tie`, NEW; §4.0 (iii), e×f)

Pins the re-arm `seq`'s placement (§4.1). Script: `setInterval(R, 10)` whose callback pushes `'R'` to `seen` and, on
its first fire only, queues a microtask that calls `setTimeout(V, 10)` (V pushes `'V'`); so V is created in the
post-task checkpoint, after R's re-run started (step 9.11 precedes HTML §8.1.7.3 step 2.8). Drain once at R's own
deadline; then force the tie on the heap exactly as §5.1 does and drain at `tie`. Assert
`seen.join(',') === 'R,R,V'` (step 4.2: R's re-run started first and R.ms ≤ V.ms). Deterministic under the fix: R
pops first (its `seq`, taken at the read, is the older); R's next re-arm is at a reading not before V's start, so its
deadline is ≥ `tie`, and a tie there goes to V's older `seq`, so V is the next head and fires. Both delays are 10 ms,
so the spec's milliseconds and the recorded values agree and the residue (§4.0 (iii)) is not in play.

Not a red cell: at this PR's base (`id`) R also pops first, so `seen` begins `R,R` there too; whether V follows in
the same drain at base depends on a reading tie between R's next re-arm and `tie` (under `id` such a tie goes to
R's re-arm and ends the drain). Its base run is recorded as observed. What it kills is M12.

### §5.3 Red cell — two intervals' re-arms pop in the order their re-runs started (`equal_re_arm_deadlines_pop_in_re_run_order`, NEW; §4.0 (iii), the case PR-2 opens; re-check #3 A3 MIN-3)

Intervals S then R (10 ms each), each pushing its letter to `seen`; S is created first, so its `id` is the older.
Read `early = Instant::now()` before the script. Force the first order (umbrella §5.1 "Forcing deadlines"): push R
back with `deadline: early` and S with `deadline: early + 1 ms`. Drain at `early + 1 ms`: R fires first and is
re-armed at `rearm_start + 10 ms`, strictly after S's forced deadline (`rearm_start ≥ early`), so S is the next head
and fires; the drain ends at a re-arm. R's re-run started before S's. Then force the tie between the two re-arms as
§5.1 does and drain at `tie`. Assert `seen.join(',') === 'R,S,R,S'`: R's re-arm pops first, then S's; R's next re-arm
is at or after `tie`, and a tie there goes to S's older `seq`. **Red at this PR's base**: `id` pops S first, and
`seen` begins `R,S,S`.

It kills M10 and M11, which §5.1 also kills, so it adds no mutant of its own. It is kept because it is the only cell
that is red at base for the equal-deadline case PR-2's clock opens (Supported-surface testing: the defect this PR
closes has a red-to-green record on each branch it closes).

### §5.4 Cells whose expectation `seq` could change

- PR-1 §4.2's three cells: one interval each; nothing to order.
- PR-1 §4.3's GC and cancellation cells (A then B, both forced to `early`): A is created first, so its `seq` is the
  older and it pops first; B's deadline is strictly before A's re-arm. The GC cell's second drain keeps its prefix
  assertion (A's re-arm `seq`, taken during A's fire, is below B's).
- PR-1 §4.6's two-interval cell (A 20 ms then B 10 ms, both forced to `early`): A is created first and pops
  first on the forced tie under `seq` as under `id`; its assertions (two results, `A,B`) do not depend on which
  re-arm pops first.
- PR-1 §4.7's mirror cell (A 10 ms then B 20 ms, both forced to `early`): A pops first on the forced tie (older
  `seq`); on PR-2's clock A's re-arm is strictly before B's (`rearm_start_B ≥ rearm_start_A` and 10 ms < 20 ms), so
  no tie decides which re-arm is `first_rearm`; two results, `A,B`, unchanged.
- PR-1 §4.8's self-clearing cell: nothing is re-armed and the forced deadlines differ; nothing to order.
- PR-1 §4.4's stop cell: R's re-arm deadline is ≤ T's, and a tie goes to R (its `seq` is taken at the read, before
  the checkpoint that creates T). Under M12 that tie would go to T, so M12 fails this cell on a reading tie only; it
  is not counted as M12's kill.
- PR-2 §4.1 (cadence): one interval and two timers three hours out; nothing is due together. PR-2 §4.2 (#681's cell):
  one interval. PR-2 §4.3 (the in-callback cell): the deadlines differ strictly, so no tie-break decides.

## §6. Mutation checks (umbrella §5.1 rule)

| # | Mutant | Expected kill (the cell's assertion; the string the mutant gives) |
|---|---|---|
| M10 | tie-break by `id` (`TimerEntry::key` fills the key's second field from the entry's `id` instead of its `seq`) | §5.1 (begins `R,R`); §5.3 (begins `R,S,S`) |
| M11 | the re-arm push keeps the entry's old `seq` instead of taking a new one | §5.1 (R's original `seq`, from its `schedule_timer`, is below U's: begins `R,R`); §5.3 (S's original `seq` is below R's: begins `R,S,S`) |
| M12 | R's re-arm `seq` taken at the re-arm push (after the checkpoint) instead of at the `rearm_start` read | §5.2 (V's `seq`, taken in the checkpoint, is below R's: begins `R,V`) |
| M8 | #681's mutant, re-run because the read site changes (take the entry from `current_timer` before the checkpoint) | PR-2 §4.2's cell |

M2 is not re-run here: PR-2 §4.3 kills it deterministically on PR-2's own tree. M9, M13–M17 (the first-re-arm
rule, its update and the stop) are PR-1's (PR-1 §5); PR-1 §4.6 and §4.7, on which M9, M13 and M15 are killed, assert
one fire per interval and no order between the two re-arms, so `seq` does not change them. A survivor falls under the
umbrella §5.1 survivor rule.

## §7. Other suites

`cargo test -p elidex-js --all-features` (no other test schedules an interval; PR-1 §6). The tie-break change does
not reorder entries that are never re-armed: `schedule_timer` and `AbortSignal.timeout` take the id and the `seq`
together, so their orders agree (until `next_timer_id` wraps, which no test reaches); only a re-armed interval, which
keeps its id and takes a new `seq`, can move. Before push: `cargo fmt --all`, `mise run ci`, `/pre-push`.

## §8. 1000-line verdicts (before = PR-1 §7's and PR-2 §7's estimates; after = estimate)

| File | Before (after PR-2) | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | ~533 (496 at `01426656`) | ~550 | under 1000 |
| `vm/tests/tests_timer.rs` | ~535 (287 at `01426656`) | ~655 | under 1000 |
| `vm/host/abort_statics.rs` | 155 (at `01426656`; PR-1 and PR-2 do not touch it) | ~158 | under 1000 |
| `vm/init.rs` | 868 (at `01426656`) | +1 | under 1000 |
| `vm/mod.rs` | 2774 (at `01426656`) | ~+2 | VM P4's verdict for this touch — the program's only touch of the file (PR-1's `vm/mod.rs` touch went with the stamp, PM 1277; Rev 2 took this verdict from PR-1 §7): one field and its doc in the flat `VmInner` field block, beside `next_timer_id`; a flat declaration list has no seam at this range, so no prereq split for this touch. The file's decomposition is the registered slot `#11-vm-inner-substruct-decomposition` (PM 517, owner VM P4, Re-eval-date 2026-12-15); whether it is a touch-time split or a design program is the owner's open proposal on that slot, and this verdict makes no claim either way (R1 A3-2 / A5-3; R2 F17) |

The implementation re-measures at its base.

## §9. Acceptance

- `git grep -n -w next_timer_seq -- crates/script/elidex-js/src ':!crates/script/elidex-js/src/vm/tests' | /usr/bin/grep -v -E '^[^:]+:[0-9]+:[[:space:]]*//'`
  (code lines only; control for the filter: the same pipeline with `current_timer` over `vm/mod.rs` at `01426656`
  keeps the `:2630` field line and drops the doc line `:2627`) lists the field
  (`vm/mod.rs`), its init (`vm/init.rs`), and a take and increment at each of three places: `schedule_timer`,
  `AbortSignal.timeout` (`vm/host/abort_statics.rs`) and, for a re-arm, the `rearm_start` read in `drain_timers` —
  not the re-arm push, which carries the local taken at the read (§4.1 "Placement").
- The three constructions, each with a `seq` field. The grep is restricted to non-test, non-`impl` code:
  `git grep -n 'TimerEntry {' -- crates/script/elidex-js/src ':!crates/script/elidex-js/src/vm/tests' | /usr/bin/grep -v -E '^[^:]+:[0-9]+:[[:space:]]*(pub\(crate\) struct|impl)'`
  lists exactly `schedule_timer`'s push, the re-arm push and `vm/host/abort_statics.rs`'s push (the §5 struct updates
  are in `vm/tests/`, excluded by the pathspec). Control at `01426656`: the same pipeline lists
  `vm/natives_timer.rs:159`, `:448` and `vm/host/abort_statics.rs:81`, and without the `grep -v` stage it also lists
  the struct (`:23`) and the four trait impls (`:38`, `:47`, `:52`, `:57`), so the filter drops exactly those.
- `TimerKey` holds `deadline` and `seq` and no `id`, and its `Ord` compares `deadline`, then `seq`; `Ord` and
  `PartialEq` for `TimerEntry` still only delegate to the key (PR-1 §8's "One comparison" check stays at 0 and 0).
- The drain's readiness test (PR-1's stop) and the `first_rearm` update are unchanged by this PR: the PR's diff
  changes no code line of either (the stop's comment loses only the id-wrap clause, §1 item 2).
- `drain_timers`' doc and the stop's comment no longer condition "ends at the first re-arm it made" on distinct ids:
  `/usr/bin/grep -n 'id-wrap-collision' crates/script/elidex-js/src/vm/natives_timer.rs` lists neither (control on
  this PR's base: both are listed, PR-1 §2).
- §5 cells green; the red records (§5.1, §5.3), the base record of §5.2, and the §6 table in the PR body.
- No code comment in `vm/natives_timer.rs` names this PR as the receiver of an open defect any more (the sentences
  PR-1 and PR-2 wrote are replaced, §1 item 2).
- At landing: umbrella §6's PR-3 items — close the slot; the PR-1b check for the two items (or the L3 message).
