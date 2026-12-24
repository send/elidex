# User activation and its three readers (PR U of umbrella W)

- Umbrella: `docs/plans/2026-12-window-load-waits.md` (§0, §1, §3, §5 items 5 and 7, §6 row U, cells W17, W18a, W18b, W20). What it decides is not repeated here.
- Base for code cites: `f537ca262`. Assumed on main: `location_navigation_type(requested, completely_loaded)` in `elidex-script-session`, called by `set_location`; the `Location` component setters, which go through `set_location`; `#11-key-event-with-no-focus-not-dispatched`, after which one function of `elidex-dom-api` (`focus`) gives the target of a key event for every owner: the focused element, or else the body element, the document element or the Document; P0, whose new file in `elidex-ecs` holds the Window root constructor.
- Everything here was read, not run. Paths without a crate are in `elidex-shell`, under `crates/shell/elidex-shell/src`.
- Narrows `#11-transient-activation-tracking` to `navigator.userActivation`, sticky and history-action activation, and the close watcher.

## §0. What this PR does

Two of the three readers take a constant today: `window.open` passes `false` (`native_window_open`, `crates/script/elidex-js/src/vm/host/window_dialogs.rs`), and a link click passes `true` (`crates/shell/elidex-shell/src/content/link_nav.rs`). The third, *Location-object navigate* step 3, does not look at activation at all.
U makes activation a fact on the Window entity. The shell writes it before it dispatches a trusted input event, the readers read it, and an open that makes a new tab consumes it.
A page sees no difference (umbrella §6, row U).

## §1. The state

`UserActivation` (NEW), a private component in P0's file of `elidex-ecs`, holds one `std::time::Instant`: the *last activation timestamp* (HTML §6.4.1). Three functions of `EcsDom` are its only access. Each takes the Window entity and, where it needs one, the time.

| Function (NEW) | Does | HTML |
|---|---|---|
| `notify_user_activation(window, now)` | sets the timestamp | §6.4.2, notification step 5.1 |
| `has_transient_activation(window, now)` | `last <= now` and `now < last + TRANSIENT_ACTIVATION_DURATION` (5 s) | §6.4.1, *transient activation* |
| `consume_user_activation(window)` | removes the component | §6.4.2, *consume user activation* step 5 |

- **No component** stands for both infinities. The definition of transient activation is false for each, and step 5 changes nothing when the timestamp is positive infinity. No reader tells "never" from "consumed"; sticky activation is a separate value in HTML, and it stays in the slot.
- **ECS check**: a fact of one entity, `Send + Sync`, with no VM handle, so a component (side-store rule of CLAUDE.md). An activation manager with a list of windows → a component on each Window and a walk by the owner of the Worlds. A timer that ends the activation → a comparison when it is read.
- **Clone**: only Nodes are cloned (`clone_subtree`, `clone_node_shallow`), and a Window is not one. A row in the policy table of `dom/tree_clone.rs` is not needed.
- **GC, unbind**: the component holds no `ObjectId`, so nothing is rooted and nothing is cleared. The Window entity outlives an unbind (`Vm::bind` reuses `HostData::window_entity`), and so does the activation: the handler of the next bracket reads it.
- **A new document** gets a new World and a new Window, without activation, as a new Window has in HTML. HTML keeps the old Window in one case (§6 item 5).
- The write moves no tree version and makes no mutation record, so it asks for no render.

**The Window exists before the first trusted input.** `Vm::bind` creates it at the first bind, and `run_initial_scripts` (`pipeline.rs`) opens a bracket also when there is no script and when scripting is disabled.

| Owner | Why no input comes earlier |
|---|---|
| Content thread | `content_thread_main` and `load_initial_document` build the pipeline, scripts included, before `run_event_loop`. `handle_navigate` runs the scripts of the new document in the call that installs it; input that is dispatched while it waits goes to the old document |
| In-process frame | `try_route_click_to_iframe` finds a frame only in the registry, and `register_iframe_entry` runs the scripts in the call that inserts the entry |
| Frame thread | the thread waits for `Activate`, builds, runs the scripts and only then enters `iframe_thread_main`, which takes the first input message |
| App inline mode | the pipeline is built before the `App` that holds it; `App::navigate` runs the scripts of the new document in the same call |

So the shell takes `window_entity` of `HostDriver` and does nothing when it is `None`. F and L2 of the umbrella keep the order "scripts, then input".

## §2. Invariants and where they cross

