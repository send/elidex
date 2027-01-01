# Activation behavior inside DOM dispatch — umbrella plan (Q1–Q4, P0, E, M, SW)

Base: `origin/main` e8db1f3e7. The three click paths are described in the shape they have after the pending caret change (focus and caret follow an uncancelled `mousedown`); that change lands first, and so do the two small PRs of §7 (the form owner and the pressed button; key activation of links and buttons). Nothing here was built or run: every statement about the code is from reading, and §11 lists what was not read. Slot: this is the first program of `#11-element-lifecycle-hooks` (its contracts "activation in every dispatch path" and "no `elidex-script-session` → `elidex-dom-api` cycle").

## §0. What is decided, and what a page gains

A click's default action for links, buttons, checkboxes, radios and labels is chosen and run by the DOM dispatch algorithm (DOM §2.9), not by the shell after the dispatch returns. Three homes:

| What | Home |
|---|---|
| which element kinds have activation behavior (one tag table) | `HtmlElementHandler` in `elidex-plugin` |
| the procedure: choosing activationTarget, legacy-pre-activation, listeners, activation or legacy-canceled-activation | the node dispatch in `elidex-script-session` |
| what each behavior does | a new engine-independent crate, `elidex-html-interaction` (NEW; depends on `elidex-form`, `elidex-dom-api`, `elidex-script-session`; `elidex-shell` and `elidex-js` depend on it) |

Requests that leave the document (follow a hyperlink, navigate for a form, open a window) are values on an ordered component of the Document entity where they arose; the document's owner performs them.

The program is eight PRs. Each replaces the old writer or entry in the same PR; none adds a registry or queue without a user.

| PR | Content | Behavior |
|---|---|---|
| Q1 | an entity captured before a possible document replacement cannot be used after it | unchanged but for §8 D1 |
| Q2 | one outbound-request component per Document; the writers and readers of `location` and `window.open` move to it, with the values and the timing they have on main | unchanged |
| Q3 | one node-dispatch procedure for both node entries; dispatch flag and GC root separated; a `once` registration is taken in one step | unchanged |
| Q4 | the shell's submit / reset synchronous part becomes functions of the new crate | unchanged |
| P0 | the four "press → mousedown, mouseup, click" sites become one entry per document | unchanged but for §8 D2 |
| E | pure state transitions, request builders and the focus event sink move to the new crate, called by the old shell code | unchanged |
| M | the two submission flags (firing submission events, constructing entry list) become marker components of the form. Both submission entries, the activation function and the VM's `requestSubmit`, read both and write the firing mark; the construction that fires `formdata` writes the constructing mark | changes: §8 D18 |
| SW | the switch: §2.9 activation for every node entry; link, submit / reset, label, checkbox, radio, Enter / Space move; the shell's selection, toggles and forwarding go | changes: §8 D3–D17, D19 |

**What a page has gained when SW lands.** The 11 rows that were red on 6952e28dd are green on main before Q1 is cut, by the two PRs of §7, and SW keeps them green through the dispatch. Mouse (4), the form-owner PR: a press on a `<span>`, a `<b><span>` or an `<img>` inside a submit button submits; on a `<span>` inside a reset button resets. Keyboard (7), the key PR: Enter on a link; Enter and Space on `<button>`, `<input type=submit>` and `<input type=button>` each fire one `click` (in a frame document the `click` fires; what it activates there arrives with SW, §8 D16).

**What SW adds**: a `click` that a script dispatches (`dispatchEvent` of a `MouseEvent`) runs the same activation; a checkbox or radio changes before the listeners and is restored on cancel; a label runs its control's activation; a frame document runs the in-document behaviors (§8).

**What stays green** (acceptance, not gains): a direct press on a button; an element inside `type=button`; a `<span>` inside `<a>` or `<label>`; an element inside a disabled button (0 submissions); Space on a checkbox; Space on a link (no activation; the page scrolls). One measured row changes its expected value: "Enter on a checkbox does not toggle it" is green on main. With SW, Enter fires a `click` at a focused checkbox exactly as Space does (§6.8, §8 D10), so that row is rewritten in SW to expect one toggle.

