# One turn for every document, and one network receiver for each

- Lane: CI/tools. One PR, three commits (§7). Closes `#11-oop-iframe-loop-no-network-tick-or-task-drain`.
- Base for code cites: `2e1f6ec2f`. Read, not run, except where §6 or §7 gives a measurement. Shell paths without a prefix are under `crates/shell/elidex-shell/src/`, VM paths (`vm/…`) under `crates/script/elidex-js/src/`.

## §0. What this decides

Today only the top-level loop (`content/event_loop.rs`, `pump_turn_within`) delivers network events and worker messages. The document of a frame gets neither, on the content thread or on its own thread; its timers run.

| # | Decision | Basis |
|---|---|---|
| T1 | One function, `PipelineResult::run_turn` (NEW, `task_turn.rs`), runs one turn of one document: queued tasks and due timers, network events, worker messages. The top-level loop, a frame on the content thread and a frame on its own thread call it. The two direct calls in `pump_turn_within` go away. | HTML §8.1.7.3 step 2 is the same for every document of an event loop. CLAUDE.md, "One issue, one way". |
| T2 | Each document has its own `NetworkHandle`: its own client id and response channel. Only the document's own thread takes from that channel. | CLAUDE.md, "Concurrency by ownership". A `NetworkHandle` has one receiver, and a VM drops an answer whose `FetchId` it does not know (`settle_fetch`), so two documents cannot share one. |
| T3 | The turn itself says whether the document must be rendered, for all three kinds of work. | HTML §8.1.7.3, *update the rendering*, step 4. A callback that changes the document must reach the screen in a frame as it does at top level. |
| T4 | The receiver belongs to the document, not to the frame or the tab. A navigation makes a new one, at top level too. | HTML §7.5.11 *abort* a document, step 2: what arrives for the old document is discarded. With one receiver for each document that holds by construction. |

T2 in detail: `fetch_blocking` also reads the channel, on the same thread. It takes its own answer and puts everything else into the buffer of the handle. So `has_events` (§5) looks at the buffer and at the channel.

## §1. Out of scope

- A frame on its own thread is built with `NetworkHandle::disconnected()`. Its `fetch` therefore settles with a failure after this PR. `#11-oop-iframe-has-no-network-handle` (CI/tools, 2027-01-31) gives it a connected one.
- Service worker requests of a frame are a feature that is not there yet: `drain_sw_client_requests` has a reader for the top document only. The receiver is `#11-frame-service-worker-requests-have-no-reader`; its condition is that the document's URL and its `TopLevelCreationUrl` are both passed to `SwCoordinator::register`.
- What a frame's document asks of its navigable (`#11-frame-cannot-navigate-itself`, L3). §4 names the place where it will read the request.
- App mode calls the turn too, but nothing wakes its loop when a network event or a worker message arrives (§4).

## §2. Coupled invariants

- **O (owner)**: each live document reads exactly one `NetworkHandle`, and no two documents read the same one.
- **S (sequence)**: in one turn: tasks and due timers, then network events, then worker messages. Each answer, event and message is a task of its own, followed by its microtask checkpoint. Order within one source is kept.
- **R (render)**: if a turn changed what the document shows, the caller is told, whichever source did it.
- **E (end)**: destroying a document cancels its fetches, closes its sockets and event sources, and ends its workers. After that no answer, socket event or worker message runs script in it.