- **A1 written first**: activation is written before the event that causes it is dispatched.
- **A2 only from input**: only the shell's input handlers write it. No native and no event dispatch does.
- **A3 the named windows**: notification reaches the document's Window, its ancestors' and its same-origin descendants'. Consumption reaches every Window of the tree.
- **A4 one clock**: writer and reader compare values of `Instant::now()`.
- **A5 own Window in the call**: after an open that makes a new tab returns, the caller's Window has no activation.
- **A6 one owner for each World**: a World is written only by the thread that has it.

| Pair | Where they meet |
|---|---|
| A1 × A3 | One call writes all Windows that this thread has, before the first event of the input. A frame thread writes its own Window before its dispatch |
| A1 × focus | The shell moves focus before it dispatches `mousedown`. The write comes before the focus change, so a `focus` or `blur` listener reads the same value as the `mousedown` listener |
| A2 × script events | `element.click()` and `dispatchEvent` run inside the VM, which has no writer. The click that `handle_label_click` dispatches on a control writes nothing; the real `mousedown` before it did |
| A3 × A6 | The tree is spread over Worlds and threads. The parent writes for itself and its in-process frames, and a message carries the rest (§3.2) |
| A3 × A5 | The call consumes one Window, the routing consumes the tree. The routing repeats the caller's Window, which changes nothing |
| A4 × A6 | No timestamp crosses a thread: a frame thread takes its own time when it handles the message |
| A5 × A1 | A turn routes the opens of an input before it takes the next message from the loop, so a consumption does not erase the activation of a later input. One exception: a form submission, the default action of a click or a key, runs before that drain, and when it waits for a service worker, `handle_navigate` dispatches the messages that arrive. The drain of a later input among them routes the earlier open, after the later input wrote its activation, and erases it (§6 item 9). U does not change the order of the drain |
| A5 × link | `perform_link_default_navigation` runs after the drain has routed the opens of the click's listeners, so the link reads the state after their consumption |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §6.4.1 Data model | transient activation | never; inside; at the end of the duration; consumed | `has_transient_activation` | ✗ (sticky, history-action: the slot) | yes |
| WHATWG HTML §6.4.2 Processing model | notification 2–5.1 | the document; ancestors; descendants by origin | `ContentState::notify_user_activation` (NEW) | ✗ (5.2–5.4: the slot) | yes |
| WHATWG HTML §6.4.2 Processing model | activation triggering input event | `keydown` but for Esc and reserved keys; `mousedown` | `is_activation_triggering` (NEW) | ✗ (the shell dispatches no pointer or touch event) | yes |
| WHATWG HTML §6.4.2 Processing model | consume 1–5 | own Window; the tree | `resolve_window_open` (NEW); `ContentState::consume_user_activation` (NEW) | ✗ (from a frame: §6) | yes |
| WHATWG HTML §7.2.4 The Location interface | Location-object navigate 3 | loaded or not × activation | `location_navigation_type` | ✓ | yes |
| WHATWG HTML §7.2.2.1 Opening and closing windows | window open step 13 | new tab; existing; named | `native_window_open` | ✓ | yes |
| WHATWG HTML §7.3.1.7 Navigable target names | choosing a navigable 8, third case, 8.1 | `_blank`; a name that the search does not find | `resolve_window_open`; `route_window_opens`; `link_nav.rs` | ✗ (first case: no popup blocker is configured; substeps 7 to 9, and the link path in the shared disposition: N8; substeps 2 to 6 and 10: `#11-browsing-context-model-window-open-postmessage`; the search itself: §6 item 6) | yes |
| WHATWG HTML §4.6.5 Following hyperlinks | follow the hyperlink 7, 11 | `_blank`; `_top`, `_parent` | `perform_link_default_navigation` | ✗ (a link with a name that is not found: §6 item 7; step 6 for named targets: with the search) | yes |
| WHATWG HTML §7.4.2.1 Supporting concepts | snapshot source snapshot params 2 | *has transient activation* | the argument of `top_navigation_allowed` | ✗ (the other items are not touched) | yes |
| WHATWG HTML §7.4.2.4 Preventing navigation | allowed by sandboxing to navigate 3.1, 3.2 | the two flags × activation | the argument; the predicate stays | ✗ (steps 1, 2, 4–6 and the test of step 3: N2b, which extends `resolve_window_open` with the relation) | yes |

N2b and N8 are PRs of `docs/plans/2026-09-ibp-sandbox.md`.

**Breadth**: K=1, M=10. One PR.

### §3.1 User-input touch audit

