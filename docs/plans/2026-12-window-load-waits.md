# The end of loading: phases and one wait (umbrella W)

- Draft 6, 2026-12-24 (PM 3243, 3245, 3252, 3253; plan reviews 1 to 3 worked in). Owner: the DOM/form lane. L1, L2, D and L3 below are PRs of this memo. Closes `#11-window-load-does-not-wait-for-frames` (L3), `#11-document-readiness-one-source` (D), `#11-window-load-legacy-target-override` (T).
- Base for code cites: `f537ca262`, plus `57706413b` (`mark_completely_loaded`, `is_completely_loaded` in `elidex-ecs`, `dom/document_loading.rs`), assumed on main. Everything here was read, not run.
- This memo says where each fact lives, who writes it, and what a page sees after each PR. Which line goes into which function is for each PR's plan; §6 lists what each plan settles.

## §0. What this decides

The Window's `load` fires before any frame of the page has started to load: `run_initial_scripts` (`pipeline.rs`) runs the scripts, `DOMContentLoaded`, "complete" and `load` in one call, and the three owners of a top-level document (`content_thread_main`, `load_initial_document`, `handle_navigate`) call `scan_initial_iframes` after it.
A page also reads "complete" from `document.readyState` at every moment: `native_document_get_ready_state` (`vm/host/document_accessors.rs`) returns a constant.

After this program the end of loading is a sequence of tasks (HTML §13.2.7 steps 4, 8, 10, 11). Step 10 is one wait: nothing delays the load event of this document. Frames are the first reason; scripts follow with S5 of `docs/plans/2026-12-script-element-umbrella.md`, images and style sheets later. Each Document has its readiness in one place.