| Pair | Where they cross | Answer |
|---|---|---|
| O × S | two documents on one thread run turns one after the other | each drains its own channel, so the order of the documents does not matter |
| O × R | the answer and the render flag belong to one document | the `TurnRender` is made by the caller for one document and given to that document's turn |
| O × E | a navigation replaces the document while its requests are in flight | the old document cancels them when it is destroyed; the new document never held the old handle (§4) |
| S × R | a network callback runs after the baseline was, or was not, taken | the baseline is taken before the first work of the turn that can run script (§5) |
| S × E | the parent's turn removes a frame for which an answer, a message or a timer already waits | the frame's turn is skipped, because its entry is not current; the rescan of the same loop turn destroys it (§4). A navigation is applied by the loop, not inside `run_turn` |
| R × E | a destroyed document asks to be rendered | its entry leaves `state.iframes` with it; at top level `pump_turn_within` breaks on `is_destroyed` |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.1.7.3 Processing model | event loop 2.1 | which task queue comes first is implementation-defined | `run_turn` | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | event loop 2.8 | a checkpoint after each task: each `fetch` answer | `tick_network`, `settle_fetch` | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | event loop 2.8 | the same: each socket event, each worker message | `dispatch_realtime_event`, `drain_worker_messages` (unchanged, §4) | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | *update the rendering* 4, "Unnecessary rendering" | first condition: no visible effect | `TurnRender` | ✗ (the second condition, no animation frame callbacks, is `needs_animation_frame`, unchanged) | no |
| WHATWG HTML §7.5.11 Aborting a document load | *abort* 2 | cancel the fetches; discard their tasks and data | `release_document_state` | ✗ (*unsalvageable* is not recorded: there is no bfcache. Step 4, the parser, is not touched) | yes |
| WHATWG HTML §7.5.10 Destroying documents | *destroy* 3 | abort | `PipelineResult::destroy` → `release_document_state` | ✓ (as the row above) | yes |
| WHATWG HTML §7.5.10 Destroying documents | *destroy* 5 | run the cleanup steps | `release_document_state` | ✗ (the two rows on the cleanup below) | no |
| WHATWG HTML §7.5.10 Destroying documents | *destroy* 6 | remove the document's tasks without running them | table below | ✓ | yes |
| WHATWG HTML §7.5.10 Destroying documents | *destroy* 9 | leave the owner set of each worker | `teardown_workers` (unchanged). A dedicated worker has one owner, so it ends | ✗ (dedicated workers only) | no |
| WHATWG HTML §7.5.9 Unloading documents | *unload* 18 | run the cleanup steps | the same call: `PipelineResult::unload` fires the event and calls `destroy` | ✗ (as *destroy* 5) | no |
| WHATWG HTML §7.5.9 Unloading documents | cleanup 2 | WebSocket: make disappear | `release_document_state` (unchanged) | ✓ | no |
| WHATWG HTML §7.5.9 Unloading documents | cleanup 5.1 | EventSource: close, if the document is not salvageable. That is always so here: there is no bfcache | `release_document_state` (unchanged) | ✗ (cleanup 5.2, the timers, is not touched: they end with the VM, and a destroyed document gets no turn) | no |

What drops each kind of task at *destroy* 6:

| Kind | Dropped by |
|---|---|
| network events (buffer and channel) | nobody runs a turn of the document again, and they end with its handle. Its fetches have no entry in `pending_fetches` any more, so a late answer would find nothing to settle |
| VM tasks | `release_document_state` clears `pending_tasks` and `deferred_tasks` (unchanged) |
| worker messages | `teardown_workers` clears `worker_entities` and drops the channels with the registry's handles (unchanged) |

**One PR.** The PM decided this (PM 3622): the receiver goes into the same PR, in a commit of its own. No smaller piece can land alone. Without its own receiver a frame's turn cannot get its answers. A turn without the render decision leaves the changes unpainted. The four invariants and their pairs are in §2.

### §3.1 User-input touch audit

Bytes from the network reach the same `settle_fetch` and `dispatch_realtime_event` as at top level. No parser and no new native is added.

## §4. The parts

### The receiver (T2, T4)

`NetworkHandle::create_sibling_handle` already makes a handle on the same broker with its own client id and channel; the `Worker` constructor uses it. The builders of a `PipelineResult` take a source handle and make the document's own from it, in one helper, `document_network_handle` (NEW, `pipeline.rs`). They are `build_pipeline_from_loaded_for_activation`, `build_pipeline_interactive_shared` (which `error_document` calls) and `build_pipeline_interactive_with_network`. No caller chooses, so a new caller cannot share by accident. The blocking load of the document itself (`receive_document`, `publish_document`) stays on the source handle.

| Case | Source | Receiver after |
|---|---|---|
| first document of a tab | the handle the tab was given | its own |
| navigation at top level (`content/navigation.rs`, `app/navigation.rs`), and its error document | the old document's | its own; the old one ends with the old document |
| any document of a frame on the content thread: URL, `srcdoc`, `about:blank`, error document | the frame's network (below) | its own, on the broker of that network |
| frame on its own thread | `disconnected()` | its own; the sibling of a disconnected handle is a disconnected handle, made without a registration |