**Not in SW**: `<select>` (input side; only its relocation, §8 D9); `<summary>` (after the `details` writer of the same slot — its three red rows are that PR's acceptance); the `click()` binding; the bodies of the VM's `requestSubmit` and `reset()` (`fe2` of the form entry-list umbrella adds the two markers to the former); a form's `target` / `formtarget` (`#11-form-navigation`); the correction of the `suppress_default` rule (`#11-script-navigation-suppresses-hyperlink`); the assigned-slot path (`docs/plans/2026-10-content-visibility.md`); new actions written for app mode; navigation performed for a frame document (§5.4). The default button of implicit submission is added by a PR of its own before SW; SW deletes the explicit call of the button's activation that follows its click.

## §1. Where things live

### §1.1 Idiom table (what is not translated from an object-oriented engine)

| Familiar shape | Here |
|---|---|
| a virtual `defaultEventHandler` on each element class | a kind declared by the tag's handler + one `match` on the kind in the behavior crate |
| per-element "pre-click state" member | a value returned by legacy-pre-activation, held on the stack of that one dispatch |
| a frame / page object that owns "pending navigation" | an ordered component on the Document entity (`OutboundRequests`, NEW), drained by the owner |
| callback from DOM code into the embedder | none: the behavior writes a value; the owner reads it in its own phase |
| "is this document still current" checks at each use | a generation carried by the handle (`ScopedEntity`, NEW), and by a request that leaves the world of its document (§2, REQ × GEN) |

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
/// clearTargets applied), `is_trusted` (for the click that a label passes on, §4.3, and for
/// the user navigation involvement of a request, HTML §7.4.2.1), the modifiers, and
/// `label_forwarded` (§4.3).
pub struct ActivationEvent {
    pub target: Option<Entity>, pub is_trusted: bool, pub modifiers: Modifiers, pub label_forwarded: bool,
}
pub trait ActivationHost { // implemented by every node driver
    fn dom(&mut self) -> &mut EcsDom;
    fn document(&self) -> Entity;
    /// A nested DOM §2.9 dispatch at a node of this document, through the same procedure;
    /// returns the value of step 13 (false if canceled).
    fn fire(&mut self, event: &mut DispatchEvent) -> bool;
    fn deliver_records(&mut self, records: &[MutationRecord]);
    fn sandbox_flags(&self) -> SandboxingFlagSet;
    /// The document's URL, read from its one home (§6.4). It is not the document base URL.
    fn document_url(&self) -> Url;
    /// Whether the owner navigates to the scheme of `url`. Logs a refusal.
    fn allows_navigation(&self, url: &Url) -> bool;
}
```

`ActivationHost` has no method that performs a navigation, moves focus or touches user activation: a behavior appends to `OutboundRequests` through `dom()`, changes focus by running the focus update steps over `fire` (§4.4), and leaves user activation to the owner that performs the request (§5.1). User involvement is not a property of the host: it is derived per event from `ActivationEvent::is_trusted`, so a nested untrusted click inside a real press is "none". A document with no script engine uses a driver whose listener snapshots are empty; path, activation and requests are the same (every `PipelineResult` has a runtime today — `PipelineResult::dispatch_event` goes through `with_bound` — so this is pinned by a unit test with a stub driver in `elidex-script-session`, not by a shell test).

### §1.4 The behaviors (`elidex-html-interaction`)

One type implements `ActivationBehaviors`: `HtmlActivation` (NEW). `has_activation_behavior` is `html_activation_kind(..) != None`. The behaviors call existing engine-independent functions and add no second copy: `toggle_radio`'s group lookup in `crates/dom/elidex-form/src/radio.rs`, `resolve_form_owner` in the same file (public on main before Q4, §7), `find_label_target` and `is_label` in `crates/dom/elidex-form-core/src/label.rs`, `is_submit_button` in `crates/dom/elidex-form-core/src/button.rs`, `build_form_submission` and `reset_form` in `crates/dom/elidex-form/src/submit.rs`, `close_the_dialog` and the focus update steps (`focusing_steps`, `crates/dom/elidex-dom-api/src/focus/update_steps.rs`) in `elidex-dom-api`, and the disabledness predicate of §4.5. The crate is also the home of the engine-independent part of input default actions (the key table of §6.8 is one), which is why it is a crate and not a module of `elidex-form`.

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
| NEST × submit | a `submit` or `formdata` listener that reaches the submission of the same form again — a click at a button, `requestSubmit()` — finds the form's marker and returns, whichever entry raised it; after `submit` the "cannot navigate" check runs again; both markers are lowered on every exit (§4.6) |
| REQ × time | a request written by an activation behavior is resolved at the step (URL, destination as written, sandbox results, user involvement). A script's `location` / `window.open` request has its URL absolute at the call, as on main, and a new-tab open consumes the user activation at the call; the owner does at the drain what it does there on main — the scheme refusal, the lookup of a frame by name |
| REQ × GEN | a request is in the world of its document and goes with it. The first reader that carries a request out of that world attaches, at the take, the generation of the pipeline it takes from, and compares it at the use; a generation is never attached after a replacement, and it is never a sandbox permission |
| REQ × ORD | the position in the one list of the document is the issue order across hyperlink, form, `location` and `window.open` writers; a take never changes the order of what it leaves |
| REQ × bound and winner | one rule, stated once in §5.1: a writer replaces only what keeps the component bounded (one `Script`, one `Form` per form element, two `Hyperlink` per destination as written, two capped lists of opens); which request wins a navigable is the owner's decision at the drain, per navigable really addressed, and a fragment navigation is not in that contest |
| REQ × `suppress_default` | the owner's rule, as on main, derived after it is known whether the `Script` request can be performed: a refused one (`javascript:`) suppresses nothing. Every hyperlink request, a new-tab one included, waits until it is known, and a suppressed one consumes no user activation |
| REQ × involvement | user involvement is a value of the event that activated (trusted → "activation", else "none"), stored in the request |
| REQ × frame | a frame document's requests are taken by the frame's owner; nothing of the parent reads a child's component |
| GEN × input handler | after any step that may replace the document, the handler resolves its `ScopedEntity`; `None` ends the turn's continuation |
| ENTRY × interface kind | `isActivationEvent` is answered once from `DispatchEvent`: the VM sets it from the event's interface, the shell from the payload |
| ENTRY × trust | every driver fills `DispatchEvent::is_trusted` and the modifiers from the event it dispatches, and a driver that creates an event object for `fire` creates it with the trust of the `DispatchEvent` it was given; the VM's UA events are no longer built with defaults in either direction |
| ENTRY × listener absence | skipping a dispatch when no listener is on the path is allowed only where no activationTarget can exist (key events); a `click` is always dispatched |
| DIS × one predicate | "disabled" is `is_effectively_disabled`, read from the current tree at the moment of the question; no reader in this program consults `FormControlState.disabled`; the cases, a label's second question after its focus change included, are the table of §4.5 |
| ORD × window opens | `window.open` opens are performed before navigations of the same turn, in issue order (main's phase order); a hyperlink's new-tab open is performed with the hyperlink step, after them, and is counted apart from them (§5.1) |
| key × ACT | Enter / Space fire `click` at the element that had focus, as the default action of an uncancelled `keydown`, inside the key entry. That `keydown` is then used: whatever the `click` and its listeners did, canceled or not, no editing, widget, implicit-submission or scroll step follows. `keyup` has no default action, and a repeated `keydown` fires again (§6.8) |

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
| WHATWG HTML §4.6.5 Following hyperlinks | 11 | navigate | E: a `Hyperlink` request in `OutboundRequests` (Q2); performed by the owner | ✓ | yes |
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
| WHATWG HTML §4.10.22.3 Form submission algorithm | 1, 5.9 | cannot navigate, before and again after `submit` | Q4: moved as is (`submit_form`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 2 | constructing entry list is true → return | `fe2` (M): read by both entries (§4.6) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 4 | sandboxed forms flag | Q4: moved as is (`ActivationHost::sandbox_flags`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 5.1–5.2, 5.7 | firing submission events: return if set; set; unset | `fe2` (M): marker component on the form, both entries (§4.6) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 5.3–5.4, 5.6, 7 | user validity and interactive validation; SubmitEvent with submitter; `formdata` | absent on this path (`submit` is a plain event) — kept (§10) | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 10–11 | method, dialog | Q4: moved as is (`build_form_submission`, `close_the_dialog`) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 13 | action is the empty string → the URL of the form document | Q4: `ActivationHost::document_url` (NEW) | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 18–25 | `formtarget`, target, noopener, choosing a navigable, history handling | not added: the destination is the form document's own navigable (`#11-form-navigation`) | ✗ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | plan to navigate 3–5 | replace the form's planned navigation; element task | not added: the form umbrella's slice; this plan performs at the points of §5.2 | ✗ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | 3 | controls are the submittable elements whose form owner is form | SW: the form is fixed before `submit`; the button is the construction's submitter only while its form owner is that form (§4.6) | ✗ | yes |
| WHATWG HTML §4.10.23 Resetting a form | reset 1–2 | fire `reset`; if not canceled reset the controls | Q4: moved as is | ✓ | yes |
| WHATWG HTML §4.10.22.2 Implicit submission | default button | Enter in a text field | a caller of Q4's functions: `activate_button` for the default button, else `submit_form` without a submitter | ✗ | yes |
| WHATWG HTML §6.4.2 Processing model | consume user activation | on opening a new tab; reaches every frame of the page | unchanged: the owner consumes when it performs (§5.1) | ✓ | yes |
| WHATWG HTML §6.5 Activation behavior of elements | "the default action of the interaction event must be to fire a click event" | Enter / Space on a focused element | the key PR (links, buttons); SW (checkbox, radio, and activation in every document) | ✓ | yes |
| WHATWG HTML §6.5 Activation behavior of elements | click() 1–5 | click in progress flag | not in this program (the binding is a later thin PR; its flag is not reused for `dispatchEvent`) | ✗ | yes |
| WHATWG HTML §7.4.2.1 Supporting concepts | user navigation involvement for an event 3–4 | `isTrusted` → "activation"; else "none" | SW: derived from `ActivationEvent`, stored in the request | ✓ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 16 | fragment navigation: applied at once, returns before step 21 | applied at the owner's drain, where it displaces no other request (§5.1); not at the step → `#11-script-fragment-navigation-synchronous-url` | ✗ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 21 | a later navigation of the same navigable replaces the ongoing one | Q2: the last `Script`; SW: the winner rule of §5.1 | ✗ | yes |
| WHATWG HTML §7.2.2.1 Opening and closing windows | window open steps | popup and named opens | Q2: same component, main's values; a new-tab open consumes the user activation at the call, and the frame of a named target is looked up at the drain (`#11-script-navigation-resolved-at-task-end`) | ✗ | yes |
| WHATWG HTML §8.1.8.3 Event firing | fire a synthetic pointer event 1–9 | key-caused and label-caused `click`: `bubbles`, `cancelable`, `composed` true | SW: built as a `click` with the Mouse payload (PointerEvent arrives with the input program) | ✗ | yes |
| UIEVENTS §3.5.6.1 keydown | default action | "If the key is the Enter or (Space) key and the current focus is on a state-changing element, the default action MUST be to dispatch a click event" | the key PR and SW: the key table is applied after an uncancelled `keydown` (§6.8) | ✓ | yes |
| UIEVENTS §3.5.6.2 keyup | default action | None | nothing is decided or fired on `keyup` | ✓ | yes |
| POINTEREVENTS3 §3.3.12.3 Event dispatch | 2 | userEvent is not a PointerEvent (key) → no target override | the key click targets the element that had focus | ✓ | yes |
| POINTEREVENTS3 §3.3.12.3 Event dispatch | 3–4 | common inclusive ancestor of down and up targets | not touched (input program); P0 keeps main's order of §11.3 | ✗ | yes |

**Breadth**: K=4 specs, M=58 rows (counted by the preflight of this file)

**Split decision**: SPLIT-DEFAULT is met and the work is split: eight PRs, each with its own plan and review. SW touches about half of the rows; it is not cut further because a cut leaves a state where a label's control is picked by its parent or an old toggle runs a second time (§4.3).

### §3.1 User-input touch audit

- `build_propagation_path`: tree, `bubbles` and `composed` are page-controlled. SW adds one read per path item (tag → kind); the walk stays capped by `MAX_ANCESTOR_DEPTH`.
- Behaviors: `href`, `target`, form attributes and checkedness are page-controlled and, with SW, reachable from a script-dispatched `click` (inert on main). The checks that guard a request (scheme allow-list; sandbox popup, top-navigation and forms flags) move with the code that reads them and run at the step for every entry; the user-activation check of an open stays where the open is performed. Neighbouring code whose exposure grows: the submission path without validation and `formdata` (§10, first row).
- `OutboundRequests`: appended by `location`, `window.open` and now by click dispatch, in a loop if a script wants. The append rule of §5.1 bounds it without a byte cap: one script navigation, one form navigation per form element under a count cap, two hyperlink navigations per destination, and two capped lists of opens.
- Nested dispatch from a behavior is the recursion a listener can already build with `dispatchEvent`. The label adds one level at most (§4.3); submission is closed against re-entry, from either entry, by the form's markers (§4.6).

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
| Button (`button`) | disabled → return; node document not fully active → return; no form owner → return; submit button → `submit_form`; Reset → the reset steps; else return | Q4: `activate_button` |
| Input | checkbox / radio: pre-activation, then `input` and `change` if still connected; submit / reset: not mutable (disabled) → return (activation step 1), no form owner → return, node document not fully active → return, then `submit_form` / the reset steps; an image button → `submit_form` without a submitter, until `#11-input-image-state` gives it its coordinate; other states nothing | E; Q4: `activate_button` |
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

**Rule (elidex's; the code comment says so): in a click that a label's activation behavior fired, no label acts.** It is one value of the dispatch, `DispatchEvent::label_forwarded` (NEW), set by the label behavior on the event it passes to `fire`. It is not visible to script and is not a property of the event object: a listener that keeps the object and dispatches it again starts an ordinary click. The value stops label behaviors only — the control's own activation (a checkbox toggle, a button's submit) runs in the forwarded click. It is separate from the interactive-content must. The forwarded click has `bubbles`, `cancelable` and `composed` true and inherits `is_trusted` from the click that activated the label — in the `DispatchEvent` and in the event object a driver creates for it (§4.4) — so a listener's `isTrusted` and the involvement of a request agree, and forwarding never raises either.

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

`ActivationHost::fire` (NEW) is the procedure itself, called again by the driver that is running. For the shell driver it is the body of `script_dispatch_event_core` under the same bracket (no second `with_bound`, no fresh `ScriptContext`; the DOM is reached through `bound_dom_mut` only). For the VM driver it is `dispatch_ua_event` (`crates/script/elidex-js/src/vm/host/event_target_dispatch.rs`), which already creates a UA event and walks the same path. Today it creates every UA event object trusted and builds the `DispatchEvent` with the untrusted defaults; SW makes trust and modifier keys one value in both: the object is created with the `is_trusted` of the event passed to `fire`, and the `DispatchEvent` carries the object's trust and modifiers.

**Focus.** The label moves focus with the existing focus update steps (`elidex_dom_api::focus::focusing_steps`), whose engine-bound part is the injected `FocusEventSink`. One sink serves every caller: `HostFocusSink` (NEW, `elidex-html-interaction`, arrives in E), written over `&mut dyn ActivationHost` — `dom` and `document` are the host's; `fire_focus_event` builds `blur` / `focusout` / `focus` / `focusin` and sends them through `fire`; `commit_change_on_blur` calls `elidex_form::take_change_on_blur` and fires `change`; `seed_focus_snapshot` calls `elidex_form::record_focus_snapshot`. These are the calls the shell's `ShellFocusSink` (`crates/shell/elidex-shell/src/content/focus.rs`) makes today; E deletes that type and makes `set_focus`, `blur_current` and `focus_fixup` construct the one sink over the shell's host, so the sink has a single implementation, and the crate is the place that can see both `elidex-form` and the host. Inside a dispatch the same sink runs over the running driver, in either engine. The VM's `HTMLElement.focus()` still fires no events (`#11-vm-host-synthetic-dom-event-dispatch`); SW does not touch it.

### §4.5 Disabled controls

**One predicate.** `is_effectively_disabled(entity, dom)` (`elidex-form-core`; planned by `docs/plans/2026-07-form-derived-state-reconciliation.md` for its Slice 1 — whichever of that slice and SW lands first creates it, the other uses it): the element has its own `disabled` attribute, or is a descendant of a disabled `fieldset` and not inside that fieldset's first `legend`. It reads attributes and the tree, at the moment it is asked. It is composed, not rewritten: the own-attribute half is the test that is private to `elidex_dom_api::focus::predicate` today (`is_actually_disabled`), moved to `elidex-form-core` (which `elidex-dom-api` already depends on) and called by both; the fieldset half is the existing `is_fieldset_disabled`. Every disabledness question of this program asks it. The readers of `FormControlState.disabled` that this program does not own — the shell's focus and text-input paths, IME, `toggle_radio`, form-control init — are not edited here; their receiver is Slice 1 / Slice 2 of that plan, and the focusable-area reader's is `#11-focusable-area-fieldset-inherited-disabled`.

| Case | Result | Where |
|---|---|---|
| user press or key on a disabled form control | `mousedown` / `mouseup` as on main; no `click` dispatched | input entry |
| user press on a child of a disabled button | `click` dispatched at the child; the button returns at step 1 | behavior |
| label whose control is disabled, before or after the label's focus change | no `click` fired at the control | label behavior |
| script-dispatched `click` at a disabled button | listeners run; the button returns at step 1 | behavior |
| script-dispatched `click` at a disabled `input` submit / reset | listeners run; the input returns at activation step 1 (not mutable) | behavior |
| script-dispatched `click` at a disabled checkbox / radio | toggles (HTML §4.10.5 activation step 1 exempts both) | behavior |

Tests beyond the table (each row above is a cell, the two `input` types of the new row included): an enabled checkbox moved into a disabled fieldset is not clicked by a press, and one moved out is; a control inside the first legend of a disabled fieldset is clicked; a `focus` listener that disables the labeled control stops the label's click.

### §4.6 Submission from a behavior

Two entries reach the form submission algorithm: `submit_form` and the VM's `requestSubmit` (`crates/script/elidex-js/src/vm/host/html_form_proto.rs`). A listener fired by one can call the other — the `submit` listener of a press calls `requestSubmit()`; a `submit` or `formdata` listener of `requestSubmit` dispatches a click at a button — so the two flags of HTML §4.10.22.3 are facts of the form, not of an entry: marker components on the form entity, `FiringSubmissionEvents` and `ConstructingEntryList`, the components `docs/plans/2026-12-form-entry-list-umbrella.md` decides for its driver. They are defined once in `elidex-form`, private to it, and written only through its functions (a test-and-set and a clear for each).

The form entry-list umbrella's slice `fe2` creates them and does the whole of M: its `during_submission_events` and `construct_entry_list` put the reads and writes at the spec's steps, for both entries: step 2 (return if the form is constructing its entry list); step 5.1–5.2 (return if it is firing submission events, else mark); the `submit` event; step 5.7 (unmark); and the constructing mark around the construction that fires `formdata` (the VM's; the shell's fires no event, so no script could see its mark). A mark is lowered on every exit, an error or an unwind included; a form left marked could never be submitted again. Nothing else of either entry changes: validation, the construction and `submit()` (which does nothing on main) are as they were, and the calls move into the umbrella's driver when it lands. Reset is independent: a `reset` inside a `submit` listener runs; a submit button of the same form pressed from a `reset` listener meets the outer mark; another form is never stopped. The reset lock belongs to the `reset()` method.

Steps 1 and 5.9 (cannot navigate: the form is not in the document that is shown, or not connected; asked again after `submit`, because a listener may have removed the form) are in `submit_form` from Q4. **SW** fixes the form: the form found from the submitter before `submit` is the one submitted, and after the event the button is the construction's submitter only if its form owner is still that form (HTML §4.10.22.4 step 3 takes the controls whose form owner is the form; a listener may have moved the button into another form, and a click there is judged by that form's marks). The common enumeration of the form umbrella's `fe1` slice (`form_owned_controls`) replaces this check when it lands.

