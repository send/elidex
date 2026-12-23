# 9da · Promise resolution and constructor surface

## §1. Red first

On 229b7bf65, use all features, a fresh VM per case and a second evaluation after the checkpoint. Ten failures. The throwing constructor getter is skipped by resolve and await. The getter/job trace is pendingS[object Object]Q instead of GSJQ7. Nested assimilation returns the object. Both a replaced native then getter and a plain throwing then getter are skipped. Subclass identity, species throw, generic catch and invalid receiver fail. Identity and native await order 7Q pass. Body throw 5 rejects on main but hangs on #1165 c7f92884. PR 1 re-enables the ignored async close test. See vm/tests/tests_promise_resolution.rs and vm/tests/tests_for_await.rs.

## §2. Delivery and coupled invariants

[VM P4 §5 row 9da](2026-07-vm-p4-slice-plan.md) is an umbrella. First PR targets intrinsic resolution and its job under #11-vm-p4-9da-promise-resolution-surface. Three axes require independent review. Paths under crates/script/elidex-js/src/vm.

- A · Identity and errors. In natives_promise_resolve.rs the common path reads the live data slot after checking the empty instance shape, direct prototype and prototype shape. Any failed guard uses ordinary Get. Root the realm Promise constructor from globals_async.rs independently of global bindings. Static resolve rejects primitive receivers before Get and compares with the actual receiver, including inherited resolve. Await and the adapter use the intrinsic. For branded promises get constructor once with receiver. Return the input only on SameValue. Getter failure throws synchronously for Promise.resolve, resumes await as a throw in its own frame (before suspension in dispatch.rs, including close), and rejects the adapter in async_iter.rs after sync close when required by §27.1.5.4 step 7.
- B · Resolving functions. In natives_promise.rs and interpreter_call.rs consume one shared cell per resolve/reject pair before any property access. Preserve the initial settlement gate. Reject self-resolution, fulfill primitives and noncallable then, reject a throwing Get, enqueue callable then even on branded promises. Remove direct forwarding. Even empty handlers (including catch success and noncallable finally) resolve the successful result anew or reject on abrupt completion. Test late installation of then before reaction delivery. A fresh pair per job can settle its still-pending target without reopening earlier pairs.
- C · Ordering and GC. Add a FIFO job holding target, receiver and captured then. Call with the receiver and fresh pair, reject abrupt calls through that pair. Trace queue, running job, cell and reaction captures through gc/roots.rs and gc/trace.rs. Root across reentry. No nested drain.
- A × B · Constructor mismatch enters ordinary resolution. A thrown constructor getter is distinct from a rejected then getter. host/service_worker/mod.rs has its own same-named fresh-wrapper helper via blob.rs. Keep fresh wrapping. The existing argument conversion order defect belongs to #11-sw-extendable-event-argument-conversion-order.
- B × C · Test both callbacks, throw after resolve, saved callbacks, nested thenables, self, getter mutation and forced GC between enqueue and drain. Force GC between callback allocations, inside the job, with just one callback retained and with reactions pending. Assert plain,thenable,plain2 and GSJQ7. Test deep finite chains and bounded test-only dequeue of a self-feeding thenable. Its queue never empties, unlike self-resolution. No production job limit, so SW deadlines can starve.
- A × C · natives_generator.rs normalizes before suspension in the async driver and subscribes once. This includes raw Yield on that driver until async generator objects land. Synchronous generators retain their raw values. Root the popped operand, unwind the root scope before throw dispatch and suspend only on success. Test synchronous catch/finally before the caller continues and adapter next/done:false throwing constructor → one synchronous close → original rejection. Keep ordinary native await free of extra jobs or wrappers. Check 7Q, altered constructor, and a getter throwing into catch/finally. Compare release repeated await on one native promise against c7f92884, same harness, interleaved A/B and A/A, 15 pairs. Target median time ≤1.05, borderline requires retired instructions ≤1.02. Measure both with /usr/bin/time -l on each pair.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §27.5.4.7.1 | 1–4 | identity, abrupt, wrap | promise_resolve | ✓ | yes |
| ECMA-262 §27.5.1.3 | 1–6 | shared guard, Get, enqueue | settle_promise_gated | ✓ | yes |
| ECMA-262 §27.5.2.2 | 1–6 | call, reject, realm | drain_queue_pass | ✓ | yes |
| ECMA-262 §27.10.5.3 | 2–8 | errors and resume | Await | ✓ | yes |
| ECMA-262 §27.1.5.4 | 6–8 | wrapper failure | adapter_call | ✓ | yes |
| ECMA-262 §27.5.4.7 | 1–3 | object check and identity only, generic construction follows | native_promise_resolve | ✓ | yes |
| ECMA-262 §27.5.2.1 | 1.d/h/i | empty handler delivery | run_reaction | ✓ | yes |
| WHATWG Streams §4.9.2 | close 5–6, error 6–8 | closed before reads, handled error | deliver_close_to_reader, reject_pending_reads | ✓ | yes |
| WHATWG Streams §4.9.3 | generic release 4–6 | reject existing if readable, else replace, mark handled before rejecting reads | native_reader_release_lock | ✓ | yes |
| WHATWG Streams §4.9.4 | enqueue 3–5 | direct read or sized queue | controller_enqueue | ✓ | yes |
| WHATWG Streams §4.6.4 | PullSteps 2–3 | close or pull before chunk steps | pull_steps | ✓ | yes |
| ECMA-262 §27.5.4.1.2 | 5 | all | iterate | ✓ | yes |
| ECMA-262 §27.5.4.2.1 | loop | allSettled | iterate | ✓ | yes |
| ECMA-262 §27.5.4.3.1 | loop | any | iterate | ✓ | yes |
| ECMA-262 §27.5.4.5.1 | 1 | race | iterate | ✓ | yes |

