# Activation behavior inside DOM dispatch — umbrella plan (Q1–Q4, P0, E, SW)

Base: `origin/main` e8db1f3e7. The three click paths are described in the shape they have after the pending caret change (focus and caret follow an uncancelled `mousedown`); that change lands first, and so does the form-owner fix (§7). Nothing here was built or run: every statement about the code is from reading, and §11 lists what was not read. Slot: this is the first program of `#11-element-lifecycle-hooks` (its contracts "activation in every dispatch path" and "no `elidex-script-session` → `elidex-dom-api` cycle").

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
| Q2 | one outbound-request component per Document; all writers and readers move to it, with the values and the timing they have on main | unchanged |
| Q3 | one node-dispatch procedure for both node entries; dispatch flag and GC root separated; a `once` registration is taken in one step | unchanged |
| Q4 | the shell's submit / reset synchronous part becomes one function of the new crate | unchanged |
| P0 | the four "press → mousedown, mouseup, click" sites become one entry per document | unchanged but for §8 D2 |
| E | pure state transitions, request builders and the focus event sink move to the new crate, called by the old shell code | unchanged |
| SW | the switch: §2.9 activation for every node entry; link, submit / reset, label, checkbox, radio, Enter / Space move; the shell's selection, toggles and forwarding go | changes: §8 D3–D17 |

**What SW fixes** — the 11 rows that are red on main (measured on 6952e28dd):
- mouse (4): a press on a `<span>`, a `<b><span>` or an `<img>` inside a submit button submits; on a `<span>` inside a reset button resets;
- keyboard (7): Enter on a link; Enter and Space on `<button>`, `<input type=submit>` and `<input type=button>` each fire one `click`.

A `click` that a script dispatches (`dispatchEvent` of a `MouseEvent`) runs the same activation.

**What stays green** (acceptance, not gains): a direct press on a button; an element inside `type=button`; a `<span>` inside `<a>` or `<label>`; an element inside a disabled button (0 submissions); Space on a checkbox; Space on a link (no activation; the page scrolls). One measured row changes its expected value: "Enter on a checkbox does not toggle it" is green on main. With SW, Enter fires a `click` at a focused checkbox exactly as Space does (§6.7, §8 D10), so that row is rewritten in SW to expect one toggle.