The new input is the event type, the key and the modifiers, all from the shell. The target string, the URL and the flags reach the same functions as before. No page value reaches the timestamp.

### §3.2 Who writes, and where

A new file `content/user_activation.rs` (NEW) has three methods of `PipelineResult` for its own Window, which read `Instant::now()` and call §1; `ContentState::notify_user_activation(source)`, where `source` is the top document or the frame at an element; `ContentState::consume_user_activation()`; and `is_activation_triggering(event_type, key, reserved)`.
The tree has two levels: only `ContentState` has an `IframeRegistry`. `#11-nested-iframe-loading` extends the two walks when a frame's document gets frames.

| Input | Site of the write | Windows |
|---|---|---|
| Click in the top document | `handle_click`, after the hit test and the routing to a frame, before any focus change | the top one, and each in-process frame whose `runtime.origin()` equals the top document's |
| Click in an in-process frame | `try_route_click_to_iframe`. The frame's hit test moves before the parent's focus change; a hit writes | the frame's and the top one |
| Click routed to a frame thread | the same function, before `MouseClick` is sent | the top one. `dispatch_click_in_pipeline` then writes the frame's, after its hit test |
| `keydown` in the top document or an in-process frame | `handle_key`, `try_route_key_to_iframe`: before the dispatch, and before the check that skips it when nothing is focused and no listener matches | as for a click |
| `keydown` routed to a frame thread | `try_route_key_to_iframe`, before `KeyEvent` is sent | the top one. `dispatch_key_in_pipeline` then writes the frame's, also before that check |
| App inline mode | `App::handle_click` after the hit test, `App::handle_keyboard` before the same check | the one Window: this mode has no frames |

**To a frame thread, downwards.** A notification never has to cross. `load_iframe_from_url` starts a thread exactly when the frame's origin differs from its parent's, so a frame thread is not a same-origin descendant. This holds while the thread keeps its first document: nothing in production sends `BrowserToIframe::Navigate`. F, if it sends it, and `#11-nested-iframe-loading`, where a frame below a thread can have the top document's origin, must check it again.
A consumption crosses as `BrowserToIframe::ConsumeUserActivation` (NEW), and the thread's loop calls its pipeline's method. The channel is in order, so a click that was sent earlier is consumed and one that is sent later is not. The message needs no generation: HTML takes the active window of each navigable at that time.
**From a frame thread, upwards.** Nothing is reported. The parent routed the input, so it writes for itself when it routes. The parent acts on input that it handled, not on a message from the frame's document, and HTML's order (written before the dispatch) holds.

### §3.3 Which keys

`mousedown` counts for every button. `keydown` counts unless `key` is `"Escape"` (the value `key_map.rs` gives) or the key is a shortcut that the shell reserves. A repeat counts, and so does a modifier key alone: HTML leaves out only those two kinds. `keyup`, `mouseup`, `click` and `wheel` do not count. Neither a focused element nor a listener is a condition: HTML §6.6.4 sends the key to the body or the document element when nothing is focused, and §6.4.2 writes before the dispatch, whoever listens.

What the shell reserves today is written in two places: `check_tab_shortcut` with the Alt+Left and Alt+Right arms in `app/threaded.rs`, and the same two arms in `app/inline.rs`. A reserved key that has an effect never reaches the page. One without an effect does: Ctrl or Cmd with 5 when there are three tabs, or Alt+Left in inline mode with no earlier entry. It is still reserved, so it must not count.
So the shortcuts become one table: `browser_shortcut(key, mods) -> Option<BrowserShortcut>` (NEW), on the DOM key and `ModifierState`, in a file `shortcuts.rs` (NEW).

Threaded mode reserves all of it: Cmd (macOS) or Ctrl with `t`, `w` and `1` to `9`; Ctrl+Tab and Ctrl+Shift+Tab; Alt+Left and Alt+Right. App inline mode has no tabs and reserves the last two only.
The two handlers match on its value to choose their action, and the writers of §3.2 ask whether there is one. What each key does, and which keys reach the page, stays as it is. The `[evidence]` tags on the comment lines of `check_tab_shortcut` move with those lines.

### §3.4 The clock

Readers and writers call `Instant::now()`, the monotonic clock of the process, which the VM's timers and `performance.now()` use too. HTML compares two *current high resolution times* of one Window; the time origin of that Window cancels out, so absolute instants give the same answer. The coarsening of High Resolution Time (§4 *Time Origin*, *coarsen time*) is not applied, because no interface returns the timestamp.
There is no clock to replace in a test. A test moves the activation, not the clock: it calls `notify_user_activation(window, t)` with `t` = now for "inside", and with `t` = now − `TRANSIENT_ACTIVATION_DURATION` for "after". The exact limits are tested in `elidex-ecs`, where the time is an argument.