**The network of a frame.** `load_iframe` chooses it once, at its top, before the nesting check, from the iframe's attributes. It is one small value, `FrameNetwork` (NEW, `content/iframe/load.rs`): the handle to make siblings from, the cookie jar, the web storage, and the owner of the broker if the frame has its own.

- A frame without `credentialless` takes the parent document's handle, jar and storage. It has no broker to own.
- A `credentialless` frame gets its own broker (`NetClient::new_credentialless`), a handle on it, and neither the jar nor the storage of the parent.

`load_iframe_from_url`, `build_iframe_pipeline` and `error_entry` take this value. Every document of the frame is built from it, and the load itself uses its handle.

The owner of the broker moves into `PipelineResult::broker_keepalive` of the document that was built, for every kind of document. There it lives exactly as long as the frame's document. The frame's broker is started with `try_spawn_network_process` (NEW, `elidex-net`), which returns an error if the thread cannot be started; `spawn_network_process`, for the start of the browser, is that call and an `expect`. On an error the frame gets a disconnected handle, no jar and no storage: its loads fail, and it never uses the parent's network. The field is declared after the VM and the handle, so the handles are dropped first and the broker last. A worker of the document gets its handle from the document's, and so stays on the same broker. If the document gets its own thread, the broker serves the load and ends with it: that document's handle is the disconnected one until `#11-oop-iframe-has-no-network-handle`.

Later navigations:

- On the content thread, `navigate_iframe` and a changed `src` or `srcdoc` go through `try_load_iframe_entity` to `load_iframe`. The network is chosen again there, by the same code, from the values that this load starts with. The old document keeps its own broker until it is unloaded.
- On the frame's own thread, `handle_navigate` (`content/iframe/thread.rs`) has no sender yet (`#11-oop-iframe-navigate-completeness`). When it gets one, it chooses the network by the same rule, from the frame's facts that it already carries (`PreEvalFrameInputs`). An error document there is a sibling of the old document's handle, and `broker_keepalive` moves to it, as in the code now.

**A handle of a frame.** A frame's handle does not depend on its parent's staying registered: each registration is separate at the broker.

**Why the handle is not a component.** It is a fact of one document, so CLAUDE.md's side-store rule asks for a component if the value is `Send + Sync` and is not an identity of one VM. A `NetworkHandle` is not `Sync`: it holds `RefCell`s (`buffered`, `outstanding_fetches`). It also holds the receiving end of a channel, and it identifies one client of the broker. So the document's `PipelineResult` and its VM own it, and it ends with them. The rule needs no new wording for this.

**The end of a document.** `release_document_state` (`vm/lifecycle.rs`) sends a cancel for each entry of `pending_fetches`, next to the closes of the sockets and event sources. The entries are removed without settling their promises. A cancel is one message to the broker and runs no script, and a late answer finds no entry. So no promise reaction of the old document runs because of it. `reject_pending_fetches_with_error` does the same walk and then rejects; the walk becomes one function that both call, `take_and_cancel_pending_fetches` (NEW, `vm/host/fetch_tick.rs`). It also clears what is keyed on the entries, as the walk does now: `pending_fetch_cors`, `fetch_signal_back_refs` and `fetch_abort_observers`.

The drop of the handle stays the backstop: `Drop` sends `UnregisterRenderer`, and the broker cancels that client's fetches and closes what is left. Nothing keeps a replaced document: there is no bfcache, and no code holds a `PipelineResult` after `destroy` except to replace it. A document kept alive in the future would keep its own handle, which is what it needs.

No fetch outlives its document in the engine: nothing in `crates/` reads the `keepalive` member of a `RequestInit` or implements `sendBeacon` (searched 2026-12-25, with `CancelFetch` as the control). Such a request would be the exception here, because Fetch §2.4 *terminate* leaves out a request whose keepalive is true.

A navigation and a destruction use the same function. Each path calls `PipelineResult::destroy`, directly or at the end of `unload`, and `destroy` reaches `release_document_state` through `HostDriver::teardown_document`:

