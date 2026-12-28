# Activation behavior inside DOM dispatch — umbrella plan (Q1–Q4, P0, E, SW)

Base: `origin/main` e8db1f3e7. The three click paths are described in the shape they have after the pending caret change (focus and caret follow an uncancelled `mousedown`); that change lands first. Nothing here was built or run: every statement about the code is from reading, and §11 lists what was not read. Slot: this is the first program of `#11-element-lifecycle-hooks` (its contracts "activation in every dispatch path" and "no `elidex-script-session` → `elidex-dom-api` cycle").

## §0. What is decided, and what a page gains

A click's default action for links, buttons, checkboxes, radios and labels is chosen and run by the DOM dispatch algorithm (DOM §2.9), not by the shell after the dispatch returns. Three homes:

| What | Home |
|---|---|
| which element kinds have activation behavior (one tag table) | `HtmlElementHandler` in `elidex-plugin` |
| the procedure: choosing activationTarget, legacy-pre-activation, listeners, activation or legacy-canceled-activation | the node dispatch in `elidex-script-session` |
| what each behavior does | a new engine-independent crate, `elidex-html-interaction` (NEW; depends on `elidex-form`, `elidex-dom-api`, `elidex-script-session`; `elidex-shell` and `elidex-js` depend on it) |

Requests that leave the document (follow a hyperlink, navigate for a form, open a window) are values on an ordered component of the Document entity where they arose; the document's owner performs them.

The program is seven PRs. Each replaces the old writer or entry in the same PR; none adds a registry or queue without a user.

| PR | Content | Behavior |
|---|---|---|
| Q1 | an entity captured before a possible document replacement cannot be used after it | unchanged but for §8 D1 |
| Q2 | one outbound-request component per Document; all writers and readers move to it | unchanged |
| Q3 | one node-dispatch procedure for both node entries; dispatch flag and GC root separated; a `once` registration is taken in one step | unchanged |
| Q4 | the shell's submit / reset synchronous part becomes one function of the new crate | unchanged |
| P0 | the four "press → mousedown, mouseup, click" sites become one entry per document | unchanged but for §8 D2 |
| E | pure state transitions and request builders move to the new crate, called by the old shell code | unchanged |
| SW | the switch: §2.9 activation for every node entry; link, submit / reset, label, checkbox, radio, Enter / Space move; the shell's selection, toggles and forwarding go | changes: §8 D3–D13 |

**What SW fixes** — the 11 rows that are red on main (measured on 6952e28dd):
- mouse (4): a press on a `<span>`, a `<b><span>` or an `<img>` inside a submit button submits; on a `<span>` inside a reset button resets;
- keyboard (7): Enter on a link; Enter and Space on `<button>`, `<input type=submit>` and `<input type=button>` each fire one `click`.

A `click` that a script dispatches (`dispatchEvent` of a `MouseEvent`) runs the same activation.

**What stays green** (acceptance, not gains): a direct press on a button; an element inside `type=button`; a `<span>` inside `<a>` or `<label>`; an element inside a disabled button (0 submissions); Space and Enter on a checkbox; Space on a link (no activation).