| Not here | Receiver |
|---|---|
| Scripts as a reason; deferred scripts (steps 7, 9) | S5 of the script umbrella (§8) |
| Images and style sheets as reasons. Parsed `<img>` and `<link>` are fetched before any script runs | `#11-img-dynamic-image-request`, `#11-link-stylesheet-dynamic-fetch`, `#11-css-background-images-never-loaded` |
| Frames inside a frame's document: only `ContentState` owns an `IframeRegistry` | `#11-nested-iframe-loading`. The child's wait then comes first with no change here |
| `pageshow` and *page showing* (steps 11.9–11.11) | `#11-pageshow-never-fired` |
| The frame's navigable made in the insertion steps; attribute steps run for a same-value set | `#11-frame-navigable-created-at-reconcile` |
| A frame's document read by its parent (`contentWindow`, `contentDocument` are null) | `#11-windowproxy-browsing-context`. The cells observe a frame through events at its element and through components |
| A document fetch blocks the content thread | `#11-navigation-fetch-blocks-content-thread` |
| A fragment-only navigation of a frame (*navigate* step 16) | `#11-iframe-fragment-navigation` |
| `navigator.userActivation`, sticky and history-action activation, the close watcher | `#11-transient-activation-tracking`, narrowed by U to these |
| `window.open` and `location` called in a frame (the shell takes those requests only from the top document's runtime); a named target resolved inside the call | `#11-browsing-context-model-window-open-postmessage` |
| A blocked `_top` from `window.open`: HTML throws "SecurityError" (§7.2.2.1 step 16.1, *navigate* step 6.2.1) | `#11-window-open-blocked-navigation-returns-null` |
| Step 8.4, the ServiceWorkerContainer's client message queue | `#11-sw-client-postmessage-inbound` |
| A 204 answer makes no document in HTML (*finalize* step 3) | `#11-navigation-no-content-answer-makes-a-document`, a small PR right after L3 |
| Steps 1–3, 5, 6 (the parser's own state), 12 (printing); 8.1, 8.3, 11.4, 11.8, 11.13 (timing: no interface reads it); 8.5, 11.6, 11.7 (WebDriver BiDi); §7.5.8 step 5 (no container but `iframe` exists) | none |

## §1. Where things live

| Fact | Form | Crate | Its one writer |
|---|---|---|---|
| Where a Document is in its loading | `LoadPhase` (NEW), a component on the Document: `Parsing`, `ContentLoadedQueued`, `Delayed`, `LoadQueued`, `Complete`, `CompletelyLoaded` | `elidex-ecs` | `EcsDom::set_load_phase` (NEW) (§13.2.7; §3.1.5 *update the current document readiness*), which replaces `mark_completely_loaded` |
| Readiness; completely loaded | read from `LoadPhase` (`EcsDom::readiness` (NEW), HTML §3.1.5; `is_completely_loaded`, §7.5.8). `ReadyState` moves down from `elidex-script-session`; `SessionCore`'s `document_ready_state` and the `CompletelyLoaded` marker go away | `elidex-ecs` | — |
| `document.readyState` | the native calls the handler `GetReadyState` (`elidex-dom-api`) through `invoke_document_accessor`; the handler reads the Document it is called on. With no VM bound the accessor answers its fallback, "complete" | — | — |
| A reason to delay | `DelaysLoadEvent { document }` (NEW), a component on the delaying element (HTML §4.8.5; §4.12.1.1 for a script) | `elidex-ecs` | for a frame: `set_frame_navigation` |
| The wait | `EcsDom::load_event_is_delayed` (NEW) (§13.2.7 step 10): is there a `DelaysLoadEvent` for this Document | `elidex-ecs` | — |
| Is a step due | `EcsDom::loading_step_due` (NEW) (§13.2.7 steps 8, 10, 11), given a Document (§4) | `elidex-ecs` | — |
| A frame's load | `FrameNavigation` (NEW), a component on the `<iframe>` element (§4.8.5; §7.4.2.2 *navigate*), in place of `lazy_pending` and of `loaded_src` / `loaded_srcdoc` of `IframeEntry` | shell (only its frame system reads it) | `set_frame_navigation` (NEW) |
| User activation | `UserActivation` (NEW) on the Window entity, with its test, its constant, the write and the consumption for one Window (HTML §6.4.1, §6.4.2); the time is an argument | `elidex-ecs` | those functions |

Side-store rule of CLAUDE.md: each is a fact of one entity, `Send + Sync`, with no VM handle, so each is a component. `IframeRegistry` keeps what is not `Send`: pipelines and channels. `finished_documents` stays there: it is a queue of events, not a fact of an entity.
`DelaysLoadEvent` is a component of its own beside `FrameNavigation`: the wait is one query in `elidex-ecs` for every kind of delaying element, and a script, an image or a style sheet writes the same mark.
No clone copies any of them (`dom/tree_clone.rs`): a clone has no parser and no navigable.
Idiom table: a counter of pending loads → marker component + query. A queued "fire load" closure → a phase on the entity that the owner's loop advances. A list of pending frame loads keyed by element → a component on the element.

**`FrameNavigation`** has the connection's incarnation, an order key, the authored `src`, `srcdoc` and `loading` (what the live `IframeData` is compared with), and three fields that follow HTML: `lazy` (*current navigation was lazy loaded*), `awaits_view: Option<source>` (*lazy load resumption steps*), `current: Idle | Queued(params) | Loading(generation)` (the ongoing navigation and the document it makes). `source` is the parsed URL, the `srcdoc` text or `about:blank`. `params` is what HTML fixes when *navigate* runs (step 18, *snapshot target snapshot params*, §7.4.2.1): the source, the sandboxing flags, the referrer policy, and `credentialless`; a lazy frame takes them when it resumes.
`DelaysLoadEvent` is present exactly when `lazy` is false and `current` is not `Idle` (cell W23). "—" below means untouched, whatever the other fields hold.

| HTML §4.8.5, §7.4.2.2 | `awaits_view` | `current` | `lazy` |
|---|---|---|---|
| Post-connection step 4, or attribute change step 4 (`srcdoc`; `src` with no `srcdoc`), run *process the iframe attributes*. Step 2.2, the URL is null (an inclusive ancestor's document has it, fragment aside) | — | — | — |
| … step 2.3, `about:blank` at the initial insertion: the element's `load` at once | — | — | — |
| … steps 1.2, 2.6, the frame will lazy load | `Some(source)` | —: a load in progress goes on | true |
| … steps 1.3, 2.7, *navigate* | — (none can be set: the attribute is eager) | `Queued(params)` | false |
| Attribute change step 1 (`loading` becomes eager), or the frame comes into view: the resumption steps, *navigate* | taken | `Queued(params)` | — (true) |
| *Navigate* by a named target | `None` if the frame will lazy load (step 12) | `Queued(params)` | — |
| Shell: the load's turn comes (J8) | — | `Loading(generation)` | — |
| Shell: an outcome, "loaded" or "died", for exactly that generation | — | `Idle` | — |

Only *navigate* replaces `current`, so two navigations before the load's turn make one request.
HTML runs the attribute change steps at once; the shell sees a change later. So there is one reconciliation of one element: `loading` first, then `src` and `srcdoc`, then the authored values are stamped. The rescan calls it, and a named navigation calls it before it writes; a frame with no component yet gets one there. The connection's end removes the component. The element's `load` is apart: it fires for the generation that the entry shows (today's test in `fire_finished_frame_loads`), also when `current` has moved on.

**`LoadPhase`** by kind of Document:

| Document | `LoadPhase` | `readyState` |
|---|---|---|
| Parsed for a navigable | `Parsing` when its owner installs the browsing context | loading, interactive, complete |
| Initial `about:blank` of a frame | `CompletelyLoaded` from registration (HTML §7.3.2.1 steps 24, 27). A later navigation to `about:blank` is an ordinary load | complete |
| `DOMParser` | until D none, and "complete" as on main. From D: `ContentLoadedQueued` when `parseFromString` returns, after "interactive" (§8.5.1). It stops at `Complete`: no browsing context (step 11.2) | interactive; complete in a later task, with `DOMContentLoaded`, then one `readystatechange` |
| A clone, `new Document()`, made in Rust | none | complete, the initial value |
| Bound before, no longer bound | keeps its component | what it had |

## §2. Invariants and where they cross

- **J1 one truth**: a Document's loading state is one component with one writer; a bound VM's reader has no value of its own.
- **J2 separate tasks**: the parser scripts, `DOMContentLoaded` and `load` are separate tasks, and the loop may run anything between the last two.
- **J3 one wait**: every reason is the same component, and the wait is one query.
- **J4 one writer for a frame**: `DelaysLoadEvent` on a frame is written only with its `FrameNavigation`.
- **J5 right document**: a step or an outcome of a replaced document or load reaches nobody.
- **J6 progress**: a step runs exactly when `loading_step_due` is true, and it moves a phase forward, registers a frame, or makes the predicate false. Nothing in a turn repeats without a bound.
- **J7 one report**: a frame's document tells its parent once, after its own `load` (`IframeToBrowser::DocumentLoaded`, `finished_documents`).
- **J8 loads after steps and after the render**: a queued frame load runs only in a turn in which the top document has no due step, after that turn's render.
- **J9 painted**: what a step's listeners change is painted through the owner's render comparison.
- **J10 activation**: transient activation is a tracked fact, written before a trusted input event is dispatched.

| Pair | Where they meet |
|---|---|
| J1 × J5 | The phase lives on the Document of its own World. A navigation replaces the pipeline and the World, so nothing that could fire the old `load` survives |
| J1 × several Documents | From D, a World can hold `DOMParser` documents that are due. A turn moves each Document that was due at its start by one step, and the owner reports only the bound one. A page that parses in every turn can neither pile them up nor hold back a frame or `load` |
| J2 × J10 | Between the tasks an input can run a handler that sets `location.href`. Location-object navigate step 3 then needs the activation. So U lands before L2 |
| J2 × the first display | `start_document`: the parser scripts' task, the registration of the frames, the bound Document's `DOMContentLoaded` step if it is due, then the display list. No render, input or frame fetch lies between. A Document's animation baseline is established at its first display and not before. When S5 makes that step wait for scripts, it is not due and the display goes first: the predicate decides. The same rule holds for every Document that is displayed (a frame's, in process or in a thread, and app inline mode's): whoever starts it runs that step before its first display |
| J3 × J6 | A frame that a script appended may not be registered when the wait is about to end. The step that would end it runs one pass of the rescan first. A pass that registered a frame or queued a load ends the step and leaves the phase; the next turn asks the predicate again. A page whose blank frame's `load` listener appends another frame each time holds its own `load` back for ever, but each turn ends |
| J4 × the old document | While a newer load is `Queued`, the old document is shown and is not touched: its events come if their tasks run before it is replaced. Its report finds no `Loading` of its generation and settles nothing |
| J4 × lazy | A frame that waits for the view has no mark, and none when it resumes or is navigated by name: `lazy` stays true. A lazy return while a load is in progress takes the mark away |
| J4 × the element's `load` | `current` becomes `Idle` before the element's `load` is dispatched: a listener that navigates the frame again writes a new `Queued`, which a later write would erase |
| J4 × a dead thread | A frame thread that ends before its report is an outcome like a report: element, generation, "died"; no `load` at the element |
| J6 × J8 | With L3, `Delayed` with a reason makes the predicate false and the queued loads run. Before L3 it is true until `load` has fired, so every frame load comes after `load`, as on main |
| J7 × J2 | The report comes after the `load` step, from the frame thread's loop or from the parent's turn for an in-process child |
| J9 × two pumps | The steps are not part of `pump_host_turn`, which also runs for children and static builds: each owner has one place that steps, and a finish cannot be lost |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §13.2.7 The end | 4, 8 | "interactive" in the parser's task; `DOMContentLoaded` in its own | L1, L2 | ✗ (8.1, 8.3–8.5: §0) | yes |
| WHATWG HTML §13.2.7 The end | 10, 13 | nothing delays; something delays | L3 | ✓ | yes |
| WHATWG HTML §13.2.7 The end | 11.1–11.3, 11.5, 11.12 | "complete"; `load` at the Window with the target override; completely loaded | L1, L2; the override in T | ✗ (the rest of 11: §0) | yes |
| WHATWG HTML §13.2.7 The end | 4, 8, 11.1, 11.2 | a `DOMParser` document | D | ✓ | yes |
| WHATWG HTML §13.2.7 The end | 7, 9 | deferred scripts; scripts that run as soon as possible | none, S5 | ✓ | yes |
| WHATWG HTML §8.5.1 The DOMParser interface | `parseFromString` 4, 5 | returns after "interactive" | D | ✗ (the XML branch is not touched) | yes |
| WHATWG HTML §3.1.5 Reporting document loading status | update the readiness 1, 2, 4; the getter | same value; new value; no parser | L1 | ✗ (3: timing) | yes |
| WHATWG HTML §7.5.8 Finishing the loading process | completely finish loading 2–4 | no container; `iframe` container | L2 | ✗ (5: §0) | no |
| WHATWG HTML §7.3.2.1 Creating browsing contexts | 24, 27 | the initial `about:blank` | L2 | ✓ | no |
| WHATWG HTML §4.8.5 The iframe element | post-connection 3, 4; attribute change 1, 4; process the iframe attributes 1.1–1.3, 2.1–2.7; shared attribute steps 1–5 | the rows of §1 | F | ✗ (a same-value set, and the order of two changes in one handler: §5) | yes |
| WHATWG HTML §2.5.7 Lazy loading attributes | will lazy load element steps 1–3 | lazy; eager | F | ✗ (1: `#11-nested-iframe-loading`) | yes |
| WHATWG HTML §7.4.2.1 Supporting concepts | snapshot target snapshot params | sandboxing flags; the iframe's referrer policy | F | ✓ | yes |
| WHATWG HTML §4.8.5 The iframe element | delays the load event | not ready; navigating; its own load delayed; lazy; no navigable | L3 | ✓ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 12, 17, 18, 21 | lazy container; a parent; the snapshot; a newer navigation | F (12, 18, 21), L3 (17) | ✗ (16: §0; the rest is not touched) | yes |
| WHATWG HTML §7.4.2.3.1 The usual cross-document navigation case | finalize 2, 3 | a document; none | L3 | ✗ (3: §0) | yes |
| WHATWG HTML §7.2.4 The Location interface | Location-object navigate 3 | not completely loaded × activation | U | ✓ | yes |
| WHATWG HTML §6.4.1 Data model | transient activation | inside the duration; outside; consumed | U | ✗ (sticky, history-action: §0) | yes |
| WHATWG HTML §6.4.2 Processing model | notification 2–5.1; consume 1–5 | the window, its ancestors, same-origin descendants | U | ✗ (5.2–5.4: §0; the shell dispatches no pointer or touch event) | yes |
| WHATWG HTML §7.3.1.7 Navigable target names | choosing a navigable 8, third case, 8.1 | a new top-level traversable | U | ✗ (first case: no popup blocker is configured) | yes |
| WHATWG HTML §7.2.2.1 Opening and closing windows | window open steps 13, 16.1 | consumption inside the call; a blocked navigation | U | ✗ (16.1's exception: §0) | yes |
| WHATWG HTML §7.4.2.4 Preventing navigation | allowed by sandboxing to navigate 3.1, 3.2 | the two top-navigation flags × activation | U (the argument) | ✗ (1, 2, 4–6: N2b of the sandbox umbrella) | yes |
| WHATWG HTML §7.5.9 Unloading documents | unload a Document 12 | `unload` at the Window with the target override | T | ✗ (salvageable state is always false) | no |

**Breadth**: K=1, M=22. Eight PRs.

### §3.1 User-input touch audit

- `location`, a form submission and `window.open` now run while the document is loading. They already read `is_completely_loaded` or take the activation as a parameter; no new input reaches them.
- A frame's document decides when it reports, so a page can hold its parent's `load` back. HTML asks for that, and the parent learns the same fact from the element's `load` today. No other fact about a frame is read, whatever its origin or sandbox.
- U gives activation to the windows that §6.4.2 steps 2–4 name: the document's, its ancestors', and the descendants that are same origin with it, compared as `elidex_plugin::SecurityOrigin`.

## §4. The phases and the predicate

| Task | Does | Phase after |
|---|---|---|
| Parser scripts | the scripts; "interactive" and its event (step 4); the due timers that this task runs today; style and layout | `ContentLoadedQueued` |
| a step | `DOMContentLoaded` (step 8) | `Delayed` |
| a step | the wait is over (steps 10, 11, 13); nothing else | `LoadQueued` |
| a step | "complete" and its event (`Complete`). With a browsing context: `load` at the Window, then completely loaded | `CompletelyLoaded`; `Complete` for a `DOMParser` document |

`loading_step_due(document)` is true in `ContentLoadedQueued` and `LoadQueued`, and in `Delayed` when `load_event_is_delayed` is false. It reads components only: no version, no render state. Before L3 nothing delays, so `Delayed` is always due and is one more step.

| Who asks | About |
|---|---|
| An owner's wait time: zero when true | any Document of a World it drives (its own, and its in-process children's) |
| A turn's steps | each Document that is due at the turn's start, one step each (before D only the bound one can be due) |
| Whoever starts a Document (`start_document`, a frame's build, app inline mode), before its first display | the bound Document, for the `DOMContentLoaded` step only |
| J8 and the order of the frames' loads | the top document only |

In `Delayed` with a reason the predicate is false: the thread sleeps as it does today, and a frame that never reports costs nothing. A zero wait is always followed by a phase change, a registered frame, a settled outcome, a queued load that ran, or a false predicate.
The owners are the content loop (the top document and its in-process children), the frame thread's loop, app inline mode's pump, and a build with no event loop, which settles itself within the bound that `finish_static_tasks` has (`MAX_STATIC_MESSAGE_TURNS`).
Between the tasks the loop runs what it runs today. A navigation or a cross-document traversal replaces the document; if it fails, the old one goes on. `Shutdown` tears down before any step of its turn.
**Held back for ever, as HTML does**: a frame thread whose script never returns never reports. Nothing else holds `load` back but the page itself (J3 × J6).

## §5. Known differences

1. The parent's delay ends at the child's report, after the child's `load`; HTML ends it one task earlier (step 13). The order a page then sees is one HTML allows.
2. The shell makes a frame's navigable at its reconcile, not in the insertion steps, and finds a new `src` by comparing values. So the rescan runs inside the wait's last step, and setting `src` to the value it has loads nothing. Two attribute changes in one handler are seen together: `src` then `loading` cannot be told from the reverse.
3. The first scan stays after all parser scripts: right for a script before the frame, wrong for one after it, until `#11-parser-blocking-script-execution`.
4. A document fetch blocks the content thread (`#11-navigation-fetch-blocks-content-thread`).
5. `window.open('/x', 'name'); location.href = '/y'` in one handler while loading, with no frame of that name: HTML consumes in the call and replaces. Here a miss is known when the shell routes the open, so the second call still pushes.
6. A frame whose answer is a 204 gets a document, a report and an element `load` (§0).
7. A blocked `_top` returns null (§0).

## §6. The PRs

Order: the `#11-location-member-setters` PR (not this memo's; same function as U) → the PR of `#11-key-event-with-no-focus-not-dispatched` (not this memo's; same function as U) → P0 → U → F → T → L1 → L2 → D → L3. T needs nothing from F and may land before it. Each has its own plan and `/elidex-plan-review`.

| PR | Content | A page sees, against main |
|---|---|---|
| **P0** | Two moves with no other change: the test module of `content/iframe/lifecycle.rs` (`wc -l`: 981); the Window and worker root constructors of `dom/mod.rs` (`wc -l`: 999, 1017 on `aeb8023e3`), a cohesive group that `UserActivation` joins | nothing |
| **U** | User activation and its three readers (Location-object navigate, `window_open_disposition`, `top_navigation_allowed`); consumption. The duration is 5 s: HTML §6.4.1 leaves the number open ("at most a few seconds"), so it is a product constant chosen by the project (PM 3243), not a measurement of another engine | nothing: `window.open` answers null in every case, a frame's request is not taken up (§0), and no input runs while a document loads |
| **F** | `FrameNavigation`; the scan registers and queues, the load runs in a later turn (J8); the settling of outcomes; step 2.2. Acceptance (PM 3245), against main with one and with five large in-process frames: the top page's first display is faster, all frames are shown within 1.05 times | the page is displayed before its frames are fetched; a frame's `load` comes turns later; two navigations of a frame in one handler make one request; a frame removed before its turn makes none; an element can get the `load` of its old document after a new `src` was set; a frame with its parent's URL stays blank, and so a blank frame in a page at `about:blank` gets no `load`; a lazy frame's relative `src` is parsed when it is set and no longer follows a later `pushState` |
| **T** | `#11-window-load-legacy-target-override`: a `DispatchEvent` flag set where `load` and `unload` are fired | `event.target` of the Window's `load` and `unload` is the document |
| **L1** readiness | `LoadPhase`, `ReadyState` moved down, the native through the handler. `run_initial_scripts` still does everything in one call and writes the phases | `readyState` is "loading" in a parser script and its timers, "interactive" from its event on, "complete" from the second `readystatechange` on; a frame's document answers for itself. A `DOMParser` document still answers "complete" |
| **L2** tasks | the predicate, the steps, `start_document`, the owners, the report after `load`, the initial `about:blank` born loaded | frames are registered before `DOMContentLoaded`: a blank frame's `load` comes before it, and a relative `src` no longer follows a `pushState` of its listener. `load` is in a later turn: timers, input, network, animation frames and observers run before it; a navigation asked for while loading replaces the document before its `load` listeners run; a timer there that sets `location` replaces, a click handler that sets it pushes, a form submission replaces. A blank frame whose `src` is set by a `DOMContentLoaded` listener gets two `load` events. The first display comes before the `load` listeners; what they change is painted a turn later, and a transition can start for a style they change. A parser script's 0 ms timer reads "interactive". A `DOMParser` document still answers "complete". A frame's own `load` and its element's `load` come in later turns |
| **D** `DOMParser` documents | their `LoadPhase`; one step for each due Document in a turn. Closes `#11-document-readiness-one-source` | a `DOMParser` document reads "interactive", then "complete" in a later task, and gets `DOMContentLoaded` and one `readystatechange` |
| **L3** the wait | `DelaysLoadEvent`, the query term, the mark in `set_frame_navigation`, the rescan in the wait's last step. Closes `#11-window-load-does-not-wait-for-frames` | "complete" and `load` come after the frames that delay; the frames' requests come before `load`; a frame thread that never reports holds `load` back, and a page can hold back its own (J3 × J6) |

What each plan settles, without changing this memo:
- **U**: which shell function walks the Windows of the tree, and where it is called for the content thread, the routing to a frame, the frame thread and app mode; which keys are left out besides Escape; how a frame thread is told of a consumption; the comments that name the slot, and those with the old step numbers 3.2/3.3 of §7.4.2.4, which are 3.1/3.2.
- **F**: what `Queued` holds (§1) is a required point of its plan's review; the home of the order counter; where the "died" outcome is put, given that `drain_frames` only reads the tree; the order of `route_window_opens`, the rescan and the queue in one turn; the two parts of `try_load_iframe_entity`; that a load which ran asks for the parent's next render; what the test helper does with queued loads, and which tests must see real turns.
- **L1**: a test that no Document answers a worse `readyState` than on main; the unbound fallback.
- **L2**: one stepping site for each owner; how a child's step reaches the render comparison; that the display after a navigation sets the render baseline of the new World; `defer_until_registered` of `DocumentActivation` as "an event loop owns this document"; the stale `TODO(S5-6b stage2 …)` above the lifecycle dispatch; that a child steps before the turn's reports are fired (W6 (b)); that a frame thread's own navigation is a start site too; that the list of due Documents is not kept across a message that replaces the World.
- **D**: that `elidex-form` sets a parsed document's first phase; where a `DOMParser` document's listeners keep their callbacks when the page drops it before the later task (`#11-domparser-document-lifetime`).

Overlaps: `#11-oop-iframe-loop-no-network-tick-or-task-drain` (the frame thread's loop); PR-5 of `docs/plans/2026-12-webcrypto-in-parallel-umbrella.md` (`idle_wait_timeout`); #1282 (`aeb8023e3`), which is on the main that P0 starts from: `screen.rs` reuses a completed screen while its `Inputs` match, so each PR that adds a component checks that neither style nor layout reads it, or adds it there; N2b of `docs/plans/2026-09-ibp-sandbox.md` (moves `top_navigation_allowed`); `#11-initial-about-blank-flag`; H-1 of `docs/plans/2026-12-m4-12-exit-gates-umbrella.md` (when a load is over); `#11-domparser-document-lifetime`; `#11-unload-fires-for-failed-navigation` (W13).

## §7. Cells

"Today" is the path a page uses at the header's base (`f537ca262` with `57706413b`). "new": the state cannot be built today. Cells about components are Rust tests.

| Cell | Input | Expected | Today | PR |
|---|---|---|---|---|
| W1 | `<iframe src>` or `srcdoc`; listeners for the element's `load`, `readystatechange`, the Window's `load` | the element's `load`, "complete", the Window's `load`; the child is `CompletelyLoaded` before the first | red: the Window's `load` is first | L3 |
| W2 | the same with a frame thread | the parent's `load` only after the report | red | L3 |
| W3 | `<iframe>` with no `src`, in a page with a URL of its own | element `load` at registration, before `DOMContentLoaded`; the child is `CompletelyLoaded`, no event is dispatched in it; `current` is `Idle` | guard for the element; red for the rest | F, L2 |
| W4 | a `loading=lazy` frame out of view; scrolled in; navigated by a named target; `loading` set to eager with no other change | `load` never waits and no mark is set; the last one starts the load at once | guard | F, L3 |
| W4b | a lazy frame out of view whose `src` changes, then scrolled in | one request, for the new URL | guard | F |
| W4c | a lazy frame that waits for `/a`: `f.loading = 'eager'; window.open('/b', 'f')`; `f.src = '/c'; window.open('/b', 'f')`; a frame appended and navigated by name in one handler | one request each time, for `/b` | guard | F |
| W4d | `sandbox`, `referrerpolicy`, `credentialless` changed while the load is `Queued` | the document is made with the values of the moment it was queued | guard | F |
| W5 | a `DOMContentLoaded` listener removes the delaying frame | `load` fires; no element `load`; no component left | guard | L3 |
| W6 | a frame's `src` changes (a) while its document loads, (b) after its report is queued | the old document's element `load` comes if its task runs before the new document replaces it, in (b) always; one for the new; the parent's `load` follows the new one's | red | F, L3 |
| W6b | a lazy return (`loading=lazy` and a new `src`, out of view) while `current` is `Queued`; while it is `Loading` | the mark goes; the load in progress goes on; `load` does not wait | new | L3 |
| W7 | the load fails; is refused; is too deep | the error document loads; the element's `load`; then the parent's | red (the order) | L3 |
| W7b | `<iframe src>` with the page's own URL, with and without a fragment; the same set while `current` is `Queued`, and while `Loading` | no request for it, no element `load`; a load in progress goes on | red: it loads | F |
| W8 | a frame thread ends before its report; a second load of that frame is `Loading` when the end is noticed | the parent's `load` fires, no element `load`; the second load's mark stays | guard; new | F, L3 |
| W9 | a frame thread that never reports | no `load` after any number of turns; the wait time is not zero; no step runs | red | L3 |
| W10 | during the wait a frame is appended by a `DOMContentLoaded` listener; a timer; a `ResizeObserver` callback in a render with no other change | each delays | red | L3 |
| W10b | in a page with a URL of its own, a blank frame whose `load` listener appends another blank frame with the same listener; then `Shutdown` | no `load`; every turn ends; `Shutdown` is handled | new | L3 |
| W11 | a frame appended in the task after the wait ended | does not delay | guard | L3 |
| W12 | the element's `load` listener sets `src` again | the parent waits for that load too | red | L3 |
| W13 | navigate the page while it waits; also with the navigation failing | old document: no `load` after a success, one after a failure; new document: one | new | L2, L3 |
| W14 | a 0 ms timer set by a `DOMContentLoaded` listener | runs before `load` (HTML fixes no order; the cell pins this loop) | red | L2 |
| W15 | `readyState` in a parser script, in a `readystatechange` listener (twice), in the `DOMContentLoaded` and `load` listeners, afterwards; in a 0 ms timer of a parser script | loading, interactive and complete, interactive, complete, complete; interactive | red for all but the last three: the constant | L1; the timer in L2 |
| W15b | `dp = new DOMParser().parseFromString(…)`: `dp.readyState` at once and in a later task; listeners added at once. Also in a frame | interactive, then complete; `DOMContentLoaded`, one `readystatechange`, no `load`; the frame reports once | red | D |
| W15f | `new DOMParser().parseFromString(…).readyState`, at once and later | complete both times, as on main, until D | guard | L1, L2 |
| W15c | a clone, `new Document()`, a bare document a test binds, the accessor unbound; every kind of Document against main | complete; never a wrong value where main answers right | guard | L1 |
| W15d | `GetReadyState` on two Documents of one World in different phases | each its own | red | L1 |
| W15e | a timer that parses a `DOMParser` document in every turn; a frame; a `load` listener | the frame loads and `load` fires; no parsed document stays due | new | D, L3 |
| W16 | `location.href = x` in a parser script, in each listener, in a timer before `load`, in one after | replace four times, then push. A document that navigates before `load` is replaced before its `load` listeners run | guard for the kinds; red for the listeners (they run today); new for the timer | L2 |
| W17 | a document that is not completely loaded: `location.href = x` with activation inside the duration; with none; after it. Shell, while loading: a click whose handler sets it; a click that submits a form | push; replace; replace. Push; replace | first red; new | U; the clicks in L2 |
| W18a | flags `allow-top-navigation-by-user-activation`: `window.open('/x', '_top')` with activation; with none | a top navigation is queued; null and nothing queued. The test pins today's null; `#11-window-open-blocked-navigation-returns-null` changes that value | first red | U |
| W18b | a trusted click in the top document; in an in-process frame; routed to a frame thread | the clicked document, its ancestors and its same-origin descendants have `UserActivation`; a frame with an opaque origin below it does not | new | U |
| W20 | while loading, in one handler with activation: `window.open('/x'); location.href = '/y'`. After the open: an in-process frame's Window, a frame thread | replace; consumed; told | red without the consumption in the call | U |
| W21 | `Shutdown` while the page waits | `unload`, no `load` | new | L2 |
| W22 | a `DOMContentLoaded` listener replaces the content; a `load` listener changes it again | the first display list has the first change and not the second; the same for the first display of an in-process frame, of a frame thread and of app inline mode | red: both | L2 |
| W22c | a `DOMContentLoaded` listener adds a class that changes a property with a transition | the first display list has the end value | guard | L2 |
| W22b | a reload whose new document ends at the same tree version as the old one | the display list is the new document's | guard | L2 |
| W23 | after every frame cell | the mark is on an `<iframe>` exactly when `lazy` is false and `current` is not `Idle` | — | L3 |
| W24 | a build with no event loop: a `load` listener changes the tree; one sets only `input.value`; one queues a task for ever | completely loaded and displayed with each change; the build returns | guard | L2 |
| W25 | app inline mode, no input; a `load` listener sets only `input.value` | `load` fires; a repaint is asked for | guard; new | L2 |
| W26 | a slow in-process frame; a `DOMContentLoaded` listener starts a `fetch` | its request starts before the frame's | guard | F, L2 |
| W27 | after every cell: the turns with a zero wait | each changed a phase, registered a frame, settled an outcome or ran a queued load | — | L2, L3 |
| W28 | two in-process frames; record `load` and the frames' requests; a `src` set in the turn of a load | F to L2: `load`, then the requests. L3: the requests, then `load`. The load runs after the render and requests the new `src` | guard | F, L2, L3 |
| W29 | an in-process child's `load` listener changes its tree; one sets only `input.value` | the child is painted in that turn; its parent hears of the finish once | red for the second | L2 |
| W30 | a `load` or `unload` listener at the Window reads `event.target`, `event.currentTarget` | the document, the window | red | T; guarded in L2 |

Mutants: the mark written outside `set_frame_navigation` → W23. An outcome settled without the generation test → W8. `lazy` cleared by a named navigation or a resumption → W4. A null URL or a lazy return that resets `current` → W7b, W6b. The element's `load` tied to `current` → W6 (b). `Idle` written after the dispatch → W12. No rescan in the wait's last step → W10. The rescan repeated inside the step → W10b. A version test in front of the step → W27. Zero wait in `Delayed` → W9. A queued load in a turn with a due step, or before the render → W28, W26. `load` in the step that ends the wait → W14. The initial `about:blank` through the phases → W3. The native keeps a constant → W15. The session's value for every Document → W15d. One Document a turn → W15e. A report for a Document that is not bound → W15b. The step inside `pump_host_turn` → W29. A step outside the render comparison → W24, W25. The display before the `DOMContentLoaded` step, or after a turn → W22. The display only when the version moved → W22b. Activation to every descendant → W18b. Consumption only when the open is routed → W20. No test of the parent's URL → W7b. The override left out of the `load` step → W30. A named navigation written before the reconciliation → W4c. A load that reads the live attributes → W4d. The baseline taken in the parser's task → W22c. A form submission that reads the activation → W17.

Supported-surface tests: `elidex-ecs` unit tests for the components, the query, the predicate and the activation functions; shell tests for the cells. WPT: `html/semantics/embedded-content/the-iframe-element` (the load-event files), `html/user-activation`, minus what §0 leaves out.

## §8. What S5 changes on top, and edits to the script umbrella

S5 sets `DelaysLoadEvent { document: preparation-time document }` where *prepare the script element* sets *delaying the load event* (HTML §4.12.1.1) and clears it where HTML does. It runs the deferred scripts in the parser's task after "interactive", and decides whether step 9 needs a term of its own in the predicate. It adds no phase machinery and no wait.

Edits to `docs/plans/2026-12-script-element-umbrella.md` (listed, not made):
1. §0 (the sentence that names the loop), §6 row S5 and the bullet "From S3 to S5": `run_initial_scripts` is the parser scripts' task after L2.
2. §1, row `ScriptState`: take out "delays the load event"; it is `DelaysLoadEvent`.
3. §3, row "§13.2.7 The end": S5 keeps steps 7 and 9; 4, 8, 10, 11 are this memo's.
4. §6, row S5: "adds the deferred scripts to the parser's task and the script reason to the wait"; "Waits for" gains L3.
5. §6, the last bullet: name this memo. The bullet "Between S4 and S5": the reason is "S4 sets no reason"; S4 may set it once L3 is on main, and C26 then turns green in S4.
6. §7, C26 and C27: expected values stay. C27 is `Delayed` holding after `DOMContentLoaded`.

Edit to `docs/plans/2026-09-ibp-sandbox.md` (listed, not made): the row of `#11-transient-activation-tracking` names N2b's plan as the one that re-evaluates it; after U the slot holds only what §0 names, and that plan re-evaluates the rest.

## §9. Decided, and open

Decided (PM 3243, 3245, 3252, 3253): `UserActivation` on the Window entity (U's plan confirms it exists before the first input); 5 s; the first scan after the parser scripts; U narrows its slot; the order of §6; step 2.2 in F; the form of the first display; L1 split in three, and `DOMParser` documents in D.

Open: nothing in this memo; §6 lists what each PR's plan settles.