## §4. The readers and the consumption

| Reader | After U |
|---|---|
| `location_navigation_type(requested, completely_loaded, has_transient_activation)` | `Replace` when the document is not completely loaded and there is no activation; otherwise `requested`. `set_location` passes the bound Window's state. `reload()` does not run this step |
| `window.open` | the native calls `resolve_window_open` (NEW) in `elidex-script-session`, with the bound `EcsDom` and Window, the target, the flags and the time. It reads the activation, asks the pure `window_open_disposition`, and for `OpenTab` consumes the Window. Unbound: no Window and no activation, as today. N2b extends this entry |
| link default action | `link_source_has_activation(state)` (NEW, `link_nav.rs`) reads the top document's Window when the link is followed. Its value is the second argument of `top_navigation_allowed`, in place of `true` |

`resolve_window_open` is in the session crate because step 8.1 is part of the algorithm; the native converts the arguments and queues the result (Layering mandate).

On main and after U. "loading": the document is not completely loaded. The `window.open` column is a frame's document with the flags of `allow-top-navigation-by-user-activation`. The link column is the value that the default action passes, not the verdict.

| The script or default action runs | `location.href = x`, loading | `window.open(x, '_top')` in the frame | Link: activation passed |
|---|---|---|---|
| in a listener of a trusted `mousedown`, `mouseup`, `click` or counted `keydown`, with no new tab opened before it | replace → push | blocked → allowed | — |
| as the default action of a trusted primary click | — | — | true → true |
| … after a listener opened a new tab, or 5 s after `mousedown` | — | — | true → false |
| in a timer or a callback, less than 5 s after such an input | replace → push | blocked → allowed | — |
| … 5 s or more after it, or after a new tab was opened | replace → replace | blocked → blocked | — |
| in a listener of a `keydown` that does not count, with no earlier input | replace → replace | blocked → blocked | — |
| in a listener of a click that a script made, with no earlier input | replace → replace | blocked → blocked | no default action in the shell |

With no top-navigation flag set, or with both set, activation changes nothing: step 3.3 allows, or 3.1 and 3.2 both block.
The link passes a snapshot (§7.4.2.1): the state when the navigation starts, not the fact that a click began it. Every trusted click but those of the third row has the activation that its own `mousedown` wrote.
Neither caller tests step 1 of §7.4.2.4, *source is target*, which allows `_top` and `_parent` in a top document whatever the flags and the activation. U changes the source of the argument only; the relation is derived once, by N2b (§6 item 8). A top document has no sandboxing flags today, so no page meets the difference.

**Consumption.**

| Open | Own Window | The other Windows |
|---|---|---|
| `window.open` to a new tab (`OpenTab`) | in the call | when `route_window_opens` takes the `Popup`, also if its URL is then refused: HTML consumes before it navigates |
| `window.open` with a name that the search does not find, `aux_nav_allowed` | when it is routed (umbrella §5 item 5), also if its URL is then refused | the same |
| … with a name that it finds, or without `aux_nav_allowed` | not consumed | not consumed |
| Link to `_blank`, popups allowed | when its URL has parsed, before the shell refuses a scheme | the same |
| Link with a name that no frame has | not consumed: it navigates the current document (§6 item 7) | not consumed |
| `_self`, `_top`, `_parent`; blocked | not consumed | not consumed |

"Finds" is `find_iframe_by_name`, which searches the frames of the document. HTML's search begins with the document's own navigable (§6 item 6).
`resolve_nav_url` parses and refuses in one step. It is split in two for the `_blank` arm (§4.6.5 step 7 chooses the navigable after step 4 has parsed the URL); its other callers keep the whole.
`ContentState::consume_user_activation` walks the top document's Window and every in-process frame, whatever its origin, and sends the message to every frame thread.

## §5. Commits

1. `elidex-ecs`: the component, the constant and the three functions, with their unit tests.
2. Shell: `browser_shortcut`; the two keyboard handlers use it. No change of behaviour.
3. `elidex-script-session` and `elidex-js`: the new argument of `location_navigation_type`, `resolve_window_open`, the two natives. Nothing writes activation yet, so every answer is as on main.
4. Shell: the writes of §3.2, the message, the consumption by the routing and by a link to `_blank`.
5. Shell: the link reader takes the tracked state. It comes after 4, so no commit passes "no activation" for every click.

