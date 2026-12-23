# Yield between posted messages

## Program boundaries

1. Global rejection notification and checkpoint ordering landed in #1194
   (31edee783). This includes handlers attached after notification and the
   ordering of callbacks within an IndexedDB transaction.
2. This per-PR plan covers `#11-vm-task-drain-turn-boundary`. Its single
   delivery guarantee is that a Window message accepted during dispatch
   runs after control returns to the host, in acceptance order, with its
   payload intact. The invariant pairs in §2 test that guarantee.
3. Other task sources belong to `#11-vm-task-turn-remaining-sources`.
   Extending the boundary requires a separate plan and review of IndexedDB
   transaction scheduling and handle lifetime across unbind.

The delivery change needs all three parts together. Deferral without a
host wake can strand a posted message. A nested checkpoint that reenters
the same drain can deliver it too early. Deferral without ordering at the
destination can reverse a local post and a child message, and collection
can reclaim a deferred payload unless the queue is traced.

## §1. Failure and boundary

On f9659d4a, `onmessage = () => postMessage(0, '*'); postMessage(0, '*')`
never returned from a bound eval within five seconds. A control stopping at
100 delivered all 100. Resolve `#11-vm-task-drain-turn-boundary` for this
chain and keep #1194's rejection ordering. HTML §8.1.7.3 steps 2.1–2.8
choose a source, run its oldest runnable task and perform a checkpoint.
Window messages have their own source (§9.3.3 step 8). A VM turn batches
such iterations and yields to its host between generations of self-posts.

## §2. Coupled invariants

- A · In pending_tasks.rs use one deferral predicate and one traced FIFO.
  During an outer settle defer PostMessage from entry and rejection tasks
  from the first notification onward. Keep the two thresholds because a
  rejection from an IDB listener must still precede the next request when
  queued first (tests_indexeddb_microtasks.rs:318). Deferring every
  notification from entry changes that trace. A script post before settle
  runs that turn, including before the next initial script, due timers and
  load. A post from its listener waits until the next outer settle.
- B · Hold the outer guard through checkpoints, selection and CE flushes.
  Reentry cannot promote deferred tasks. Keep the full drain for other
  sources. Preserve notification snapshots before IDB cleanup.
- C · Preserve posted-message order per destination and keep waiting
  payloads rooted across collection and ordinary unbind.
- A × B · At outer exit reset both thresholds. At next entry move deferred
  work ahead of new tasks once. A synchronous dispatch, microtask, second
  message hop or CE callback cannot bypass the rule. Test #1194's four
  chains, late catch and timer progress.
- A × C · Serialize local and remote acceptance at the destination. Reuse
  WindowInbox's mailbox lock. At the local enqueue point after cloning,
  atomically take any earlier accepted remote prefix before publishing
  the self-post to the local FIFO. A later sender stays in the mailbox.
  At the shell's normal inbox take, enqueue the remaining remote batch
  behind older local posts and run a bound turn. Never hold the lock
  across JS. Keep external string data, source and origin semantics.
  Use the same destination queue for TestWindowMessage at receipt.
  Check DocumentTarget, generation and target origin at delivery. Test
  both orders including an earlier timer self-post and a child send.
- B × C · Keep only sendable records in the mailbox. Move them into a
  PostMessage task with a string payload and no local source. The
  receiver checks document identity at intake (one VM per generation),
  then target origin at dispatch. This shares the local predicate and
  GC path and needs no separate marker queue. Disconnect revokes only
  sender access under the same lock, preserving the accepted prefix.
  Trace local clones in both VM queues. On teardown clear both queues
  and stop the old settle even if a replacement refills them. Test GC,
  disconnect, document replacement and nested dispatch.

### Hosts and lifetime

- Content keeps held input first. Generalize #1194's expired-timer wake
  to deferred work, then pump before due timers. Preserve network,
  worker delivery and rendering opportunities. In-process and OOP
  children already call run_queued_tasks (iframe/render.rs and
  iframe/thread.rs:132). Use that pump once before timers and never a
  second synthetic timer pump for the same wake. Keep hidden frames
  live. The missing network tick in
  `#11-oop-iframe-loop-no-network-tick-or-task-drain` is independent.
- Expose PipelineResult::run_queued_tasks for interactive callers after
  eval_script and drain_timers. Return whether a turn ran. For one-shot
  build_pipeline run at most MAX_STATIC_MESSAGE_TURNS (32) additional
  turns, render the resulting state, and report outstanding work at
  exhaustion. In inline App, about_to_wait pumps one pending turn,
  applies the existing navigation drain, requests redraw on change and
  selects Poll while runnable. Test the second hop in each host.
- Worker postMessage sends only to the parent. HTML “close a worker”
  step 1 discards already queued local tasks before setting the closing
  flag. Preserve outgoing messages. Test FileReader on either side of
  close. Neither worker loop receives Window posts. Leave their waits
  and service worker deadlines to the remaining sources work.
- MessageChannel and MessagePort are absent (`#11-messageport-transfer`).
  Their future deliveries need the same per-source rule. IDB, Cache,
  FileReader, hashchange, selection and CE stay in the current turn.
  `#11-vm-task-turn-remaining-sources` needs IDB turn-spanning transactions
  and held-state preservation across unbind first.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.1.7.3 | 2.1–2.8 | source, FIFO, checkpoint | drain_tasks | ✓ | yes |
| WHATWG HTML §8.1.7.3 | checkpoint 1–5 | nested jobs, notification before IDB | drain_microtasks | ✓ | yes |
| WHATWG HTML §8.1.4.7 | 4 | queued notification | notify_about_rejected_promises | ✓ | yes |
| WHATWG HTML §9.3.3 | 7–8 | clone, enqueue, target check and delivery | native_window_post_message, dispatch_post_message | ✓ | yes |
| WHATWG HTML §10.2.2 | close a worker 1–2 | discard existing tasks and refuse new ones | native_worker_close | ✓ | yes |

### §3.1 User-input touch audit

Scripts control payloads, transfer lists, origins and callbacks. Keep
conversion and clone failures synchronous. No new opcode or native.

## §4. Acceptance

Only migrate second-hop tests. Read counters without eval via get_global
or DOM inspection. Never pop tasks on unbound reads. Close and reopen the
bracket, assert first delivery, pending work, then second delivery. Test
IDB request through complete and selectionchange in the original turn.
A two-for-one chain can grow without bound. No time budget here. Verify
input, timer, paint and shutdown progress between turns under finite
external supervision. Measure release empty-pump instructions and elapsed
time over one million checked iterations, 15 alternating pairs plus A/A.
Measure 10,000 self-posts on the same builds. Require no increase beyond noise. Run JS and shell all features, Clippy,
docs, fmt, trip-wires and ratchet before the single code gate.