| What ends the document | Caller |
|---|---|
| navigation at top level | `replace_document` (`content/navigation.rs`): `unload_with_frames` |
| the tab closes; the loop ends without a `Shutdown` | `handle_message` (`content/message_dispatch.rs`): `unload_with_frames`; `run_event_loop`: `destroy_all`, then `destroy` |
| app mode: navigation, close, drop | `load_url_into_pipeline` and `close_documents` (`app/navigation.rs`): `unload_with_frames`; `Drop` of `App`: `destroy` |
| the parent document ends | `unload_frames` → `unload_entries` (`content/iframe/lifecycle.rs`): `unload`, or `BrowserToIframe::Unload` to the frame's thread |
| navigation of a frame on the content thread | `try_load_iframe_entity` → `unload_entries` |
| navigation of a frame on its own thread | `handle_navigate`: `unload` |
| a frame's element was removed | `retire_iframe_connection` → `destroy_iframe_handle`: `destroy`, or `Shutdown` to the thread |
| the end of a frame's thread | `iframe_thread_main`: `unload` for `Unload`, and `destroy` after the loop in every case |

A `PipelineResult` that is dropped without either (a one-shot build, an unwinding panic) reaches the same function through the `Drop` of `ElidexJsEngine`. The cancels need no bound VM, so they are sent there too.

**Tests.** A mock handle (`mock_with_responses`) keeps its answers and its log in the handle. A sibling of a mock must answer from the same map and write to the same logs, so these become shared (`Arc<Mutex<…>>`, `test-hooks` only); the queue of arrived answers stays per handle.

### The turn (T1)

`run_turn(&mut self, render: &mut TurnRender)` replaces `pump_into`:

1. If a task is queued or a timer is due: what `pump_into` does today.
2. If something has arrived (`has_deliveries`, §5), one bracket with one call, `HostDriver::deliver_arrivals` (NEW): the network events, what they left queued, the workers' messages, what they left queued. Everything that a callback of the delivery queues runs in this bracket, except a posted message: it waits for the next turn, behind those that already wait. The VM is in `TaskTurn::Draining` for the whole delivery, so `TaskTurn::defers` puts such a message into `deferred_tasks`, and `deferred_tasks` is not taken in. The order between a posted message and the other tasks is free: they come from different task sources, and HTML §8.1.7.3 step 2.1 leaves the choice to the implementation. The order among posted messages is kept.
3. If nothing is queued, due or arrived, `run_turn` opens no bracket: every bracket ends with a checkpoint, so none is owed, and opening one costs time that grows with the document (§6).

A turn thus runs one generation of posted messages, with or without an arrival: a message that a page posts to itself while a turn runs waits for the next turn, in every document. A generation is made of posted messages only; other tasks run to the end in the bracket that queued them. There are two exceptions. Each due timer that fires starts one more generation after its callback, as today. A paint that follows has checkpoints of its own, which can run one more.

A message that waits makes the next wait of the loop zero, so the next turn follows at once. The painted result is the same; a chain of n such messages takes n baselines instead of one.

The other tasks cannot wait for the next turn: the end of a bracket (`Vm::unbind`) clears the state that they need, such as the IndexedDB tables and a pending `selectionchange`. The receiver for that is `#11-vm-task-turn-remaining-sources`.

`PipelineResult::tick_network` and `PipelineResult::drain_worker_messages` fold into this step and are no longer public functions of their own. The one test that calls one of them (`worker_secure_context`, `content/iframe_document_url_tests.rs`) runs a turn instead.

**A task for each answer.** Each delivered `fetch` answer is a task (HTML §8.1.7.3 step 2.8). `tick_network` performs the microtask checkpoint after each settled answer: before the next answer, and before the first socket event. An answer that reaches `dispatch_realtime_event` gets the same checkpoint. The answers of one turn are already out of the handle when the first reaction runs; if that reaction aborts a later one, `settle_fetch` finds no entry and does nothing. One more checkpoint stays at the end of `tick_network`: a call with no handle or no arrival still drains what is queued.

A dedicated worker runs `tick_network` too (`pump_once`, `vm/worker_thread.rs`). HTML *close a worker* step 1 discards the tasks that wait. So `tick_network` looks at the worker's closing flag before each answer and each socket event, and drops the rest if a reaction has called `close()`.

Socket events and worker messages need no change. Each listener call ends with the checkpoint of `invoke_callback`, for a `WebSocket`, an `EventSource` and a `Worker` alike, and the `WebSocket` arm performs one more after the event.