Each commit corrects the comments of the code it changes. The full list:
- The slot's name or "no tracking yet": `crates/core/elidex-plugin/src/sandbox.rs` (doc of `top_navigation_allowed`), `crates/script/elidex-js/src/vm/host/window_dialogs.rs`, `crates/shell/elidex-shell/src/content/link_nav.rs`, `crates/script/elidex-js/src/vm/tests/tests_window_open_modals.rs`, and in `crates/script/elidex-script-session/src/navigation.rs` the docs of `window_open_disposition` and `location_navigation_type`. None of them names the slot afterwards.
- Steps 3.2/3.3 of §7.4.2.4, which are 3.1/3.2: `sandbox.rs` (the same doc, and the comment in the test over the two flags), `navigation.rs` (the doc, and one test comment), `link_nav.rs`, `tests_window_open_modals.rs`.

File sizes (`wc -l`): `content/event_handlers.rs` 953. If the calls bring it over 1000, its section "Iframe event routing" is a unit of its own and moves out first, in a commit before 4. `app/threaded.rs` 854 gets smaller.

At landing, outside the code:
- `#11-transient-activation-tracking`: the narrowed text.
- `docs/plans/2026-09-ibp-sandbox.md`: the row of that slot. `docs/plans/2026-09-ibp-sandbox-input.md`, section C: in the row of `window_dialogs.rs`, `resolve_window_open` is the session's entry that N2b extends; in the row of `link_nav.rs`, N8's `activation = true` becomes the tracked state.
- `#11-nested-iframe-loading`: it extends the two walks of §3.2. `#11-browsing-context-model-window-open-postmessage`: its routing of a frame's open calls the same consumption, and it owns §6 items 6 and 7.

## §6. Known differences

Besides §5 items 5 and 7 of the umbrella:
1. A click routed to a frame thread activates the parent's Window also when the thread's hit test finds nothing and no event fires.
2. An open called in a frame: a `_blank` one consumes only that frame's Window, a named one consumes nothing. The shell does not take a frame's requests yet, so it opens no tab and does not learn of the call (`#11-browsing-context-model-window-open-postmessage`).
3. App inline mode drops every open. A `_blank` open still consumes in the call; a named one does not.
4. Between the call and the routing, the Windows of the frames still have their activation. No reader in a frame has an effect that a page sees (umbrella §0).
5. When a same-origin document replaces the initial `about:blank`, HTML keeps the Window, and so its activation (§7.5.1, *create and initialize a Document object* step 10). Here every document has a new World.
6. A name that is the document's own finds it in HTML. Here it is not found, so `window.open` opens a tab and consumes (`#11-browsing-context-model-window-open-postmessage`).
7. A link with a name that is not found opens a new tab in HTML, and consumes. Here it navigates the current document (the same slot).
8. Step 1 of §7.4.2.4 is not tested (§4). Receiver: N2b.
9. An open that waits behind a form submission can erase the activation of a later input (§2, A5 × A1).

`navigator.userActivation.isActive` would show all but 8, so the narrowed slot lists them.

## §7. Cells

"Today" is main with the changes of the header. "new": the state cannot be built there.