**Breadth** K=2, M=15 for PR1.

### §3.1 User-input touch audit

Getters, callbacks and jobs can reenter, throw and collect. No mutable borrow survives script. Test existing VM limit and rejection reporting channels. Run focused tests, full JS, Clippy, docs, fmt and ratchets.

**Root audit.** A shared stack scope must protect every detached promise before allocation or settlement through the entire batch. Cover SW deliver_registered (both outcomes), deliver_unregistered, stream deliver_close_to_reader, reject_pending_reads, native_reader_release_lock and fetch_tick reject_pending_fetches_with_error. Forced GC at the first close result on main 0ddd3b5e panics with `object already freed`. The prerequisite landed in #1169, including the popped read and chunk in deliver_pending_reads. Test two SW registrations where the first getter collects and the second reaction still runs. Check stream release from a result getter (CQ), error ordering and no unhandled replacement.

**Audited callers.** Constructor executor throws and race share the initial gate. All four combinators resolve and subscribe to each input before taking the next step. Async returns resolve normally. Dynamic import is stubbed and top-level await unsupported. Stream start/pull/cancel wrap afresh with internal subscriptions, read results observe then. Existing capabilities remain for single fetch and abort, blob, body_mixin, cache, subtle_crypto, offscreen_canvas/encode, indexeddb/factory, wasm/namespace, html_image_proto, custom_elements define/lookup and SW container/clients/registration/ready. events_extras takes an object directly for PromiseRejectionEvent.

**Following children, separately reviewed.** Capability/species after PR1 uses construct_synchronous (§27.5.1.5), validates executor pair and receiver, honors subclass newTarget and installs inherited @@species. Construct through actual C for static resolve after identity misses and for reject. Public then gets SpeciesConstructor (§7.3.22) and a capability before subscribing, stores traced custom resolve/reject for reaction delivery, keeps internal subscribers independent. Test subclass, invalid C, throwing/null species and custom executor. Generic catch invokes observable then. Separate finally cleanup preserves original value/reason unless cleanup fails. Checkpoint/rejection tracking owns embedder reporting, then try and withResolvers use generic capabilities. 9db retains IteratorClose on abrupt per-item work and generic combinator capabilities. Keep 9da open until these children land.

## §4. Settlement order audit

- In `reader.rs`, `native_reader_read` settles released, errored and closed reads from final state. A readable stream goes through `pull_steps` in `controller.rs`. It removes the chunk and its recorded size, then clears the controller algorithms and closes on the final requested chunk, or calls pull if needed, before resolving the read. An empty queue records the request before calling pull.
- `controller_enqueue` removes a waiting request before direct fulfillment, skips sizing in that case and checks pull demand afterward. `controller_close` either requests deferred close or clears algorithms and calls `finalize_close`. That sets the final state before `deliver_close_to_reader` resolves closed, detaches pending reads and settles their results. `error_stream` records the error and clears the queue before `reject_pending_reads`. `native_reader_release_lock` handles closed and unlocks before rejecting reads. Rejection does not invoke a then getter.
- In `mod.rs`, `do_stream_cancel` handles final states immediately. Otherwise it empties the queue and closes before invoking the source cancel callback. `run_cancel_step` resolves with undefined or rejects. Stream cancel while locked and reader cancel after release reject directly. Start and pull install stream state and the in-flight flag respectively before wrapping a callback result.
- In `natives_promise_combinator.rs`, a rooted iterator record encloses each resolve and subscription. The open iterator contributes one count until exhaustion. For all, allSettled and any, each unfilled slot contributes another and accepts one callback. Race uses the same loop but its resolving pair alone can settle the result, so an empty race stays pending. Iteration failures reject the result, including after earlier subscriptions.
