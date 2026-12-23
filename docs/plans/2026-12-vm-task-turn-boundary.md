# A finite VM task turn

## §1. Failure and unit

`#11-vm-task-drain-turn-boundary`. At f9659d4a, in a bound page, run
`onmessage = () => postMessage(0, '*'); postMessage(0, '*')`.
The initial eval failed to return within five seconds. Window.onmessage and
addEventListener reproduced it. A control stopping after 100 messages ran
all 100 in one eval. No Promise is involved. #1194 protects rejection
notifications alone. Replace that exception with one FIFO rule for every
PendingTask. Baseline for the change is #1194 at 7bcb5273.

## §2. Coupled invariants

- A · Scheduling. HTML §8.1.7.3 steps 2.1–2.8 choose a queue and run one
  runnable task, then a checkpoint. A VM turn groups a finite prefix of
  these iterations. Record the queue length once on entering the outer
  settle. Pop at most that many tasks, one at a time. Any enqueue during
  that turn waits for the next turn. Keep the existing single FIFO and
  discard the notification flag, deferred queue and special GC walk.
- B · Checkpoints. Preserve the checkpoint after the script and each task,
  including jobs added by jobs, reaction cleanup after callbacks, rejection
  snapshots and IndexedDB cleanup in that order. Flush custom element
  reactions even on an empty turn. Keep selectionchange coalesced.
- C · Progress. A nonempty queue requests another host turn without new
  input. The host must service input, due timers, network and rendering
  between successive batches of self-posts. A script that never returns or
  a microtask queue that never empties is outside this task rule.
- D · Lifetime. The VM owns the only queue. Unbind preserves it. Navigation
  discards the old document's tasks before binding a replacement.
- A × B · Keep the depth guard through the checkpoint, one selectionchange
  dispatch and CE flush. Nested calls may flush reactions but cannot take a
  new snapshot. Clear the selection bit before dispatch. A second mutation
  leaves it set for a later turn. No loop back from CE or selection.
- A × C · Separate callback cleanup from scheduler entry. Several shell
  brackets can call drain_reactions in one frame. Only the designated task
  pump consumes a prefix in that frame. No double turn via a synthetic timer.
- A × D · Count in place, never detach the prefix. Drop the current task
  from the queue only when its executor takes responsibility for rooting its
  payload. Stop on teardown. Nothing from the old document runs on the new one.
- B × C · A checkpoint can create the only waiting task. Include pending
  selections, rejection work and the FIFO in the wake predicate. Timer
  callbacks keep their individual microtask and reaction checkpoints.
- B × D · Carry the existing eval result or thrown value root through
  cleanup. Force collection during callbacks and between turns with only
  queued owners of messages, promises and IDB outcomes.
- C × D · Check for runnable work on the live pipeline before sleep, with
  no posted wake holding a stale VM pointer. Keep worker close and service
  worker lifetime deadlines authoritative.

### Host scheduling

In elidex-js, keep one finite turn for standalone Vm::eval. Split its
post-script cleanup so shell and worker evaluation can finish the script
and checkpoint without entering a second task pump. Preserve bound
dispatch and CE cleanup for history steps, rendering, network callbacks
and timers. Give ScriptEngine a distinct bound task-turn entry used by
PipelineResult::run_queued_tasks. Keep HostDriver::has_queued_tasks a cheap
peek. Remove the notification-specific deadline and drain from engine.rs.