| Cell | Input | Expected | Today | Mutant that turns it red |
|---|---|---|---|---|
| W17 a | VM, loading, activation at now: `location.href = '/a'`; `assign('/a')`; `replace('/a')` | push; push; replace | replace each: red | `set_location` passes `false` |
| W17 b | the same with no activation; with activation at now − 5 s | replace each | guard | `set_location` passes `true`; the end of the duration is not tested |
| W18a | VM, `iframe_depth` 1, by-activation flags: `window.open('/x', '_top')` with activation; with none; at now − 5 s | returns null and a push navigation to `/x` is queued; null and nothing is queued, twice | first red | the constant `false`; the constant `true` |
| W18b 1 | a click in the top document that has a `srcdoc` frame and a frame with `sandbox` and `srcdoc` | active: top, first frame. Not active: the sandboxed one | new | no origin test; no descendants |
| W18b 2 | a click in the plain frame; in the sandboxed one | active: the clicked frame and the top. Not active: the other frame | new | no ancestor; the walk for the top document used for a frame |
| W18b 3 | a click on a frame whose entry has a test's channel; the frame thread's dispatch run on a pipeline | the top is active and `MouseClick` is sent; the pipeline's Window is active | new | no write at the routing; none in the thread |
| W18b 4 | an in-process frame, `srcdoc` and `sandbox="allow-scripts allow-top-navigation-by-user-activation"`; a click on its button, whose `mousedown` listener calls `window.open(x, '_top')` with an absolute URL; the same with a `focus` listener | the frame's runtime has a queued push navigation to `x`, in both | red | the write after the dispatch; after the focus change |
| W18c 1 | each in a fresh document: `keydown` of `a`, `Shift`, a repeat; `keydown` of `a` with nothing focused and no listener, in the top document and in an in-process frame (no click before: the fixture sets the parent's focus and `focused_iframe`); `Escape`; `keyup` of `a`; Ctrl or Cmd with `5` | active for all up to `Escape`; not active from there | new | no test for Escape; reserved keys not asked; the event type not tested; the write sits after the check for a listener |
| W18c 2 | app inline mode: a click; Alt+Left with no earlier entry; Ctrl or Cmd with `t` | active; not active; active | new | inline mode asks for every shortcut, or for none |
| W18c 3 | `dispatchEvent` of a `MouseEvent`, `click` and `mousedown`, in a timer (`el.click()` does not exist: `#11-vm-host-synthetic-dom-event-dispatch`) | not active | new | a write in the dispatch path |
| W18d | the top document; a click on a link whose listener calls `preventDefault()`; the same with a listener that also calls `window.open('/x')`; then `link_source_has_activation`. Third: the document modelled as a frame's (`set_iframe_depth(1)`, `allow-scripts allow-popups` and by-activation flags), a click on a `_top` link whose listener calls `window.open('/x')` | true; false; one tab opens and the link does not navigate | new; new; red | the function answers `true`; the consumption is missing; the default action still passes `true` |
| W20 a | VM, loading, activation: `window.open('/x'); location.href = '/y'` | one tab is queued; replace | guard; with W17 a and without the consumption, red | consumption only when the open is routed |
| W20 b | shell, after that open is routed: the top Window, an in-process frame of each origin, a frame thread | none is active; the message is sent | new | only same-origin frames; no message |
| W20 c | a frame thread's loop: click, a test's question, the message, the question again | active; not active | new | the message has no effect |
| W20 d | `window.open('/x', 'nobody')`; with the name of a frame; with `nobody` and no `allow-popups`; a link to `_blank`; with a `javascript:` URL: that link, `window.open` to `_blank` and to `nobody` | after the routing consumed; not; not; consumed; the last three consumed in every Window and no tab | new | consumption for every named open; for none; none for a link; after the scheme is refused |

No cell expects a block where the source is the target. So the first two parts of W18d test the value, not the verdict; the verdict over flags × activation is the predicate's test in `sandbox.rs`. W18a and the third part of W18d set `iframe_depth`, which neither reader looks at yet, so that they stay right with N2b.
The shell's half of W17, a click while the page loads, starts with L2, because no input is handled before. For W20 c the loop takes a `#[cfg(test)]` message that answers with the state, as `TestWindowMessage` does today.

**Tests by crate**
- `elidex-ecs`: never written; at `last`; just before `last + 5 s`; at `last + 5 s`; before `last`; consumed; written again after a consumption; two Windows.
- `elidex-script-session`: `location_navigation_type` over the eight combinations; `resolve_window_open` consumes for `OpenTab` and for no other disposition.
- `elidex-js`: W17, W18a (it replaces `open_top_by_user_activation_only_is_blocked_for_script`), W20 a; the activation is still there after an unbind and a bind.
- `elidex-shell`: `browser_shortcut` as a table, and the other cells. `link_top_nav_rekey_honours_user_activation_flag` is deleted: it calls only the predicate, whose own test has its cases.
- WPT: `html/user-activation` needs `navigator.userActivation` and goes with the slot.

## §8. Decided

- The parent writes when it routes to a frame thread, and the thread reports nothing — specification (written before the dispatch); Security by structure.
- An absent component is also "consumed" — specification: the definition gives one answer for both infinities.
- A shortcut without an effect does not count, and there is one table — specification ("reserved by the user agent"); One issue, one way.
- A link to `_blank` consumes, before the scheme is refused — specification (§4.6.5 steps 4 and 7, §7.3.1.7 step 8.1).
- Step 1 of §7.4.2.4 is left to N2b — One issue, one way.
- A key's write waits for neither a focused element nor a listener — specification (§6.4.2, §6.6.4).
- The write comes before the focus change — specification: it precedes the event, and the focus change here belongs to the same input.
