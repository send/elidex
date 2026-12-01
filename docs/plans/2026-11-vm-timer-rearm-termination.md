# Timer re-arm termination — PR-1 (per-PR plan, cadence umbrella §5)

**Status**: Rev 4.5 (plan-review R2 folded, PM 1199; R2's focused re-checks folded, PM 1207; Rev 2.0: the step-4.2
fire order is PR-3's, PM 1212; Rev 3.0: D-2's mechanism was the generation stamp, PM 1222; `0c80d35c`: PM 1229's
interim note on §1.3, withdrawn below; Rev 4.0: the slice review at `0c80d35c` folded — D-2's mechanism is a
drain-local first re-arm, PM 1277; the step-4.1 / step-4.3 and step-6 defect wording; Rev 4.1: the D-2 focused
re-check at `c7e53641` folded, accepted by the PM (unnumbered reply 11-29, main-0a) — the swapped-repeat cell §4.7
and its mutant M15, the step-4.2 / step-4.3 split of the waits behind a re-arm (§1.3, §2, §3), the mutant MINs
(§1.1's update form, §4.8 and M16, §5, §8), and IMP-B ruled by PM 1286: `TimerKey`, its hand-written trait impls
and `TimerEntry::key` are items PR-1b gates of their own (§1.1; PM 1284 (1), which read them as no site, is
WITHDRAWN by PM 1286); Rev 4.2: clerical fold of the delta re-check (`535e0d17`) and PM 1288 — §1.3's third
bullet, and §8's `PartialOrd` hop and base / head split of the O(1) item; Rev 4.3: landing shape (S), user decision
via PM 1291 — §1.3 "Bound" states this tree's bound, and the landing-dependent sentences are un-suspended (§1.1,
§1.3, §3, §3.1, §8); **Rev 4.4 (PM 1296)**: the clock premise re-derived (umbrella §0.1 P2) — the stop cell §4.4 is
rebuilt as a real branch (i) instance (Rev 4.3's T, created in a microtask, started before R's re-run: branch (ii); the new T is created by another timer's callback), with
its mutants' kills re-derived (§5); the re-arm comment's cancellation cite is corrected (§1 item 3, §2) and §3's
cancellation rows with it; §7's `tests_timer.rs` estimate; the headline Rev, which Rev 4.3 left at 4.2, corrected;
umbrella §0.3); Rev 4.5 (PM 1303 / PM 1305): the umbrella's full re-review at `67d6e0ee` folded — §1.3's sentence on
what can still fire T before R points to the umbrella's one list of what stays open in step 4.2 (umbrella §1 Out);
no mechanism, cell or mutant changes; `957db69c` (PR-2 Rev 3.2's sibling edit): §1.3 "What the stop does to the
order" points to PR-2 §4.3b, which pins its floor-independence bullet on PR-2's tree; no mechanism, cell or mutant
changes; unnumbered, keyed to the PR-1 §4.4 focused re-check commit: Status line and §4.4 wording (T's second-drain due-ness stated as a reading tie with R′), no mechanism, cell or mutant changes. For a slice
re-review under the umbrella. Not ratified. Lane: VM P4. Slot: `#11-vm-timer-interval-cadence-restart` (owner VM P4).
Implementation order PR-1 → PR-2 → PR-3 (umbrella §5; PR-2 is `docs/plans/2026-11-vm-timer-rearm-clock.md`, PR-3
`docs/plans/2026-11-vm-timer-fire-order.md`). **Landing shape (S) stacked** (user decision via PM 1291; umbrella §5
"Landing shape"): this PR's PR is cut from `origin/main`; PR-2's PR has this PR's branch as its base and gets its
own full review; main receives both in one merge, and this PR is never merged to main alone (§1.3 "Bound").

## §0. Frame

**Umbrella**: `docs/plans/2026-11-vm-timer-interval-cadence-restart.md` (Rev 4.1). It holds the defect (§0), the
edge-matrix (§2), decision D-2 and its rejected options (§4), the order and the landing shape (§5), the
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

1. **The heap's key** in `vm/natives_timer.rs`: `TimerKey` (NEW) with its `Ord` and `PartialOrd` impls (NEW),
   `TimerEntry::key` (NEW, in an inherent `impl TimerEntry`), and `Ord` / `PartialEq` for `TimerEntry` (`:38-45`,
   `:52-56`) delegating to it (§1.1). No field is added to `TimerEntry`.
2. **`drain_timers`** (`vm/natives_timer.rs:331-466`): the local `first_rearm`, its update at the re-arm push
   (`:448-454`) and the stop in the readiness test (`:337-343`) (§1.1). The re-arm still goes to `timer_queue`, as
   at base.
3. **Doc / comment rewrites** (each site's cite string in §2):
   - `MIN_INTERVAL_REPEAT_MS` (`:63-69`): the floor is nesting defect (b), a defect against HTML timer
     initialization steps, step 6 (§2), with the receiver `#11-vm-timer-nesting-level-clamp` (replacing the
     unregistered "phase 4 primitive-wrapper polish" deferral); not a termination mechanism.
   - `schedule_timer`'s interval comment (`:144-149`): drop "cannot wedge `drain_timers`"; the floor is that defect,
     termination is the drain's stop.
   - `drain_timers`' doc (`:311-312`): a drain fires each interval at most once, so entries that are due can remain
     after it; it ends at the first re-arm it made while the keys of live entries are distinct, which the id-wrap
     defect can break (`#11-vm-timer-id-wrap-collision`; §1.1 "Distinct keys"). PR-3's `seq` key removes that
     condition, and PR-3 drops the qualifier (PR-3 §1 item 3).
   - the peek comment at the loop head (`:334-336`): the stop.
   - the re-arm comment (`:430-443`): the termination statement; its cancellation sentence is corrected (§2: a
     cancellation from a microtask is the step-9.9/9.10 check, not the next task's); its last sentence ("We keep the
     monotonic `deadline + repeat` cadence so callbacks don't drift") becomes a statement of the deviation that names
     this slot and PR-2 as the receiver, and the comment gains the fire-order sentence that names step 4.2's open
     defect with this slot's PR-3 as its receiver (CLAUDE.md "TODO 先送り禁止": the receiving side is named where the
     deferral is written).
   - the `tests_timer_checkpoint_gc.rs` module doc (`:23-24`): the reason the first drain does not re-fire becomes
     D-2's structural statement ("an entry re-armed by a drain is not fired by that drain").
   - the string-handler comment in `schedule_timer` (`:113-117`): one sentence naming the receiver
     `#11-vm-timer-string-handler-dynamic-code` (umbrella §3 step-9.8 row), as the `:63-69` rewrite names its slot
     (One issue one way: both deferral notes of the file carry their receiver; R2 F7). Its "§8.7 step 1" cite is left
     as it is: it stays in the CS lane's population (umbrella §1.1, CS-lane row).
   - the two caller contracts the stop makes false (slice review A3): the `ScriptEngine::drain_timers` trait doc,
     "Drain and execute all ready timers." (`crates/script/elidex-script-session/src/engine.rs:100`), and the
     implementation's comment, "fire every expired setTimeout/setInterval callback" (`engine.rs:333-341`). Each
     becomes: one call fires each interval at most once, so ready timers can remain for the next call (termination
     only; where the call ends is `drain_timers`' doc). No code of either file changes.
4. **Cells**: the helper, the three re-derived catch-up cells, the GC and cancellation guards, the two two-interval
   cells, the self-clearing cell and the stop cell (§4).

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

- **The key.** `TimerKey` (NEW) is a struct of the fields the heap orders by — `deadline` and `id` — declared
  `#[derive(Clone, Copy, PartialEq, Eq)]` (the derived equality is the base `PartialEq for TimerEntry`'s, field by
  field), with two hand-written impls: `impl Ord for TimerKey`, the comparison `Ord for TimerEntry` has at base,
  moved to it unchanged, and `impl PartialOrd for TimerKey` (`Some(self.cmp(other))`, as the base `PartialOrd for
  TimerEntry`). `TimerEntry::key(&self)` (NEW, in an inherent `impl TimerEntry` block) builds it, and `Ord` / `PartialEq` for `TimerEntry` become `self.key().cmp(&other.key())` /
  `self.key() == other.key()`. So the heap and the stop share one comparison, and it is written once.
  Lens: 設計優先 — the existing `Ord` is on `TimerEntry`, and a value outside the heap can use it only as a copied
  entry, which would carry the callback's `ObjectId` and the args outside every root (the a×c class), so the part
  `Ord` reads is factored out; One issue one way — one comparison for the heap and the stop, where a second,
  hand-written `(deadline, id)` test in the drain would have to follow every change of `Ord` (PM 1277 condition 1).
  No principle picks the copied entry or the hand-written test.
- **The local.** `drain_timers` declares `first_rearm: Option<TimerKey>`, `None`, before the loop. It is the key of
  the re-arm that pops before every other re-arm this drain has pushed.
- **The update.** At the re-arm push — in the not-cancelled branch, after the cancellation re-check — the drain
  takes the new entry's key (`TimerEntry::key`, on the entry it is about to push) and keeps the one of it and
  `first_rearm` that pops before the other, in this form:
  `first_rearm = Some(match first_rearm { None => key, Some(f) => f.max(key) });` — `TimerKey`'s `Ord::max`, one
  comparison per re-arm, O(1). Not `first_rearm.max(Some(key))`: `Option`'s `Ord` puts `None` below every `Some`,
  so that form's `min` mutant would keep `None` for ever and degenerate to M1 (no stop) instead of testing the
  comparison (M9, §5).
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

**Items PR-1b gates** (PM 1286; umbrella §1.1 holds the program's list). This PR adds no field to `TimerEntry` or
`VmInner`, no counter and no initialiser (PM 1277 condition 5; Rev 3.0's stamp field, drain counter and init do not
exist), and `first_rearm` is a local inside the already gated `impl VmInner` (`:267`). It does add items that
PR-1b's surface gate (PM 616 (3) / 617) must name and act on, because in Rust a `#[cfg]` on `struct TimerEntry`
removes neither the separate struct `TimerKey` nor its impls — they would survive, dead in `default` — and the
inherent `impl TimerEntry { fn key }` stops compiling once the type is gated out. The items, all in
`crates/script/elidex-js/src/vm/natives_timer.rs`:

1. `struct TimerKey` (its derived `Clone`, `Copy`, `PartialEq`, `Eq` go with the struct's own gate: a `#[cfg]` on
   an item removes it before its derives expand);
2. `impl Ord for TimerKey`;
3. `impl PartialOrd for TimerKey`;
4. the inherent `impl TimerEntry` block holding `fn key`.

They take no gate in this PR while `TimerEntry` has none (ungated today, like the struct and its trait impls, which
read them). Whichever of PR-1b and this PR lands later puts them under the PR-1b gate (PM 1207's rule, applied to
this PR's items by PM 1286): if PR-1b is on the base this PR has at the stacked landing (umbrella §5), this PR
gates the four itself, beside `TimerEntry`'s own gate; otherwise the PM tells L3 at the stacked landing (umbrella §6). PM 1284 (1)'s reading — that they were part of
the entry type's definition, not a site, and that a gate on `TimerEntry` took them with it — is WITHDRAWN by
PM 1286: it was false in Rust.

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

**Which wait is which** (slice review A4 IMP-1; D-2 focused re-check IMP-A; PR-3 §4.0 words it the same way). Run
steps after a timeout has three waits: step 4.1 (its own milliseconds), step 4.2 (until the invocations with the same
orderingIdentifier that started before it and whose milliseconds are ≤ its own "have completed") and step 4.3 (an
optional implementation-defined further wait) (`webref body html run-steps-after-a-timeout`). Behind a held re-arm R
they divide as follows.

- **The re-arm's own hold** is VM-defined (termination), not step 4.3. The re-arm stands for a new invocation of run
  steps after a timeout (timer initialization steps, step 9.11 → step 13 → run steps after a timeout, step 2): its
  step-4.1 wait of `repeat` starts when the re-run starts, after the callback and its microtasks, so at the drain's `now` it has not
  elapsed, and holding the re-arm lies within that wait. The re-arm is due at `now` only through the
  `entry.deadline + repeat` anchor, the step-2 deviation this slot names with PR-2 as its receiver. (With a 0 ms
  repeat, which the floor excludes today, the wait is empty and the hold is that invocation's own step 4.3.)
- **An entry that started before R's re-run** (step 4.2 relates nothing of it to R's re-run, which started after
  it): its wait behind R is its own invocation's step 4.3 — lateness, never earliness.
- **An entry T that started after R's re-run, and against which R's re-run meets the step-4.2 condition** (R's
  milliseconds ≤ T's; PR-3 §4.0): T waits by its own step 4.2 until R's re-run has completed, which is the order the
  stop gives (branch (i), below). That part is required, not a further wait. Only the time T waits past R's
  completion is T's own step 4.3.
- **An entry T that started after R's re-run, against which R does not meet the condition**: as an entry that started before the re-run —
  step 4.2 orders nothing between them, and T's wait behind R is its own step 4.3.

**Branch (i)** (PR-3 §4.0; PM 1222). Rev 2.0's pending list kept a due re-arm R outside the heap while a timer T,
started after R's re-run and due in the same drain, fired. Now R's re-arm is in the heap: if `Ord` puts it before T,
the drain ends at it and T waits with it — by step 4.2 where R meets the condition against T (the third bullet
above). `Ord` puts R first wherever the recorded deadlines do: T's deadline is its
start plus its recorded delay, and a tie goes to R's older `id` (T, first scheduled after R's re-run, has the newer
one until `next_timer_id` wraps, §1.1 "Distinct keys"). What can still fire T before R is not a wait: it is
the residue of recorded values in umbrella §1 Out's one list of what stays open in step 4.2 — nesting defects
(a) / (b), `#11-vm-timer-nesting-level-clamp`, and the `long` conversion, `#11-webidl-integer-conversion-canonical`
(the list's two open inputs concern where a re-run's start is read, which this tree does not read) — and the
tie-break itself, which is PR-3's.

**Bound** (what the stop can hold back, per tree).

- **On this PR's tree alone: unbounded — so this tree never reaches main alone** (the one statement of this bound;
  PM 1277, which withdrew PM 1229 reading 2; landing shape (S), user decision via PM 1291). For a drain period P
  greater than the repeat r, the interval fires once per drain, its re-arm at `entry.deadline + repeat` falls
  further behind real time with every drain and stays the head, and every due entry ordered after it waits: the
  lateness is (P/r − 1)·t, where t is the time the interval's recorded deadlines have advanced (r per fire), with no
  upper bound. P > r holds for the worker and service-worker loops whenever r is below their period (they wait a
  fixed 16 ms between drains, `vm/worker_thread.rs:214`, `vm/sw_thread.rs:235-240`) and for the content shell
  whenever its turn period exceeds r. Base fires every entry due at the drain's `now` within that drain (the
  catch-up burst included), so this is a regression from base on a core supported surface. In spec terms it is still lateness — run steps after
  a timeout, step 4.3 has no upper bound — so the defect is the lost bound, not a violation of step 4.3. The order
  in which entries fire is the base's order within one drain, cut at each interval fire; what is unbounded is how
  late they fire. Therefore PR-1's tree never reaches main alone: under (S) main receives PR-1 and PR-2 in one merge
  (umbrella §5 "Landing shape"), so main goes from base directly to PR-2's tree, whose bound is the next bullet.
- From PR-2 on the re-arm deadline is `rearm_start + repeat`, and in the shell every reading taken during a drain is
  ≥ the drain's `now` (`engine.rs:344`, `vm/worker_thread.rs:227`, `vm/sw_thread.rs:475` pass `Instant::now()` taken
  at the call). While the 4 ms floor stands, or from PR-3 on, an entry that is due when the drain starts is then
  ordered before every re-arm the drain makes and is never held. The condition matters: once the floor is lifted, a
  0 ms re-arm's deadline is its `rearm_start`, which can equal `now` on a reading tie, and on PR-2's tree an entry
  whose deadline is exactly `now`, with a newer `id` than that interval, then pops after the re-arm and is held; PR-3's `seq` puts it
  first (it started before the re-run). Only a timer started during the drain, after a re-run, can otherwise be
  held, and for one drain. While the floor stands the re-arm's deadline is ≥ `now + 4 ms`, so in the shell the head
  that ends a drain is not due anyway; the stop acts under a test's `now` ahead of real time and, in the shell, once
  the nesting slot lifts the floor. Like termination, the order does not rest on the floor. PR-2 §4.3b pins this bullet on PR-2's tree (an entry due when the drain starts, behind an interval whose recorded deadline lags a real `now` by more than its repeat, fires in that drain).

**Consequences on the umbrella's text** (made in the umbrella):

- Umbrella §1 Out, "Timers created during a drain still fire in the same drain when due": now "… when due and
  ordered before every re-arm the drain has made". PM 987 framed that bullet (it scopes the structural guarantee to
  re-arms); PM 1220 accepted the narrowing with the condition that the review treats it as a change to that bullet;
  PM 1222 moves the stop, and with it the narrowing, to this PR. It lands with this PR, at the stacked landing
  (umbrella §5, §6).
- Umbrella §4 D-2: the mechanism and the rejected stamp, pending list, unrooted `Vec` and snapshot.
- Umbrella §2 (a), (b), (c), a×b, a×c, b×c, c×d, c×e and the `next_timer_deadline` paragraph.

## §2. Cite strings per new or rewritten site (R1 A4-3)

| Site | Cite it carries |
|---|---|
| `TimerKey` doc and `TimerEntry::key` doc (NEW) | no spec cite (VM-defined): the fields the heap orders by, and the one comparison for the heap and for the drain's stop. No claim that a gate on `TimerEntry` covers them (they are items of their own, §1.1). Worded so it holds in every configuration the type compiles in, with `VmInner::drain_timers` as a plain code span, not an intra-doc link, as `current_timer`'s doc does (`vm/mod.rs:2627-2629`) (the PM 662 class; R2 F2). The comparison's own comment (`:35-37`) moves with it, unchanged (PR-3 rewrites it) |
| the stop (the loop's readiness test and its peek comment, `:334-343`) and the `first_rearm` local | VM-defined, stated as such (termination): a drain does not fire a re-arm it made; it ends at the first one while the keys of live entries are distinct, which the id-wrap defect can break (receiver `#11-vm-timer-id-wrap-collision`; PR-3's `seq` key removes the condition and PR-3 drops this clause). The held re-arm is a new invocation of "HTML §8.7 run steps after a timeout" (timer initialization steps, step 9.11 → step 13): its step-4.1 wait has not elapsed, and it is due only through the previous-deadline anchor (the step-2 deviation, this slot, PR-2). For the due entries ordered after it, as §1.3 divides them: an entry that started after the re-run and against which the re-run meets the condition (milliseconds ≤ its own) waits by its own "run steps after a timeout, step 4.2" until the re-run completes — the order the stop gives — and only its wait past that completion is its own step 4.3; every other entry behind it waits by its own step 4.3 (lateness) |
| the re-arm decision comment (`:430-443`) | keeps "HTML §8.7 timer initialization steps, 9.9–9.12" and **corrects the cancellation sentence** — the base text sends every cancellation made during the checkpoint to "the next task's step 9.2/9.3 (after the 9.11 re-arm)". Planned text: a `clearInterval` from the callback, or from a microtask it queued, is the step-9.9/9.10 check itself, because that microtask checkpoint runs inside step 9.7 ("Web IDL §3.12 invoke a callback function", step 13.2 → "HTML §8.1.4.4 clean up after running script", step 3); a `clearInterval` from a task the per-fire checkpoint drains afterwards comes after the step-9.11 re-run in the spec, which honours it at the next task's step 9.2/9.3; the VM folds both into this one re-check — same observable result, no further fire; states the update of `first_rearm` and that the entry is not fired by this drain — VM-defined (termination), within the new invocation's step-4.1 wait as the stop's row states it, not step 4.3; names the fire order as a **defect against the spec** ("run steps after a timeout, step 4.2") as PR-3 §4.0 states it for this tree — the in-callback order, branch (ii), a defect at base — with its receiver, this slot's PR-3 (`docs/plans/2026-11-vm-timer-fire-order.md`), not the nesting slot (R2 F5; PM 1212); names the remaining deviation (time anchored on the previous deadline; HTML run steps after a timeout, step 2) with this slot and PR-2 |
| the string-handler comment (`:113-117`) | the receiver `#11-vm-timer-string-handler-dynamic-code` only; no new spec cite (the step cite is the CS lane's) |
| `MIN_INTERVAL_REPEAT_MS` doc (`:63-69`) | a **defect against the spec**, "HTML §8.7 timer initialization steps, step 6" (the 4 ms clamp applies when nestingLevel is greater than 5; nestingLevel, steps 4 and 10–11, is not tracked): the floor is applied to every re-arm unconditionally, and a nested first schedule gets no clamp. Receiver `#11-vm-timer-nesting-level-clamp`. States that the floor is not a termination mechanism |
| `schedule_timer` interval comment (`:144-149`) | the same defect against "step 6", by pointer to the constant's doc; no termination claim |
| `drain_timers` doc (`:311-312`) | no new spec cite; the one-fire-per-drain rule and the stop as VM-defined; ready entries can remain after a drain |
| `ScriptEngine::drain_timers` trait doc (`crates/script/elidex-script-session/src/engine.rs:100`) and the implementation's comment (`engine.rs:333-341`) | no new spec cite (the comment's "WHATWG HTML §8.7" stays): one call fires each interval at most once; ready timers can remain for the next call |

Every step number above was read with `webref body html timer-initialisation-steps`,
`webref body html run-steps-after-a-timeout`, `webref body webidl invoke-a-callback-function` and
`webref body html clean-up-after-running-script` (section numbers by `webref dfn`). The other `§8.7 step N` cites of the file are the CS lane's (umbrella
§0.2). The name "nesting defect (b)" for the floor (and "(a)" for the missing clamp on a nested first schedule) is
the program's one name for this deviation: PR-3 §4.0 defines both, and the code comments state the defect without
the memo's letter.

## §3. Spec coverage map

The umbrella's §3 rows this PR touches (labels and anchors as there).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.9–9.10 | id cleared during the handler or by a microtask it queued (both inside step 9.7; umbrella §0.1 P2) | folded re-check at the decision (`:445`), unchanged; the not-cancelled branch pushes to `timer_queue` and updates `first_rearm` (the update is after the re-check: a cancelled re-arm leaves `first_rearm` as it was; §4.8, M16) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 9.2–9.3 (next task) | id cleared after the re-run started: by a task the per-fire checkpoint drains after the microtasks, or by a later fire of the same drain after the re-arm | the first: the same folded re-check, unchanged (the entry is still in `current_timer`; same observable result, no further fire). The second: the entry is in `timer_queue`, lazily cancelled, and is skipped at its pop in a later drain (`:348-361`) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, step 9.11 | repeat true → re-run with previousId = id | the re-arm push (`:448-454`); its key goes into `first_rearm` (NEW, a local); id kept in `active_timer_ids`; time `entry.deadline + repeat` unchanged (PR-2) | ✓ | yes |
| WHATWG HTML §8.7 Timers | timer initialization steps, steps 5–6 | nestingLevel > 5 and timeout < 4 → 4 | `MIN_INTERVAL_REPEAT_MS` doc only (value and use unchanged): nesting defect (b), named as a defect against step 6 (§2) | ✗ (out, umbrella §1.1) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.1 | wait until milliseconds have passed | the held re-arm: a new invocation whose wait of `repeat` has not elapsed at `now`; the stop keeps it for a later drain (VM-defined, termination). It is due at `now` only through the step-2 deviation (`entry.deadline + repeat`; PR-2) | ✗ (the step-2 anchor; PR-2) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.2 | ordering among same-orderingIdentifier invocations (condition and branches: PR-3 §4.0) | a pointer: the row is PR-3 §3's and its owner is PR-3. This PR's effect, as PR-3 §4.0 states per tree: branch (i) is closed by the stop (§1.3: a later-started entry the re-run meets the condition against waits by this step until the re-run completes); branch (ii) is unchanged from base — an open defect against the spec, receiver PR-3, named in the decision comment (§2); branch (iii) holds as at base, up to the residue | ✗ (open in (ii); PR-3) | yes |
| WHATWG HTML §8.7 Timers | run steps after a timeout, step 4.3 | optional further implementation-defined wait | the due entries ordered after a held re-arm wait with it (§1.3 "Which wait is which"): an entry that started before the re-run, or after it with no step-4.2 relation to it, waits by its own step 4.3; an entry that started after the re-run and against which the re-run meets the condition waits by its step 4.2 until the re-run completes (the step-4.2 row; branch (i)), and only its wait past that completion is its own step 4.3. Not the re-arm's own hold (the step-4.1 row). How long that wait can be: §1.3 "Bound" | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | step 2.8 | microtask checkpoint after each task | `drain_timer_fire_checkpoint`, unchanged by this PR (which of its parts stands for which spec step is umbrella §3's); the entry stays in `current_timer` through the whole function (#681); earlier re-arms of the drain are in `timer_queue`, a root, through later checkpoints | ✓ | yes |

**Breadth**: K=1 spec, M=8 rows. **Split decision**: single PR (a slice under the umbrella). Rev 3.0's step-13 row
is gone: no construction changes (it had also listed `AbortSignal.timeout` under HTML's step 13; that construction
is DOM's `timeout(milliseconds)` method steps, step 3, `webref body dom dom-abortsignal-timeout`, and PR-3 §3 has
its row).

### §3.1 User-input touch audit

Umbrella §3.1. This PR removes the catch-up burst (one fire per drain per interval). The stop's own cost does not
grow with the number of timers a page creates (§1.1: O(1) per head, one comparison per re-arm; §8). That is a
statement about the stop only: each drain the content shell plans is preceded by `next_timer_deadline`, which scans
the heap (`:285-291`, O(n), as at base), and on this PR's tree alone a late interval takes one drain per fire, so
the scans multiply with the fires a late drain used to batch — part of why this tree never reaches main alone
(§1.3 "Bound").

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
globalThis.r = setInterval(function () { seen.push('R'); }, 10);
globalThis.x = setTimeout(function () {
  seen.push('X');
  globalThis.t = setTimeout(() => { seen.push('T'); }, 10);
}, 10);
```

**Rebuilt in Rev 4.4** (PM 1296). Branch (i) needs a T that starts after R's re-run and is due in the drain that
re-ran R. A timer created by R's own callback, or by a microtask that callback queues, does not qualify: it starts
before the re-run, because the microtask checkpoint is inside timer initialization steps, step 9.7 (umbrella §0.1 P2).
That is branch (ii), where step 4.2 orders T first. Rev 4.3's cell created T in such a microtask and asserted `R,R`,
so it was labelled (i) and pinned the order of a (ii) instance the wrong way round (PR-3 R1, A4 CRIT). Here T is
created by the callback of another timer, X, which fires after R in the same drain: X's task runs after R's task, so
after R's re-run.

Read `early = Instant::now()` before the script and force R and X to `early` (umbrella §5.1 "Forcing deadlines"). Let
`far = early + 60 s`. Drain at `far`: R pops first (equal deadlines, the older `id`), fires, and is re-armed strictly
after `early` on either clock (`early + 10 ms` here), so X, at `early`, is the next head and fires; its callback
creates T with deadline `t_T + 10 ms`, `t_T ≥ early`. R's re-arm is not after T's deadline, and a tie goes to R's
older `id`, so R's re-arm is the head; it is the drain's first re-arm, and the drain ends at it. Assert (1) exactly
two results, (2) `seen.join(',') === 'R,X'`, (3) `timer_deadline(r)` and `timer_deadline(t)` are both `Some`. Then
drain at `timer_deadline(r)`, read after the first drain, and assert (4) `seen.slice(0, 3).join(',') === 'R,X,R'`: R's
re-run fires before T. T is due in the second drain only on a reading tie with R′ (umbrella §5.1: not asserted).

This is branch (i): R's re-run started before T and meets step 4.2's condition against it (10 ≤ 10); T is due at
`far`, in a run shorter than a minute; and R cannot fire again in the drain that re-ran it. The stop makes T wait with
R.

**Red at base** on (1): the base fires R about 6000 times in the first drain (and X, and T).

The assertions hold on every tree of the program. Under PR-2 R's re-arm is at `rearm_start + 10 ms`: strictly after
X's forced `early`, so X still fires, and not after T's deadline, because T starts in X's callback, after R's read. A
tie goes to R (`id`: T's is the newer; `seq` under PR-3: R's is taken in R's own checkpoint, before X fires). If R's
re-arm is not due at `far` the drain ends at it all the same, by its deadline. No assertion depends on how long the
test ran.

**The O(1) stop** is pinned in two parts: this cell, §4.6, §4.7, §4.8 and the mutants M9, M13, M14, M15 and M16 pin
what the stop does (it ends the drain at the first re-arm the drain made, and only there); that it iterates nothing is
a mechanical check with a control (§8).

**The 0 ms variant, for the nesting slot.** What the nesting slot owes when it lifts the floor, and why, is stated
once in PR-3 §4.0 c×f; this paragraph only specifies the variant it names. It is this script with `setInterval(…, 0)`
for R and `setTimeout(…, 0)` for T (X keeps any delay: its deadline is forced), added by the nesting slot when it
lifts the floor, on a tree that has PR-2's clock. R and X are forced to `early` as here, and the test spins until
`Instant::now() > early` before the first drain, so that R's 0 ms re-arm, at its `rearm_start`, is strictly after X's
forced deadline and X fires. Expected then: after the first drain at `far`, two results and `seen` is `'R,X'` (R's
re-arm is at its start reading, T's at a later or equal one, a tie to R); under M6 (§5: no stop, R's re-arm set aside
outside the heap, so after X the head is T, which fires, and then the heap is empty) it is `'R,X,T'`. While the floor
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
is the reverse of the order they were made in, so it pins which re-arm `first_rearm` holds (M9, M13). Its mirror,
§4.7, makes them in pop order; each cell kills a mutant the other cannot see.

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

### §4.7 Two intervals in a late drain — the first re-arm made pops first (`each_interval_fires_once_when_the_first_re_arm_made_pops_first`, NEW, `tests_timer.rs`; umbrella §2 c×e; D-2 focused re-check IMP-1)

§4.6 with the repeats swapped, so the re-arm made first is also the one that pops first, and a later re-arm that
does not pop first must not displace it (M15).

Read `early = Instant::now()` before the script. Schedule interval A with 10 ms, then B with 20 ms; each callback
pushes its letter to `seen`. Force both deadlines to `early` (umbrella §5.1). Drain at `early + 35 ms`: A pops first
(equal deadlines, the older `id`), fires, and is re-armed at A′ = `early + 10 ms`; `first_rearm` is A′. B, at
`early`, pops strictly before A′ and fires; B′ = `early + 20 ms`. The update keeps A′ (it pops before B′). The head is
A′, which does not pop strictly before `first_rearm`: the drain ends. Assert (1) the drain returned exactly two
results, (2) `seen.join(',') === 'A,B'`, (3) `timer_deadline` is `Some` for both ids.

**Red at base** on (1): six results (`A,B,A,A,B,A`: A at `early`, B at `early`, A at `+10`, then A and B at `+20` (a
tie to A's older `id`), A at `+30`; the heads at `+40` are not due).

The assertions hold on every tree of the program. On PR-2's clock A′ is at `rearm_start_A + 10 ms` with
`rearm_start_A ≥ early`, strictly after B's forced `early`, so B fires; B′ is at `rearm_start_B + 20 ms` with
`rearm_start_B ≥ rearm_start_A`, so A′ pops strictly before B′ and is `first_rearm`; the drain ends at A′ (by the
stop if it is due at `early + 35 ms`, by its deadline if not). On PR-3's tree the same, with the `early` tie going to
A's older `seq` (A is created first). Either way two results, `A,B`, both in the queue. The mutant run is on this
PR's tree.

### §4.8 An interval that clears itself holds nothing back (`an_interval_cleared_in_its_callback_holds_back_nothing`, NEW, `tests_timer.rs`; umbrella §2 b×c)

Pins where the update is made: after the cancellation re-check, on the push (M16). Green at base (a regression guard).

```js
globalThis.seen = [];
globalThis.a = setInterval(function () { seen.push('A'); clearInterval(a); }, 10);
globalThis.b = setTimeout(function () { seen.push('B'); }, 10);
```

Read `early = Instant::now()` before the script. Force A to `early` and B to `early + 15 ms` (umbrella §5.1). Drain
at `early + 35 ms`: A fires and clears itself; the re-check at the decision drops it, so nothing is pushed and
`first_rearm` stays `None`. B is the head, due, and fires. Assert (1) the drain returned exactly two results, (2)
`seen.join(',') === 'A,B'`, (3) `timer_deadline(a)` and `timer_deadline(b)` are `None`, (4) A's id is in neither
`active_timer_ids` nor `cancelled_timers` (as §4.2's clearing cell).

The assertions hold on every tree of the program: nothing is re-armed, so neither the re-arm time (PR-2) nor the
tie-break (PR-3) is read. The mutant run is on this PR's tree, where the dropped re-arm's key would have been
`early + 10 ms`, before B's forced deadline.

## §5. Mutation checks (umbrella §5.1 rule)

The kill is the first assertion the mutant fails, numbered as in §4. Each was derived by running the cell's script
by hand against the mutant on this PR's tree (re-arm time `entry.deadline + repeat`); the derivation is below the
table. The mutants are of the min rule (§1.1): M9 and M13 of Rev 3.0 (the stamp's value, the stamp's comparison)
have no subject any more, and their numbers are reused.

| # | Mutant | Expected kill (first failing assertion) |
|---|---|---|
| M1 | no stop: the readiness test does not consult `first_rearm` (the base's loop) | §4.2 first cell (1): 4 fires. Also the other two §4.2 cells, §4.6 (1) and §4.7 (1) (six results each) and §4.4 (1) |
| M6 | the base loop with no stop, and each re-arm set aside in a drain-local `Vec` (not in `timer_queue`, no root) that is pushed to the heap after the loop (Rev 2.0's list without its root; `first_rearm` is not read) | §4.3 GC cell (3): A's callback was collected, no third `A`. §4.4 (1): T fires in the first drain, three results (T is due at `far` in a mutant run shorter than a minute: a property of that run, not of an assertion under the fix) |
| M7 | `MIN_INTERVAL_REPEAT_MS = 0` | must **survive**: §4.2 zero-delay cell still green (termination without the floor) |
| M8 | #681's mutant (take the entry from `current_timer` before the checkpoint) | §4.5 cell |
| M9 | the update keeps the re-arm that pops last instead of the one that pops first: `Some(f) => f.min(key)` for `f.max(key)` in §1.1's form | §4.6 (1): six results. Also §4.7 (1): six results |
| M13 | `first_rearm` is set by the drain's first re-arm and never replaced (`Some(f) => f`) | §4.6 (1): three results |
| M14 | the loop ends as soon as the drain has re-armed anything (not only when its first re-arm is the head) | §4.3 GC cell (1): B does not fire, one result. §4.3 cancellation cell (1): A is still in `active_timer_ids`. §4.4 (1), §4.6 (1) and §4.7 (1): one result |
| M15 | the update replaces without comparing, so `first_rearm` keeps the last re-arm made (`first_rearm = Some(key)`) | §4.7 (1): three results (A fires twice in one drain) |
| M16 | the update is made before the cancellation re-check, so a re-arm the re-check drops still sets `first_rearm` | §4.8 (1): one result |
| M17 | the stop's comparison non-strict (`>=` for `>`) | §4.2 first cell (1): two fires |

**Derivations** (A, B as in each cell; X′ is X's re-arm; "before" is pop order).

- **M1** — §4.2 first cell, drain at `d + 35 ms`: with no stop the interval fires at `d`, `d + 10`, `d + 20`,
  `d + 30`; assertion (1) expects count 1.
- **M6** — GC cell: A′ sits in the unrooted `Vec` while B's checkpoint collects, so A's callback and `{ tag }` are
  gone; (1) and (2) still hold (two results, the flag consumed), and the second drain cannot push a third `A`: (3).
  §4.4: R′ is not in the heap; X fires and creates T, and T (due at `far`) is then the head and fires: three
  results (`R,X,T`), (1).
- **M7** — zero-delay cell with a 0 ms repeat: the re-arm is at `d`, due at `d + 1 s`; it is `first_rearm`, the head
  does not pop strictly before it, the drain ends with one result. Each drain the same: green.
- **M9** (in §1.1's form, `Some(match first_rearm { None => key, Some(f) => f.min(key) })`; `min` in `TimerKey`'s
  `Ord` is the key that pops last) — §4.6, `E = early`, drain at `E + 35 ms`. A fires; A′ = `E + 20`, the first key.
  B fires (before A′); B′ = `E + 10`; `min(A′, B′)` is A′. B′ is due and before A′: fires (third result) — (1) fails
  here. The run goes on: B″ = `E + 20` (newer `id` than A′), `min` keeps B″; A′ pops before it and fires; A″ =
  `E + 40` is kept; B″ fires, B‴ = `E + 30`; B‴ fires, B⁗ = `E + 40` (the `min` is B⁗, the newer `id`); the head A″ is
  not due. Six results (`A,B,B,A,B,B`), as at base. §4.7: A′ = `E + 10`, then B′ = `E + 20` is kept (it pops last);
  A′ pops before it and fires (third result) — (1) fails — and the run likewise reaches six results. In the cells
  with one interval, and in §4.3's (where the second drain's re-arms are not due), the mutant behaves as the fix.
  Had the update been written `first_rearm.max(Some(key))`, its `min` mutant would be `first_rearm.min(Some(key))`,
  which is `None` at every step (`None < Some`): it would be M1, not a test of the comparison — so §1.1 fixes the
  form.
- **M13** — §4.6: `first_rearm` stays A′ = `E + 20`. B′ = `E + 10` is due and before A′: fires (third result) —
  (1) fails. Its re-arm is `E + 20` with the newer `id`, so A′ is then the head and the drain ends: three results.
  Wherever the first re-arm made is also the first to pop (every other cell, §4.7 included: there `first_rearm` stays
  A′, which is right), the mutant behaves as the fix. So §4.6 is needed for M13 and §4.7 for M15.
- **M14** — GC cell, drain at `early`: A fires and is re-armed, the loop ends, B has not fired: one result, (1).
  Cancellation cell: B never runs `clearInterval(A)`, so A is still active: (1). §4.4 (X never fires), §4.6 and
  §4.7: one result, (1). The
  one-interval cells do not see it (the head after the re-arm is that re-arm).
- **M15** — §4.7, drain at `E + 35 ms`: A fires, A′ = `E + 10`, `first_rearm` = A′. B fires, B′ = `E + 20`, and the
  mutant sets `first_rearm` = B′. A′ pops strictly before B′ and is due: A fires a second time in the drain (third
  result) — (1) fails, and at-most-once is broken. A″ = `E + 20` replaces `first_rearm`; the head is A″ (the tie with
  B′ goes to A's older `id`), equal to `first_rearm`: the drain ends with three results (`A,B,A`). §4.6: A′ =
  `E + 20`, then B′ = `E + 10` replaces it — B′ is also the right key there, so the mutant behaves as the fix; that is
  why §4.6 alone missed it. The one-interval cells and §4.3 (their second re-arm is not due in the drain) do not see
  it.
- **M16** — §4.8, drain at `E + 35 ms`: A fires and clears itself; the mutant sets `first_rearm` to the key the
  dropped re-arm would have had, `E + 10 ms` with A's `id`, then the re-check drops it. B, at `E + 15 ms`, does not
  pop strictly before that key: the drain ends with one result — (1). Termination is not at stake (every pushed
  re-arm still pops after `first_rearm`); what the mutant adds is lateness for B. Every other cell keeps it as the
  fix: their cancelling fires either have nothing due behind them (§4.2's clearing cell) or cancel a re-arm already
  pushed (§4.3's cancellation cell). §4.8 is added for it (a cheap cell; the survivor rule, umbrella §5.1, accepts no
  survivor, and a survivor here would leave the update's place unpinned).

- **M17** — a mutant of its own, not M1 (Rev 4.0 listed it as M1 by the argument that the head never pops after
  `first_rearm`; that argument assumes the stop, so it was circular). Under `>=` the drain fires the head whose key
  equals `first_rearm` — its first re-arm — once, and stops at the next one: on §4.2's first cell, drain at
  `d + 35 ms`, A fires at `d`, A′ = `d + 10` is fired as the equal key, and A″ = `d + 20` pops after the key kept,
  A′'s: two fires, (1). §4.2's zero-delay cell keeps the floor (repeat 4 ms) and likewise sees two fires at its (1).
  With a 0 ms repeat (the floor lifted, M7's tree) it would not terminate: each re-arm has the key of the one it
  replaces (`deadline + 0`, the same `id`), so it is fired as equal for ever.

**Mutants that are one of the above, not run separately** (stated so the comparison's mutants are enumerated):

- the comparison reversed (`<` for `>`): never true once a re-arm exists — M14;
- the key taken from the entry before its deadline is advanced (the popped entry's key): every later head pops after
  it — M14 in these cells;
- the update never made (`first_rearm` stays `None`) — M1;
- `!=` for `>` is not a mutant: the two agree because the head never pops after `first_rearm`, and that holds under
  `!=` itself (the entry with `first_rearm`'s key is the maximum of the drain's re-arms and stays in the heap until a
  pop, which `!=` refuses for it, so the head is never below it). The plan asks for `>` so the stop reads as the
  order it is.

M6 replaces Rev 2.0's mutant of that number (the dropped `GcRoots` mark loop), whose subject no longer exists. M15
and M16 are new in Rev 4.1 (D-2 focused re-check IMP-1 and MIN 4), and so is M17's number (it was listed as M1).
M14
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
| `vm/tests/tests_timer.rs` | 287 | ~600 | under 1000 |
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
- **The stop is O(1)** (PM 1277 condition 4). The body of `drain_timers` has no iteration besides its own `loop`.
  The pipeline, `P(fn, rev)`:
  `git show <rev>:F | sed -n '/pub(crate) fn <fn>/,/^    }$/p' | /usr/bin/grep -v -E '^[[:space:]]*//' | /usr/bin/grep -c -E '\.iter\(|\.iter_mut\(|\.into_iter\(|\.drain\(|\.retain\(|(^|[^[:alnum:]_])(for|while) '`.
  - **Measured at the plan base `01426656`** (the base `drain_timers`, before PR-1; not a measurement of PR-1's
    body): `P(drain_timers, 01426656)` → 0 (the base loop iterates nothing either, so the count must stay 0); control
    `P(next_timer_deadline, 01426656)` → 1 (its `.iter()`, `F:287`).
  - **Acceptance — runs at the implementation head, not the plan base**: `P(drain_timers, <head>)`, on the new body,
    → expected 0; control `P(next_timer_deadline, <head>)` → expected 1.
  - The grep covers only `drain_timers`' own body, so the reader also checks that the stop's path calls nothing that
    iterates: the readiness test calls only `BinaryHeap::peek`, `TimerEntry::key` (a copy of two fields) and
    `TimerKey`'s `Ord` (`>`), and the update only `TimerEntry::key` and `TimerKey`'s `Ord::max` — the reader opens
    those three definitions on `<head>`, and `impl PartialOrd for TimerKey` with them: `>` dispatches through
    `PartialOrd::gt`, the provided method that calls `partial_cmp` (the mechanical form of that hop is the next
    item). The other calls of the body — `fire_current_timer`, `drain_timer_fire_checkpoint`, the
    `AbortSignal.timeout` abort path (`internal_abort_signal`, `build_dom_exception`) and the `cancelled_timers` /
    `active_timer_ids` removals — run once per popped entry that fires or is skipped, not in the test that decides
    whether to pop; the reader checks that they stay outside the readiness test, not what they cost (they are as at
    base).
- **The `PartialOrd` hop of the comparison — runs at the implementation head, not the plan base** (`TimerKey` does
  not exist at `01426656`, so no control can hit this site there, and none is recorded for it). The stop's `>` on two
  `TimerKey`s reaches `impl PartialOrd for TimerKey` (`Some(self.cmp(other))`, §1.1) through `PartialOrd::gt`.
  Hit: `git show <head>:F | sed -n '/^impl PartialOrd for TimerKey/,/^}/p' | /usr/bin/grep -v -E '^[[:space:]]*//' | /usr/bin/grep -c -E 'self\.cmp\(other\)'`
  → expected 1 (the range selects the impl, and the delegation to `cmp` is the site `PartialOrd::gt` reaches).
  Negative controls, both expected 0: the same pipeline with the range anchored on a name that must not appear
  (`/^impl PartialOrd for TimerKeyNoSuch/,/^}/p`, an empty range, so the hit's 1 is this impl's and not a pattern that
  matches anywhere in `F`); and the iteration pattern of the O(1) item over the hit's range
  (`'\.iter\(|\.iter_mut\(|\.into_iter\(|\.drain\(|\.retain\(|(^|[^[:alnum:]_])(for|while) '` in place of
  `self\.cmp\(other\)`).
- `/usr/bin/grep -n -i 'infinite\|wedge\|drift\|monotonic .deadline' crates/script/elidex-js/src/vm/natives_timer.rs`
  → 0 hits (control at `01426656`: `:66`, `:145`, `:442`, `:443`). Rev 3.0's alternative "cannot drift" matched
  nothing at base (the text is "callbacks don't / drift", split over `:442-443`).
- `git grep -n 'entry.deadline + repeat' -- crates/script/elidex-js/src` → 1 hit, the re-arm push (PR-2 removes it).
- `git grep -n -i 'all ready timers\|every expired' <head> -- crates/script` → 0 hits (control at `01426656`:
  `crates/script/elidex-script-session/src/engine.rs:100` and `crates/script/elidex-js/src/engine.rs:333`).
- §4 cells green; red-at-base records and the §5 table in the PR body; the `// Readers:` comment and the
  `#[cfg(any(test, feature = "engine"))] impl VmInner` gate unchanged; the `default` row green. The four items PR-1b
  gates (§1.1) are ungated in this PR unless PR-1b is on its base, in which case each is under PR-1b's gate
  (checked by reading the four on `<head>`).
- The re-arm decision comment names step 4.2's open defect with PR-3 as its receiver (§2).
- At the stacked landing (PR-1 + PR-2, umbrella §5): umbrella §6's items for the PM.