| Loop | Progress and ordering |
|---|---|
| Content | In content/event_loop.rs make idle_wait_timeout zero for runnable work in the page or a local child. Keep held input and navigation first. Run one bound prefix in step 5 before due timers. Keep the cross-window message, network and worker phases and render check. Mark a consumed turn dirty. Return to intake even if more tasks wait. |
| In-process iframe | Include children in the parent readiness check. Keep iframe/render.rs run_iframe_tasks before tick_iframe_timers. Propagate needs_render and leave new work for the parent loop. |
| OOP iframe | In iframe/thread.rs shorten recv_timeout to zero for queued work. Preserve shutdown and input priority, run_queued_tasks, due timers and the frame cadence. The queue pump already exists at line 132. The missing network tick in #11-oop-iframe-loop-no-network-tick-or-task-drain is independent. This change needs no network tick to deliver a local message. |
| Dedicated worker | A nonempty queue shortens the channel timeout to zero. Receive at most one input before pump_once. Run a prefix, checkpoint, service due timers and tick_network, then forward outgoing messages. |
| Service worker | Use the same pump and shorten the receive wait without extending idle lifetime. Exercise pump_lifetime and pump_response with waiting tasks and a deadline. A timeout used to poll work must not signal idle shutdown. |

The scheduler chooses amongst task sources. This preserves the VM's
batching of tasks already waiting. It does not promise a render or a timer
between every pair in a batch. Keep the existing timer heap and network
delivery policies. A timer may enqueue a task for the next turn. A second
due timer need not observe that task before it fires.

### Consumers and acceptance

1. Run the real bound self-post case under an external timeout. Observe
   one new callback per turn, input and a zero-delay timer making progress,
   including a second hop. Preload A and B, enqueue C during A, observe
   A, its microtasks and B before C. Exercise cross-document target origin
   rechecks, worker delivery, shutdown and a hidden iframe without input.
   MessageChannel and MessagePort have no installed VM implementation
   (pending_tasks.rs and #11-messageport-transfer). Their future producer
   must use the same queue. Do not invent a port substitute for this test.
2. Keep transaction activation and deactivation at the same checkpoints.
   Request listeners can enqueue requests. Auto-commit queues complete or
   abort for a later turn. Check request, microtask, follow-up request and
   completion separately. Cover FileReader, Cache, hashchange and selection
   listeners that enqueue work. CE callbacks still run during cleanup, and
   tasks they enqueue must wake the host.
3. Replace tests that assume an eval exhausts descendants with a test-only
   run_turns_until_idle helper on a bound VM. Check a caller-supplied limit
   and fail with outstanding work on exhaustion. Keep explicit single-turn
   assertions for ordering, timer interleaving, GC, navigation and #1194's
   rejection chains. No production caller uses this helper.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.1.7.3 | 1–2.3 | empty, oldest runnable, nested entry | drain_tasks | ✓ | yes |
| WHATWG HTML §8.1.7.3 | 2.4–2.8 | dispatch and checkpoint | execute_task | ✓ | yes |
| WHATWG HTML §8.1.7.3 | checkpoint 1–5 | reentry, jobs, rejection notification, IDB cleanup | drain_microtasks | ✓ | yes |
| WHATWG HTML §8.1.7.3 | 5–6 | window idle and worker progress | idle_wait_timeout, pump_once | ✓ | yes |
| WHATWG HTML §8.1.4.7 | 4 | pending report and late handler | notify_about_rejected_promises | ✓ | yes |
| WHATWG HTML §9.3.3 | 8 | queued delivery and origin check | dispatch_post_message | ✓ | yes |

### §3.1 User-input touch audit

Script supplies callbacks, cloned payloads, target origins, transaction
requests and rejection reasons. No new opcode, native or conversion.
Retain dispatch-time origin checks and the close gate in queue_task.

## §4. Verification

Before and after, measure a release bound empty pump over one million
turns with a checked no-work result, and an empty script bracket with the
same callback count. Use black_box on the receiver and results, 15
alternating pairs and same-binary controls. Report median retired
instructions per turn and elapsed ratios. Require no measurable increase
outside control noise and investigate any delta before landing. No scan,
allocation or new wake on idle. Run JS, script-session and shell tests,
worker and iframe integration probes, both Clippy configurations, docs,
formatting, trip-wires and ratchet. One plan review before code and one
code gate across the VM and host changes.
