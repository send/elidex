# Timer re-arm termination — PR-1 (per-PR plan, cadence umbrella §5)

**Status**: Rev 4.0 (plan-review R2 folded, PM 1199; R2's focused re-checks folded, PM 1207; Rev 2.0: the step-4.2
fire order is PR-3's, PM 1212; Rev 3.0: D-2's mechanism was the generation stamp, PM 1222; `0c80d35c`: PM 1229's
interim note on §1.3, withdrawn below; Rev 4.0: the slice review at `0c80d35c` folded — D-2's mechanism is a
drain-local first re-arm, PM 1277; the step-4.1 / step-4.3 and step-6 defect wording; umbrella §0.3). For a slice
re-review under the umbrella. Not ratified. Lane: VM P4. Slot: `#11-vm-timer-interval-cadence-restart` (owner VM P4).
Implementation order PR-1 → PR-2 → PR-3 (umbrella §5; PR-2 is `docs/plans/2026-11-vm-timer-rearm-clock.md`, PR-3
`docs/plans/2026-11-vm-timer-fire-order.md`). **How PR-1 reaches main is pending** (PM 1277; §1.3 "Bound", umbrella
§5 "Landing shape").

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 3.2). It holds the defect (§0), the
edge-matrix (§2), decision D-2 and its rejected options (§4), the order and the pending landing shape (§5), the
shared helper, the forcing technique and the determinism rule (§5.1), the landing obligations (§6) and the dates
(§7). This memo carries D-2's mechanism and does not restate those.

**Ratified-surface change — the slice review treats it as one** (PM 1277). D-2's mechanism was ratified as a rooted
pending list (PM 987's frame, PM 1134's split), then as a generation stamp in the heap (PM 1222 Q2). PM 1277
supersedes PM 1222 Q2 for the mechanism: it is a local of the drain that holds the first re-arm the drain made
(§1.1). The termination guarantee is unchanged: one drain fires each interval at most once. What the stop does is
unchanged from Rev 3.0, and stays in this review's scope:

- the drain stops at the first re-arm it made, so a due entry ordered after that re-arm waits with it (§1.3). This
  closes branch (i) of the fire order here (PM 1222 supersedes PM 1220's acceptance of the order stop in PR-3);
- umbrella §1 Out's bullet on timers created during a drain is narrowed by that stop. PM 987 framed the bullet;
  PM 1220's condition stands: the review treats the narrowing as a change to a PM-987-framed bullet (§1.3
  "Consequences").

**Invariants touched** (umbrella §2): (a) rooting, (b) cancellation, (c) termination, (e) test expectations; pairs
a×b, a×c, a×e (the #681 cell is kept), b×c, b×e, c×d, c×e. Of the fire-order pairs (PR-3 §4.0): c×f (the stop closes
branch (i)), b×f (the lazy-cancel skip, as at base; a cancelled re-arm at the head) and e×f (the §4.3 / §4.4 cells'
order under the `id` tie-break). Not (d): the re-arm time stays `entry.deadline + repeat` in this PR; PR-2 changes it.

**Fire order (f)** is PR-3's: its statement, condition and branches are PR-3 §4.0 (PM 1222 Q1). On this PR's tree it
is an **open defect against HTML run steps after a timeout, step 4.2** in its branch (ii) (the in-callback order, as
at base), with PR-3 as its receiver; this PR names it in code (§2). Branch (i) is closed here (§1.3); branch (iii)
holds as at base, up to the residue.

**Base**: `origin/main` at **`01426656`**. Every `file:line` below is at `01426656`. Paths are under
`crates/script/elidex-js/src/` unless they start with `crates/`. The implementation re-reads them at its own base.

## §1. Scope

**In**:

1. **The heap's key** in `vm/natives_timer.rs`: `TimerKey` (NEW), `TimerEntry::key` (NEW), and `Ord` / `PartialEq`
   for `TimerEntry` (`:38-45`, `:52-56`) delegating to it (§1.1). No field is added to `TimerEntry`.
2. **`drain_timers`** (`vm/natives_timer.rs:331-466`): the local `first_rearm`, its update at the re-arm push
   (`:448-454`) and the stop in the readiness test (`:337-343`) (§1.1). The re-arm still goes to `timer_queue`, as
   at base.