**The top level.** The network and worker steps move from after the delivery of frame messages to before it. Step 2.1 of the event loop leaves this choice to the implementation, and `send_queued_for_others` and `route_window_opens`, which come later in the loop, then see what those callbacks queued in the same turn.

**Loading steps.** `docs/plans/2026-12-window-load-waits.md` is not affected. `run_turn` runs no loading step, so its J9 × two pumps row holds: the steps stay out of `pump_host_turn`. `fire_finished_frame_loads` still follows the delivery of frame messages, and its J7 × J2 row holds: a frame reports after its own `load`.

**Other callers.** `pump_host_turn` keeps its contract (`None`: there was no work, where work now includes an arrival) and calls `run_turn`. App mode (`App::pump_inline_tasks`) thus delivers network events and worker messages when its loop turns. That loop sleeps until input or a timer. App mode gets no wake of its own here: the question ends with the second driver itself (`#11-app-mode-second-navigation-driver`). `build_pipeline` gives the VM no network handle, so nothing changes there for the network. `finish_static_tasks` runs at most `MAX_STATIC_MESSAGE_TURNS` turns, as today.

### The frame's turn

`iframe::run_frame_turn(&mut PipelineResult) -> bool` (NEW, `content/iframe/turn.rs`) runs `run_turn` and returns whether the frame must be rendered. It is the one place after a frame's turn, for both kinds of frame: `#11-frame-cannot-navigate-itself` reads the frame's navigation request there and extends the return value.

- **On the content thread**: `tick_iframe_timers`, renamed `run_frame_turns`, calls it for each frame and sets `needs_render`. Directly before the call it asks `IframeEntry::is_current(dom, entity)`, as `advance_document_animation_frames` does, and skips the frame if the answer is no. This is the only such check. So a frame that the parent's turn removed runs no script: no answer, no worker message, no timer. The removal changed the version of the parent's tree, so the same loop turn renders the parent, and the rescan there (`rescan_iframes_by_diff` → `retire_iframe_connection`) destroys the document, without an `unload` event (HTML §4.8.5).
- **On its own thread**: `iframe_thread_main` calls it in place of `pump_tasks_and_due_timers`, which is removed. It ignores the returned bool: the loop renders and sends the display list every 16 ms in any case (`render_and_send`). When the element of such a frame is removed, the parent's rescan sends `Shutdown` and waits; the thread leaves its loop, destroys the document and ends.

**Order with L3.** PR #1371 (branch `frame-reuse-pass-impl`, open) edits `task_turn.rs`, `lib.rs`, `pipeline.rs` and `content/mod.rs` too. The one that lands second merges main and runs its tests again. The overlap is in the files, not in the functions of this plan: there it is a comment on `RenderInputs`, `re_render` and `ScreenRead`, `run_initial_scripts` and `build_paged_pipeline`, and test modules. `run_turn`, `TurnRender`, the builders and the loops are not in it. L3's frame navigation work (`#11-frame-cannot-navigate-itself`) starts after this PR. L3 also prepares a PR that puts the loads of frames in a queue; its place in the order is open. It fixes the values of a load when the navigation starts, and `load_iframe` takes them as one parameter. The choice of `FrameNetwork` then reads `credentialless` from that parameter; the rest of this plan does not change. The one that lands second merges main here too.

**How long an answer waits.** An arrival does not wake a loop. A frame on the content thread waits as the top level does, at most the 100 ms of `DEFAULT_POLL_INTERVAL`; a frame on its own thread at most 16 ms. The wake is PR-5 of `docs/plans/2026-12-webcrypto-in-parallel-umbrella.md` (`#11-webcrypto-ops-not-in-parallel`). That item covers the end of a `fetch` and the arrival of a worker's message, with one wake.

## §5. The render decision (T3)

`TurnRender` compares a baseline (`RenderInputs`: document version, viewport, focus, the live state of form controls) with the state after the turn. Today the baseline is taken when a task is queued or a timer is due. A network or worker callback can change the document with neither.

- `HostDriver::has_deliveries` (NEW) says whether a network event or a worker message has arrived. It is a peek that joins two booleans, and neither the VM nor the shell looks inside them:
  - `NetworkHandle::has_events` (NEW, `elidex-net`), asked of the VM's handle: the buffer or the channel is not empty. A VM without a handle has none.
  - `WorkerRegistry::has_deliveries` (NEW, `elidex-api-workers`): for some worker, `WorkerHandle::has_delivery` (NEW) is true, that is, a message waits or the thread has ended. The second half matters: a worker that ends without a last message leaves an empty channel, and only `drain_worker_messages` finds that it is gone and releases it.