**Not in SW**: `<select>` (input side; only its relocation, §8 D9); `<summary>` (after the `details` writer of the same slot — its three red rows are that PR's acceptance); the `click()` binding; the VM's `requestSubmit` and `reset()`; the correction of the `suppress_default` rule (`#11-script-navigation-suppresses-hyperlink`); the assigned-slot path (`docs/plans/2026-10-content-visibility.md`); new actions written for app mode; navigation performed for a frame document (§5.4); the default button of implicit submission.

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
/// clearTargets applied), `is_trusted` (only to derive the user navigation involvement of a
/// request, HTML §7.4.2.1), the modifiers, and `label_forwarded` (§4.3).
pub struct ActivationEvent {
    pub target: Option<Entity>, pub is_trusted: bool, pub modifiers: Modifiers, pub label_forwarded: bool,
}
pub trait ActivationHost { // implemented by every node driver
    fn dom(&mut self) -> &mut EcsDom;
    fn document(&self) -> Entity;
    fn generation(&self) -> DocumentGeneration;
    /// A nested DOM §2.9 dispatch at a node of this document, through the same procedure;
    /// returns the value of step 13 (false if canceled).
    fn fire(&mut self, event: &mut DispatchEvent) -> bool;
    fn deliver_records(&mut self, records: &[MutationRecord]);
    fn sandbox_flags(&self) -> SandboxingFlagSet;
}
```

`ActivationHost` has no method that performs a navigation, moves focus or touches user activation: a behavior appends to `OutboundRequests` through `dom()`, changes focus by running the focus update steps over `fire` (§4.4), and leaves user activation to the owner that performs the request (§5.1). User involvement is not a property of the host: it is derived per event from `ActivationEvent::is_trusted`, so a nested untrusted click inside a real press is "none". A document with no script engine uses a driver whose listener snapshots are empty; path, activation and requests are the same (every `PipelineResult` has a runtime today — `PipelineResult::dispatch_event` goes through `with_bound` — so this is pinned by a unit test with a stub driver in `elidex-script-session`, not by a shell test).

### §1.4 The behaviors (`elidex-html-interaction`)

One type implements `ActivationBehaviors`: `HtmlActivation` (NEW). `has_activation_behavior` is `html_activation_kind(..) != None`. The behaviors call existing engine-independent functions and add no second copy: `toggle_radio`'s group lookup in `crates/dom/elidex-form/src/radio.rs`, `resolve_form_owner` in the same file (public on main before Q4, §7), `find_label_target` and `is_label` in `crates/dom/elidex-form-core/src/label.rs`, `is_submit_button` in `crates/dom/elidex-form-core/src/button.rs`, `build_form_submission` and `reset_form` in `crates/dom/elidex-form/src/submit.rs`, `close_the_dialog` and the focus update steps (`focusing_steps`, `crates/dom/elidex-dom-api/src/focus/update_steps.rs`) in `elidex-dom-api`, and the disabledness predicate of §4.5. The crate is also the home of the engine-independent part of input default actions (the key → "fire a click" decision of §6.7 is its first member), which is why it is a crate and not a module of `elidex-form`.

## §2. Invariants and where they meet

Axes: **ACT** one activationTarget per dispatch, chosen while the path is built · **PRE** legacy-pre-activation runs before any listener and is undone from saved values · **FLAG** the event's dispatch flag is unset at step 12 · **ROOT** the event object stays alive for the whole call · **NEST** a behavior may dispatch another event · **REQ** an outbound request is a value performed by the owner · **GEN** nothing of a replaced document is used · **ENTRY** every node entry runs the same procedure · **DIS** disabled controls · **ORD** requests keep issue order.

| Pair | The intersection, in one line |
|---|---|
| ACT × NEST | a label fires `click` at its control; if the control has activation behavior the inner dispatch picks it first, and if it has none (`output`, `meter`, `progress`, `select`, `textarea`) the click bubbles and a label is picked again — which does nothing, because no label acts in a click that a label fired (§4.3). Forwarding is one level deep by construction, with no state outside the event |
| ACT × tree change | the target is fixed at path construction; a listener that moves the target under another link does not re-pick; the behavior reads the chosen element's current attributes |
| ACT × non-bubbling | a non-bubbling `click` picks only the target itself or a new shadow-adjusted target (steps 6.5, 6.9.8.2), never a plain ancestor (6.9.6.1) |
| PRE × cancel | `Saved` holds, for every `input`, the checkedness, the indeterminateness and the checked member of the radio group as they were before pre-activation; the canceled steps branch on the type the element has when the cancel is processed, so a checkbox that a listener turned into a radio ends unchecked and the old checkbox value is not written back (§4.2) |
| PRE × NEST | `Saved` lives in the frame of its own dispatch; a nested dispatch at the same checkbox has its own record |
| PRE × listener writes | a listener that sets `checked` or changes `name` between pre and cancel is not replayed by an inverse toggle; only the saved values are written back |
| FLAG × NEST | at step 12 the original event is re-dispatchable: an `input` listener fired by the behavior may `dispatchEvent` the original `click` |
| FLAG × ROOT | two stores: the flag is a field of the event object (steps 1–10); the root is an entry of the VM's existing temporary-root stack for the whole call, popped by its guard on every exit |
| FLAG × service worker events | `waitUntil` / `respondWith` read the flag, not the root set |
| ROOT × unwind | the guard pops on unwind and on an `Err` return; the flag is cleared on the same exits, so neither stays set and the stack depth is what it was |
| NEST × borrow | the behavior takes `dom()` for one short borrow at a time and holds none across `fire` |
| NEST × microtasks | `fire` from a shell-entered dispatch runs each listener's checkpoint as a top-level listener call does; from a script-entered dispatch none runs until the outer script ends (same as nested `dispatchEvent` today) |
| NEST × focus | a behavior changes focus only through the focus update steps with `fire` as the event sink, inside the bracket of the running dispatch; no shell focusing function is called from a dispatch |
| NEST × submit | a `submit` listener that clicks the same button again finds the form's `FiringSubmissionEvents` marker and returns; after the event the "cannot navigate" check runs again; the marker is lowered on every exit (§4.6) |
| REQ × time | a request written by an activation behavior is resolved at the step (URL, destination, sandbox results, user involvement). A script's `location` / `window.open` request keeps the value and the drain-time resolution it has on main. User activation is checked and consumed by the owner when it performs an open, for both |
| REQ × GEN | each request carries the generation of its document; the owner drops a request whose generation is not the pipeline's; the generation is never a sandbox permission |
| REQ × ORD | one sequence number per document across hyperlink, form, `location` and `window.open` writers |
| REQ × bound and winner | one rule, stated once in §5.1: per destination navigable the component keeps the last navigation of each kind, opens of a new tab share one cap, and the owner chooses the winner per destination before it replaces any document |
| REQ × `suppress_default` | the owner's rule, as on main; every hyperlink request, a new-tab one included, waits until it is known, and a suppressed one consumes no user activation |
| REQ × involvement | user involvement is a value of the event that activated (trusted → "activation", else "none"), stored in the request |
| REQ × frame | a frame document's requests are taken by the frame's owner; nothing of the parent reads a child's component |
| GEN × input handler | after any step that may replace the document, the handler resolves its `ScopedEntity`; `None` ends the turn's continuation |
| ENTRY × interface kind | `isActivationEvent` is answered once from `DispatchEvent`: the VM sets it from the event's interface, the shell from the payload |
| ENTRY × trust | every driver fills `DispatchEvent::is_trusted` and the modifiers from the event it dispatches; the VM's UA events are no longer built with the untrusted defaults |
| ENTRY × listener absence | skipping a dispatch when no listener is on the path is allowed only where no activationTarget can exist (key events); a `click` is always dispatched |
| DIS × one predicate | "disabled" is `is_effectively_disabled`, read from the current tree at the moment of the question; no reader in this program consults `FormControlState.disabled`; the cases, a label's second question after its focus change included, are the table of §4.5 |
| ORD × window opens | `window.open` opens are performed before navigations of the same turn, in issue order (main's phase order); a hyperlink's new-tab open is performed with the hyperlink step, after them |
| key × ACT | Enter / Space fire `click` at the focused element as the default action of an uncancelled `keydown`; they change nothing themselves, `keyup` has no default action, and a repeated `keydown` fires again (§6.7) |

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
| WHATWG HTML §4.6.2 Links created by a and area elements | 3–5 | `ismap` suffix; user involvement; download preference | user involvement: SW (from the event); the rest absent on main, not added | ✗ | yes |
| WHATWG HTML §4.6.5 Following hyperlinks | 1 | cannot navigate | absent on main for links; not added (named in §10) | ✗ | yes |
| WHATWG HTML §4.6.5 Following hyperlinks | 3–5 | target attribute, URL parse failure | E: request builder (moved from `perform_link_default_navigation`) | ✓ | yes |
| WHATWG HTML §4.6.5 Following hyperlinks | 6–8 | noopener, choose navigable (`_blank`, `_top` / `_parent`, named, self) | E: request builder; sandbox read at the step, the open's activation check by the owner (§5.1) | ✓ | yes |
| WHATWG HTML §4.6.5 Following hyperlinks | 11 | navigate | Q2: `OutboundRequests` (NEW); performed by the owner | ✓ | yes |
| WHATWG HTML §4.10.4 The label element | activation | event targeted at an interactive-content descendant → nothing (a must); the rest is left to the platform's label behavior → elidex: focus the labeled control and fire `click` at it, and no label acts in a click that a label fired | SW: label behavior reads `ActivationEvent`, then `fire` | ✓ | yes |
| WHATWG HTML §4.10.5 The input element | activation 1 | not mutable and neither checkbox nor radio | SW: input behavior | ✓ | yes |
| WHATWG HTML §4.10.5 The input element | activation 2 | input activation behavior of the type state | SW: checkbox, radio, submit, reset, button rows | ✗ (file, color, image: absent, not added) | yes |
| WHATWG HTML §4.10.5 The input element | activation 3–4 | form owner and not Button state → return; popover target | popover target: absent on main; not added | ✗ | yes |
| WHATWG HTML §4.10.5 The input element | legacy-pre 1–2 | checkbox: flip checkedness, indeterminate false; radio: remember the checked member, check this | SW; E moves the unconditional transitions | ✓ | yes |
| WHATWG HTML §4.10.5 The input element | legacy-canceled 1–2 | by the type at cancel time — checkbox: restore both values; radio: check the saved member if still in the group, else uncheck this | SW | ✓ | yes |
| WHATWG HTML §4.10.5.1.15 Checkbox state (type=checkbox) | input activation 1–3 | not connected → return; `input`; `change` | SW | ✓ | yes |
| WHATWG HTML §4.10.5.1.16 Radio Button state (type=radio) | input activation | 1–3: not connected → return; `input`; `change` | SW | ✓ | yes |
| WHATWG HTML §4.10.5.1.18 Submit Button state (type=submit) | input activation 1–3 | no form owner → return; document not fully active → return; submit with the event's user involvement | SW | ✓ | yes |
| WHATWG HTML §4.10.5.1.20 Reset Button state (type=reset) | input activation 1–3 | no form owner → return; document not fully active → return; reset | SW | ✓ | yes |
| WHATWG HTML §4.10.6 The button element | activation 1–2 | disabled; document not fully active | SW | ✓ | yes |
| WHATWG HTML §4.10.6 The button element | activation 3.1–3.3 | submit button; Reset; Auto | SW calls Q4's functions | ✓ | yes |
| WHATWG HTML §4.10.6 The button element | activation 4–6 | command, popover target | absent on main; not added | ✗ | yes |
| WHATWG HTML §4.10.19.5 Enabling and disabling form controls: the disabled attribute | "disabled" | own attribute; descendant of a disabled fieldset, except inside its first legend | SW: `is_effectively_disabled` (§4.5) | ✓ | yes |
| WHATWG HTML §4.10.19.5 Enabling and disabling form controls: the disabled attribute | "must prevent any click events … queued on the user interaction task source" | user click on a disabled control | SW: the input entry and the label behavior | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 1, 5.9 | cannot navigate, before and again after `submit` | SW: `activation_submit` | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 2 | constructing entry list is true → return | not read: this path fires no `formdata`, so it never sets the flag; the reader arrives with the form umbrella's driver (§4.6) | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 4 | sandboxed forms flag | Q4: moved as is (`forms_allowed`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 5.1–5.2, 5.7 | firing submission events: return if set; set; unset | SW: marker component on the form (§4.6) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 5.3–5.4, 5.6, 7 | user validity and interactive validation; SubmitEvent with submitter; `formdata` | absent on this path (`submit` is a plain event) — kept (§10) | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 10–11 | method, dialog | Q4: moved as is (`build_form_submission`, `close_the_dialog`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | plan to navigate 3–5 | replace the form's planned navigation; element task | not added: the form umbrella's slice; this plan performs at the points of §5.2 | ✗ | yes |
| WHATWG HTML §4.10.23 Resetting a form | reset 1–2 | fire `reset`; if not canceled reset the controls | Q4: moved as is | ✓ | yes |
| WHATWG HTML §4.10.22.2 Implicit submission | default button | Enter in a text field | unchanged caller of Q4's function; default-button routing is its own slot | ✗ | yes |
| WHATWG HTML §6.4.2 Processing model | consume user activation | on opening a new tab; reaches every frame of the page | unchanged: the owner consumes when it performs (§5.1) | ✓ | yes |
| WHATWG HTML §6.5 Activation behavior of elements | "the default action of the interaction event must be to fire a click event" | Enter / Space on a focused element | SW: key → click in the behavior crate | ✓ | yes |
| WHATWG HTML §6.5 Activation behavior of elements | click() 1–5 | click in progress flag | not in this program (the binding is a later thin PR; its flag is not reused for `dispatchEvent`) | ✗ | yes |
| WHATWG HTML §7.4.2.1 Supporting concepts | user navigation involvement for an event 3–4 | `isTrusted` → "activation"; else "none" | SW: derived from `ActivationEvent`, stored in the request | ✓ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 16 | fragment navigation, synchronous | not at the step: performed at the owner's drain (§5.2) | ✗ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 21 | a later navigation of the same navigable replaces the ongoing one | Q2 / SW: the keep-last and winner rule of §5.1 | ✗ | yes |
| WHATWG HTML §7.2.2.1 Opening and closing windows | window open steps | popup and named opens | Q2: same component, main's values and drain-time resolution | ✗ | yes |
| WHATWG HTML §8.1.8.3 Event firing | fire a synthetic pointer event 1–9 | key-caused and label-caused `click`: `bubbles`, `cancelable`, `composed` true | SW: built as a `click` with the Mouse payload (PointerEvent arrives with the input program) | ✗ | yes |
| UIEVENTS §3.5.6.1 keydown | default action | "If the key is the Enter or (Space) key and the current focus is on a state-changing element, the default action MUST be to dispatch a click event" | SW: the key decision runs after an uncancelled `keydown` (§6.7) | ✓ | yes |
| UIEVENTS §3.5.6.2 keyup | default action | None | SW: nothing is decided or fired on `keyup` | ✓ | yes |
| POINTEREVENTS3 §3.3.12.3 Event dispatch | 2 | userEvent is not a PointerEvent (key) → no target override | SW: key click targets the focused element | ✓ | yes |
| POINTEREVENTS3 §3.3.12.3 Event dispatch | 3–4 | common inclusive ancestor of down and up targets | not touched (input program); P0 keeps main's order of §11.3 | ✗ | yes |

**Breadth**: K=4 specs, M=55 rows (counted by the preflight of this file)

**Split decision**: SPLIT-DEFAULT is met and the work is split: seven PRs, each with its own plan and review. SW touches about half of the rows; it is not cut further because a cut leaves a state where a label's control is picked by its parent or an old toggle runs a second time (§4.3).

### §3.1 User-input touch audit

- `build_propagation_path`: tree, `bubbles` and `composed` are page-controlled. SW adds one read per path item (tag → kind); the walk stays capped by `MAX_ANCESTOR_DEPTH`.
- Behaviors: `href`, `target`, form attributes and checkedness are page-controlled and, with SW, reachable from a script-dispatched `click` (inert on main). The checks that guard a request (scheme allow-list; sandbox popup, top-navigation and forms flags) move with the code that reads them and run at the step for every entry; the user-activation check of an open stays where the open is performed. Neighbouring code whose exposure grows: the submission path without validation and `formdata` (§10, first row).
- `OutboundRequests`: appended by `location`, `window.open` and now by click dispatch, in a loop if a script wants. The rule of §5.1 bounds it by the number of destinations and the open cap, and a form body by one per form.
- Nested dispatch from a behavior is the recursion a listener can already build with `dispatchEvent`. The label adds one level at most (§4.3); submission is closed against re-entry by the marker (§4.6).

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

`isTrusted` is not a condition. An empty path runs no pre-activation and no activation. A stopped propagation does not remove the activation. `preventDefault()` on an event that is not cancelable cancels nothing, so its activation runs.

### §4.2 Per-kind behavior

| Kind | Behavior (spec steps in §3) | Uses |
|---|---|---|
| Hyperlink (`a`, `area`, SVG `a`) | no `href` → return; build the request at the step (E) and append it | `OutboundRequests` |
| Button (`button`) | disabled → return; node document not fully active → return; no form owner → return; submit button → `activation_submit`; Reset → `activation_reset`; else return | Q4 |
| Input | checkbox / radio: pre-activation, then `input` and `change` if still connected; submit / reset: no form owner → return, node document not fully active → return, then `activation_submit` / `activation_reset`; other states nothing (an image button does not submit on main; `#11-input-image-state` adds it) | E, Q4 |
| Label | three separate conditions, each ending in "nothing": the click was fired by a label (§4.3, elidex's rule); the target is at or inside an interactive-content descendant (a must of HTML §4.10.4); the labeled control is missing or disabled. Otherwise move focus to the control (§4.4), ask "still disabled?" again, and `fire` a `click` at it | `find_label_target` |

The form owner is `resolve_form_owner` (the `form` attribute of a connected control, else the nearest ancestor form). "Fully active" is asked of the element's node document (`EcsDom::node_document`): a button of a document that is not the driver's active one — a copy made by a script, a template's contents — writes no request into the active document. `is_submit_button` answers neither disabledness nor ownership, so the button behavior checks both itself.

**Checkbox and radio.** `Saved` is one shape for every `input`: `{ checked, indeterminate, group_checked: Option<Entity> }`, read before pre-activation changes anything. Pre-activation branches on the type at that moment (checkbox: flip, indeterminate false; radio: check this one — an already-checked radio is recorded like any other, with itself as the saved member). The canceled steps branch on the type at cancel time:

| Type when canceled | Written back |
|---|---|
| checkbox | `checked` and `indeterminate` from `Saved` |
| radio | if pre-activation ran as a radio and its saved member is still in what is now this element's group, that member is checked; otherwise this element is unchecked (so checkbox → radio ends unchecked: no reference was obtained) |
| anything else | nothing |

The transition functions hold only the unconditional writes. The conditions that stop main's functions (a disabled control, an already-checked radio) are not part of them: before SW they stay in the shell caller, and in SW the dispatch has no such condition (§8 D5, D11).

### §4.3 The label rule and its cases (tests of SW)

**Rule (elidex's; the code comment says so): in a click that a label's activation behavior fired, no label acts.** It is one value of the dispatch, `DispatchEvent::label_forwarded` (NEW), set by the label behavior on the event it passes to `fire`. It is not visible to script and is not a property of the event object: a listener that keeps the object and dispatches it again starts an ordinary click. The value stops label behaviors only — the control's own activation (a checkbox toggle, a button's submit) runs in the forwarded click. It is separate from the interactive-content must. The forwarded click has `bubbles`, `cancelable` and `composed` true and inherits `is_trusted` from the click that activated the label, so forwarding never raises user involvement.

Each case counts the `click` events seen by a listener on every label involved, and the forwards.

1. `<label><input type=checkbox> text</label>`, press on the checkbox: activationTarget is the checkbox; the label is on the path but not chosen. One toggle, one `input`, one `change`; the label sees 1.
2. Same markup, press on the text: the label is chosen and forwards; the inner dispatch picks the checkbox. One toggle; the label sees 2.
3. `<label><output></output>text</label>` (and `meter`, `progress`), user press on the text and on the `output`: the label forwards once; the forwarded click bubbles, the label is chosen again and does nothing. The label sees 2; one forward.
4. `<label for=x>` with `x` outside the label: one forward; the label sees 1.
5. Two labels that point at an `output` inside each other; a ring of three: one forward, then nothing — each label on the forwarded path sees it once, none forwards again.
6. A label inside a label around a checkbox, press on the inner text: the inner label is chosen (nearest), forwards once; one toggle; each label sees 2.
7. `<label for=x><button type=button><span>b</span></button></label>`: the button is chosen; nothing is forwarded to `x`. `<label><a href>l</a></label>`: the link is chosen. `<label><select>…</select></label>`, press on the select: `select` has no activation behavior, so the label is chosen, and does nothing because the target is inside interactive content.
8. A listener on the label cancels the outer click: the control is not clicked. A listener cancels the forwarded click: the checkbox is restored from `Saved`.
9. Label of a radio: the radio is checked (§8 D5). Label of a submit or reset button: the button's own activation runs in the forwarded click (§8 D15).

### §4.4 Nested dispatch, focus, and the two drivers

`ActivationHost::fire` (NEW) is the procedure itself, called again by the driver that is running. For the shell driver it is the body of `script_dispatch_event_core` under the same bracket (no second `with_bound`, no fresh `ScriptContext`; the DOM is reached through `bound_dom_mut` only). For the VM driver it is `dispatch_ua_event` (`crates/script/elidex-js/src/vm/host/event_target_dispatch.rs`), which already creates a UA event and walks the same path; SW makes it pass the object's trust and modifier keys into the `DispatchEvent` it builds.

**Focus.** The label moves focus with the existing focus update steps (`elidex_dom_api::focus::focusing_steps`), whose engine-bound part is the injected `FocusEventSink`. One sink serves every caller: `HostFocusSink` (NEW, `elidex-html-interaction`, arrives in E), written over `&mut dyn ActivationHost` — `dom` and `document` are the host's; `fire_focus_event` builds `blur` / `focusout` / `focus` / `focusin` and sends them through `fire`; `commit_change_on_blur` calls `elidex_form::take_change_on_blur` and fires `change`; `seed_focus_snapshot` calls `elidex_form::record_focus_snapshot`. These are the calls the shell's `ShellFocusSink` (`crates/shell/elidex-shell/src/content/focus.rs`) makes today; E deletes that type and makes `set_focus`, `blur_current` and `focus_fixup` construct the one sink over the shell's host, so the sink has a single implementation, and the crate is the place that can see both `elidex-form` and the host. Inside a dispatch the same sink runs over the running driver, in either engine. The VM's `HTMLElement.focus()` still fires no events (`#11-vm-host-synthetic-dom-event-dispatch`); SW does not touch it.

### §4.5 Disabled controls

**One predicate.** `is_effectively_disabled(entity, dom)` (`elidex-form-core`; planned by `docs/plans/2026-07-form-derived-state-reconciliation.md` for its Slice 1 — whichever of that slice and SW lands first creates it, the other uses it): the element has its own `disabled` attribute, or is a descendant of a disabled `fieldset` and not inside that fieldset's first `legend`. It reads attributes and the tree, at the moment it is asked. It is composed, not rewritten: the own-attribute half is the test that is private to `elidex_dom_api::focus::predicate` today (`is_actually_disabled`), moved to `elidex-form-core` (which `elidex-dom-api` already depends on) and called by both; the fieldset half is the existing `is_fieldset_disabled`. Every disabledness question of this program asks it. The readers of `FormControlState.disabled` that this program does not own — the shell's focus and text-input paths, IME, `toggle_radio`, form-control init — are not edited here; their receiver is Slice 1 / Slice 2 of that plan, and the focusable-area reader's is `#11-focusable-area-fieldset-inherited-disabled`.

| Case | Result | Where |
|---|---|---|
| user press or key on a disabled form control | `mousedown` / `mouseup` as on main; no `click` dispatched | input entry |
| user press on a child of a disabled button | `click` dispatched at the child; the button returns at step 1 | behavior |
| label whose control is disabled, before or after the label's focus change | no `click` fired at the control | label behavior |
| script-dispatched `click` at a disabled button | listeners run; the button returns at step 1 | behavior |
| script-dispatched `click` at a disabled checkbox / radio | toggles (HTML §4.10.5 activation step 1 exempts both) | behavior |

Tests beyond the table: an enabled checkbox moved into a disabled fieldset is not clicked by a press, and one moved out is; a control inside the first legend of a disabled fieldset is clicked; a `focus` listener that disables the labeled control stops the label's click.

### §4.6 Submission from a behavior

In SW a script can reach submission from inside a `submit` listener (it dispatches a click at the button), so `activation_submit` gains the re-entry steps of HTML §4.10.22.3: step 1 (cannot navigate: the form's document is not fully active, or the form is not connected); step 5.1–5.2 (return if the form is firing submission events, else mark it); the `submit` event; step 5.7 (unmark); step 5.9 (cannot navigate, again — a listener may have removed the form). The mark is a marker component on the form entity, `FiringSubmissionEvents`, the same component `docs/plans/2026-12-form-entry-list-umbrella.md` decides for its driver: defined once in `elidex-form`, written only by functions of that crate, created by whichever of the two lands first. It is lowered by a guard on every exit, an error or an unwind included; a form left marked could never be submitted again.

Step 2 (constructing entry list) is not read here: only the construction that fires `formdata` sets that flag, and this path fires none, so the flag cannot be set by it; its reader arrives with the umbrella's driver. The VM's `requestSubmit` is not touched, so one path remains that neither reads nor sets the marker: a `submit` listener that calls `requestSubmit()`, or a click dispatched from a `requestSubmit`-fired `submit`. Receiver: `#11-form-requestsubmit-reentrancy-guard`, closed by that umbrella. Reset has no such flag on the button path (the reset lock belongs to the `reset()` method).

## §5. Outbound requests (Q2)

### §5.1 The type, its bound, and the winner

`OutboundRequests` (NEW) is a component on the Document entity, defined in `elidex-script-session` (seen by the VM, the shell and the behavior crate; `Send + Sync`; holds no VM handle). Each entry is `{ seq, generation, request }`: issue order within the document, the `DocumentGeneration` of the source document, and one of four values.

| `request` | Content | Resolved |
|---|---|---|
| `Script(NavigationRequest)` | the existing type, as `location` and `window.open(_self / _top)` build it today | by the owner at the drain, as on main |
| `Open(WindowOpenIntent)` | the existing type (popup, named frame) | by the owner at the drain, as on main: URL, name lookup, user-activation consumption |
| `Hyperlink(..)` (NEW) | source navigable; destination `Current` / `Parent` / `Top` / `Frame(NavigableId)` / `NewTab`; parsed URL; policy: user involvement, the sandbox results (popup, top navigation, auxiliary navigation), referrer policy, noopener | at the step, by the behavior |
| `Form(..)` (NEW) | the same fields, the form element, and for POST the serialized bytes and content type | at the step, by `activation_submit` |

**Q2 moves the home and nothing else.** A script's request keeps the value and the moment of resolution it has on main: a `window.open` during load followed by `location.assign` is still a push, because the open's user activation is consumed at the drain and not at the call; a named open still looks its frame up at the drain, so a frame removed in between is a miss. Resolving a script's request at the call is a change of behavior and is not part of this program (§10). Only the requests that activation writes are resolved at the step, because their inputs (the element, its attributes, the event) are facts of the step. One part of them is deliberately left to the owner: the user-activation check and consumption of a new-tab open, and its propagation to every frame of the page. Reasons: consumption is the owner's operation on main (it tells the other frames), a behavior has no way to reach them, and a hyperlink request that `suppress_default` drops must consume nothing.

**Bound and winner — the one rule.** (i) Per destination navigable, the component keeps the last navigation of each kind (`Script`, `Hyperlink`, `Form`): a new one replaces the older in place and takes a new `seq`. For `Script` this is main's single slot. A form element, moreover, has at most one `Form` request, whatever its destination: a new one drops the form's earlier one (the form's *planned navigation*, HTML §4.10.22.3). (ii) Requests whose destination is a new tab — `Open` and `Hyperlink` / `Form` with `NewTab` — share main's cap (`MAX_PENDING_WINDOW_OPENS`, 1024; over it the new request is dropped). (iii) Before it replaces any document, the owner chooses one winner per destination: `Form` if present; else `Script`; else `Hyperlink`, unless `suppress_default` holds. So navigations are bounded by the number of destinations, opens by the cap, serialized form bodies by the number of forms (a new-tab destination included), and no request is lost to a replacement that an earlier request of the same turn caused. The caps are elidex's (the comments say so). (i) and (ii) live in the component's one append function, (iii) in the owner's drain; no writer or reader has a rule of its own.

**`window.open` moves to the same component.** One issue, one way → fold (after SW a `target=_blank` link and `window.open` are one kind of effect; two homes would be two places for one kind). ECS-native → fold (a fact of the issuing document, `Send + Sync`, no VM handle). Concurrency by ownership → fold (one reader, one phase). Behavior → unchanged. All lines agree. The comment on `pending_window_open` in `crates/script/elidex-js/src/vm/host/navigation.rs` that keeps it VM-side is replaced in Q2. `pending_history` is not a request of this kind and stays.

### §5.2 When each kind is performed

| Kind | The spec's point | Main | After Q2 | After SW |
|---|---|---|---|---|
| hyperlink | §4.6.5 step 11 calls navigate inside the behavior; the document changes in a later task | end of `handle_click`, after the drain, unless `suppress_default` | same call site reads the request it just wrote | the owner's drain at the end of the task, after `suppress_default` is known — a `NewTab` one too; a dropped one consumes no user activation |
| form navigation | plan to navigate: an element task on the DOM manipulation task source, replacing the form's earlier one | synchronously inside `execute_submission` | same site: written, then performed at once | the owner's drain at the end of the task (§8 D4); the task stays the form umbrella's |
| `location` / `window.open(_self)` | §7.4.2.2 synchronous part; a later navigation to the same navigable wins | Phase 1c of `DrainCoordinator` | same phase, from the component | same |
| `window.open` popup / named | §7.2.2.1 window open steps; activation consumed at the call | Phase 1a (`route_window_opens`), consumed there | same phase, from the component | same |

After SW the click turn ships its frame exactly once in every case — a plain click, a suppressed one, a followed link: the drain ships if it applied something, otherwise the handler does (the rule `handle_key` has today). The early `return` under `suppress_default` and the shipping that `perform_link_default_navigation` owns are both replaced by that one check.

What the winner rule gives, per sequence inside one task:

| Sequence | Spec | elidex after SW | Remaining difference → receiver |
|---|---|---|---|
| a script clicks self-target link A, then B | B (navigate step 21: the later navigation replaces the ongoing one) | B (keep-last) | none |
| a submit button is clicked, then a link | the form (its navigation is a later task, hence the later navigate) | the form | the form's navigation is not a task of its own → the form umbrella (`fe4b`) |
| a link is clicked, then a submit button | the form | the form | same |
| a click listener sets `location`; the link's activation follows | the link (later) | `location` (`suppress_default`) | `#11-script-navigation-suppresses-hyperlink` |
| a script sets `location`, then dispatches a click at a link | the link (later) | `location` (`suppress_default`) | same slot |
| a script dispatches a click at a link, then sets `location` | `location` | `location` | none |
| a timer's script dispatches a click at a link | navigate at the step; the document changes later | performed at the owner's drain after that task | none observable |
| a script dispatches a click at a fragment link | URL and scroll position change inside the behavior (navigate step 16) | at the drain: later script of the same task still reads the old URL | no slot yet (inert on main); SW's per-PR plan names it |

### §5.3 Writers and readers, and where they go

| Today | Kind | After Q2 |
|---|---|---|
| `NavigationState::enqueue_navigation` (`crates/script/elidex-js/src/vm/host/navigation.rs`), called from `crates/script/elidex-js/src/vm/host/location.rs` (href / assign / replace, and reload) and `crates/script/elidex-js/src/vm/host/window_dialogs.rs` (self / top) | writer | appends the same `NavigationRequest` to the bound document's component; the field `pending_navigation` goes |
| `enqueue_window_open` (same file; popup and named) | writer | appends the same `WindowOpenIntent`; `pending_window_open` goes |
| `perform_link_default_navigation` (`crates/shell/elidex-shell/src/content/link_nav.rs`) | writer + performer | writes a request, then the same function asks the owner to perform it (E moves the builder; SW deletes the function) |
| `execute_submission` (`crates/shell/elidex-shell/src/content/form_input.rs`) | writer + performer | same shape |
| app mode `handle_click` link block (`crates/shell/elidex-shell/src/app/events.rs`) | writer + performer | same shape |
| `ScriptEngine::take_pending_navigation`, `take_pending_window_opens` (`crates/script/elidex-script-session/src/engine.rs`) | reader interface | removed; readers query the component |
| content: `handle_navigation` and `route_window_opens` in `crates/shell/elidex-shell/src/content/drain_host.rs`; the pure-async read in `crates/shell/elidex-shell/src/content/event_loop.rs` | reader (top document) | read the component, same phases |
| app mode: `crates/shell/elidex-shell/src/app/drain_host/host.rs` | reader | read the component, same phases |
| frame in the page's thread; frame in its own thread | no reader on main (`git grep -n -w take_pending_navigation -- crates/shell` and the same for `take_pending_window_opens` hit only the top-document and app-mode readers above) | §5.4 |

References to move, tests included: 94 hits in 24 files (verified 2026-12-29 via `git grep -c -w 'take_pending_navigation\|take_pending_window_opens\|pending_navigation\|pending_window_open' -- crates`).

Why Q2's result equals main: the values are the existing ones; writers keep their call order and gain a `seq`; the reader applies the same phases to the same set (opens in order, then the last script navigation, then the hyperlink unless suppressed) and resolves at the same moment; a hyperlink or form request is written and performed at once, so the keep-last rule never has two to choose from; the cap is the same.

### §5.4 Frames

On main nothing reads a frame document's navigation or window-open requests, and a frame document runs no default action. Q2 gives each frame document the same component, and its owner takes it once per frame turn (`run_frame_turn` in `crates/shell/elidex-shell/src/content/iframe/turn.rs`; the thread loop `iframe_thread_main` in `crates/shell/elidex-shell/src/content/iframe/thread.rs`). Until a frame owner can perform them, the taken requests are not performed — the observable result of main — and the list does not grow. The receiver is the program in which a frame document navigates its own frame (`#11-oop-iframe-navigate-completeness`, separate plan): it makes this owner the performer. The owner's take returns how many requests it did not perform, tests read that count, and a comment at the take says that the requests stop there and names the receiver. The top document's actions are not copied into a frame. After SW a frame document runs every in-document behavior (checkbox, radio, label, `submit` / `reset` events, reset; §8 D16); its outbound requests reach its owner and stop there. So SW closes the in-document half of `#11-frame-click-and-key-default-actions-missing`; the half that leaves the frame stays open with that receiver.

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

- **Touches**: the files of §5.3; `crates/shell/elidex-navigation/src/traversal_queue/host.rs` (the `DrainHost` comments name the old interface). `UserInvolvement` exists in `elidex-navigation`; the request's policy uses that one type, moved to where the component can name it — no second enum.
- **Carries**: the existing `NavigationRequest` and `WindowOpenIntent` values unchanged; URL resolution, name lookup and user-activation consumption stay at the drain (§5.1).
- **Removes**: `pending_navigation`, `pending_window_open`, both `take_pending_*` trait methods and their two engine implementations.
- **Tests**: the VM tests that read the fields read the component; order cells: `window.open` then `location`, `location` then `window.open`, two `location` writes (last wins), popup cap, frame document writes are taken, counted and not performed (both kinds of frame), a request of an older generation is dropped; timing cells: a real click during load whose listener calls `window.open` and then `location.assign` navigates as a push; a named `window.open` whose frame is removed before the drain opens a tab (the miss branch), as on main.
- **Red proof**: a structural cell — no `take_pending_navigation` symbol in `crates`; a mutant that performs navigations before opens fails the order cells; a mutant that consumes user activation at the `window.open` call fails the push cell.
- **Stop line**: 550.

### §6.3 Q3 — the dispatch side

Cut after the object-listener fix, which lands first in the same VM files. The public `EventTarget` change edits the same files with no data dependency: whichever is ready second merges the other.

- **One procedure**: `dispatch_node_event` (NEW) with path construction, `final_targets`, path publication, `run_phases`, steps 7–11 and the return. `script_dispatch_event_core` and `dispatch_script_event` become its two callers through a driver trait `NodeDispatchDriver` (NEW); `finish_node_dispatch` is reached from one place.
- **Flag and root**: `dispatched_events` (a `HashSet<ObjectId>` on `VmInner`) is both the dispatch flag and a GC root. It is replaced by (i) a `dispatching` field in the event object's state, set at step 1 and cleared at step 10, and (ii) a root held for the whole call on the VM's existing temporary-root stack (`push_temp_root`, `crates/script/elidex-js/src/vm/temp_root.rs`), whose guard restores the stack on drop, unwinding included. No new root type is added. Insert/remove bracket sites to convert: 11 (verified 2026-12-29 via `git grep -n -w dispatched_events -- crates/script/elidex-js/src ':!*tests*'`: `vm/host/event_target.rs` 706/716, `vm/host/event_target_dispatch.rs` 400/402, `vm/host/event_target_dispatch_vm.rs` 267/269, `vm/host/events_extras.rs` 184/190, `vm/host/indexeddb/dispatch.rs` 244/246, `vm/host/pending_tasks.rs` 602/605, `vm/host/service_worker/event.rs` 149/154, `vm/host/worker.rs` 260/264, `vm/host/worker_scope.rs` 361/364, `vm/host/dom_selection_proto.rs` 678/687, and the lazy pair in `engine.rs` 395/308). Flag readers: 3 sites (`vm/host/event_target.rs` 686; `vm/host/service_worker/event.rs` 202 and 245). GC readers: `vm/gc/roots.rs`, `vm/gc/collect.rs`, `vm/gc/prune.rs`. Targets that are not nodes (IndexedDB, workers, service worker, messages, selection) root the same way and keep their timing.
- **Return value**: DOM step 13 returns true when the event was not canceled. The shell entry returns "prevented", `finish_node_dispatch` returns "not prevented", and the VM's UA helpers (`dispatch_ua_event`, `dispatch_simple_event`, `dispatch_submit_event`) return "canceled". `dispatch_node_event` returns one named outcome type, `DispatchOutcome` (NEW: `Canceled` / `NotCanceled`), and each existing entry converts once at its boundary.
- **Once listeners**: `ListenerDriver::remove_once` returns whether the registration was still present; a missing one is skipped without a second lookup.
- **Tests**: re-dispatch of an event from its own listener throws; sequential re-dispatch succeeds; the event survives a GC forced inside a listener for each of the 11 sites' kinds; a listener that throws leaves no flag; after an empty path, an `Err` return and an unwind the flag is clear and the temporary-root stack has its earlier depth; `waitUntil` outside a dispatch still throws; a `once` registration already removed by an earlier listener is skipped.
- **Red proof**: on Q3's head no script runs between step 10 and the return, so the two mutants that matter — the root released at step 10, the flag kept until the root is released — are killed in SW (§6.7), and Q3 names that cell.
- **Stop line**: 450.

### §6.4 Q4 — submit and reset as one function each

```rust
// elidex-html-interaction (NEW crate, created here)
pub fn activation_submit(host: &mut dyn ActivationHost, submitter: Entity, involvement: UserInvolvement);
pub fn activation_reset(host: &mut dyn ActivationHost, button: Entity);
```

- **Moves, unchanged**: the synchronous part of `handle_form_submit` and `handle_form_reset` (`crates/shell/elidex-shell/src/content/form_input.rs`): forms flag, form lookup, `submit` / `reset` / `close` through `ActivationHost::fire`, `build_form_submission`, the URL building of `navigate_submission` / `build_submission_url`, and the request written to `OutboundRequests`. The form lookup is `resolve_form_owner`, which both shell functions already call when Q4 is cut (§7). The shell keeps a call to each function and the "perform now" read of §5.2.
- **Shape for the form umbrella**: the arguments are the ones the submission driver of `docs/plans/2026-12-form-entry-list-umbrella.md` takes that do not change during the algorithm (form found from the submitter, submitter, user involvement). When that driver lands, the body of `activation_submit` becomes a call to it and nothing else here changes; the umbrella's separate "shell entry" slice has nothing left to do (§9).
- **Introduces** `ActivationHost` with its first user, and the shell's implementation of it for calls made outside a dispatch (its `fire` is `PipelineResult::dispatch_event`).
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

### §6.6 E — transitions, builders and the focus sink

Moves into `elidex-html-interaction`, each with the shell as its caller:

- the checkbox and radio transitions of §4.2 — the unconditional writes only, returning `Saved`. The shell callers (`toggle_checkbox_if_needed`'s sites, the radio branch around `toggle_radio`) keep the conditions that stop them today (disabled, already checked), so nothing observable changes;
- the hyperlink request builder (target, scheme filter, `_blank` / `_top` / `_parent` / named-frame resolution and their sandbox reads, from `perform_link_default_navigation`); the activation check of a new-tab open stays in the performer;
- `HostFocusSink` (§4.4), replacing `ShellFocusSink`; the shell's focus entries construct it over the shell's host;
- the key decision of §6.7 as a pure function (its caller arrives in SW; until then the checkbox Space branch of `handle_key_widget` calls it).

`find_link_ancestor_with_target` and `find_label_ancestor` stay until SW deletes them.

- **Tests**: unit tests of each function (the canceled table of §4.2 cell by cell, with a stub for the type change); existing shell and focus tests unchanged.
- **Stop line**: 450. E exists so that SW stays under its own stop line; if SW's per-PR plan counts less than 600 without E, E is folded back and not opened.

### §6.7 SW — the switch (one PR)

- **Adds**: `DispatchEvent::is_activation_event` (NEW, §4.1), with cells for `new MouseEvent("click")`, `new PointerEvent("click")` and `new WheelEvent("click")` (true: PointerEvent and WheelEvent inherit from MouseEvent), `new Event("click")` (false) and a shell-built click (true); `DispatchEvent::label_forwarded` (NEW, §4.3); `activation_target` in `build_propagation_path`; steps 6.12, 12 and 13 in `dispatch_node_event`; `ActivationBehaviors` and `HtmlActivation`; the declaration and three handlers (§1.2); the VM driver's `ActivationHost`, with trust and modifiers taken from the event object; the label behavior; `is_effectively_disabled` if not yet on main, and `no click at a disabled control` in the input entry; the fully-active steps; the submission marker and re-checks (§4.6); the winner rule and the deferred hyperlink step in the owner's drain (§5.1, §5.2); key activation.
- **Key activation** (`#11-keyboard-activation-missing` closes here). `click` is the default action of an uncancelled `keydown` (UI Events §3.5.6.1); `keyup` has none (§3.5.6.2). After the `keydown` dispatch, if it was not canceled, the input side asks one function whether to fire a `click` at the element that had focus:

| Focused | Enter | Space |
|---|---|---|
| `a` / `area` with `href` | yes | no |
| `button`, `input` submit / reset / button | yes | yes |
| `input` checkbox / radio | yes | yes |

UI Events names the elements only as "state-changing element" and does not define the term (no definition in the spec's index), so this table is elidex's and the code comment says so. Its two principles: the spec's sentence does not tell Enter from Space, so no row tells them apart where the element changes state or submits; a link changes no state of its own, and Space on it keeps the page scroll it has on main. A repeated `keydown` fires `click` like the first (the spec has no repeat condition; a held Space toggles main's checkbox on every repeat, and that stays). Modifier keys are copied to the `click` and are not a condition, as on main. No `click` at a disabled control. A `keydown` that fires a `click` counts as used and does not scroll. `dispatch_key_event` keeps skipping a key event nobody listens to, but the decision runs whether or not it was skipped. Enter on a checkbox or radio does nothing on main (implicit submission starts from text controls only), so no action of main is displaced.
- **Removes**, in the same PR: the checkbox, radio, select, submit / reset and label blocks and the link call of `handle_click`; `handle_label_click`, `toggle_checkbox_if_needed`, `dispatch_state_change_events`' shell callers; `perform_link_default_navigation`; the app-mode link block, `find_link_ancestor` and `find_link_ancestor_with_target`; the checkbox and radio Space branches of `handle_key_widget`; the early `return` under `suppress_default`. Old call sites to delete in production shell code: 14 (verified 2026-12-29 via `git grep -n -P '\b(handle_form_submit|handle_form_reset|handle_label_click|toggle_checkbox_if_needed|perform_link_default_navigation|find_link_ancestor_with_target|find_link_ancestor)\(' -- crates/shell ':!*tests*'`, definitions excluded; the text-field Enter call of the submit function stays, §10).
- **Select**: the dropdown toggle leaves the post-click block and becomes part of the `mousedown` default step of the press entry, for the primary button only (§8 D9). Nothing else of `<select>` changes.
- **Acceptance**: the 11 red rows of §0 green; the green rows of §0 still green, the Enter-on-checkbox row with its new value; a script-dispatched `MouseEvent` click runs each behavior and `new Event("click")` runs none; every behavior with zero listeners; both kinds of frame run the in-document behaviors (nothing that leaves the frame, §5.4); app mode follows a link through the same path; the cells of §4.2 (canceled table), §4.3, §4.5 and §4.6; the sequences of §5.2; a loop that clicks one `target=_blank` POST button leaves one body, and one that clicks one link leaves one request; one frame shipped per click turn, plain and suppressed; re-dispatch of the click from an `input` listener.
- **Cells named one by one**: a `bubbles: false` click inside a button does not activate the ancestor button; `preventDefault()` on a non-cancelable click does not stop the activation; `composed` true and false across a shadow boundary; clearTargets leaves `ActivationEvent::target` empty; a checkbox disconnected by a listener toggles but fires neither `input` nor `change`; Enter and Space with no listener anywhere, in the top document and in both kinds of frame; a key-caused and a label-caused `click` have `bubbles`, `cancelable` and `composed` true; a `keydown` canceled → no `click`, a `keyup` canceled → the `click` already happened; a held key; a nested untrusted click at another submit button inside a real press submits with involvement "none"; a `submit` listener that clicks the same button submits once; a listener that removes the form stops the submission; a button with `form=` in a document that is not active writes nothing; a `_blank` link whose listener calls `pushState` opens nothing and consumes no user activation.
- **Root and flag** (the cell Q3 points at): a UA `click` with no outside reference survives a GC forced after the inner dispatch of step 12 has finished, and the same object can be dispatched again from there; canceling only that inner dispatch still makes the outer step 13 return false.
- **Red proof**: the 11 rows are red on main (log of 6952e28dd); mutants: skip step 6.12; run step 12 before step 10; release the root at step 10; keep the flag until the root is released; drop `label_forwarded`; restore by inverse toggle; restore by the type at pre-activation; read `FormControlState.disabled`; perform a hyperlink open before `suppress_default` is known; leave the submission marker set on the canceled exit.
- **Stop line**: 900 added production lines (expected about 850 added, 400 removed, with E). The switch is not cut: every item of "Adds" is read by a behavior that moves in this PR, and a behavior left behind is the double toggle of §4.3.

## §7. Edges and parallel work

- Edges: {Q1, Q2, Q3, Q4, P0, E} → SW. The form-owner fix (a separate small PR: `resolve_form_owner` in `elidex-form` becomes public, searches the control's own tree, reads the `form` attribute of connected controls only, and the shell's `handle_form_submit` / `handle_form_reset` call it) → Q4: it is on main before Q4 is cut, and this program adds no form-owner work. Q2 → Q4 (Q4 writes the request type). Q4 → E (the crate). P0 → E (E's callers sit in the press entry's callers). The pending caret change → Q1 and P0. The frame display-list turn PR (`docs/plans/2026-12-frame-display-lists.md` PR 3) → P0.
- Landing order in the shared files `vm/host/event_target*.rs`: the object-listener fix → Q3. The public `EventTarget` change has no fixed order with Q3; the later one merges the earlier.
- Can run side by side: Q3 (VM and `elidex-script-session`) with any of Q1, Q2-shell-part, P0; Q1 with Q2. Not side by side: Q1 / P0 / E / SW with each other (all edit `handle_click` and `handle_key`); Q2 and Q4 (both edit `form_input.rs`).
- The slot-path and closed-tree work is recommended before or with SW, and is not an edge: without it SW is correct for every page that has no assigned slot on the click path.

| Neighbour | Shared files | Order |
|---|---|---|
| frame display-list PR 3 | `content/event_handlers.rs` (routed input, `re_render`), `content/iframe/turn.rs`, `content/iframe/thread.rs` | it lands first; P0 and Q2's frame readers are written on it |
| key scrolling | `handle_key` in `content/event_handlers.rs`, `content/scroll.rs` | either side of Q1; before SW it must leave alone a Space `keydown` that fires a `click` (§6.7) |
| the pending caret change | `content/event_handlers.rs`, `content/caret.rs`, `content/iframe/thread.rs` | first |
| layout: the scroll-container and clipping PRs | none read in the event or navigation files; `hit_test` results are consumed, not edited (not verified against those PRs' file lists, §11) | independent |
| form entry-list umbrella | `content/form_input.rs`, `crates/dom/elidex-form/src/submit.rs` | Q4 moves the shell part first; the umbrella's later slices replace the function body (§9) |

File sizes at the base: `content/event_handlers.rs` 977 lines (936 after the caret change); P0 and SW both shrink it, and no PR here adds to it. `crates/shell/elidex-shell/src/lib.rs` is 1013 lines and gets `pointer_input` and `scoped` / `resolve` in `key_dispatch.rs`-style sibling files, not in it.

## §8. Differences from main, by PR

Q1–Q4, P0 and E change nothing observable except D1 and D2, which are accepted. App mode's scope, in one sentence: it gets exactly what the shared dispatch and the press entry give every document, nothing is written for it, and it has no production caller.

| # | PR | Difference | Basis |
|---|---|---|---|
| D1 | Q1 | after a submission or navigation replaces the document inside an input turn, the label and link steps of the old press no longer run against the new document | principle (a replaced document's entities are not facts of the new one); the slot |
| D2 | P0 | app mode moves focus after an uncancelled `mousedown` and places the caret, as content mode does | One issue, one way; no production caller |
| D3 | SW | checkedness changes before the `click` listeners and is restored from saved values on cancel, by the type the element has then | spec (HTML §4.10.5) |
| D4 | SW | a form navigation started by a click is performed at the end of the input task, not in the middle of the dispatch | spec direction (plan to navigate is a later task); Q1's replacement in the middle of a turn cannot occur any more for activation |
| D5 | SW | a label checks its radio; an already-checked radio that is clicked fires `input` and `change` | label: elidex keeps firing `click` at the control (HTML §4.10.4 leaves this to the platform), and the control's own activation then follows from DOM §2.9; radio: spec (§4.10.5.1.16 fires both whenever the element is connected) |
| D6 | SW | a script-dispatched MouseEvent `click` activates; it submits without validation and `formdata` (§10), and with user involvement "none"; a button of a document that is not fully active does nothing | spec (DOM §2.9 has no `isTrusted` condition; HTML §7.4.2.1; §4.10.6 step 2) |
| D7 | SW | a user click on a disabled form control dispatches no `click`; a label no longer forwards a click to a disabled control; "disabled" is read from the current tree, so a control moved into or out of a disabled fieldset is judged where it is | spec (HTML §4.10.19.5) |
| D8 | SW | a press inside a button, at any depth, activates the button; a control inside a link activates the control only (nearest wins) | spec (DOM §2.9 step 6) |
| D9 | SW | a `<select>` opens on an uncancelled primary-button `mousedown` (a secondary button does not open it); cancelling `click` no longer keeps it closed | spec direction (the picker is not an activation behavior); input side |
| D10 | SW | Space on a checkbox or radio fires `click` as the default action of `keydown` and honours that click's cancellation (on main the checkbox changes regardless, and a radio fires none); Enter does the same (on main it does nothing) | spec (UI Events §3.5.6.1; HTML §6.5); which elements count is elidex's table (§6.7) |
| D11 | SW | a script-dispatched click at a disabled checkbox or radio toggles it | spec (HTML §4.10.5 legacy-pre-activation has no disabled condition; activation step 1 exempts both) |
| D12 | SW | a script-dispatched click that activates a label moves focus to the labeled control | principle: what a script-made event also triggers lives in the dispatch, what only user input triggers lives in the input entry; HTML §4.10.4 leaves the label's behavior to the platform |
| D13 | SW | a label no longer acts on a click at, or inside, its interactive-content descendants | spec (HTML §4.10.4, must) |
| D14 | SW | an `area` with `href` is followed; an `a` or `area` whose `href` is empty navigates to the document's own URL (main follows only an `a` with a non-empty `href`, and walks past one without) | spec (HTML §4.6.2 step 1 tests presence; §4.6.5 step 4 parses the value) |
| D15 | SW | a label of a submit or reset button submits or resets; a label of any control runs that control's activation (main toggles a checkbox only) | DOM §2.9 applied to the forwarded click; forwarding itself is elidex's (D5) |
| D16 | SW | a frame document, in the page's thread or its own, runs the in-document behaviors (checkbox, radio, label, `submit` / `reset` events, reset, Enter / Space); nothing leaves the frame (§5.4) | One issue, one way (one dispatch for every document) |
| D17 | SW | app mode runs the same in-document behaviors; on main it follows links only | same; no production caller |

Each PR's body carries its rows of this table verbatim. The tests of D5, D7, D10, D11, D13 and D14 name the spec step in the test name or a comment.

## §9. Text to fix later (not in this program's PRs)

- SW's PR body, one line: "Submission from a press and from a script-dispatched click runs without interactive validation and without `formdata`; the latter changes from 'nothing happens' to 'submits without validation'. Receiver: the form entry-list umbrella."
- `docs/plans/2026-12-form-entry-list-umbrella.md`, in the first PR of that umbrella after SW:
  - the acceptance of its validation slice (`fe3`) and of its driver slice (`fe4a`), one line each: the press path and the dispatched-click path run validation / `formdata` through the driver;
  - §5.1 (the path table) and the entry table under its decision Q4-b: the rows "submit button activation (shell pointer click)" and "script-originated click" become one row, "activation behavior → `activation_submit` → driver"; its `fe5` slice loses the shell-entry part;
  - its premise that the shell entry cannot be re-entered and that a script-originated click does not reach submission (decision Q4-g, and the PATH and FLAG × PATH rows of its §2): after SW a `submit` listener reaches the entry by dispatching a click, the marker is what closes it, and the cells "a click during construction" and "a click during `reset`" become cells of that umbrella's flags;
  - its decision Q4-c item 1: the single mouth is the Document's `OutboundRequests`, not `NavigationState::pending_navigation`; item 3 (the per-form planned navigation) is unchanged;
  - its §3 row for DOM §2.9 ("not touched, handed to the lifecycle-hooks slot") points here.
- `docs/plans/2026-07-form-derived-state-reconciliation.md`: if SW creates `is_effectively_disabled`, its Slice 1 row says "uses" instead of "authors".
- `crates/shell/elidex-shell/src/app/events.rs`: the invariant comment about entities across a rebuild is deleted by Q1 with the code it guards.
- `docs/architecture/script.md`, `dom.md` and `shell.md`: the dispatch entry, the request component, the focus sink and the new crate, with SW.

## §10. What is still missing after SW (each is "this step is absent")

| Absent step | Receiver |
|---|---|
| HTML §4.10.22.3 steps 2 (constructing entry list), 5.3–5.4 (validation), 5.6 (SubmitEvent, submitter), 7 (`formdata`), and the planned-navigation task, on the activation path | the form entry-list umbrella |
| the submission marker on the VM's `requestSubmit` path (§4.6) | `#11-form-requestsubmit-reentrancy-guard` (same umbrella) |
| `<summary>` activation (HTML §4.11.2) | the `details` writer PR of this slot, then one row in the table |
| `click()` (HTML §6.5 steps 1–5); focus events from `HTMLElement.focus()` in the VM | `#11-vm-host-synthetic-dom-event-dispatch` (`click()` is a thin PR after SW) |
| DOM §2.9 steps 6.6–6.9.2 (assigned slots), closed-tree flags of the path | the slot-path work |
| navigation performed for a frame document's requests | the frame-navigation work (§5.4) |
| HTML §4.6.5 step 1 for links (cannot navigate), §4.6.2 step 3 (`ismap`), download, button `command` and popover targets | not opened here; the per-PR plan of SW writes the receiver slot beside each `match` arm it leaves empty |
| the `suppress_default` rule against the spec's navigate (§5.2, rows 4–5) | `#11-script-navigation-suppresses-hyperlink` |
| a fragment navigation applied inside the behavior (§5.2, last row) | no slot yet; named in SW's per-PR plan |
| a script's `window.open` / `location` resolved and consumed at the call (HTML §7.2.2.1) | not opened here: a change of behavior of its own; Q2's per-PR plan names the slot |
| readers of `FormControlState.disabled` outside this program (§4.5) | the reconciliation plan's Slice 1 / 2; `#11-focusable-area-fieldset-inherited-disabled` |
| default button and field count of implicit submission | `#11-implicit-submission-default-button-and-field-count` |
| `input` on checkbox / radio is fired with the InputEvent payload (the spec fires a plain Event) | kept as on main; named in SW's per-PR plan with a receiver |
| `click` as a PointerEvent; press and release as separate inputs | the input program (after SW) |

## §11. Not verified

Read only, nothing built or run. Not read: the bodies of `try_route_key_to_iframe` and `dispatch_key_in_pipeline`; `find_iframe_by_name` (whether a tree lookup by `iframe_navigable` gives the same answer); the VM's `focus()` operation; how a frame thread renders after a press; the old `EcsDom`'s drop order at a replacement; the file lists of the layout PRs named in §7; whether each of Q3's 11 sites can hold the `push_temp_root` guard across its dispatch (the guard borrows the VM); whether the driver's document can itself stop being fully active while it dispatches; what reads `UserInvolvement` for a navigation today; which rule the drain outside an input turn (`event_loop.rs`) applies to a hyperlink request; whether a form navigation and a script navigation of one turn end, on main, with the form's (§5.1 (iii) assumes so); the form-owner fix (§7) is described from its statement, not from its diff. The counts of §5.3 and §6 were produced by the quoted commands on 2026-12-29; the line numbers of §6.3 come from a read of each site at the base and move with the changes that land before Q3.