3. **Doc / comment rewrites** (each site's cite string in §2):
   - `MIN_INTERVAL_REPEAT_MS` (`:63-69`): the floor is nesting defect (b), a defect against HTML timer
     initialization steps, step 6 (§2), with the receiver `#11-vm-timer-nesting-level-clamp` (replacing the
     unregistered "phase 4 primitive-wrapper polish" deferral); not a termination mechanism.
   - `schedule_timer`'s interval comment (`:144-149`): drop "cannot wedge `drain_timers`"; the floor is that defect,
     termination is the drain's stop.
   - `drain_timers`' doc (`:311-312`): a drain fires each interval at most once and ends at the first re-arm it
     made, so entries that are due can remain after it.
   - the peek comment at the loop head (`:334-336`): the stop.
   - the re-arm comment (`:430-443`): the termination statement; its last sentence ("We keep the monotonic `deadline +
     repeat` cadence so callbacks don't drift") becomes a statement of the deviation that names this slot and PR-2 as
     the receiver, and the comment gains the fire-order sentence that names step 4.2's open defect with this slot's
     PR-3 as its receiver (CLAUDE.md "TODO 先送り禁止": the receiving side is named where the deferral is written).
   - the `tests_timer_checkpoint_gc.rs` module doc (`:23-24`): the reason the first drain does not re-fire becomes
     D-2's structural statement ("an entry re-armed by a drain is not fired by that drain").
   - the string-handler comment in `schedule_timer` (`:113-117`): one sentence naming the receiver
     `#11-vm-timer-string-handler-dynamic-code` (umbrella §3 step-9.8 row), as the `:63-69` rewrite names its slot
     (One issue one way: both deferral notes of the file carry their receiver; R2 F7). Its "§8.7 step 1" cite is left
     as it is: it stays in the CS lane's population (umbrella §1.1, CS-lane row).
   - the two caller contracts the stop makes false (slice review A3): the `ScriptEngine::drain_timers` trait doc,
     "Drain and execute all ready timers." (`crates/script/elidex-script-session/src/engine.rs:100`), and the
     implementation's comment, "fire every expired setTimeout/setInterval callback" (`engine.rs:333-341`). Each
     becomes: one call fires each interval at most once and ends at the first re-arm it made, so ready timers can
     remain for the next call. No code of either file changes.
4. **Cells**: the helper, the three re-derived catch-up cells, the GC and cancellation guards, the two-interval
   cell and the stop cell (§4).

Not touched, where Rev 3.0 touched them: `vm/mod.rs`, `vm/init.rs` and `vm/host/abort_statics.rs` (no field, no
counter, no initialiser; §1.1). Not touched, as in Rev 3.0: `vm/gc/roots.rs` and `vm/gc/collect.rs` (no new root,
§1.2); the `cancel_timer` comment (`:217-220`) and the `active_timer_ids` doc (`vm/mod.rs:2633-2640`), which already
say what holds (a re-armed entry is in the heap, and its id stays in the set).

**Out** (here): the re-arm time and its doc — `TimerEntry`'s `repeat` field doc (`:27-28`) and the cadence part of the
re-arm comment — are PR-2's. The fire order's tie-break (the start-order `seq`) is PR-3's. Everything the umbrella's
§1 lists as Out.

### §1.1 Mechanism: the drain's first re-arm (D-2; PM 1277)

**Terms.** X *pops before* Y when the heap would pop X first. `BinaryHeap` is a max-heap and `Ord` reverses the
deadline (`:35-45`), so "pops before" is `Ord`'s "greater": the earlier deadline, then the older `id`. PM 1277's
"minimum of the re-arms" is the re-arm that pops before the others — the `Ord` maximum.

- **The key.** `TimerKey` (NEW) is a `Copy` struct of the fields the heap orders by — `deadline` and `id` — and it
  carries the comparison `Ord for TimerEntry` has at base, moved to it unchanged. `TimerEntry::key(&self)` (NEW)
  builds it, and `Ord` / `PartialEq` for `TimerEntry` become `self.key().cmp(&other.key())` /
  `self.key() == other.key()`. So the heap and the stop share one comparison, and it is written once.
  Lens: 設計優先 — the existing `Ord` is on `TimerEntry`, and a value outside the heap can use it only as a copied
  entry, which would carry the callback's `ObjectId` and the args outside every root (the a×c class), so the part
  `Ord` reads is factored out; One issue one way — one comparison for the heap and the stop, where a second,
  hand-written `(deadline, id)` test in the drain would have to follow every change of `Ord` (PM 1277 condition 1).
  No principle picks the copied entry or the hand-written test.
- **The local.** `drain_timers` declares `first_rearm: Option<TimerKey>`, `None`, before the loop. It is the key of
  the re-arm that pops before every other re-arm this drain has pushed.
- **The update.** At the re-arm push the drain takes the new entry's key (`TimerEntry::key`, on the entry it is
  about to push) and keeps the one of it and `first_rearm` that pops before the other (`Ord`'s `max`): one
  comparison per re-arm, O(1).
- **The stop.** The readiness test becomes: the head exists, `head.deadline <= now`, and `first_rearm` is `None` or
  the head pops strictly before it (`head.key() > first`, through `TimerKey`'s `Ord`). If it fails, the loop ends.
  The test reads the peeked head and the local only: it is O(1) and iterates nothing, whatever the number of timers
  a page holds (checked mechanically, §8). Which condition ends the loop is not observable.
- **Only `Ord`** (PM 1277 condition 1). The update and the stop compare `TimerKey`s with `max` and `>`; neither
  names a field of the key. PR-2 changes the deadline the re-arm push writes, and PR-3 changes the key's second
  field and its comparison (`seq` for `id`); neither changes a line of the update or of the stop.
- **Termination.** Every re-arm the drain pushed has a key that does not pop strictly before `first_rearm` (it is
  the first of them), and the drain pops only heads that do. So the drain never pops a re-arm it made: one drain
  fires each interval at most once, whatever the clock or the 4 ms floor says. This holds without any assumption on
  the keys.
- **The drain ends exactly at its first re-arm.** A re-arm leaves the heap only by a pop (`cancel_timer` is lazy,
  `:217-220`; the heap's only other writers are the pushes, §1.2), and the drain does not pop its own re-arms, so
  all of them are in the heap for the rest of the drain. The head therefore never pops after `first_rearm`. A head
  that pops strictly before it is not one of the drain's re-arms and fires. A head that does not has the key
  `first_rearm`, and — the keys of live entries being distinct — is that re-arm. The behaviour is Rev 3.0's (the
  drain ended at a head carrying its own stamp, which was its first re-arm in `Ord` order).
- **Distinct keys.** Two entries have the same key only if they have the same `id` and deadline. Ids come from
  `next_timer_id`, which wraps (`wrapping_add`, `:156-157`, and `vm/host/abort_statics.rs:75-76`) with no check that
  the id is free. HTML timer initialization steps, step 3 asks for an id that "does not already exist in global's
  map of setTimeout and setInterval IDs", so after 2^32 schedules an id still in use can be handed out again: a
  defect against step 3, at base, which also breaks cancellation. Its receiver is the registered slot
  `#11-vm-timer-id-wrap-collision` (owner VM P4; PM 1279); this PR does not fix it. The statement above — the head
  that ends the drain is the drain's own re-arm — holds up to that defect; termination does not depend on it. From
  PR-3 on the key is `(deadline, seq)`, and `seq` does not wrap (PR-3 §4.1).
- **The next drain.** `first_rearm` is a local: the next drain starts with `None`, and the re-arm is an ordinary
  heap entry for it, fired when it is the head and due.
- **A lazily cancelled re-arm at the head** ends the drain like a live one: the stop is part of the peek, which
  precedes the pop-time cancellation skip (`:348-361`). The entry is skipped at its pop in a later drain, the existing
  lazy-cancel path. No special case is written; what it costs the entries behind it is one drain (PR-3 §4.0 b×f).
- **`next_timer_deadline`** (`:285-291`) is unchanged and sees every re-arm directly: a re-arm is in `timer_queue`
  from its push on. After a drain that stopped at a due re-arm the hint is already past. Only the content shell
  reads the hint; the worker and service-worker loops wait a fixed interval between drains
  (`vm/worker_thread.rs:214`, `:227`; `vm/sw_thread.rs:235-240`, `:475`; `FRAME_INTERVAL` is 16 ms). What that means for
  the entries a drain leaves due is §1.3 "Bound".

**No timer-surface site, no gate** (PM 1277 condition 5). The umbrella's PR-1b rule counts fields of `TimerEntry`
and of `VmInner` and their initialisers (umbrella §1.1). This PR adds none: no field, no counter, no init, and so no
interim gate (Rev 3.0's three sites and their `any(test, feature = "engine")` gates do not exist). `first_rearm`
is a local inside the already gated `impl VmInner` (`:267`). `TimerKey` and `TimerEntry::key` are part of the entry
type's own definition: `Ord for TimerEntry` reads them wherever `TimerEntry` is compiled, so they are never dead and
take no gate of their own, and a gate on `TimerEntry` and its trait impls takes them with it. The landing tells L3
of them in that form (umbrella §6); L3's count of this program's sites is 3, all PR-3's.

### §1.2 Rooting and VM unbind

- **GC.** `TimerKey` holds an `Instant` and a `u32`, no `ObjectId`: nothing to root. The re-armed entry itself never
  leaves a root: the decision takes it out of `current_timer` and pushes it to `timer_queue` with no JS and no
  allocation between (umbrella §2 a×b, as at base), and `timer_queue` is a root (the `timer_queue` field of
  `GcRoots`, `vm/gc/roots.rs:81-82`, marked at `:431-433`).
- **The heap's writers.** `git grep -n timer_queue 01426656 -- crates/script/elidex-js/src ':!crates/script/elidex-js/src/vm/tests'`
  lists, as writes, the two pushes of `vm/natives_timer.rs` (`:159`, `:448`), `AbortSignal.timeout`'s
  (`vm/host/abort_statics.rs:80`), the drain's pop (`:345`) and the initialisation (`vm/init.rs:834`); the rest are
  reads (`:286`, `:338`, the `GcRoots` borrow `vm/gc/collect.rs:1103`, `vm/gc/roots.rs:431`), a declaration or doc.
  So the pop is the only way out of the heap.
- **Unbind: nothing persists** (PM 1277 condition 3; PM 1222's unbind condition is moot). Rev 3.0 kept a per-VM drain
  counter and a per-entry stamp across `Vm::unbind`, and had to forbid a reset. Now no state outlives the drain: the
  local dies with it, and `drain_timers` is not re-entrant (`:328-330`), so no second drain sees it. There is no
  unbind interaction.

### §1.3 What the stop does to the order

A drain fires the heap in `Ord` order (`:38-45`: deadline, then ascending `id`) and ends at the first head it
re-armed itself. So a drain is a prefix of one order over all entries, cut at the first re-arm it made; nothing is
held outside that order.

**Which wait is which** (slice review A4 IMP-1; PR-3 §4.0 words it the same way).

- **The re-arm's own hold** is VM-defined (termination), not step 4.3. The re-arm stands for a new invocation of run
  steps after a timeout (timer initialization steps, step 9.11 → step 13 → run steps after a timeout, step 2): its
  step-4.1 wait of `repeat` starts when the re-run starts, after the callback, so at the drain's `now` it has not
  elapsed, and holding the re-arm lies within that wait. The re-arm is due at `now` only through the
  `entry.deadline + repeat` anchor, the step-2 deviation this slot names with PR-2 as its receiver. (With a 0 ms
  repeat, which the floor excludes today, the wait is empty and the hold is that invocation's own step 4.3.)
- **The due entries ordered after it** wait with it. Each of those is a further wait of that entry's own invocation:
  its own step 4.3, lateness and never earliness.

**Branch (i)** (PR-3 §4.0; PM 1222). Rev 2.0's pending list kept a due re-arm R outside the heap while a timer T,
started after R's re-run and due in the same drain, fired. Now R's re-arm is in the heap: if `Ord` puts it before T,
the drain ends at it and T waits with it. `Ord` puts R first wherever the recorded deadlines do: T's deadline is its
start plus its recorded delay, and a tie goes to R's older `id` (T, first scheduled after R's re-run, has the newer
one until `next_timer_id` wraps, §1.1 "Distinct keys"). What can still fire T before R is not a wait: it is the
recorded values (the residue, `#11-vm-timer-nesting-level-clamp`) — and the tie-break itself, which is PR-3's.

**Bound** (what the stop can hold back, per tree).

- **On this PR's tree alone — PENDING (PM 1277).** PM 1229 reading 2 withdrawn (PM 1277): on PR-1's tree alone
  lateness is unbounded, (P/r − 1)·t; PR-1 does not land on main without PR-2 — landing shape pending the user's
  choice (PM 1277). (P is the period between drains, r the repeat, t the time the interval has run; P > r. The
  worker and service-worker loops drain every 16 ms; the content shell is affected when its turn period exceeds the
  repeat.) The order in which entries fire is the base's order within one drain, cut at each interval fire; what is
  unbounded is how late they fire. Nothing else is stated here until the landing shape is ruled.
- From PR-2 on the re-arm deadline is `rearm_start + repeat`, and in the shell every reading taken during a drain is
  ≥ the drain's `now` (`engine.rs:344`, `vm/worker_thread.rs:227`, `vm/sw_thread.rs:475` pass `Instant::now()` taken
  at the call). An entry that is due when the drain starts is then ordered before every re-arm the drain makes and is
  never held. Only a timer started during the drain, after a re-run, can be held, and for one drain. While the 4 ms
  floor stands the re-arm's deadline is ≥ `now + 4 ms`, so in the shell the head that ends a drain is not due anyway;
  the stop acts under a test's `now` ahead of real time and, in the shell, once the nesting slot lifts the floor.
  Like termination, the order does not rest on the floor.

**Consequences on the umbrella's text** (made in the umbrella):

- Umbrella §1 Out, "Timers created during a drain still fire in the same drain when due": now "… when due and
  ordered before every re-arm the drain has made". PM 987 framed that bullet (it scopes the structural guarantee to
  re-arms); PM 1220 accepted the narrowing with the condition that the review treats it as a change to that bullet;
  PM 1222 moves the stop, and with it the narrowing, to this PR. It lands with this PR.
- Umbrella §4 D-2: the mechanism and the rejected stamp, pending list, unrooted `Vec` and snapshot.
- Umbrella §2 (a), (b), (c), a×b, a×c, b×c, c×d, c×e and the `next_timer_deadline` paragraph.

## §2. Cite strings per new or rewritten site (R1 A4-3)

| Site | Cite it carries |
|---|---|
| `TimerKey` doc and `TimerEntry::key` doc (NEW) | no spec cite (VM-defined): the fields the heap orders by, and the one comparison for the heap and for the drain's stop. Worded so it holds in every configuration the type compiles in, with `VmInner::drain_timers` as a plain code span, not an intra-doc link, as `current_timer`'s doc does (`vm/mod.rs:2627-2629`) (the PM 662 class; R2 F2). The comparison's own comment (`:35-37`) moves with it, unchanged (PR-3 rewrites it) |
| the stop (the loop's readiness test and its peek comment, `:334-343`) and the `first_rearm` local | VM-defined, stated as such (termination): a drain does not fire a re-arm it made, and ends at the first one. The held re-arm is a new invocation of "HTML §8.7 run steps after a timeout" (timer initialization steps, step 9.11 → step 13): its step-4.1 wait has not elapsed, and it is due only through the previous-deadline anchor (the step-2 deviation, this slot, PR-2). "run steps after a timeout, step 4.3" is cited for the due entries ordered after it only: each waits by its own invocation's step 4.3 (lateness) |
| the re-arm decision comment (`:430-443`) | keeps "HTML §8.7 timer initialization steps, 9.9–9.12" and the 9.2/9.3 folding; states the update of `first_rearm` and that the entry is not fired by this drain — VM-defined (termination), within the new invocation's step-4.1 wait as the stop's row states it, not step 4.3; names the fire order as a **defect against the spec** ("run steps after a timeout, step 4.2") as PR-3 §4.0 states it for this tree — the in-callback order, branch (ii), a defect at base — with its receiver, this slot's PR-3 (`docs/plans/2026-11-vm-timer-fire-order.md`), not the nesting slot (R2 F5; PM 1212); names the remaining deviation (time anchored on the previous deadline; HTML run steps after a timeout, step 2) with this slot and PR-2 |
| the string-handler comment (`:113-117`) | the receiver `#11-vm-timer-string-handler-dynamic-code` only; no new spec cite (the step cite is the CS lane's) |
| `MIN_INTERVAL_REPEAT_MS` doc (`:63-69`) | a **defect against the spec**, "HTML §8.7 timer initialization steps, step 6" (the 4 ms clamp applies when nestingLevel is greater than 5; nestingLevel, steps 4 and 10–11, is not tracked): the floor is applied to every re-arm unconditionally, and a nested first schedule gets no clamp. Receiver `#11-vm-timer-nesting-level-clamp`. States that the floor is not a termination mechanism |
| `schedule_timer` interval comment (`:144-149`) | the same defect against "step 6", by pointer to the constant's doc; no termination claim |
| `drain_timers` doc (`:311-312`) | no new spec cite; the one-fire-per-drain rule and the stop as VM-defined; ready entries can remain after a drain |
| `ScriptEngine::drain_timers` trait doc (`crates/script/elidex-script-session/src/engine.rs:100`) and the implementation's comment (`engine.rs:333-341`) | no new spec cite (the comment's "WHATWG HTML §8.7" stays): one call fires each interval at most once; ready timers can remain for the next call |

Every step number above was read with `webref body html timer-initialisation-steps` /
`webref body html run-steps-after-a-timeout`. The other `§8.7 step N` cites of the file are the CS lane's (umbrella
§0.2). The name "nesting defect (b)" for the floor (and "(a)" for the missing clamp on a nested first schedule) is
the program's one name for this deviation: PR-3 §4.0 defines both, and the code comments state the defect without
the memo's letter.

## §3. Spec coverage map

The umbrella's §3 rows this PR touches (labels and anchors as there).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.9–9.10 | id cleared during the handler | folded re-check at the decision (`:445`), unchanged; the not-cancelled branch pushes to `timer_queue` and updates `first_rearm` | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.2–9.3 (next task) | id cleared by a later fire of the same drain after the re-arm | the entry is in `timer_queue`, lazily cancelled; skipped at its pop in a later drain (`:348-361`) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | the re-arm push (`:448-454`); its key goes into `first_rearm` (NEW, a local); id kept in `active_timer_ids`; time `entry.deadline + repeat` unchanged (PR-2) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 5–6 | nestingLevel > 5 and timeout < 4 → 4 | `MIN_INTERVAL_REPEAT_MS` doc only (value and use unchanged): nesting defect (b), named as a defect against step 6 (§2) | ✗ (out, umbrella §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.1 | wait until milliseconds have passed | the held re-arm: a new invocation whose wait of `repeat` has not elapsed at `now`; the stop keeps it for a later drain (VM-defined, termination). It is due at `now` only through the step-2 deviation (`entry.deadline + repeat`; PR-2) | ✗ (the step-2 anchor; PR-2) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | ordering among same-orderingIdentifier invocations (condition and branches: PR-3 §4.0) | a pointer: the row is PR-3 §3's and its owner is PR-3. This PR's effect, as PR-3 §4.0 states per tree: branch (i) is closed by the stop (§1.3); branch (ii) is unchanged from base — an open defect against the spec, receiver PR-3, named in the decision comment (§2); branch (iii) holds as at base, up to the residue | ✗ (open in (ii); PR-3) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.3 | optional further implementation-defined wait | the due entries ordered after a held re-arm wait with it: each one's own invocation's further wait. Not the re-arm's own hold (the step-4.1 row). How long that wait can be on this PR's tree alone: §1.3 "Bound" (pending) | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | unchanged; the entry stays in `current_timer` through it (#681); earlier re-arms of the drain are in `timer_queue`, a root, through later checkpoints | ✓ | yes |

**Breadth**: K=1 spec, M=8 rows. **Split decision**: single PR (a slice under the umbrella). Rev 3.0's step-13 row
is gone: no construction changes (it had also listed `AbortSignal.timeout` under HTML's step 13; that construction
is DOM's `timeout(milliseconds)` method steps, step 3, `webref body dom dom-abortsignal-timeout`, and PR-3 §3 has
its row).

### §3.1 User-input touch audit

Umbrella §3.1. This PR removes the catch-up burst (one fire per drain per interval). The stop's own cost does not
grow with the number of timers a page creates (§1.1: O(1) per head, one comparison per re-arm; §8). That is a
statement about the stop only: each drain the content shell plans is preceded by `next_timer_deadline`, which scans
the heap (`:285-291`, O(n), as at base), and on this PR's tree alone a late interval takes one drain per fire, so
the scans multiply with the fires a late drain used to batch — part of the pending bound (§1.3).

## §4. Test plan

Files: `vm/tests/tests_timer.rs` (287 lines), `vm/tests/tests_timer_checkpoint_gc.rs` (78).

Commit order: (1) the helper, the re-derived cells and the new cells against the base drain (red where marked),
(2) the fix, (3) the doc rewrite. Record each red cell's failing assertion at commit (1) in the PR body.

Each cell's assertions are numbered in the order the test makes them: §5 names the first one a mutant fails.

### §4.1 Helper

`timer_deadline(vm, id) -> Option<Instant>` (NEW), as umbrella §5.1 defines it.

### §4.2 Re-derived cells (one fire per drain per interval; umbrella §2 c×e, b×e)

- `set_interval_re_arms_after_each_fire`: `setInterval(f, 10)`; three times: `drain_timers(timer_deadline(id) + 35 ms)`,
  then assert (1) count 1, (2) count 2, (3) count 3, each with the entry back in `timer_queue`. Red at base on (1)
  (4 fires in the first drain: the deadline and `+10`, `+20`, `+30`).
- `set_interval_zero_delay_drains_finitely` (renamed from `..._does_not_infinite_loop`): `setInterval(f, 0)`; three
  drains at `timer_deadline(id) + 1 s` → each returns one result, count 1, 2, 3. Termination cell: no reliance on the
  4 ms floor (M7). Red at base (about 250 fires in the first drain).
- `clear_interval_stops_repetition`: callback clears itself at `count >= 2`; drains at `timer_deadline(id) + 100 ms`
  → count 1, then 2; after the second, `timer_deadline(id)` is `None`, the id is in neither `active_timer_ids` nor
  `cancelled_timers`; a third drain at `Instant::now() + 1 s` leaves count 2. Red at base (2 fires in one drain).

Each reads the deadline from the queue after the previous drain, so none depends on the re-arm time; PR-2 leaves them
unchanged.

### §4.3 GC and cancellation of a re-arm made earlier in the same drain (green at base; regression guards)

Both cells need A to fire before B in one drain, with B ordered before A's re-arm; otherwise the stop ends the drain
before B. Two `schedule_timer` readings cannot give that by monotonicity alone (it would bound the time between the
two calls by the interval), so both cells force the deadlines (umbrella §5.1 "Forcing deadlines"): read
`early = Instant::now()` before the script, schedule intervals A then B (10 ms each), then push both back with
`deadline: early`. A drain at `early` pops A first (equal deadlines, A's `id` is the older) and re-arms it strictly
after `early` on either clock (`early + 10 ms` here; `rearm_start + 10 ms` with `rearm_start ≥ early` under PR-2), so
B is the next head and fires. The 10 ms repeat is above the floor, so this does not rest on it.

- `rearmed_interval_survives_gc_in_a_later_fire_of_the_same_drain` (NEW, `tests_timer_checkpoint_gc.rs`; umbrella §2
  a×c): each callback and its `{ tag }` arg are created inline, so only the timer holds them; each callback pushes
  `a.tag` to `seen`. B's callback queues `mfn` and, as its last statement and only on its first fire, calls
  `__armGc()` (as the #681 cell), so the collection lands inside B's checkpoint, after A was re-armed. Drain at
  `early`; assert (1) the drain returned two results, (2) the flag was consumed (as the #681 cell's check, which
  alone would also pass if B never armed it). Then drain at `timer_deadline(A)` and assert (3)
  `seen.slice(0, 3).join(',') === 'A,B,A'`. Not `seen === 'A,B,A'`: whether B's re-arm also fires in the second drain
  depends on the tree (it does here, where both re-arms are at `early + 10 ms`; under PR-2 only on equal re-arm
  readings), and A's re-arm pops before it either way (`deadline(A) ≤ deadline(B)`, a tie to A; PR-3 §4.0 e×f;
  umbrella §2 (e); R1 A2-1).
  **What it still pins.** No root is added by this PR: A's re-arm is in `timer_queue`, which is already marked. The
  cell is a regression guard for a×c — a re-arm stays reachable from a root while later fires of the same drain
  collect — against the one change that would break it, taking re-arms out of the heap for the rest of the drain
  (M6, the unrooted form of Rev 2.0's list).
- `clear_interval_of_a_re_arm_made_in_the_same_drain_is_honoured` (NEW, `tests_timer.rs`; umbrella §2 b×c): B's
  callback calls `clearInterval(A)`. One drain at `early`: A fires and is re-armed, then B fires and clears it.
  (With B first, B would clear A before A fires and the base would drop A at its pop; R2 F11.) Assert (1) A is not in
  `active_timer_ids`, (2) A's id is in `cancelled_timers`, (3) `timer_deadline(A)` is `Some` (the lazily cancelled
  re-arm is in the heap). Then a drain at that deadline; assert (4) A did not fire again, (5) `timer_deadline(A)` is
  `None`, (6) A's id is not in `cancelled_timers`. Green at base (the base re-arm is lazily cancelled the same way),
  and M1 survives it by design: it does not pin the stop. It guards the existing lazy-cancel path on the changed
  decision site and kills M14.

### §4.4 Stop cell — a timer started after a due re-arm waits with it (`timer_started_after_a_due_re_arm_fires_after_it`, NEW, `tests_timer.rs`; PR-3 §4.0 c×f, branch (i))

```js
globalThis.seen = [];
globalThis.r = setInterval(function () {
  seen.push('R');
  if (seen.length === 1) queueMicrotask(() => {
    globalThis.t = setTimeout(() => { seen.push('T'); }, 10);
  });
}, 10);
```

Before the first drain, spin until `Instant::now() > timer_deadline(r)` (an `Instant` ordering, umbrella §5.1; at
most 10 ms), so T, created in the checkpoint, starts strictly after R's old deadline `d_old`. Let
`far = timer_deadline(r) + 60 s`, read before the first drain. Drain at `far`: R fires and is re-armed at
`d_old + 10 ms`, strictly before T's deadline (T's start plus 10 ms), so R's re-arm is the head and the drain ends at
it. Assert (1) exactly one result, (2) `seen.join(',') === 'R'`, (3) `timer_deadline(r)` and `timer_deadline(t)` are
both `Some`. Then drain at `timer_deadline(r)`, read after the first drain, and assert (4)
`seen.slice(0, 2).join(',') === 'R,R'`: R's re-run fires before T. Whether T also fires in the second drain depends
on the tree, so it is not asserted.

**Red at base** on (1): the base fires R about 6000 times in the first drain (and T).

The assertions hold on every tree of the program. Under PR-2 R's re-arm is at `rearm_start + 10 ms ≤` T's deadline
(T starts after the read), and a tie goes to R (`id`: T's is the newer; `seq` under PR-3: R's is taken at the read).
If R's re-arm is not due at `far` the drain ends at it all the same, by its deadline. No assertion depends on how
long the test ran.

**The O(1) stop** is pinned in two parts: this cell, §4.6 and the mutants M9, M13 and M14 pin what the stop does
(it ends the drain at the first re-arm the drain made, and only there); that it iterates nothing is a mechanical
check with a control (§8).

**The 0 ms variant, for the nesting slot.** What the nesting slot owes when it lifts the floor, and why, is stated
once in PR-3 §4.0 c×f; this paragraph only specifies the variant it names. It is this script with
`setInterval(…, 0)` and `setTimeout(…, 0)`, added by the nesting slot when it lifts the floor. Expected then: after the first drain at `far`, one result and `seen` is `'R'` (R's
re-arm is at its start reading, T's at a later or equal one, a tie to R); under M6 it is `'R,T'`. While the floor
stands that variant is not deterministic (R records 4 ms, T 0 ms: which is first depends on elapsed time — the
residue, PR-3 §4.0 (iii)), so it is not a cell of this program. M1 is not run on it: with a 0 ms repeat and no stop
the drain does not end before real time passes `far`.

### §4.5 #681's cell (umbrella §2 a×e)

`interval_callback_and_args_survive_per_fire_checkpoint_gc` keeps both drains and their assertions: under PR-1 the
re-armed deadline is still `first + 10 ms`, so the second drain at `first + 10 ms` is exactly due, and the first drain
at `first` cannot re-fire it (the stop, and here also its deadline). Only the module doc's reason changes (§1
item 3). The decision site changes in this PR, so #681's mutant is re-run (M8). PR-2 re-derives the second drain.

### §4.6 Two intervals in a late drain — the first re-arm is not the first one made (`each_interval_fires_once_when_a_later_re_arm_pops_first`, NEW, `tests_timer.rs`; umbrella §2 c×e)

The other cells make one re-arm per drain, or two that are not due (§4.3). This one makes two due re-arms whose pop order
is the reverse of the order they were made in, so it pins which re-arm `first_rearm` holds (M9, M13).

Read `early = Instant::now()` before the script. Schedule interval A with 20 ms, then B with 10 ms; each callback
pushes its letter to `seen`. Force both deadlines to `early` (umbrella §5.1). Drain at `early + 35 ms`: A pops first
(equal deadlines, the older `id`) and is re-armed strictly after `early` on either clock; B, at `early`, is the next
head and fires; then the head is whichever re-arm pops first, and the drain ends at it. On this PR's tree the
re-arms are A's at `early + 20 ms` and B's at `early + 10 ms`: both are due at `early + 35 ms`, and B's, made second,
pops first. Assert (1) the drain returned exactly two results, (2) `seen.join(',') === 'A,B'`, (3) `timer_deadline`
is `Some` for both ids.

**Red at base** on (1): six results (`A,B,B,A,B,B`: the deadlines `early`, `early`, `+10`, `+20`, `+20`, `+30`).

The assertions hold on every tree of the program: each interval fires once, whatever the re-arm time, and B at
`early` is strictly before A's re-arm on PR-2's clock too (`rearm_start + 20 ms`, `rearm_start ≥ early`). Which
re-arm pops first is tree-dependent and is not asserted; the mutants that depend on it are run on this PR's tree.

## §5. Mutation checks (umbrella §5.1 rule)

The kill is the first assertion the mutant fails, numbered as in §4. Each was derived by running the cell's script
by hand against the mutant on this PR's tree (re-arm time `entry.deadline + repeat`); the derivation is below the
table. The mutants are of the min rule (§1.1): M9 and M13 of Rev 3.0 (the stamp's value, the stamp's comparison)
have no subject any more, and their numbers are reused.

| # | Mutant | Expected kill (first failing assertion) |
|---|---|---|
| M1 | no stop: the readiness test does not consult `first_rearm` (the base's loop) | §4.2 first cell (1): 4 fires. Also the other two §4.2 cells, §4.6 (1) (six results) and §4.4 (1) |
| M6 | re-arms are set aside in a drain-local `Vec` and pushed to the heap after the loop (Rev 2.0's list without its root) | §4.3 GC cell (3): A's callback was collected, no third `A`. §4.4 (1): T fires in the first drain, two results (T is due at `far` in a mutant run shorter than a minute: a property of that run, not of an assertion under the fix) |
| M7 | `MIN_INTERVAL_REPEAT_MS = 0` | must **survive**: §4.2 zero-delay cell still green (termination without the floor) |
| M8 | #681's mutant (take the entry from `current_timer` before the checkpoint) | §4.5 cell |
| M9 | the update keeps the re-arm that pops last instead of the one that pops first (`min` for `max`) | §4.6 (1): six results |
| M13 | `first_rearm` is set by the drain's first re-arm and never replaced | §4.6 (1): three results |
| M14 | the loop ends as soon as the drain has re-armed anything (not only when its first re-arm is the head) | §4.3 GC cell (1): B does not fire, one result. §4.3 cancellation cell (1): A is still in `active_timer_ids`. §4.6 (1): one result |

**Derivations** (A, B as in each cell; X′ is X's re-arm; "before" is pop order).

- **M1** — §4.2 first cell, drain at `d + 35 ms`: with no stop the interval fires at `d`, `d + 10`, `d + 20`,
  `d + 30`; assertion (1) expects count 1.
- **M6** — GC cell: A′ sits in the unrooted `Vec` while B's checkpoint collects, so A's callback and `{ tag }` are
  gone; (1) and (2) still hold (two results, the flag consumed), and the second drain cannot push a third `A`: (3).
  §4.4: R′ is not in the heap, so T (due at `far`) is the head and fires: two results, (1).
- **M7** — zero-delay cell with a 0 ms repeat: the re-arm is at `d`, due at `d + 1 s`; it is `first_rearm`, the head
  does not pop strictly before it, the drain ends with one result. Each drain the same: green.
- **M9** — §4.6, `E = early`, drain at `E + 35 ms`. A fires; A′ = `E + 20`, kept. B fires (before A′); B′ =
  `E + 10`; the mutant keeps the later one, A′. B′ is due and before A′: fires (third result) — (1) fails here. The
  run continues to six results (`A,B,B,A,B,B`), as at base. In the cells with one interval, and in §4.3's (where the
  second drain's re-arms are not due), the mutant behaves as the fix.
- **M13** — §4.6: `first_rearm` stays A′ = `E + 20`. B′ = `E + 10` is due and before A′: fires (third result) —
  (1) fails. Its re-arm is `E + 20` with the newer `id`, so A′ is then the head and the drain ends: three results.
  Wherever the first re-arm made is also the first to pop (every other cell), the mutant behaves as the fix.
- **M14** — GC cell, drain at `early`: A fires and is re-armed, the loop ends, B has not fired: one result, (1).
  Cancellation cell: B never runs `clearInterval(A)`, so A is still active: (1). §4.6: one result, (1). The
  one-interval cells do not see it (the head after the re-arm is that re-arm).

**Mutants that are one of the above, not run separately** (stated so the comparison's mutants are enumerated):

- the stop's comparison non-strict (`>=` for `>`): the head never pops after `first_rearm` (§1.1), so the test is
  always true — M1;
- the comparison reversed (`<` for `>`): never true once a re-arm exists — M14;
- the key taken from the entry before its deadline is advanced (the popped entry's key): every later head pops after
  it — M14 in these cells;
- the update never made (`first_rearm` stays `None`) — M1;
- `!=` for `>` is not a mutant: the two agree because the head never pops after `first_rearm`. The plan asks for
  `>` so the stop reads as the order it is.

M6 replaces Rev 2.0's mutant of that number (the dropped `GcRoots` mark loop), whose subject no longer exists. M14
was PR-3's; its subject, the stop, is this PR's. The slice review's finding on Rev 3.0's M9 (its kill site was (1),
not (2)) is moot: that mutant is gone. M7 is the one "must survive" mutant; every other survivor falls under the
umbrella §5.1 survivor rule.

## §6. Other suites

`cargo test -p elidex-js --all-features`. No other test schedules an interval: `git grep -n -c setInterval -- crates`
at `01426656` lists, among test files, only `vm/tests/tests_timer.rs` (6) and `vm/tests/tests_timer_checkpoint_gc.rs`
(3). The stop acts only on a re-arm, so no other suite's drain changes. Before push: `cargo fmt --all`,
`mise run ci`, `/pre-push`.

## §7. 1000-line verdicts (`wc -l` at `01426656`; after = estimate)

| File | Now | After | Verdict |
|---|---|---|---|
| `vm/natives_timer.rs` | 496 | ~530 | under 1000 |
| `vm/tests/tests_timer.rs` | 287 | ~465 | under 1000 |
| `vm/tests/tests_timer_checkpoint_gc.rs` | 78 | ~135 | under 1000 |
| `engine.rs` | 829 | ~830 | under 1000 (comment only) |
| `crates/script/elidex-script-session/src/engine.rs` | 722 | ~724 | under 1000 (doc only) |

`vm/mod.rs` (2774 lines), `vm/init.rs` and `vm/host/abort_statics.rs` are not touched (Rev 3.0 touched all three),
nor are `vm/gc/roots.rs` and `vm/gc/collect.rs`. The first cadence PR to touch `vm/mod.rs` is PR-3, and the verdict
for that touch is PR-3 §8's.

## §8. Acceptance

`F` below is `crates/script/elidex-js/src/vm/natives_timer.rs`; `<head>` is the PR's head.

- **Nothing persists.** `git diff --stat <base>..<head>` lists exactly five files: `F`, the two timer test files,
  `crates/script/elidex-js/src/engine.rs` and `crates/script/elidex-script-session/src/engine.rs` (the last two with
  comment / doc lines only). So no field on `TimerEntry` or `VmInner`, no initialiser, no `vm/host/` line and no GC
  root is added.
- **The local.** `git grep -n -w first_rearm <head> -- crates/script/elidex-js/src` lists lines of `F` only, all
  inside `drain_timers`: the declaration, the stop's read and the update (and the comments that name it). Control
  for the form: `git grep -n -w head_ready 01426656 -- crates/script/elidex-js/src` lists `F:337`, `:341`, `:347`,
  all inside `drain_timers` (`:331-466`).
- **One comparison.** `Ord` and `PartialEq` for `TimerEntry` name no field:
  `git show <head>:F | sed -n '/^impl Ord for TimerEntry/,/^}/p' | /usr/bin/grep -v -E '^[[:space:]]*//' | /usr/bin/grep -c -E 'deadline|\.id'`
  → 0, and the same with `impl PartialEq for TimerEntry` → 0 (controls at `01426656`: 3 and 1). The update and the
  stop compare `TimerKey`s with `max` and `>` and name no field of the key (by reading the three `first_rearm` lines).
- **The stop is O(1)** (PM 1277 condition 4). The body of `drain_timers` has no iteration besides its own `loop`:
  `git show <head>:F | sed -n '/pub(crate) fn drain_timers/,/^    }$/p' | /usr/bin/grep -v -E '^[[:space:]]*//' | /usr/bin/grep -c -E '\.iter\(|\.iter_mut\(|\.into_iter\(|\.drain\(|\.retain\(|(^|[^[:alnum:]_])(for|while) '`
  → 0. Control, the same pipeline at `01426656` with `next_timer_deadline` in place of `drain_timers`: 1 (its
  `.iter()`, `F:287`); and with `drain_timers` at `01426656`: 0 (the base loop iterates nothing either, so the count
  must stay 0). The update is one `max` per re-arm.
- `/usr/bin/grep -n -i 'infinite\|wedge\|drift\|monotonic .deadline' crates/script/elidex-js/src/vm/natives_timer.rs`
  → 0 hits (control at `01426656`: `:66`, `:145`, `:442`, `:443`). Rev 3.0's alternative "cannot drift" matched
  nothing at base (the text is "callbacks don't / drift", split over `:442-443`).
- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 1 hit, the re-arm push (PR-2 removes it).
- `git grep -n -i 'all ready timers\|every expired' <head> -- crates/script` → 0 hits (control at `01426656`:
  `crates/script/elidex-script-session/src/engine.rs:100` and `crates/script/elidex-js/src/engine.rs:333`).
- §4 cells green; red-at-base records and the §5 table in the PR body; the `// Readers:` comment and the
  `#[cfg(any(test, feature = "engine"))] impl VmInner` gate unchanged; the `default` row green (no gate is added).
- The re-arm decision comment names step 4.2's open defect with PR-3 as its receiver (§2).
- At landing: umbrella §6's PR-1 items for the PM.