- If it is true, `run_turn` calls `TurnRender::before_script` and then delivers. `before_tasks` stays as today. An event that arrives after the peek waits for the next turn, so nothing is delivered without a baseline.
- With no delivery there is no copy of form state, so an idle page pays for two peeks.

## §6. Cost

**A handle for each document.** One registration for each document waits for the broker's answer (`register_with_ack`, at most 500 ms if the broker hangs). The broker sleeps in a `Select` that includes the control channel, so a registration wakes it.

Measured, release build, 500 handles in each run, all registered. Made one after the other: median 1.0 µs, p99 17 µs, slowest 28 µs. Made 5 ms apart, so that the broker sleeps in between: median 34 µs, p99 4.6 ms, slowest 14 ms. Our reading, not measured: the slow tail is the wait until the broker's thread is scheduled (the machine also ran other work, load average 4). So the usual cost is tens of microseconds for each document, next to its load, and a rare wait is a few milliseconds.

A page with 100 frames pays 100 of these, next to the load of 100 documents.

**A broker for a `credentialless` frame.** Each load of such a frame starts one broker thread, and it lives as long as the document that was built. A frame with a `src` or `srcdoc` loads twice at first (the initial `about:blank`, then its source), so it starts two, one after the other. The end of the document joins the thread. If a `WebSocket` is open then, the join waits for its closing, about 100 ms (`GRACEFUL_CLOSE_GRACE`). Not measured. Other frames pay nothing.

**The baseline of a turn with an arrival.** It copies the state of every form control once and compares it once. At top level this is new: such a turn has no baseline today. Measured, release build: one copy and one comparison take 0.5 µs without controls, 3 µs with 100 text fields and 28 µs with 1,000 (median of 500).

**An idle turn.** The network step and the worker step of the top level open one bracket each, in every loop turn. With this PR `run_turn` opens none if there is no work, at top level and in a frame. Measured, release build, one empty `tick_network`: 4.5 µs in a document without form controls, 14 µs with 100 and 100 µs with 1,000 (median of 500). The animation step (`advance_document_animation_frames`) opens a bracket of its own for each visible document in every loop turn. This PR does not change it.

## §7. Commits and tests

Each commit uses only what the ones before it made.

1. **Receiver**: `document_network_handle`, the builders, `FrameNetwork`, the cancels at the end of a document, the shared mock.
2. **Turn**: `has_deliveries` and the two peeks under it, `run_turn`, `run_frame_turn`, the current check, the three loops, the checkpoint after each answer.
3. **Render**: the baseline before a delivery (`before_script` in `run_turn`).

Comments that become false in commit 2, and change with it:

- `lib.rs`, `PipelineResult::run_queued_tasks`: "it has no network tick".
- `content/event_loop.rs`, step 5: the list of phases that may stage a navigation (`drain_timers`, `WindowInbox::deliver`, `tick_network`, `drain_worker_messages`), whose order changes; "the VM-native network turn" above the call of `tick_network`; "worker-drive needs_render now comes from the version-delta" above the call of `drain_worker_messages`. The last two go with the calls.
- `content/event_loop.rs`, step 6: the same list of phases in "the R9 BOTTOM drain"; and "Window-open routing stays EXACTLY-ONCE across THREE drain points". There, point 2 now also takes the opens of network and worker callbacks, and point 3 no longer takes "the LEFTOVER opens staged by the later `tick_network` / `drain_worker_messages`", only those of the steps that follow point 2.
- `content/iframe/thread.rs`: "Frame tick: run queued tasks, drain timers."
- `content/iframe/render.rs` and `content_focus_fixup_tests.rs`: the text that names `tick_iframe_timers`.
- `task_turn.rs`, `pump_host_turn`: "one generation followed by its due timers".
- `vm/host/fetch_tick.rs`: in the module text and in `tick_network`, that the reactions of the answers share one checkpoint; in `dispatch_realtime_event`, that a settled answer waits for the checkpoint at the end of `tick_network`. `Vm::tick_network` and `HostDriver::tick_network` say "a checkpoint at the end"; they get "after each task, and once at the end".