## §5. Outbound requests (Q2)

### §5.1 The type, its bound, and the winner

`OutboundRequests` (NEW) is a component on the Document entity, defined in `elidex-script-session` (seen by the VM, the shell and the behavior crate; `Send + Sync`; holds no VM handle). It is one private list, and the position in the list is the issue order within the document. An entry holds no sequence number, which could only repeat the position, and no generation: each document has its own world, and the component goes with it. Each entry is one of four values, and a kind comes with its writers: Q2 defines `Script` and `Open`, E adds `Hyperlink`, Q4 adds `Form`.

| `request` | Content | Decided |
|---|---|---|
| `Script(NavigationRequest)` | the existing type, as `location` and `window.open(_self / _top)` build it today; the URL is absolute | at the call: the URL (`resolve_url_or_syntax_error`, `crates/script/elidex-js/src/vm/host/location.rs`). At the drain, as on main: the scheme refusal |
| `Open(WindowOpenIntent)` | the existing type (popup, named frame); the URL is absolute | at the call (`native_window_open`): the URL. Also there, for a new tab: the check and consumption of user activation (`resolve_window_open`). At the drain, as on main: the lookup of a frame by name |
| `Hyperlink(..)` (NEW) | source navigable; destination as written: `Current` / `Parent` / `Top` / `Frame(NavigableId)` / `NewTab`; parsed URL; policy: user involvement (with its reader, §6.8), the sandbox results (popup, top navigation, auxiliary navigation), referrer policy, noopener | at the step, by the behavior |
| `Form(FormNavigation)` (Q4) | a `NavigationRequest` (the absolute URL, the document's URL at the step, and push or replace by *completely loaded*); for POST the serialized bytes and content type. The identity of the form and the user involvement come with their readers (§6.8). No destination: a form navigates the navigable of its own document — `target` and `formtarget` are not read (`#11-form-navigation`; the same decision as the form umbrella's submission table for steps 18–25) | at the step, by `submit_form` |

**Q2 moves the home and nothing else.** A script's request keeps the value and the moments it has on main. Its URL is absolute when the call returns. What the owner does at the drain is what it does there today: it refuses a scheme it does not navigate to, and looks a named frame up (a frame removed in between is a miss). A new-tab `window.open` consumes the user activation at the call, so a `location.assign` that follows it during load is a replace. Choosing the navigable of a named target at the call is `#11-script-navigation-resolved-at-task-end`, after SW. Only the requests that activation writes are resolved at the step, because their inputs (the element, its attributes, the event) are facts of the step. One part of them is deliberately left to the owner: the user-activation check and consumption of a new-tab open, and its propagation to every frame of the page. Reasons: consumption is the owner's operation on main (it tells the other frames), a behavior has no way to reach them, and a hyperlink request that `suppress_default` drops must consume nothing.

**Bound and winner — the one rule.** A writer replaces only what keeps the component bounded; which request wins a navigable is decided by the owner, at the drain.