**Not in SW**: `<select>` (input side; only its relocation, §8 D9); `<summary>` (after the `details` writer of the same slot — its three red rows are that PR's acceptance); the `click()` binding; the correction of the `suppress_default` rule (`#11-script-navigation-suppresses-hyperlink`); the assigned-slot path (`docs/plans/2026-10-content-visibility.md`); new actions in app mode; navigation performed for a frame document (§5.4); the default button of implicit submission.

## §1. Where things live

### §1.1 Idiom table (what is not translated from an object-oriented engine)

| Familiar shape | Here |
|---|---|
| a virtual `defaultEventHandler` on each element class | a kind declared by the tag's handler + one `match` on the kind in the behavior crate |
| per-element "pre-click state" member | a value returned by legacy-pre-activation, held on the stack of that one dispatch |
| a frame / page object that owns "pending navigation" | an ordered component on the Document entity (`OutboundRequests`, NEW), drained by the owner |
| callback from DOM code into the embedder | none: the behavior writes a value; the owner reads it in its own phase |
| "is this document still current" checks at each use | a generation carried by the handle (`ScopedEntity`, NEW) and by each request |

### §1.2 The declaration (`elidex-plugin`)

`HtmlElementHandler::activation` (NEW) returns `ActivationKind` (NEW): `None` (default), `Hyperlink`, `Button`, `Input`, `Label`; `Summary` is added by the `<summary>` PR. `html_activation_kind(namespace, local_name)` (NEW) is the one lookup; it resolves the built-in handlers by static dispatch. `create_html_element_registry` registers 6 tags today (verified 2026-12-29 by reading `crates/core/elidex-plugin/src/handlers/html.rs`: `div`, `a`, `img`, `script`, `button`, `iframe`), and has no production caller outside `elidex-plugin` (`git grep -n create_html_element_registry -- crates` hits only that crate). SW adds the handlers for `input`, `label` and `area` and makes `html_activation_kind` the first production reader. Whether an element has activation behavior depends on namespace and local name only (an `a` without `href` has it and does nothing). The SVG `a` element follows a hyperlink on main (`find_link_ancestor_with_target` matches the tag in any namespace and reads `href` before `xlink:href`); its row stays, declared for the SVG namespace.

### §1.3 The procedure (`elidex-script-session`)

After Q3 one function, `dispatch_node_event` (NEW), holds DOM §2.9 from path construction to step 13. Both node entries call it: the shell entry `script_dispatch_event_core` (`crates/script/elidex-script-session/src/event_dispatch/mod.rs`) and the VM's `dispatch_script_event` (`crates/script/elidex-js/src/vm/host/event_target_dispatch.rs`). The third caller of `run_phases` (`crates/script/elidex-js/src/vm/host/event_target_dispatch_vm.rs`, targets that are not nodes) has no activation and does not call it. Production `run_phases(` call sites: 3 (verified 2026-12-29 via `git grep -n -P 'run_phases\(' -- crates ':!*tests*'`).

SW adds the two traits below to that function's required arguments. A driver cannot dispatch at a node without them, so no entry can skip activation.

```rust
// elidex-script-session::event_dispatch::activation (NEW in SW; ActivationHost arrives in Q4)
pub trait ActivationBehaviors {
    type Saved; // legacy-pre-activation record of ONE dispatch
    fn has_activation_behavior(&self, dom: &EcsDom, node: Entity) -> bool;
    fn legacy_pre_activation(&self, dom: &mut EcsDom, target: Entity) -> Option<Self::Saved>;
    fn activate(&self, host: &mut dyn ActivationHost, target: Entity, event: &ActivationEvent);
    fn legacy_canceled_activation(&self, dom: &mut EcsDom, target: Entity, saved: Self::Saved);
}
/// What a behavior may read of the event (step 12.1): `target` after step 11 (None when
/// clearTargets applied), `is_trusted`, and the modifiers (for the request's policy only).
pub struct ActivationEvent { pub target: Option<Entity>, pub is_trusted: bool, pub modifiers: Modifiers }
pub trait ActivationHost { // implemented by every node driver
    fn dom(&mut self) -> &mut EcsDom;
    fn document(&self) -> Entity;
    fn generation(&self) -> DocumentGeneration;
    /// A nested DOM §2.9 dispatch at a node of this document, through the same procedure;
    /// returns the value of step 13 (false if canceled).
    fn fire(&mut self, event: &mut DispatchEvent) -> bool;
    fn deliver_records(&mut self, records: &[MutationRecord]);
    fn sandbox_flags(&self) -> SandboxingFlagSet;
    fn has_transient_activation(&self) -> bool;
    fn consume_user_activation(&mut self);
    fn focus(&mut self, node: Entity); // the driver's existing focusing path (§4.4)
}
```

`ActivationHost` has no method that performs a navigation: a behavior appends to `OutboundRequests` through `dom()`. A document with no script engine uses a driver whose listener snapshots are empty; path, activation and requests are the same (every `PipelineResult` has a runtime today — `PipelineResult::dispatch_event` goes through `with_bound` — so this is pinned by a unit test with a stub driver in `elidex-script-session`, not by a shell test).

### §1.4 The behaviors (`elidex-html-interaction`)

One type implements `ActivationBehaviors`: `HtmlActivation` (NEW). `has_activation_behavior` is `html_activation_kind(..) != None`. The behaviors call existing engine-independent functions and add no second copy: `toggle_radio` and the radio group in `crates/dom/elidex-form/src/radio.rs`, `find_label_target` and `is_label` in `crates/dom/elidex-form-core/src/label.rs`, `is_submit_button` in `crates/dom/elidex-form-core/src/button.rs`, `build_form_submission`, `find_form_ancestor` and `reset_form` in `crates/dom/elidex-form/src/submit.rs`, `close_the_dialog` in `elidex-dom-api`. The crate is also the home of the engine-independent part of input default actions (the key → "fire a click" decision of §6.7 is its first member), which is why it is a crate and not a module of `elidex-form`.

## §2. Invariants and where they meet

Axes: **ACT** one activationTarget per dispatch, chosen while the path is built · **PRE** legacy-pre-activation runs before any listener and is undone from saved values · **FLAG** the event's dispatch flag is unset at step 12 · **ROOT** the event object stays alive for the whole call · **NEST** a behavior may dispatch another event · **REQ** an outbound request is resolved at the step and performed by the owner · **GEN** nothing of a replaced document is used · **ENTRY** every node entry runs the same procedure · **DIS** disabled controls · **ORD** requests keep issue order.

| Pair | The intersection, in one line |
|---|---|
| ACT × NEST | a label fires `click` at its control: the inner dispatch picks the control first, so the label on the inner path is never chosen; no "already toggled" argument exists |
| ACT × tree change | the target is fixed at path construction; a listener that moves the target under another link does not re-pick; the behavior reads the chosen element's current attributes |
| ACT × non-bubbling | a non-bubbling `click` picks only the target itself or a new shadow-adjusted target (steps 6.5, 6.9.8.2), never a plain ancestor (6.9.6.1) |
| PRE × cancel | a canceled click restores checkedness and indeterminateness from `Saved`; a radio restores the saved member only if it is still in the element's current group, else unchecks the element |
| PRE × NEST | `Saved` lives in the frame of its own dispatch; a nested dispatch at the same checkbox has its own record |
| PRE × listener writes | a listener that sets `checked` or changes `name` / `type` between pre and cancel is not replayed by an inverse toggle; only the saved values are written back |
| FLAG × NEST | at step 12 the original event is re-dispatchable: an `input` listener fired by the behavior may `dispatchEvent` the original `click` |
| FLAG × ROOT | two stores: the flag is a field of the event object (steps 1–10); the root is a scope entry for the whole call, popped by a guard on every exit |
| FLAG × service worker events | `waitUntil` / `respondWith` read the flag, not the root set |
| ROOT × unwind | the guard pops on unwind; the flag is cleared by the same guard, so a panic leaves neither set |
| NEST × borrow | the behavior takes `dom()` for one short borrow at a time and holds none across `fire` |
| NEST × microtasks | `fire` from a shell-entered dispatch runs each listener's checkpoint as a top-level listener call does; from a script-entered dispatch none runs until the outer script ends (same as nested `dispatchEvent` today) |
| REQ × GEN | each request carries the generation of its document; the owner drops a request whose generation is not the pipeline's; the generation is never a sandbox permission |
| REQ × ORD | one sequence number per document across hyperlink, form, `location` and `window.open` writers |
| REQ × receiver rules | "last script navigation to the same navigable wins" and `suppress_default` are rules of the reader, applied to the ordered list; the writer never drops |
| REQ × sandbox / user activation | the popup check and the consumption of user activation happen at the step, and their result is stored in the request |
| REQ × frame | a frame document's requests are taken by the frame's owner; nothing of the parent reads a child's component |
| GEN × input handler | after any step that may replace the document, the handler resolves its `ScopedEntity`; `None` ends the turn's continuation |
| ENTRY × interface kind | `isActivationEvent` is answered once from `DispatchEvent`: the VM sets it from the event's interface, the shell from the payload |
| ENTRY × listener absence | skipping a dispatch when no listener is on the path is allowed only where no activationTarget can exist (key events); a `click` is always dispatched |
| DIS × user input | the input entry does not dispatch `click` at a disabled form control (HTML §4.10.19.5); a script-dispatched `click` is dispatched |
| DIS × behavior | `button` returns at its step 1 when disabled; `input` returns at step 1 only when not mutable and neither checkbox nor radio — a script-dispatched click toggles a disabled checkbox |
| DIS × label | a label does not fire `click` at a disabled labeled control |
| ORD × window opens | window opens are performed before navigations of the same turn, in issue order (main's phase order), from the one component |
| key × ACT | Enter / Space only fire `click` at the focused element; they change nothing themselves |
| key × focus change | Space arms on `keydown` and fires on `keyup` only if the same element still has focus; a canceled `keydown` / `keyup`, a focus move or a document replacement disarms |

## §3. Spec coverage map

Numbering is that of `webref body dom concept-event-dispatch` on 2026-12-29. The table was started from `.claude/tools/webref coverage-map`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §2.9 Dispatching events | 1, 10 | dispatch flag set / unset | Q3: flag field of the event object, `dispatch_node_event` (NEW) | ✓ | yes |
| WHATWG DOM §2.9 Dispatching events | 6.4 | event is a MouseEvent and type is `click` | SW: `DispatchEvent::is_activation_event` (NEW) | ✓ | yes |
| WHATWG DOM §2.9 Dispatching events | 6.5 | target has activation behavior | SW: `build_propagation_path` | ✓ | yes |
| WHATWG DOM §2.9 Dispatching events | 6.9.6.1 | plain ancestor; needs `bubbles` and no target yet | SW: `build_propagation_path` | ✓ | yes |
| WHATWG DOM §2.9 Dispatching events | 6.9.8.2 | new shadow-adjusted target; no `bubbles` condition | SW: `build_propagation_path` | ✓ | yes |
| WHATWG DOM §2.9 Dispatching events | 6.6–6.9.2 | assigned-slot traversal | not touched (absent on main; the slot-path work) | ✗ | yes |
| WHATWG DOM §2.9 Dispatching events | 6.12 | activationTarget has legacy-pre-activation | SW: `dispatch_node_event` (NEW) | ✓ | yes |
| WHATWG DOM §2.9 Dispatching events | 6.13–6.14 | capture, bubble | unchanged: `run_phases` | ✓ | yes |
| WHATWG DOM §2.9 Dispatching events | 7–11 | cleanup, clearTargets | Q3: one copy in `dispatch_node_event` (NEW) | ✓ | yes |
| WHATWG DOM §2.9 Dispatching events | 12.1, 12.2 | not canceled → activation behavior; canceled → legacy-canceled-activation | SW | ✓ | yes |
| WHATWG DOM §2.9 Dispatching events | 13 | return value read after step 12 | SW (a behavior can cancel the event again) | ✓ | yes |
| WHATWG DOM §2.9 Dispatching events | empty path | step 6 condition false | no pre-activation, no activation | ✓ | yes |
| WHATWG DOM §2.7 Interface EventTarget | dispatchEvent 1 | dispatch flag set → InvalidStateError | Q3: `native_event_target_dispatch_event` reads the flag | ✓ | yes |
| WHATWG HTML §4.6.2 Links created by a and area elements | 1 | no `href` → return | SW: hyperlink behavior | ✓ | yes |
| WHATWG HTML §4.6.2 Links created by a and area elements | 3–5 | `ismap` suffix; user involvement; download preference | absent on main; not added | ✗ | yes |
| WHATWG HTML §4.6.5 Following hyperlinks | 1 | cannot navigate | absent on main; not added (named in §10) | ✗ | yes |
| WHATWG HTML §4.6.5 Following hyperlinks | 3–5 | target attribute, URL parse failure | E: request builder (moved from `perform_link_default_navigation`) | ✓ | yes |
| WHATWG HTML §4.6.5 Following hyperlinks | 6–8 | noopener, choose navigable (`_blank`, `_top` / `_parent`, named, self) | E: request builder; sandbox and activation read at the step | ✓ | yes |
| WHATWG HTML §4.6.5 Following hyperlinks | 11 | navigate | Q2: `OutboundRequests` (NEW); performed by the owner | ✓ | yes |
| WHATWG HTML §4.10.4 The label element | activation | event targeted at an interactive-content descendant → nothing (a must); the rest is left to the platform's label behavior → elidex keeps main's: focus the labeled control and fire `click` at it | SW: label behavior reads `ActivationEvent::target`, then `fire` | ✓ | yes |
| WHATWG HTML §4.10.5 The input element | activation 1 | not mutable and neither checkbox nor radio | SW: input behavior | ✓ | yes |
| WHATWG HTML §4.10.5 The input element | activation 2 | input activation behavior of the type state | SW: checkbox, radio, submit, reset, button rows | ✗ (file, color, image: absent, not added) | yes |
| WHATWG HTML §4.10.5 The input element | activation 3–4 | form owner and not Button state → return; popover target | popover target: absent on main; not added | ✗ | yes |
| WHATWG HTML §4.10.5 The input element | legacy-pre 1–2 | checkbox: flip checkedness, indeterminate false; radio: remember the checked member, check this | SW; E moves the transitions | ✓ | yes |
| WHATWG HTML §4.10.5 The input element | legacy-canceled 1–2 | checkbox restore; radio restore or uncheck | SW | ✓ | yes |
| WHATWG HTML §4.10.5.1.15 Checkbox state (type=checkbox) | input activation 1–3 | not connected → return; `input`; `change` | SW | ✓ | yes |
| WHATWG HTML §4.10.5.1.16 Radio Button state (type=radio) | input activation | 1–3: not connected → return; `input`; `change` | SW | ✓ | yes |
| WHATWG HTML §4.10.6 The button element | activation 1–2 | disabled; document not fully active | SW | ✓ | yes |
| WHATWG HTML §4.10.6 The button element | activation 3.1–3.3 | submit button; Reset; Auto | SW calls Q4's functions | ✓ | yes |
| WHATWG HTML §4.10.6 The button element | activation 4–6 | command, popover target | absent on main; not added | ✗ | yes |
| WHATWG HTML §4.10.19.5 Enabling and disabling form controls: the disabled attribute | "must prevent any click events … queued on the user interaction task source" | user click on a disabled control | SW: the input entry and the label behavior | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 4 | sandboxed forms flag | Q4: moved as is (`forms_allowed`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 5.4, 5.6, 7 | interactive validation; SubmitEvent with submitter; `formdata` | absent on this path (`submit` is a plain event) — kept (§10) | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 10–11 | method, dialog | Q4: moved as is (`build_form_submission`, `close_the_dialog`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | plan to navigate 3–5 | replace the form's planned navigation; element task | not added: the form umbrella's slice; this plan performs at the points of §5.2 | ✗ | yes |
| WHATWG HTML §4.10.23 Resetting a form | reset 1–2 | fire `reset`; if not canceled reset the controls | Q4: moved as is | ✓ | yes |
| WHATWG HTML §4.10.22.2 Implicit submission | default button | Enter in a text field | unchanged caller of Q4's function; default-button routing is its own slot | ✗ | yes |
| WHATWG HTML §6.5 Activation behavior of elements | "the default action of the interaction event must be to fire a click event" | Enter / Space on a focused element | SW: key → click in the behavior crate | ✓ | yes |
| WHATWG HTML §6.5 Activation behavior of elements | click() 1–5 | click in progress flag | not in this program (the binding is a later thin PR) | ✗ | yes |
| WHATWG HTML §8.1.8.3 Event firing | fire a synthetic pointer event 1–9 | key-caused and label-caused `click` | SW: built as a `click` with the Mouse payload (PointerEvent arrives with the input program) | ✗ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate, synchronous part | later navigation to the same navigable wins | Q2: reader rule, unchanged result | ✗ | yes |
| WHATWG HTML §7.2.2.1 Opening and closing windows | window open steps | popup and named opens | Q2: same component, order kept | ✗ | yes |
| POINTEREVENTS3 §3.3.12.3 Event dispatch | 2 | userEvent is not a PointerEvent (key) → no target override | SW: key click targets the focused element | ✓ | yes |
| POINTEREVENTS3 §3.3.12.3 Event dispatch | 3–4 | common inclusive ancestor of down and up targets | not touched (input program); P0 keeps main's order of §11.3 | ✗ | yes |

**Breadth**: K=3 specs, M=44 rows (counted by the preflight of this file)

**Split decision**: SPLIT-DEFAULT is met and the work is split: seven PRs, each with its own plan and review. SW touches about half of the rows; it is not cut further because a cut leaves a state where a label's control is picked by its parent or an old toggle runs a second time (§4.3).

### §3.1 User-input touch audit

- `build_propagation_path`: tree, `bubbles` and `composed` are page-controlled. SW adds one read per path item (tag → kind); the walk stays capped by `MAX_ANCESTOR_DEPTH`.
- Behaviors: `href`, `target`, form attributes and checkedness are page-controlled and, with SW, reachable from a script-dispatched `click` (inert on main). The checks that guard a request (scheme allow-list; sandbox popup, top-navigation and forms flags; user activation) move with the code that reads them and run at the step for every entry. Neighbouring code whose exposure grows: the submission path without validation and `formdata` (§10, first row).
- `OutboundRequests`: appended by `location`, `window.open` and now by click dispatch. The bounds of §5.1 keep the list finite.
- Nested dispatch from a behavior is the recursion a listener can already build with `dispatchEvent`; a label never fires at itself and the inner dispatch cannot pick the label.

## §4. The dispatch with activation (SW)

### §4.1 Steps and today's code

| DOM §2.9 | Today | After SW |
|---|---|---|
| 3, 6.4 | none | `DispatchEvent::is_activation_event` (NEW, SW): type is `click` and the event is a MouseEvent. The VM sets the bit from `ObjectKind::implements_event_interface` with `EventInterface::Mouse` (true for PointerEvent, false for `new Event("click")`); a shell-built event answers from `EventPayload::Mouse` |
| 6.5, 6.9.6.1, 6.9.8.2 | `find_link_ancestor_with_target` and `find_label_ancestor` walk up after the dispatch; controls are read at `hit_entity` only | `build_propagation_path` returns the path and `activation_target: Option<Entity>`; the first match wins |
| 6.12 | none (checkbox / radio change after the listeners) | `legacy_pre_activation`; the record stays in the frame |
| 6.13–6.14 | `run_phases` | same |
| 7–11 | two copies (shell entry; `finish_node_dispatch`) | one copy (Q3) |
| 12.1 | `handle_click` blocks: checkbox, radio / select / submit / reset, label, drain, link; app mode: link only | `activate` — no shell code reads `click_prevented` to choose an action |
| 12.2 | none | `legacy_canceled_activation` |
| 13 | `flags.default_prevented` read before any default action | read after step 12 |

`isTrusted` is not a condition. An empty path runs no pre-activation and no activation. A stopped propagation does not remove the activation.

### §4.2 Per-kind behavior

| Kind | Behavior (spec steps in §3) | Uses |
|---|---|---|
| Hyperlink (`a`, `area`, SVG `a`) | no `href` → return; build the request (E) and append it | `OutboundRequests` |
| Button (`button`) | disabled → return; form owner: submit button → `activation_submit`; Reset → `activation_reset`; else return | Q4 |
| Input | checkbox / radio: pre-activation, then `input` and `change` if connected; submit → `activation_submit`; reset → `activation_reset`; other states nothing (an image button does not submit on main; `#11-input-image-state` adds it) | E, Q4 |
| Label | target at or inside an interactive-content descendant → nothing (a must of HTML §4.10.4; main forwards the click); labeled control missing or disabled → nothing; else `focus` the control and `fire` a `click` at it, for every event that activates the label (no `isTrusted` branch; the code comment says that focusing is elidex's choice) | `find_label_target` |

The form owner is found as main finds it (`find_form_ancestor`; the form-owner component is another slot's). `is_submit_button` answers neither disabledness nor ownership, so the button behavior checks both itself. "Disabled" is read with the predicate the moved shell code reads on main; the per-PR plan pins that the answer is the same.

### §4.3 The label counterexamples (tests of SW)

1. `<label><input type=checkbox> text</label>`, press on the checkbox: activationTarget is the checkbox; the label is on the path but not chosen. One toggle, one `input`, one `change`.
2. Same markup, press on the text: the label is chosen and fires `click` at the checkbox; the inner dispatch picks the checkbox. One toggle; a listener on the label sees two clicks, as on main.
3. `<label for=x><button type=button><span>b</span></button></label>`: the button is chosen; nothing is forwarded to `x`. `<label><a href>l</a></label>`: the link is chosen.
4. `<label><select>…</select></label>`, press on the select: `select` has no activation behavior, so the label is chosen, and does nothing because the target is inside interactive content.
5. A listener on the label cancels the outer click: the control is not clicked. A listener cancels the inner click: the checkbox is restored from the saved values.
6. Label of a radio: the radio is checked (on main only a checkbox toggles through a label; §8 D5).

### §4.4 Nested dispatch, focus, and the two drivers

`ActivationHost::fire` (NEW) is the procedure itself, called again by the driver that is running. For the shell driver it is the body of `script_dispatch_event_core` under the same bracket (no second `with_bound`, no fresh `ScriptContext`). For the VM driver it is `dispatch_ua_event` (`crates/script/elidex-js/src/vm/host/event_target_dispatch.rs`), which already creates a UA event and walks the same path. `focus` is the driver's existing path: the shell's `set_focus` (`crates/shell/elidex-shell/src/content/focus.rs`); in the VM, the operation behind `HTMLElement.focus()` — its known gap belongs to `#11-vm-host-synthetic-dom-event-dispatch`, and SW adds no second focusing path.

### §4.5 Disabled controls

| Case | Result | Where |
|---|---|---|
| user press or key on a disabled form control | `mousedown` / `mouseup` as on main; no `click` dispatched | input entry |
| user press on a child of a disabled button | `click` dispatched at the child; the button returns at step 1 | behavior |
| label whose control is disabled | no `click` fired at the control | label behavior |
| script-dispatched `click` at a disabled button | listeners run; the button returns at step 1 | behavior |
| script-dispatched `click` at a disabled checkbox / radio | toggles (HTML §4.10.5 activation step 1 exempts both) | behavior |

## §5. Outbound requests (Q2)

### §5.1 The type

`OutboundRequests` (NEW) is a component on the Document entity, defined in `elidex-script-session` (seen by the VM, the shell and the behavior crate; `Send + Sync`; holds no VM handle).

| Field | Content |
|---|---|
| `seq` | issue order within the document |
| `generation` | `DocumentGeneration` of the source document |
| `source` | the source navigable (`NavigableId` of the container, or the top) |
| `destination` | resolved at the step: `Current`, `Parent`, `Top`, `Frame(NavigableId)`, `NewTab` |
| `kind` | `Navigate { history: Push / Replace / Reload }`, `FormSubmit`, `OpenWindow` |
| `initiator` | `Script`, `Hyperlink`, `Form` (the reader's rules need it) |
| `url`, `body` | the parsed URL; for POST the serialized bytes and content type |
| `policy` | user involvement; the sandbox results read at the step (popup, top navigation, auxiliary navigation); whether user activation was consumed; referrer policy; noopener |

Bounds: `OpenWindow` keeps main's cap at the writer. A `Navigate` with `initiator: Script` to a destination that already has one replaces it in place but takes a new `seq` — this is main's single-slot last-wins, and it bounds the list.

**`window.open` moves to the same component.** One issue, one way → fold (after SW a `target=_blank` link and `window.open` are one kind of request; two homes would be two places for one kind). ECS-native → fold (a fact of the issuing document, `Send + Sync`, no VM handle). Concurrency by ownership → fold (one reader, one phase). Behavior → unchanged: the reader performs `OpenWindow` entries first, in `seq` order, which is main's phase order. All lines agree. The comment on `pending_window_open` in `crates/script/elidex-js/src/vm/host/navigation.rs` that keeps it VM-side is replaced in Q2. `pending_history` is not a request of this kind and stays.

### §5.2 When each kind is performed

| Kind | The spec's point | Main | After Q2 | After SW |
|---|---|---|---|---|
| hyperlink | §4.6.5 step 11 calls navigate inside the behavior; the document changes in a later task | end of `handle_click`, after the drain, unless `suppress_default` | same call site reads the request it just wrote | the owner's drain at the end of the input task; dropped under `suppress_default` |
| form navigation | plan to navigate: an element task on the DOM manipulation task source, replacing the form's earlier one | synchronously inside `execute_submission` | same site: written, then performed at once | the owner's drain at the end of the task (§8 D4); the task and the replacement stay the form umbrella's |
| `location` / `window.open(_self)` | §7.4.2.2 synchronous part; a later navigation to the same navigable wins | Phase 1c of `DrainCoordinator` | same phase, from the component | same |
| `window.open` popup / named | §7.2.2.1 window open steps; activation consumed at the call | Phase 1a (`route_window_opens`) | same phase, from the component | same; a `_blank` link's entry is in the same ordered list |

### §5.3 Writers and readers, and where they go

| Today | Kind | After Q2 |
|---|---|---|
| `NavigationState::enqueue_navigation` (`crates/script/elidex-js/src/vm/host/navigation.rs`), called from `crates/script/elidex-js/src/vm/host/location.rs` (href / assign / replace, and reload) and `crates/script/elidex-js/src/vm/host/window_dialogs.rs` (self / top) | writer | appends to the bound document's component; the field `pending_navigation` goes |
| `enqueue_window_open` (same file; popup and named) | writer | same; `pending_window_open` goes |
| `perform_link_default_navigation` (`crates/shell/elidex-shell/src/content/link_nav.rs`) | writer + performer | writes a request, then the same function asks the owner to perform it (E moves the builder; SW deletes the function) |
| `execute_submission` (`crates/shell/elidex-shell/src/content/form_input.rs`) | writer + performer | same shape |
| app mode `handle_click` link block (`crates/shell/elidex-shell/src/app/events.rs`) | writer + performer | same shape |
| `ScriptEngine::take_pending_navigation`, `take_pending_window_opens` (`crates/script/elidex-script-session/src/engine.rs`) | reader interface | removed; readers query the component |
| content: `handle_navigation` and `route_window_opens` in `crates/shell/elidex-shell/src/content/drain_host.rs`; the pure-async read in `crates/shell/elidex-shell/src/content/event_loop.rs` | reader (top document) | read the component, same phases |
| app mode: `crates/shell/elidex-shell/src/app/drain_host/host.rs` | reader | read the component, same phases |
| frame in the page's thread; frame in its own thread | no reader on main (`git grep -n -w take_pending_navigation -- crates/shell` and the same for `take_pending_window_opens` hit only the top-document and app-mode readers above) | §5.4 |

References to move, tests included: 94 hits in 24 files (verified 2026-12-29 via `git grep -c -w 'take_pending_navigation\|take_pending_window_opens\|pending_navigation\|pending_window_open' -- crates`).

Why the result equals main: writers keep their call order and gain a `seq`; the reader applies the same phases to the same set (opens in order, then the last script navigation, then the hyperlink unless suppressed); no request waits longer than it does on main; the bound and the last-wins replacement are the same.

### §5.4 Frames

On main nothing reads a frame document's navigation or window-open requests, and a frame document runs no default action. Q2 gives each frame document the same component, and its owner takes it once per frame turn (`run_frame_turn` in `crates/shell/elidex-shell/src/content/iframe/turn.rs`; the thread loop `iframe_thread_main` in `crates/shell/elidex-shell/src/content/iframe/thread.rs`). Until a frame owner can perform them, the taken requests are not performed — the observable result of main — and the list does not grow. The receiver is the program in which a frame document navigates its own frame (`#11-oop-iframe-navigate-completeness`, separate plan): it makes this owner the performer. The owner's take returns how many requests it did not perform, tests read that count, and a comment at the take says that the requests stop there and names the receiver. The top document's actions are not copied into a frame. After SW a frame document runs every in-document behavior (checkbox, radio, label, `submit` / `reset` events, reset); its outbound requests reach its owner and stop there. So SW closes the in-document half of `#11-frame-click-and-key-default-actions-missing`; the half that leaves the frame stays open with that receiver.

## §6. The PRs

Stop line = added production lines; passing it means the PR is cut again before review.

### §6.1 Q1 — generation and the replacement tool

- **Type**: `ScopedEntity` (NEW, `elidex-script-session`, beside `DocumentGeneration` in `crates/script/elidex-script-session/src/types.rs`) = an entity and the generation of the document it was read from. `PipelineResult::scoped` (NEW) makes one; `PipelineResult::resolve` (NEW) returns `Option<Entity>`, `None` when the pipeline's generation differs. Input handlers keep hits and focus targets as `ScopedEntity` across any call that may replace the document.
- **Return value**: every step that may replace the document makes the next use go through `resolve`; a `None` ends the continuation (the turn still ships its frame).
- **Replaces**: the bare `hit_entity` uses after `handle_form_submit` and after the drain in `handle_click`; the bare `target` use after `handle_key_text` in `handle_key` (`crates/shell/elidex-shell/src/content/event_handlers.rs`); the link block after the drain in app mode, whose long comment about the unreachable case goes with it.
- **Test tool**: a fixture in the shell test support that serves a second document for a submission or script navigation inside an input turn and records every dispatch after the replacement.
- **Tests**: submit button inside a label, and inside a link, whose submission replaces the document: no event and no navigation is produced for the new document by the old press; the same for Enter in a text field; a script navigation in a click listener; app mode link after a drain that replaced.
- **Red proof**: the label and link cells fail on main (a dispatch reaches the new document).
- **Slot**: closes the click and key facets of `#11-stale-entity-across-document-swap` in both shells. Delayed answers from other threads and processes stay with the slot.
- **Stop line**: 150.

### §6.2 Q2 — one outbound-request component

- **Touches**: the files of §5.3; `crates/shell/elidex-navigation/src/traversal_queue/host.rs` (the `DrainHost` comments name the old interface).
- **Removes**: `pending_navigation`, `pending_window_open`, both `take_pending_*` trait methods and their two engine implementations.
- **Tests**: the VM tests that read the fields read the component; order cells: `window.open` then `location`, `location` then `window.open`, two `location` writes (last wins), popup cap, a `_blank` link in a turn with a `window.open` popup (tab order), frame document writes are taken, counted and not performed (both kinds of frame), a request of an older generation is dropped.
- **Red proof**: a structural cell — no `take_pending_navigation` symbol in `crates`; and a mutant that performs navigations before opens fails the order cells.
- **Stop line**: 550.

### §6.3 Q3 — the dispatch side

Cut after the object-listener fix, which lands first in the same VM files. The public `EventTarget` change edits the same files with no data dependency: whichever is ready second merges the other.

- **One procedure**: `dispatch_node_event` (NEW) with path construction, `final_targets`, path publication, `run_phases`, steps 7–11 and the return. `script_dispatch_event_core` and `dispatch_script_event` become its two callers through a driver trait `NodeDispatchDriver` (NEW); `finish_node_dispatch` is reached from one place.
- **Flag and root**: `dispatched_events` (a `HashSet<ObjectId>` on `VmInner`) is both the dispatch flag and a GC root. It is replaced by (i) a `dispatching` field in the event object's state, set at step 1 and cleared at step 10, and (ii) a root scope, `DispatchRoot` (NEW), a guard that roots the event for the whole call. Insert/remove bracket sites to convert: 11 (verified 2026-12-29 via `git grep -n -w dispatched_events -- crates/script/elidex-js/src ':!*tests*'`: `vm/host/event_target.rs` 706/716, `vm/host/event_target_dispatch.rs` 400/402, `vm/host/event_target_dispatch_vm.rs` 267/269, `vm/host/events_extras.rs` 184/190, `vm/host/indexeddb/dispatch.rs` 244/246, `vm/host/pending_tasks.rs` 602/605, `vm/host/service_worker/event.rs` 149/154, `vm/host/worker.rs` 260/264, `vm/host/worker_scope.rs` 361/364, `vm/host/dom_selection_proto.rs` 678/687, and the lazy pair in `engine.rs` 395/308). Flag readers: 3 sites (`vm/host/event_target.rs` 686; `vm/host/service_worker/event.rs` 202 and 245). GC readers: `vm/gc/roots.rs`, `vm/gc/collect.rs`, `vm/gc/prune.rs`. Targets that are not nodes (IndexedDB, workers, service worker, messages, selection) use the same guard and keep their timing.
- **Return value**: DOM step 13 returns true when the event was not canceled. The shell entry returns "prevented", `finish_node_dispatch` returns "not prevented", and the VM's UA helpers (`dispatch_ua_event`, `dispatch_simple_event`, `dispatch_submit_event`) return "canceled". `dispatch_node_event` returns one named outcome type, `DispatchOutcome` (NEW: `Canceled` / `NotCanceled`), and each existing entry converts once at its boundary.
- **Once listeners**: `ListenerDriver::remove_once` returns whether the registration was still present; a missing one is skipped without a second lookup.
- **Tests**: re-dispatch of an event from its own listener throws; sequential re-dispatch succeeds; the event survives a GC forced inside a listener for each of the 11 sites' kinds; a listener that throws leaves no flag; `waitUntil` outside a dispatch still throws; a `once` registration already removed by an earlier listener is skipped.
- **Red proof**: a mutant that clears the root at step 10 fails the GC cell; a mutant that keeps the flag until the guard drops is caught in SW's re-dispatch cell (named there, since on Q3's head no script runs between step 10 and the return).
- **Stop line**: 450.

### §6.4 Q4 — submit and reset as one function each

```rust
// elidex-html-interaction (NEW crate, created here)
pub fn activation_submit(host: &mut dyn ActivationHost, submitter: Entity);
pub fn activation_reset(host: &mut dyn ActivationHost, button: Entity);
```

- **Moves, unchanged**: the synchronous part of `handle_form_submit` and `handle_form_reset` (`crates/shell/elidex-shell/src/content/form_input.rs`): forms flag, form lookup, `submit` / `reset` / `close` through `ActivationHost::fire`, `build_form_submission`, the URL building of `navigate_submission` / `build_submission_url`, and the request written to `OutboundRequests`. The shell keeps a call to each function and the "perform now" read of §5.2.
- **Shape for the form umbrella**: the arguments are the ones the submission driver of `docs/plans/2026-12-form-entry-list-umbrella.md` takes that do not change during the algorithm (form found from the submitter, submitter, user involvement from the host). When that driver lands, the body of `activation_submit` becomes a call to it and nothing else here changes; the umbrella's separate "shell entry" slice has nothing left to do (§9).
- **Introduces** `ActivationHost` with its first user, and the shell's implementation of it.
- **Does not touch** the VM's `requestSubmit` and `reset()`.
- **Tests**: the existing submit / reset shell tests stay green unchanged; unit tests of both functions with a stub host (GET, POST, dialog, canceled `submit`, sandboxed forms, canceled `reset`, reset records delivered).
- **Red proof**: structural — `crates/shell` fires no `submit` or `reset` event itself.
- **Stop line**: 400.

### §6.5 P0 — one press entry per document

`PipelineResult::pointer_input` (NEW), in the layer of `dispatch_key_event` (`crates/shell/elidex-shell/src/key_dispatch.rs`): hit test with the caller's scroll offset → `mousedown` → caret and focus if `follows_mousedown` → `mouseup` → `click` or `auxclick`; returns the hit and whether `click` was canceled. It adds no `activate` to the shell.

The four sites, after the pending caret change (differences stay; none is copied to another path):

| | top `handle_click` | frame in the page's thread `try_route_click_to_iframe` | frame thread `dispatch_click_in_pipeline` | app mode `App::handle_click` |
|---|---|---|---|---|
| hit-test scroll offset | the viewport's | the frame's `scroll_state` | zero | zero (chrome height subtracted) |
| user activation | before the events | at the parent, if the frame was hit | in the frame, after the hit | after the hit |
| focus | after uncancelled `mousedown`: caret, blur of a focused frame, `set_focus` | parent focuses the frame element before the events; inside: caret, `set_focus` after `mousedown` | caret, `set_focus` after `mousedown` | `set_focus` before `mousedown`; no caret |
| `:active` chain | set from the hover chain | – | – | – |
| after the events | default actions, `re_render`, drain, link | `needs_render` on the frame; the parent renders and ships | none in this function | `re_render`, drain, link |
| drain | `drain_synchronous_phase` | none | none | `process_pending_navigation` |

The entry takes the scroll offset as an argument and one caller step that runs between the caret and `set_focus` (the top document's blur of a focused frame). User activation, `:active`, rendering and the drain stay in the callers, in their current order. App mode calls the same entry, which moves its focus after `mousedown` (§8 D2); app mode has no production caller (`git grep -n -w new_interactive_with_url -- crates` hits the definition, comments and `crates/shell/elidex-shell/src/app_test_support.rs` only), and keeping a second order for it would be a second entry in all but name.

- **Frame thread message**: `BrowserToIframe::MouseClick` carries no document generation. The per-PR plan pins whether the thread that receives it can hold a later document than the one that was pressed; if it can, the message carries the generation and a stale press is dropped, as a named difference.
- **Removes**: the four event loops; `click_event_types` and `mouse_event_init_from_click` become private to the entry.
- **Tests**: one "press" helper replaces direct `handle_click` use in tests; a cell per column of the table above pins each kept difference.
- **Red proof**: structural — one construction site of a `mousedown` event in `crates/shell`.
- **Stop line**: 300.

### §6.6 E — transitions and builders

Moves into `elidex-html-interaction`, each with the shell as its caller: the checkbox transition (`toggle_checkbox_if_needed`), the radio check with the remembered member (around `toggle_radio`), both returning the `Saved` value that SW will keep. Neither reads disabledness: today's functions stop at a disabled control, and §8 D11 needs the transition without that stop, so the caller decides (E's shell caller keeps the check, SW's input entry replaces it); the hyperlink request builder (target, scheme filter, `_blank` / `_top` / `_parent` / named-frame resolution and their sandbox and activation reads, from `perform_link_default_navigation`); the key decision table of §6.7 as a pure function (its caller arrives in SW; until then the checkbox Space branch of `handle_key_widget` calls it). `find_link_ancestor_with_target` and `find_label_ancestor` stay until SW deletes them.

- **Tests**: unit tests of each function; existing shell tests unchanged.
- **Stop line**: 400. E exists so that SW stays under its own stop line; if SW's per-PR plan counts less than 600 without E, E is folded back and not opened.

### §6.7 SW — the switch (one PR)

- **Adds**: `DispatchEvent::is_activation_event` (NEW, §4.1), with cells for `new MouseEvent("click")`, `new PointerEvent("click")` and `new WheelEvent("click")` (true: PointerEvent and WheelEvent inherit from MouseEvent), `new Event("click")` (false) and a shell-built click (true); `activation_target` in `build_propagation_path`; steps 6.12, 12 and 13 in `dispatch_node_event`; `ActivationBehaviors` and `HtmlActivation`; the declaration and three handlers (§1.2); the VM driver's `ActivationHost`; the label behavior; `no click at a disabled control` in the input entry; key activation.
- **Key activation** (`#11-keyboard-activation-missing` closes here). After the key event's dispatch, the input side asks one function whether to fire a `click` at the focused element:

| Focused | Enter (`keydown`) | Space (`keyup`) |
|---|---|---|
| `a` / `area` with `href` | yes | no |
| `button`, `input` submit / reset / button | yes | yes |
| `input` checkbox / radio | no | yes |

Not with Ctrl, Alt or Meta; not on a repeated Enter; not on a disabled control. Space arms on `keydown` (which then counts as used and does not scroll) and fires on `keyup` if the same element still has focus; the armed element is a Document component, `KeyActivationState` (NEW), cleared by a canceled `keydown` / `keyup`, a focus move or a replacement. The table is elidex's (HTML §6.5 names no keys). `dispatch_key_event` keeps skipping a key event nobody listens to, but the activation decision runs whether or not it was skipped.
- **Removes**, in the same PR: the checkbox, radio, select, submit / reset and label blocks and the link call of `handle_click`; `handle_label_click`, `toggle_checkbox_if_needed`, `dispatch_state_change_events`' shell callers; `perform_link_default_navigation`; the app-mode link block, `find_link_ancestor` and `find_link_ancestor_with_target`; the checkbox and radio Space branches of `handle_key_widget`; the early `return` under `suppress_default` (the reader drops the hyperlink request instead). Old call sites to delete in production shell code: 14 (verified 2026-12-29 via `git grep -n -P '\b(handle_form_submit|handle_form_reset|handle_label_click|toggle_checkbox_if_needed|perform_link_default_navigation|find_link_ancestor_with_target|find_link_ancestor)\(' -- crates/shell ':!*tests*'`, definitions excluded; the text-field Enter call of the submit function stays, §10).
- **Select**: the dropdown toggle leaves the post-click block and becomes part of the `mousedown` default step of the press entry (§8 D9). Nothing else of `<select>` changes.
- **Acceptance**: the 11 red rows of §0 green; the green rows of §0 still green; a script-dispatched `MouseEvent` click runs each behavior and `new Event("click")` runs none; every behavior with zero listeners; both kinds of frame run the in-document behaviors (nothing that leaves the frame, §5.4); app mode follows a link through the same path; the label cells of §4.3; the disabled cells of §4.5; the checkbox / radio cancel cells of §2 (PRE rows); re-dispatch of the click from an `input` listener.
- **Red proof**: the 11 rows are red on main (log of 6952e28dd); mutants: skip step 6.12; run step 12 before step 10; pick the label on the inner path; restore by inverse toggle.
- **Stop line**: 800 added production lines (expected about 750 added, 400 removed, with E).

## §7. Edges and parallel work

- Edges: {Q1, Q2, Q3, Q4, P0, E} → SW. Q2 → Q4 (Q4 writes the request type). Q4 → E (the crate). P0 → E (E's callers sit in the press entry's callers). The pending caret change → Q1 and P0. The frame display-list turn PR (`docs/plans/2026-12-frame-display-lists.md` PR 3) → P0.
- Landing order in the shared files `vm/host/event_target*.rs`: the object-listener fix → Q3. The public `EventTarget` change has no fixed order with Q3; the later one merges the earlier.
- Can run side by side: Q3 (VM and `elidex-script-session`) with any of Q1, Q2-shell-part, P0; Q1 with Q2. Not side by side: Q1 / P0 / E / SW with each other (all edit `handle_click` and `handle_key`); Q2 and Q4 (both edit `form_input.rs`).
- The slot-path and closed-tree work is recommended before or with SW, and is not an edge: without it SW is correct for every page that has no assigned slot on the click path.

| Neighbour | Shared files | Order |
|---|---|---|
| frame display-list PR 3 | `content/event_handlers.rs` (routed input, `re_render`), `content/iframe/turn.rs`, `content/iframe/thread.rs` | it lands first; P0 and Q2's frame readers are written on it |
| key scrolling | `handle_key` in `content/event_handlers.rs`, `content/scroll.rs` | either side of Q1; before SW it must leave the Space `keydown` of an armed control alone (§6.7) |
| the pending caret change | `content/event_handlers.rs`, `content/caret.rs`, `content/iframe/thread.rs` | first |
| layout: the scroll-container and clipping PRs | none read in the event or navigation files; `hit_test` results are consumed, not edited (not verified against those PRs' file lists, §11) | independent |
| form entry-list umbrella | `content/form_input.rs`, `crates/dom/elidex-form/src/submit.rs` | Q4 moves the shell part first; the umbrella's later slices replace the function body (§9) |

File sizes at the base: `content/event_handlers.rs` 977 lines (936 after the caret change); P0 and SW both shrink it, and no PR here adds to it. `crates/shell/elidex-shell/src/lib.rs` is 1013 lines and gets `pointer_input` and `scoped` / `resolve` in `key_dispatch.rs`-style sibling files, not in it.

## §8. Differences from main, by PR

Q1–Q4, P0 and E change nothing observable except D1 and D2, which are accepted.

| # | PR | Difference | Basis |
|---|---|---|---|
| D1 | Q1 | after a submission or navigation replaces the document inside an input turn, the label and link steps of the old press no longer run against the new document | principle (a replaced document's entities are not facts of the new one); the slot |
| D2 | P0 | app mode moves focus after an uncancelled `mousedown` and places the caret, as content mode does | One issue, one way; no production caller |
| D3 | SW | checkedness changes before the `click` listeners and is restored from saved values on cancel | spec (HTML §4.10.5) |
| D4 | SW | a form navigation started by a click is performed at the end of the input task, not in the middle of the dispatch | spec direction (plan to navigate is a later task); Q1's replacement in the middle of a turn cannot occur any more for activation |
| D5 | SW | a label checks its radio; an already-checked radio that is clicked fires `input` and `change` | label: elidex keeps firing `click` at the control (HTML §4.10.4 leaves this to the platform), and the control's own activation then follows from DOM §2.9; radio: spec (§4.10.5.1.16 fires both whenever the element is connected) |
| D6 | SW | a script-dispatched MouseEvent `click` activates; it submits without validation and `formdata` (§10) | spec (DOM §2.9 has no `isTrusted` condition) |
| D7 | SW | a user click on a disabled form control dispatches no `click`; a label no longer forwards a click to a disabled control | spec (HTML §4.10.19.5) |
| D8 | SW | a press inside a button, at any depth, activates the button; a control inside a link activates the control only (nearest wins) | spec (DOM §2.9 step 6) |
| D9 | SW | a `<select>` opens on an uncancelled `mousedown`; cancelling `click` no longer keeps it closed | spec direction (the picker is not an activation behavior); input side |
| D10 | SW | Space on a checkbox fires `click` on `keyup` and honours its cancellation; Space on a radio fires `click` (on main the checkbox changes on `keydown` regardless, and a radio fires none) | spec (HTML §6.5) |
| D11 | SW | a script-dispatched click at a disabled checkbox or radio toggles it | spec (HTML §4.10.5 legacy-pre-activation has no disabled condition; activation step 1 exempts both) |
| D12 | SW | a script-dispatched click that activates a label moves focus to the labeled control | principle: what a script-made event also triggers lives in the dispatch, what only user input triggers lives in the input entry; HTML §4.10.4 leaves the label's behavior to the platform |
| D13 | SW | a label no longer acts on a click at, or inside, its interactive-content descendants | spec (HTML §4.10.4, must) |

Each PR's body carries its rows of this table verbatim. The tests of D5, D7, D11 and D13 name the spec step in the test name or a comment.

## §9. Text to fix later (not in this program's PRs)

- SW's PR body, one line: "Submission from a press and from a script-dispatched click runs without interactive validation and without `formdata`; the latter changes from 'nothing happens' to 'submits without validation'. Receiver: the form entry-list umbrella."
- `docs/plans/2026-12-form-entry-list-umbrella.md`, in the first PR of that umbrella after SW:
  - the acceptance of its validation slice (`fe3`) and of its driver slice (`fe4a`), one line each: the press path and the dispatched-click path run validation / `formdata` through the driver;
  - §5.1 (the path table) and the entry table under its decision Q4-b: the rows "submit button activation (shell pointer click)" and "script-originated click" become one row, "activation behavior → `activation_submit` → driver"; its `fe5` slice loses the shell-entry part;
  - its decision Q4-c item 1: the single mouth is the Document's `OutboundRequests`, not `NavigationState::pending_navigation`; item 3 (the per-form planned navigation) is unchanged;
  - its §3 row for DOM §2.9 ("not touched, handed to the lifecycle-hooks slot") points here.
- `crates/shell/elidex-shell/src/app/events.rs`: the invariant comment about entities across a rebuild is deleted by Q1 with the code it guards.
- `docs/architecture/script.md` and `shell.md`: the dispatch entry, the request component and the new crate, with SW.

## §10. What is still missing after SW (each is "this step is absent")

| Absent step | Receiver |
|---|---|
| HTML §4.10.22.3 steps 5.4 (validation), 5.6 (SubmitEvent, submitter), 7 (`formdata`), and the planned-navigation task, on the activation path | the form entry-list umbrella |
| `<summary>` activation (HTML §4.11.2) | the `details` writer PR of this slot, then one row in the table |
| `click()` (HTML §6.5 steps 1–5) | `#11-vm-host-synthetic-dom-event-dispatch`, a thin PR after SW |
| DOM §2.9 steps 6.6–6.9.2 (assigned slots), closed-tree flags of the path | the slot-path work |
| navigation performed for a frame document's requests | the frame-navigation work (§5.4) |
| HTML §4.6.5 step 1 (cannot navigate), §4.6.2 step 3 (`ismap`), download, button `command` and popover targets | not opened here; the per-PR plan of SW writes the receiver slot beside each `match` arm it leaves empty |
| the `suppress_default` rule against the spec's navigate | `#11-script-navigation-suppresses-hyperlink` |
| default button and field count of implicit submission | `#11-implicit-submission-default-button-and-field-count` |
| `input` on checkbox / radio is fired with the InputEvent payload (the spec fires a plain Event) | kept as on main; named in SW's per-PR plan with a receiver |
| `click` as a PointerEvent; press and release as separate inputs | the input program (after SW) |

## §11. Not verified

Read only, nothing built or run. Not read: the bodies of `try_route_key_to_iframe` and `dispatch_key_in_pipeline`; `find_iframe_by_name` (whether a tree lookup by `iframe_navigable` gives the same answer); the VM's `focus()` operation; whether `FormControlState::disabled` already includes a disabling fieldset; how a frame thread renders after a press; the old `EcsDom`'s drop order at a replacement; the file lists of the layout PRs named in §7. The counts of §5.3 and §6 were produced by the quoted commands on 2026-12-29; the line numbers of §6.3 come from a read of each site at the base and move with the changes that land before Q3.