The text of `TurnRender` ("No queued work means no form-value copies") changes in commit 3. The texts on the handle in `content/iframe/load.rs` change in commit 1.

The last column names the commit that a test belongs to.

| # | Test | Commit |
|---|---|---|
| 1–6 | {top level, frame on the content thread, frame on its own thread} × {`fetch` settles, a worker's message arrives}, each with a timer as control. For the frame on its own thread `fetch` settles with a failure | 2 (frames) |
| 7 | the parent and a frame on its thread fetch at the same time; each gets its own answer, whichever turn runs first | 1 |
| 8 | the parent and a frame on its thread each have a `WebSocket`; each document receives its own socket's messages. The test, in `elidex-shell`, puts the events into the handle of one document with `NetworkHandle::rebuffer_events`, which is public; the model is `inject_ws_event_and_tick` in `vm/tests/tests_websocket/mod.rs` | 1 |
| 9 | a `fetch` callback and a worker's message each change the document of a frame on the content thread; the frame's display list changes. A second row sets only `input.value`, which does not change the document version. (The loop of a frame on its own thread renders in any case, so it has no row) | 3 |
| 10 | the second row of 9 at top level | 3 |
| 11 | a navigation at top level with a `fetch` in flight: the old request is cancelled at the broker, and the new document sees no event of the old one | 1 |
| 12a | a frame is removed with a `fetch` in flight and a live worker: no script runs, and the worker ends | control |
| 12b | the parent's own network callback removes the frame while an answer for that frame already waits; no script of the frame runs. The same with a worker callback of the parent, and with a due timer in the frame | 2, the current check |
| 13 | a worker whose thread ends without a last message: `has_deliveries` is true, and it is out of `worker_entities` after the next delivery (`elidex-js`); `WorkerHandle::has_delivery` alone (`elidex-api-workers`) | the "thread has ended" half of the peek |
| 14a | an idle page takes no baseline (`SNAPSHOTS` stays 0); a page whose only work is a rejected promise, a mutation observer or a custom element reaction queued by an event still runs it | control |
| 14b | an idle `run_turn` opens no bracket, at top level and in a frame. A counter for tests next to `SNAPSHOTS` counts the brackets that `run_turn` opens, not those of the animation step | 2 |
| 20 | a frame on the content thread sends a message to its parent and one to itself in one generation, while an answer waits for it; the parent's handler runs before the frame's second generation | 2 |
| 21 | at top level and in a frame, a turn with an answer and a worker's message runs one generation of a chain of messages to itself; a message that waits from the turn before comes ahead of one that a delivered callback posts | 2 |
| 22 | a message that a delivered callback posts to itself runs in the next turn, and its change is painted. While it waits the wait of the loop is zero, and afterwards it is not. An IndexedDB request and a `selectionchange` that such a callback causes arrive in the same turn | 2 |
| 23 | a custom element reaction that a delivered callback queues runs in the same turn | 2 |
| 15 | the siblings of one mock answer from one map and write to one log | 1 |
| 16 | every kind of document in a `credentialless` frame (URL, `srcdoc`, `about:blank`, error document) uses the frame's network: after the broker in `broker_keepalive` is shut down, a `send` on the document's handle returns false; and the document has the jar and the storage of the frame's network. A broker that cannot be started gives a disconnected handle. The row for a URL looks at the load, since that document has its own thread. A frame without the attribute is the control | 1 |
| 17 | two fetches are pending when the document is destroyed: `drain_recorded_outgoing` shows a `CancelFetch` for each, next to the closes, and no reaction runs. A second destroy sends nothing (`elidex-js`) | 1 |
| 18 | two answers in one turn: a reaction of the first, and a reaction which that one queues, run before the second promise settles. The same before a socket event of that turn (`elidex-js`) | 2 |
| 19 | a worker gets two answers in one tick, and a reaction of the first calls `close()`: the second is not delivered (`elidex-js`) | 2 |

Measured on the base (2026-12-25), with a probe that drives the two documents by hand: a frame on the content thread sends a `fetch` and its network step is then called. If the parent's step ran first, the frame's promise never settles; if the frame's ran first, it settles. With the real loop, timers run in all three kinds of document, and `fetch` and a worker's message arrive only at top level.