- (i) **On append.** `Script`: one — a new one removes the old and goes to the end of the list. `Form`, from SW (before it, who submits takes the request at once, and the append has no rule): one per form element, the form's *planned navigation* (HTML §4.10.22.3) — a new submission replaces the earlier request of the same form with its body and takes the new place in the order; a request of another form is never looked at. At most 1024 forms have a request at once; the request of a further form is dropped, and a test can see that it was. `Hyperlink` to a navigable: per destination as written, the component keeps the newest and, of the earlier ones, the newest whose URL differs from it in more than the fragment — the request a fragment navigation must not displace. A replacement never looks at another kind or another destination.
- (ii) **Opens.** `Open` keeps main's cap (`MAX_PENDING_WINDOW_OPENS`, 1024; over it the new one is dropped). A `Hyperlink` with `NewTab` is counted apart, under the same number, so clicks at `_blank` links cannot use up the room of a later `window.open` that main performs.
- (iii) **At the drain**, before it replaces any document, the owner puts the navigations into groups by the navigable they really address (`Current`, `Parent` and `Top` are one group where they are one navigable) and decides each group in this order. First, a request it cannot perform is no candidate: for `Script` that is main's scheme refusal (`javascript:` among the refused). Second, a request that is a fragment navigation of the group's document (navigate step 16, which a POST never is, the owner's `classify_navigation` as on main) is out of the contest: it is applied, in issue order, before the winner, and displaces nothing — a form whose action is a fragment of its document does not take the place of a script's navigation. Third, the winner among the rest: the last `Form`; else the `Script`; else the last `Hyperlink`. `suppress_default` stays main's signal, read after the first step: it holds when a script navigation was performed (a fragment one too) or a traversal is pending, and then every `Hyperlink` of the turn is dropped, fragment and new-tab ones included.

So the component holds at most one script navigation, one form navigation per form with a body at most each, two hyperlink navigations per destination and two capped lists of opens; no byte cap is needed (a form's request is one copy of values that its controls held), and no request is lost to a replacement that an earlier request of the same turn caused. One loss is named: of three or more hyperlink requests to one destination in one task, a fragment navigation older than the two kept is not applied (§10). The numbers are elidex's (the comments say so). (i) and (ii) live in the component's one append function, (iii) in the owner's drain; no writer or reader has a rule of its own. A change that splits the list in two adds a number for the order.

**`window.open` moves to the same component.** One issue, one way → fold (after SW a `target=_blank` link and `window.open` are one kind of effect; two homes would be two places for one kind). ECS-native → fold (a fact of the issuing document, `Send + Sync`, no VM handle). Concurrency by ownership → fold (one reader, one phase). Behavior → unchanged. All lines agree. The comment on `pending_window_open` in `crates/script/elidex-js/src/vm/host/navigation.rs` that keeps it VM-side goes with the field in Q2. `pending_history` stays: it is not a request to the owner of a navigable but the list of history changes that the VM has already applied to its own view.

### §5.2 When each kind is performed

| Kind | The spec's point | Main | After Q2 | After SW |
|---|---|---|---|---|
| hyperlink | §4.6.5 step 11 calls navigate inside the behavior; the document changes in a later task | end of `handle_click`, after the drain, unless `suppress_default` | unchanged; from E the same call site reads the request it just wrote | the owner's drain at the end of the task, after `suppress_default` is known — a `NewTab` one too; a dropped one consumes no user activation |
| form navigation | plan to navigate: an element task on the DOM manipulation task source, replacing the form's earlier one | synchronously inside `execute_submission` | unchanged; from Q4 `submit_form` writes and `perform_form_request` performs at once | the owner's drain at the end of the task (§8 D4); the task stays the form umbrella's |
| `location` / `window.open(_self)` | §7.4.2.2 synchronous part; a later navigation to the same navigable wins | Phase 1c of `DrainCoordinator` | same phase, from the component | same |
| `window.open` popup / named | §7.2.2.1 window open steps; the navigable is chosen and activation consumed at the call | a new tab consumes the activation at the call; a named frame is looked up in Phase 1a (`route_window_opens`) | same phase, from the component | same |

After SW the click turn ships its frame exactly once in every case — a plain click, a suppressed one, a followed link: the drain ships if it applied something, otherwise the handler does (the rule `handle_key` has today). The early `return` under `suppress_default` and the shipping that `perform_link_default_navigation` owns are both replaced by that one check.

What the rule of §5.1 gives, per sequence inside one task:

| Sequence | Spec | elidex after SW | Remaining difference → receiver |
|---|---|---|---|
| a script clicks self-target link A, then B | B (navigate step 21: the later navigation replaces the ongoing one) | B (the last hyperlink of the navigable) | none |
| a script clicks link A, then a link to `#b` of the document | A, after the fragment step (navigate step 16 returns before step 21 and replaces nothing) | the fragment step, then A | the fragment step waits for the drain → `#11-script-fragment-navigation-synchronous-url` |
| a script submits form A to `/next`, then form B whose action is a fragment of the document, by clicking their buttons | `/next`, after the fragment step (each form has its own planned navigation) | the fragment step, then `/next` | the fragment step waits for the drain → same slot |
| a script submits form A to `/next`, then form A again with its action changed to a fragment of the document | the fragment step only (the second planned navigation replaces the first) | the same: A's first request is replaced on append | same slot |
| a script submits form A to `/next`, then form B to `/next`, then form B again with its action changed to a fragment of the document | `/next` after the fragment step: A's planned navigation was never replaced | the fragment step, then `/next` from A's request | same slot |
| a script calls `location.assign('/y')`, then clicks a submit button whose action is a fragment of the document | `/y`, after the fragment step | the fragment step, then `/y` — what main gives a press whose `submit` listener sets `/y` | same slot |
| a submit button is clicked, then a link | the form (its navigation is a later task, hence the later navigate) | the form | the form's navigation is not a task of its own → the form umbrella (`fe4b`) |
| a link is clicked, then a submit button | the form | the form | same |
| a click listener sets `location`; the link's activation follows | the link (later) | `location` (`suppress_default`) | `#11-script-navigation-suppresses-hyperlink` |
| a click listener sets `location.href = 'javascript:void(0)'`; the link's activation follows | the link (later) | the link: the owner refuses the scheme, no script navigation was performed, nothing is suppressed — as on main | none |
| a script sets `location`, then dispatches a click at a link | the link (later) | `location` (`suppress_default`) | same slot |
| a script dispatches a click at a link, then sets `location` | `location` | `location` | none |
| a timer's script dispatches a click at a link | navigate at the step; the document changes later | performed at the owner's drain after that task | none observable |
| a script dispatches a click at a fragment link | URL and scroll position change inside the behavior (navigate step 16) | at the drain: later script of the same task still reads the old URL | `#11-script-fragment-navigation-synchronous-url` (the hyperlink writer joins the `location` one there) |

### §5.3 Writers and readers, and where they go

| Today | Kind | After Q2 |
|---|---|---|
| `NavigationState::enqueue_navigation` (`crates/script/elidex-js/src/vm/host/navigation.rs`), called from `crates/script/elidex-js/src/vm/host/location.rs` (href / assign / replace, and reload) and `crates/script/elidex-js/src/vm/host/window_dialogs.rs` (self / top) | writer | appends the same `NavigationRequest` to the bound document's component; the field `pending_navigation` goes |
| `enqueue_window_open` (same file; popup and named) | writer | appends the same `WindowOpenIntent`; `pending_window_open` goes |
| `perform_link_default_navigation` (`crates/shell/elidex-shell/src/content/link_nav.rs`) | writer + performer | unchanged; E: writes a request, then the same function asks the owner to perform it (SW deletes the function) |
| `execute_submission` (`crates/shell/elidex-shell/src/content/form_input.rs`) | writer + performer | unchanged; Q4: `submit_form` writes, the shell's `perform_form_request` performs at once |
| app mode `handle_click` link block (`crates/shell/elidex-shell/src/app/events.rs`) | writer + performer | unchanged; E: same shape (SW deletes it) |
| `ScriptEngine::take_pending_navigation`, `take_pending_window_opens` (`crates/script/elidex-script-session/src/engine.rs`) | reader interface | removed; readers call `take_script_request` and `take_window_opens` of the component |
| `ScriptEngine::has_pending_session_history_work` (same file), read by app mode's `staged_work_pending` | question of the drain loop | narrowed to the history and renamed `has_pending_history`; `PipelineResult::has_staged_navigation_work` (NEW) asks it or `has_outbound_requests`, which together are what the first phase of `drain_same_turn` takes |
| content: `handle_navigation` and `route_window_opens` in `crates/shell/elidex-shell/src/content/drain_host.rs`; `hand_on_requests` in `crates/shell/elidex-shell/src/content/queued_for_others.rs` | reader (top document) | read the component, same phases |
| app mode: `crates/shell/elidex-shell/src/app/drain_host/host.rs` | reader | read the component, same phases |
| frame in the page's thread; frame in its own thread | no reader on main (`git grep -n -w take_pending_navigation -- crates/shell` and the same for `take_pending_window_opens` hit only the top-document and app-mode readers above) | §5.4 |

References to move, tests included: 94 hits in 24 files (verified 2026-12-29 via `git grep -c -w 'take_pending_navigation\|take_pending_window_opens\|pending_navigation\|pending_window_open' -- crates`).

Why Q2's result equals main: the values are the existing ones; writers keep their call order, which is the order of the list; the reader applies the same phases to the same set (opens in order, then the script navigation) and does at the drain what main does there; the cap is the same. Without a bound document a native writes no request, and its return value is the same. A hyperlink (E) or form (Q4) request is written and performed at once, so before SW no part of §5.1 (iii) ever has two to choose from.

### §5.4 Frames

On main nothing reads a frame document's navigation or window-open requests, and a frame document runs no default action. From Q2 a frame document has the same component, bounded as §5.1 says. SW adds the first further writer in a frame, and with it the take: the frame's owner takes the component once per frame turn (`run_frame_turn` in `crates/shell/elidex-shell/src/content/iframe/turn.rs`; the thread loop `iframe_thread_main` in `crates/shell/elidex-shell/src/content/iframe/thread.rs`). Until a frame owner can perform them, the taken requests are not performed — the observable result of main — and the list does not grow. The receiver is the program in which a frame document navigates its own frame (`#11-oop-iframe-navigate-completeness`, separate plan): it makes this owner the performer. The owner's take returns how many requests it did not perform, tests read that count, and a comment at the take says that the requests stop there and names the receiver. The top document's actions are not copied into a frame. After SW a frame document runs every in-document behavior (checkbox, radio, label, `submit` / `reset` events, reset; §8 D16); its outbound requests reach its owner and stop there. So SW closes the in-document half of `#11-frame-click-and-key-default-actions-missing`; the half that leaves the frame stays open with that receiver.

## §6. The PRs

Stop line = added production lines; passing it means the PR is cut again before review.

### §6.1 Q1 — generation and the replacement tool

- **Type**: `ScopedEntity` (NEW, `elidex-script-session`, beside `DocumentGeneration` in `crates/script/elidex-script-session/src/types.rs`) = an entity and the generation of the document it was read from. `PipelineResult::scoped` (NEW) makes one; `PipelineResult::resolve` (NEW) returns `Option<Entity>`, `None` when the pipeline's generation differs. Input handlers keep hits and focus targets as `ScopedEntity` across any call that may replace the document.
- **Return value**: every step that may replace the document makes the next use go through `resolve`; a `None` ends the continuation (the turn still ships its frame).
- **Replaces**: the bare `hit_entity` uses after `activate_button` and after the drain in `click_defaults` (`crates/shell/elidex-shell/src/content/event_handlers.rs`), for a mouse and for a key; the link block after the drain in app mode, whose long comment about the unreachable case goes with it. `handle_key` reads no entity after an implicit submission: it has a test and no code.
- **Test tool**: a fixture in the shell test support that serves a second document for a submission or script navigation inside an input turn and records every dispatch after the replacement.
- **Tests**: submit button inside a label, and inside a link, whose submission replaces the document: no event and no navigation is produced for the new document by the old press; the same for Enter in a text field; a script navigation in a click listener; app mode link after a drain that replaced.
- **Red proof**: the label and link cells fail on main (a dispatch reaches the new document).
- **Slot**: closes the click and key facets of `#11-stale-entity-across-document-swap` in both shells. Delayed answers from other threads and processes stay with the slot.
- **Stop line**: 150.

### §6.2 Q2 — one outbound-request component

- **Touches**: the files of §5.3; `crates/shell/elidex-navigation/src/traversal_queue/host.rs` (the `DrainHost` comments name the old interface). `UserInvolvement` stays in `elidex-navigation`: it moves to where the component can name it with its first reader (§6.8) — no second enum.
- **Carries**: the existing `NavigationRequest` and `WindowOpenIntent` values unchanged, their URLs absolute as the calls leave them; the scheme refusal and the lookup of a named frame stay at the drain, and a new-tab open consumes the user activation at the call (§5.1).
- **One writer function** in `crates/script/elidex-js/src/vm/host/navigation.rs` appends through the bound host; without one it writes nothing. The VM keeps no second list, and nothing reads the component for tests only.
- **Removes**: `pending_navigation`, `pending_window_open`, both `take_pending_*` trait methods and their two engine implementations.
- **Tests**: the VM tests that read the fields read the component; order cells: `window.open` then `location`, `location` then `window.open`, two `location` writes (last wins), popup cap; requests are appended to the old document, the document is really replaced, and only the requests of the new one can be taken; timing cells: a real click during load whose listener calls `window.open` and then `location.assign` navigates as a replace; a named `window.open` whose frame is removed before the drain opens a tab (the miss branch), as on main.
- **Red proof**: a structural cell — no `take_pending_navigation` symbol in `crates`; a mutant that performs navigations before opens fails the order cells; a mutant that leaves the user activation for the drain fails the replace cell.
- **Hands on**: `Hyperlink` to E (§6.6), `Form` to Q4 (§6.4), the frame take and the user involvement to SW (§6.8), the generation of a request to the first reader that carries one out of its document's world (§2, REQ × GEN).
- **Stop line**: 250.

### §6.3 Q3 — the dispatch side

Cut after the object-listener fix, which lands first in the same VM files. The public `EventTarget` change edits the same files with no data dependency: whichever is ready second merges the other.

- **One procedure**: `dispatch_node_event` (NEW) with path construction, `final_targets`, path publication, `run_phases`, steps 7–11 and the return. `script_dispatch_event_core` and `dispatch_script_event` become its two callers through a driver trait `NodeDispatchDriver` (NEW); `finish_node_dispatch` is reached from one place.
- **Flag and root**: `dispatched_events` (a `HashSet<ObjectId>` on `VmInner`) is both the dispatch flag and a GC root. It is replaced by (i) a `dispatching` field in the event object's state, set at step 1 and cleared at step 10, and (ii) a root held for the whole call on the VM's existing temporary-root stack (`push_temp_root`, `crates/script/elidex-js/src/vm/temp_root.rs`), whose guard restores the stack on drop, unwinding included. No new root type is added. Insert/remove bracket sites to convert: 11 (verified 2026-12-29 via `git grep -n -w dispatched_events -- crates/script/elidex-js/src ':!*tests*'`: `vm/host/event_target.rs` 706/716, `vm/host/event_target_dispatch.rs` 400/402, `vm/host/event_target_dispatch_vm.rs` 267/269, `vm/host/events_extras.rs` 184/190, `vm/host/indexeddb/dispatch.rs` 244/246, `vm/host/pending_tasks.rs` 602/605, `vm/host/service_worker/event.rs` 149/154, `vm/host/worker.rs` 260/264, `vm/host/worker_scope.rs` 361/364, `vm/host/dom_selection_proto.rs` 678/687, and the lazy pair in `engine.rs` 395/308). Flag readers: 3 sites (`vm/host/event_target.rs` 686; `vm/host/service_worker/event.rs` 202 and 245). GC readers: `vm/gc/roots.rs`, `vm/gc/collect.rs`, `vm/gc/prune.rs`. Targets that are not nodes (IndexedDB, workers, service worker, messages, selection) root the same way and keep their timing.
- **Return value**: DOM step 13 returns true when the event was not canceled. The shell entry returns "prevented", `finish_node_dispatch` returns "not prevented", and the VM's UA helpers (`dispatch_ua_event`, `dispatch_simple_event`, `dispatch_submit_event`) return "canceled". `dispatch_node_event` returns one named outcome type, `DispatchOutcome` (NEW: `Canceled` / `NotCanceled`), and each existing entry converts once at its boundary.
- **Once listeners**: `ListenerDriver::remove_once` returns whether the registration was still present; a missing one is skipped without a second lookup.
- **Tests**: re-dispatch of an event from its own listener throws; sequential re-dispatch succeeds; the event survives a GC forced inside a listener for each of the 11 sites' kinds; a listener that throws leaves no flag; after an empty path, an `Err` return and an unwind the flag is clear and the temporary-root stack has its earlier depth; `waitUntil` outside a dispatch still throws; a `once` registration already removed by an earlier listener is skipped.
- **Red proof**: on Q3's head no script runs between step 10 and the return, so the two mutants that matter — the root released at step 10, the flag kept until the root is released — are killed in SW (§6.8), and Q3 names that cell.
- **Stop line**: 450.

### §6.4 Q4 — submission and reset as functions of the crate

```rust
// elidex-html-interaction (NEW crate, created here)
pub fn activate_button(host: &mut dyn ActivationHost, button: Entity);
pub fn submit_form(host: &mut dyn ActivationHost, form: Entity, submitter: Option<Entity>);
```

- **`activate_button`** is the activation behavior of a submit, image or reset button: disabled or without a form owner → nothing; submit button → `submit_form` with itself as the submitter; image button → the same without a submitter (`#11-input-image-state`); reset button → the reset steps. SW calls it for the kinds Button and Input.
- **`submit_form`** takes the form and the submitter as two arguments, as "submit form from submitter" does: implicit submission from a text control submits the form from itself (HTML §4.10.22.2 step 3), which one argument cannot say.
- **Moves** the synchronous part of the shell's submission and reset (`crates/shell/elidex-shell/src/content/form_input.rs`) to the crate. The order there: "cannot navigate", the forms flag, `submit` through `ActivationHost::fire`, "cannot navigate" again, the entry list, `build_form_submission`; then, for the method `dialog`, the dialog and `close`; for the others the URL, the scheme question (`ActivationHost::allows_navigation`, asked once, before anything is encoded), the query or the body, the history handling, and the request written to `OutboundRequests`. A reset fires `reset` and then resets the controls.
- **The shell** implements `ActivationHost` for its page (`fire` is `PipelineResult::dispatch_during_turn` with its answer negated). Its two callers, the press and implicit submission, call the crate and then `perform_form_request` (NEW), which takes the request and navigates at once.
- **Shape for the form umbrella**: the arguments are the ones the submission driver of `docs/plans/2026-12-form-entry-list-umbrella.md` takes that do not change during the algorithm. When that driver lands, the body of `submit_form` becomes a call to it and nothing else here changes; the umbrella's separate "shell entry" slice has nothing left to do (§9). The user involvement is an argument once a step reads it (§6.8).
- **Adds** the kind `Form` to `OutboundRequest`, with its writer. The caller performs the request at once, so one is never left for the drain before SW. Its history handling is the one of a script's request (`script_history_handling`).
- **The document's URL**: `ActivationHost::document_url` (NEW) reads the one home that `docs/plans/2026-12-document-base-url-umbrella.md` §2.1 names — the VM's `NavigationState::current_url`, which the shell reads through `runtime.current_url()`; the shell's `pipeline.url` is a copy and is not what the function gets. No second home is made, and if that umbrella moves the home the reader's body follows it. An empty `action` is this URL (HTML §4.10.22.3 step 13) and not the document base URL: in `/a/p` with `<base href="/b/">`, `action=""` submits to `/a/p`, and after a `pushState()` of a `submit` listener to the pushed URL. The base against which a non-empty `action` or a relative `href` is parsed is a separate, explicit input of the functions that parse them (§6.6).
- **Does not touch** the VM's `requestSubmit` and `reset()`.
- **Tests**: the existing submit / reset shell tests stay green; unit tests of both functions with a stub host (GET, POST, dialog, canceled `submit`, sandboxed forms, canceled `reset`, reset records delivered, a refused scheme, empty `action` under a `base` element); empty `action` after `pushState` in the shell.
- **Red proof**: structural — `crates/shell` fires no `submit`, `reset` or `close` event itself.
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
- **Removes**: the four event loops; `click_event_types` and `mouse_event_init_from_click` become private to the entry. The post-click default-action function that the key PR extracted from `handle_click` (§7) is taken over as it is: the press path and the key path call the one function until SW deletes it.
- **Tests**: one "press" helper replaces direct `handle_click` use in tests; a cell per column of the table above pins each kept difference.
- **Red proof**: structural — one construction site of a `mousedown` event in `crates/shell`.
- **Stop line**: 300.

### §6.6 E — transitions, builders and the focus sink

Moves into `elidex-html-interaction`, each with the shell as its caller:

- the checkbox and radio transitions of §4.2 — the unconditional writes only, returning `Saved`. The shell callers keep the conditions that stop them today (disabled, already checked) and their notifications, so nothing observable changes: `toggle_checkbox_if_needed`'s sites, the radio branch around `toggle_radio`, and the radio arrow keys (`toggle_radio_with_events`), which share the one transition and stay in the shell after SW with their own condition and their `input` / `change` notification;
- the hyperlink request builder (target, scheme filter, `_blank` / `_top` / `_parent` / named-frame resolution and their sandbox reads, from `perform_link_default_navigation`); the activation check of a new-tab open stays in the performer. The base for a relative `href` is an explicit input of the builder, apart from `document_url`: E passes what main's link code passes when E is cut. Putting that parse, and the one of a non-empty `action`, on the document base URL is PR d of the document base URL umbrella; whichever of the two lands second edits one call;
- the kind `Hyperlink` of `OutboundRequest` and its append rule (§5.1), with both of its writers in the one PR: `perform_link_default_navigation` and the link block of app mode (`crates/shell/elidex-shell/src/app/events.rs`). SW deletes both callers;
- `HostFocusSink` (§4.4), replacing `ShellFocusSink`; the shell's focus entries construct it over the shell's host. (The key table is not E's: the key PR writes it, §7, and it is in this crate by the time E lands.)

`find_link_ancestor_with_target` and `find_label_ancestor` stay until SW deletes them.

- **Tests**: unit tests of each function (the canceled table of §4.2 cell by cell, with a stub for the type change); existing shell and focus tests unchanged.
- **Stop line**: 400. E exists so that SW stays under its own stop line; if SW's per-PR plan counts less than 600 without E, E is folded back and not opened.

### §6.7 M — the submission markers in both entries

Done by slice `fe2` of `docs/plans/2026-12-form-entry-list-umbrella.md`, which takes its firing mark from `fe4a` for this; nothing of M is left. The markers are private to `elidex-form` and have one writer each: `during_submission_events`, which reads both and is called by the press entry and by the VM's `requestSubmit`, and `construct_entry_list`, which the VM calls. The cells that were listed here are in `tests_form_event_flags.rs`, in `content/form_entries_tests.rs` and in the unit tests of `form_flags.rs`.

### §6.8 SW — the switch (one PR)

- **Adds**: `DispatchEvent::is_activation_event` (NEW, §4.1), with cells for `new MouseEvent("click")`, `new PointerEvent("click")` and `new WheelEvent("click")` (true: PointerEvent and WheelEvent inherit from MouseEvent), `new Event("click")` (false) and a shell-built click (true); `DispatchEvent::label_forwarded` (NEW, §4.3); `activation_target` in `build_propagation_path`; steps 6.12, 12 and 13 in `dispatch_node_event`; `ActivationBehaviors` and `HtmlActivation`; the declaration and three handlers (§1.2); the VM driver's `ActivationHost`, with trust and modifiers one value in the `DispatchEvent` and the event object (§4.4); the label behavior; `is_effectively_disabled` if not yet on main, and `no click at a disabled control` in the input entry; the fully-active steps; the fixed form (§4.6); the append rules for `Hyperlink` and `Form`, the winner rule and the deferred hyperlink step in the owner's drain (§5.1, §5.2); the checkbox and radio rows of the key table.
- **Receives from Q2**: the performing of `Form` in the owner's drain — from then on several `Form` requests can wait, so `Form` gets the identity of its form here; the frame take of §5.4, with a test that reads the number of requests not performed for both kinds of frame; `ActivationEvent::is_trusted`, always, because the click that a label passes on has the trust of the event that the label got.
- **User involvement, whole or not at all.** Either SW adds all of it — an explicit argument of the submission, which implicit submission gives too (it has no click), a value kept in the request, and a step that reads it — or its derivation, its place in the request and its reading go together to one receiver, and the same commit corrects REQ × involvement (§2), the row of HTML §7.4.2.1 (§3) and D6 (§8). It is never worked out from a request afterwards.
- **Key activation.** `click` is the default action of an uncancelled `keydown` (UI Events §3.5.6.1); `keyup` has none (§3.5.6.2). The decision is one pure function of the element that had focus and the key — the key table, written once, in full, by the key PR (§7):

| Focused | Enter | Space |
|---|---|---|
| `a` / `area` with `href` | yes | no |
| `button`, `input` submit / reset / button | yes | yes |
| `input` checkbox / radio | yes | yes |

UI Events names the elements only as "state-changing element" and does not define the term (no definition in the spec's index), so this table is elidex's and the code comment says so. Its two principles: the spec's sentence does not tell Enter from Space, so no row tells them apart where the element changes state or submits; a link changes no state of its own, and Space on it keeps the page scroll it has on main. A repeated `keydown` fires `click` like the first (the spec has no repeat condition; a held Space toggles main's checkbox on every repeat, and that stays). Modifier keys are copied to the `click` and are not a condition, as on main. No `click` at a disabled control. Enter and Space in a text field or a `textarea` have no row and stay with editing.

A `keydown` that fires a `click` is used (`KeyDispatch::used` (NEW), from the key PR). The `click` is fired and finished inside `dispatch_key_event`, for the top document and for both kinds of frame, and after it the caller runs no editing, widget, implicit-submission or scroll step — also when the `click` was canceled, and whatever its listeners did (a `click` listener that turns the submit button into a text field gets no implicit submission from Enter and no character from Space). The `click` goes to the element that had focus before the `keydown` dispatch, even if a listener moved focus or removed that element. `dispatch_key_event` keeps skipping a key event nobody listens to, but the decision runs whether or not it was skipped.

What is on main before SW, and what SW changes: from the key PR the link and button rows fire a `click` in every document, and in the top document the post-click default actions follow through the function taken from `handle_click`; the checkbox and radio rows are not applied yet, and main's branches stand (Space toggles a checkbox whatever the click does; Space checks a radio and fires no `click`; Enter does nothing, so no action of main is displaced). SW applies those two rows, deletes the branches and the post-click function, and activation follows from the dispatch in every document. What is left of `#11-keyboard-activation-missing` closes here.
- **Removes**, in the same PR: the checkbox, radio, select, submit / reset and label blocks and the link call of `handle_click`, with `pressed_control` and the post-click function (§7); `handle_label_click`, `toggle_checkbox_if_needed`, the click-path and Space-path callers of `dispatch_state_change_events` (the function and its other callers, the radio arrow among them, stay); `perform_link_default_navigation`; the app-mode link block, `find_link_ancestor` and `find_link_ancestor_with_target`; the checkbox and radio Space branches of `handle_key_widget`; the early `return` under `suppress_default`. Old call sites to delete in production shell code, counted at the base: 14 (verified 2026-12-29 via `git grep -n -P '\b(handle_form_submit|handle_form_reset|handle_label_click|toggle_checkbox_if_needed|perform_link_default_navigation|find_link_ancestor_with_target|find_link_ancestor)\(' -- crates/shell ':!*tests*'`, definitions excluded; the text-field Enter call of the submit function for a form without a submit button stays, §10). From Q4 the submit / reset sites are the calls of `activate_button` in `click_defaults` and `submit_implicitly`.
- **Select**: the dropdown toggle leaves the post-click block and becomes part of the `mousedown` default step of the press entry, for the primary button only (§8 D9). Nothing else of `<select>` changes.
- **Acceptance**: the 11 rows of §0 stay green, now through the dispatch, and the keyboard rows are green in both kinds of frame; the other green rows of §0 still green, the Enter-on-checkbox row with its new value; a script-dispatched `MouseEvent` click runs each behavior and `new Event("click")` runs none; every behavior with zero listeners; both kinds of frame run the in-document behaviors (nothing that leaves the frame, §5.4); app mode follows a link through the same path; the cells of §4.2 (canceled table), §4.3, §4.5 and §4.6; the sequences of §5.2; a loop that submits one form leaves one request with one body, and one that submits 1025 forms leaves 1024; one that clicks links to one destination leaves two requests at most, and after a loop of `_blank` link clicks has filled its count a `window.open` is still performed; one frame shipped per click turn, plain and suppressed; re-dispatch of the click from an `input` listener.
- **Cells named one by one**: a `bubbles: false` click inside a button does not activate the ancestor button; `preventDefault()` on a non-cancelable click does not stop the activation; `composed` true and false across a shadow boundary; clearTargets leaves `ActivationEvent::target` empty; a checkbox disconnected by a listener toggles but fires neither `input` nor `change`; a nested untrusted click at another submit button inside a real press submits with involvement "none"; a script-dispatched click at the label of a submit button shows the forwarded click's listener `isTrusted` false and submits with involvement "none", and a real press shows true and "activation"; a `submit` listener that clicks the same button submits once; a `submit` or `formdata` listener of `requestSubmit` that clicks a submit button of the form starts no submission; the same click in a `formdata` listener of `new FormData(form)` starts none, and in a `reset` listener it submits; a `submit` listener that moves the named submit button into another form leaves its entry out; a listener that removes the form stops the submission; a button with `form=` in a document that is not active writes nothing; a `_blank` link whose listener calls `pushState` opens nothing and consumes no user activation; a link to a frame, clicked after two links to the current navigable, loses nothing to them. **Key cells**: Enter and Space with no listener anywhere, in the top document and in both kinds of frame; a key-caused and a label-caused `click` have `bubbles`, `cancelable` and `composed` true; a `keydown` canceled → no `click`, a `keyup` canceled → the `click` already happened; a held key; a `keydown` listener moves focus away → the `click` goes to the element that had focus; it removes that element → the `click` is dispatched at the removed element, and a removed checkbox toggles without `input` or `change`; a `click` listener changes the button's `type` to `text` → no implicit submission after Enter, no character after Space, canceled or not; Enter in a text field beside a submit button fires one `click` at the default button, and its activation submits once.
- **Root and flag** (the cell Q3 points at): a UA `click` with no outside reference survives a GC forced after the inner dispatch of step 12 has finished, and the same object can be dispatched again from there; canceling only that inner dispatch still makes the outer step 13 return false.
- **Red proof**: red before SW — a script-dispatched `MouseEvent` click at a link, a button and a checkbox does nothing; a canceled checkbox click shows its listener the old value; a label does not check its radio; a frame document's checkbox does not toggle. Mutants: skip step 6.12; run step 12 before step 10; release the root at step 10; keep the flag until the root is released; drop `label_forwarded`; restore by inverse toggle; restore by the type at pre-activation; read `FormControlState.disabled`; perform a hyperlink open before `suppress_default` is known; let an unperformable `Script` request suppress the link; let a fragment request win its group; replace a hyperlink request of another destination on append; count link opens in the `window.open` cap; create the forwarded click's object trusted.
- **Stop line**: 900 added production lines (expected about 870 added, 430 removed, with E and M). The switch is not cut: every item of "Adds" is read by a behavior that moves in this PR, and a behavior left behind is the double toggle of §4.3.

## §7. Edges and parallel work

- Two small PRs of their own are on main before Q1 is cut, and this program adds no work to either. **The form-owner PR**: `resolve_form_owner` in `elidex-form` becomes public, searches the control's own tree, reads the `form` attribute of connected controls only, and the shell's `handle_form_submit` / `handle_form_reset` call it; and a press inside a submit or reset button, at any depth, submits or resets through that button (`pressed_control` in `content/form_input.rs`, which SW deletes). **The key PR**: an uncancelled `keydown` of Enter on a link, and of Enter or Space on a `button` or an `input` submit / reset / button, fires a `click`; it writes the key table's pure function and `KeyDispatch::used` (§6.8), and moves the post-click default actions of `handle_click`, as they are, into one function that P0 takes over and SW deletes. It changes no checkbox or radio key.
- Edges: {Q1, Q2, Q3, Q4, P0, E, `fe2`} → SW. The form-owner PR → Q4. The key PR → Q1 and P0 (the same functions). Q2 → Q4 (Q4 writes the request type). Q4 → E (the crate). `fe2` and Q4 have no fixed order: the one that lands second carries the call of `during_submission_events` in the press entry. P0 → E (E's callers sit in the press entry's callers). The pending caret change → Q1 and P0. The frame display-list turn PR (`docs/plans/2026-12-frame-display-lists.md` PR 3) → P0.
- Landing order in the shared files `vm/host/event_target*.rs`: the object-listener fix → Q3. The public `EventTarget` change has no fixed order with Q3; the later one merges the earlier.
- Can run side by side: Q3 (VM and `elidex-script-session`) with any of Q1, Q2-shell-part, P0; Q1 with Q2; `fe2` (`elidex-form`, the VM's form prototype, the press entry's `submit`) with Q1, P0 or E. Not side by side: Q1 / P0 / E / SW with each other (all edit `handle_click` and `handle_key`); Q2 and Q4 (both edit `form_input.rs`).
- The slot-path and closed-tree work is recommended before or with SW, and is not an edge: without it SW is correct for every page that has no assigned slot on the click path.

| Neighbour | Shared files | Order |
|---|---|---|
| frame display-list PR 3 | `content/event_handlers.rs` (routed input, `re_render`), `content/iframe/turn.rs`, `content/iframe/thread.rs` | it lands first; P0 and SW's frame take are written on it |
| key scrolling | `handle_key` in `content/event_handlers.rs`, `content/scroll.rs` | either side of Q1; it scrolls for no `keydown` that the key entry reports as used (§6.8) |
| the pending caret change | `content/event_handlers.rs`, `content/caret.rs`, `content/iframe/thread.rs` | first |
| layout: the scroll-container and clipping PRs | none read in the event or navigation files; `hit_test` results are consumed, not edited (not verified against those PRs' file lists, §11) | independent |
| form entry-list umbrella | `content/form_input.rs`, `crates/dom/elidex-form/src/submit.rs`, the two markers | Q4 moves the shell part and `fe2` creates the markers, in either order; the umbrella's later slices replace the function body and take the marker calls into its driver (§9) |
| document base URL umbrella (PR d) | the link and form-action parses, in `content/link_nav.rs` / `content/form_input.rs` or, after E and Q4, in the builder and `submit_form` | either order; the later one edits the base input of one call (§6.6) |

File sizes at the base: `content/event_handlers.rs` 977 lines (936 after the caret change); P0 and SW both shrink it, and no PR here adds to it. `crates/shell/elidex-shell/src/lib.rs` is 1013 lines and gets `pointer_input` and `scoped` / `resolve` in `key_dispatch.rs`-style sibling files, not in it.

## §8. Differences from main, by PR

Q1–Q4, P0, E and M change nothing observable except D1, D2 and D18. App mode's scope, in one sentence: it gets exactly what the shared dispatch and the press entry give every document, nothing is written for it, and it has no production caller.

| # | PR | Difference | Basis |
|---|---|---|---|
| D1 | Q1 | after a submission or navigation replaces the document inside an input turn, the label and link steps of the old press no longer run against the new document | principle (a replaced document's entities are not facts of the new one); the slot |
| D2 | P0 | app mode moves focus after an uncancelled `mousedown` and places the caret, as content mode does | One issue, one way; no production caller |
| D3 | SW | checkedness changes before the `click` listeners and is restored from saved values on cancel, by the type the element has then | spec (HTML §4.10.5) |
| D4 | SW | a form navigation started by a click is performed at the end of the input task, not in the middle of the dispatch | spec direction (plan to navigate is a later task); Q1's replacement in the middle of a turn cannot occur any more for activation |
| D5 | SW | a label checks its radio; an already-checked radio that is clicked fires `input` and `change` | label: elidex keeps firing `click` at the control (HTML §4.10.4 leaves this to the platform), and the control's own activation then follows from DOM §2.9; radio: spec (§4.10.5.1.16 fires both whenever the element is connected) |
| D6 | SW | a script-dispatched MouseEvent `click` activates; it submits without validation and `formdata` (§10), and with user involvement "none"; a button of a document that is not fully active does nothing | spec (DOM §2.9 has no `isTrusted` condition; HTML §7.4.2.1; §4.10.6 step 2) |
| D7 | SW | a user click on a disabled form control dispatches no `click`; a label no longer forwards a click to a disabled control; "disabled" is read from the current tree, so a control moved into or out of a disabled fieldset is judged where it is | spec (HTML §4.10.19.5) |
| D8 | SW | a control inside a link activates the control only (nearest wins); a press inside any button activates that button through the dispatch (submit and reset buttons already do on main, §7) | spec (DOM §2.9 step 6) |
| D9 | SW | a `<select>` opens on an uncancelled primary-button `mousedown` (a secondary button does not open it); cancelling `click` no longer keeps it closed | spec direction (the picker is not an activation behavior); input side |
| D10 | SW | Space on a checkbox or radio fires `click` as the default action of `keydown` and honours that click's cancellation (on main the checkbox changes regardless, and a radio fires none); Enter does the same (on main it does nothing). Links and buttons have their rows on main already (§7) | spec (UI Events §3.5.6.1; HTML §6.5); which elements count is elidex's table (§6.8) |
| D11 | SW | a script-dispatched click at a disabled checkbox or radio toggles it | spec (HTML §4.10.5 legacy-pre-activation has no disabled condition; activation step 1 exempts both) |
| D12 | SW | a script-dispatched click that activates a label moves focus to the labeled control | principle: what a script-made event also triggers lives in the dispatch, what only user input triggers lives in the input entry; HTML §4.10.4 leaves the label's behavior to the platform |
| D13 | SW | a label no longer acts on a click at, or inside, its interactive-content descendants | spec (HTML §4.10.4, must) |
| D14 | SW | an `area` with `href` is followed; an `a` or `area` whose `href` is empty navigates to the document's own URL (main follows only an `a` with a non-empty `href`, and walks past one without) | spec (HTML §4.6.2 step 1 tests presence; §4.6.5 step 4 parses the value) |
| D15 | SW | a label of a submit or reset button submits or resets; a label of any control runs that control's activation (main toggles a checkbox only) | DOM §2.9 applied to the forwarded click; forwarding itself is elidex's (D5) |
| D16 | SW | a frame document, in the page's thread or its own, runs the in-document behaviors (checkbox, radio, label, `submit` / `reset` events, reset, and what an Enter / Space `click` activates); nothing leaves the frame (§5.4) | One issue, one way (one dispatch for every document) |
| D17 | SW | app mode runs the same in-document behaviors; on main it follows links only | same; no production caller |
| D18 | M | a `submit` or `formdata` listener that calls `requestSubmit()` on the form being submitted — by a press or by `requestSubmit` — starts no second submission (on main the VM entry fires `submit` again) | spec (HTML §4.10.22.3 steps 2 and 5.1) |
| D19 | SW | a submit button that a `submit` listener moved into another form adds no entry to the form being submitted | spec (HTML §4.10.22.4 step 3) |

Each PR's body carries its rows of this table verbatim. The tests of D5, D7, D10, D11, D13, D14, D18 and D19 name the spec step in the test name or a comment.

## §9. Text to fix later (not in this program's PRs)

- SW's PR body, one line: "Submission from a press and from a script-dispatched click runs without interactive validation and without `formdata`; the latter changes from 'nothing happens' to 'submits without validation'. Receiver: the form entry-list umbrella."
- `docs/plans/2026-12-form-entry-list-umbrella.md`, in the first PR of that umbrella after SW:
  - the acceptance of its validation slice (`fe3`) and of its driver slice (`fe4a`), one line each: the press path and the dispatched-click path run validation / `formdata` through the driver;
  - §5.1 (the path table) and the entry table under its decision Q4-b: the rows "submit button activation (shell pointer click)" and "script-originated click" become one row, "activation behavior → `submit_form` → driver"; its `fe5` slice loses the shell-entry part;
  - its premise that the shell entry cannot be re-entered and that a script-originated click does not reach submission (decision Q4-g, and the PATH and FLAG × PATH rows of its §2): after SW a `submit` listener reaches the entry by dispatching a click, the markers are what closes it, and the cells "a click during construction" and "a click during `reset`" become cells of that umbrella's flags;
  - its decision Q2-b and the rows of its `fe2` and `fe4a` slices: `fe2` creates both markers and their functions, and both entries call them; `fe4a` moves the calls into the driver. Its `fe1` slice: `form_owned_controls` replaces SW's owner check of the submit button (§4.6);
  - its decision Q4-c item 1: the single mouth is the Document's `OutboundRequests`, not `NavigationState::pending_navigation`, and it holds one `Form` request per form (§5.1); item 3 (the per-form planned navigation) is unchanged;
  - its §3 row for DOM §2.9 ("not touched, handed to the lifecycle-hooks slot") points here.
- `docs/plans/2026-07-form-derived-state-reconciliation.md`: if SW creates `is_effectively_disabled`, its Slice 1 row says "uses" instead of "authors".
- `crates/shell/elidex-shell/src/app/events.rs`: the invariant comment about entities across a rebuild is deleted by Q1 with the code it guards.
- `docs/architecture/script.md`, `dom.md` and `shell.md`: the dispatch entry, the request component, and the focus sink, with SW.

## §10. What is still missing after SW (each is "this step is absent")

| Absent step | Receiver |
|---|---|
| HTML §4.10.22.3 steps 5.3–5.4 (validation), 5.6 (SubmitEvent, submitter), 7 (`formdata`), and the planned-navigation task, on the activation path | the form entry-list umbrella |
| a form's `target` / `formtarget`: a form navigation of another navigable or of a new tab (HTML §4.10.22.3 steps 18–25) | `#11-form-navigation` |
| a relative `href` and a non-empty `action` parsed against the document base URL (§6.6) | PR d of the document base URL umbrella |
| `<summary>` activation (HTML §4.11.2) | the `details` writer PR of this slot, then one row in the table |
| `click()` (HTML §6.5 steps 1–5); focus events from `HTMLElement.focus()` in the VM | `#11-vm-host-synthetic-dom-event-dispatch` (`click()` is a thin PR after SW) |
| DOM §2.9 steps 6.6–6.9.2 (assigned slots), closed-tree flags of the path | the slot-path work |
| navigation performed for a frame document's requests | the frame-navigation work (§5.4) |
| HTML §4.6.5 step 1 for links (cannot navigate), §4.6.2 step 3 (`ismap`), download, button `command` and popover targets | not opened here; the per-PR plan of SW writes the receiver slot beside each `match` arm it leaves empty |
| the `suppress_default` rule against the spec's navigate (§5.2, rows 4–5) | `#11-script-navigation-suppresses-hyperlink` |
| a fragment navigation applied inside the behavior (§5.2); with it, the fragment request that §5.1 (i) does not keep | `#11-script-fragment-navigation-synchronous-url` |
| a script's `window.open` choosing its navigable and consuming user activation at the call (HTML §7.2.2.1) | `#11-script-navigation-resolved-at-task-end` |
| readers of `FormControlState.disabled` outside this program (§4.5) | the reconciliation plan's Slice 1 / 2; `#11-focusable-area-fieldset-inherited-disabled` |
| default button and field count of implicit submission | `#11-implicit-submission-default-button-and-field-count` |
| `input` on checkbox / radio is fired with the InputEvent payload (the spec fires a plain Event) | kept as on main; named in SW's per-PR plan with a receiver |
| `click` as a PointerEvent; press and release as separate inputs | the input program (after SW) |

## §11. Not verified

Read only, nothing built or run. Not read: the bodies of `try_route_key_to_iframe` and `dispatch_key_in_pipeline`; `find_iframe_by_name` (whether a tree lookup by `iframe_navigable` gives the same answer); the VM's `focus()` operation; how a frame thread renders after a press; the old `EcsDom`'s drop order at a replacement; the file lists of the layout PRs named in §7; whether each of Q3's 11 sites can hold the `push_temp_root` guard across its dispatch (the guard borrows the VM); whether the driver's document can itself stop being fully active while it dispatches; what reads `UserInvolvement` for a navigation today; which rule the drain outside an input turn (`event_loop.rs`) applies to a hyperlink request; whether a form navigation and a script navigation of one turn end, on main, with the form's (§5.1 (iii) assumes so); the two PRs that precede Q1 (§7) are described from their statements, not from their diffs — `pressed_control`, `KeyDispatch::used`, the key table and the post-click function are not at the base, and which crate holds the key table before E is the key PR's to say; the body of the VM's `requestSubmit` outside its `submit` and `formdata` dispatches; whether `runtime.current_url()` has a value at every point where a submission can start; what `classify_navigation` answers for a GET submission whose action is a fragment; whether any reader on main depends on a script navigation that a later one of another destination replaced (§5.1 (i) keeps main's one slot). The counts of §5.3 and §6 were produced by the quoted commands on 2026-12-29; the line numbers of §6.3 come from a read of each site at the base and move with the changes that land before Q3.
