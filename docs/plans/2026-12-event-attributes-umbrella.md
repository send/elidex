# Event attributes on their declaring interfaces

Revised after structural and plan review (PM 3421 and 3426). DOM owns `#11-event-attributes-are-own-data-properties` (revisit 2027-02-28).
Inventory at bd5dc76e3, under `crates/script/elidex-js/src/vm`. Land the separate
[dispatchEvent step 2](https://dom.spec.whatwg.org/#dom-eventtarget-dispatchevent)
trust fix first. Its tests remain acceptance tests through the change of storage.

## §1. What a page sees

For a fresh Event, Object.keys changes from nine names to just isTrusted.
Reading target still gives null before dispatch. Deleting an absent own target
leaves the inherited getter in place. A listener can define its own target and
still observe the real receiver through the original Event.prototype getter.

[Web IDL §3.7.6](https://webidl.spec.whatwg.org/#js-attributes) puts each
regular readonly attribute on its declaring prototype as an enumerable,
configurable getter with no setter. Install the [LegacyUnforgeable] isTrusted
getter on every instance, enumerable and non-configurable. Share its function
within the realm. Preserve writable accessor pairs such as BeforeUnloadEvent.returnValue.

[Web IDL §3.7.3 steps 12–14](https://webidl.spec.whatwg.org/#interface-prototype-object)
puts regular attributes in member order before operations, then constants,
then the constructor link. Build each prototype in that order, including when
an existing helper installs operations or the link early. For the supported
[DOM §2.2](https://dom.spec.whatwg.org/#interface-event) Event attributes test
type, target, srcElement, currentTarget, eventPhase, bubbles, cancelable,
defaultPrevented, composed, timeStamp in that order. Keep isTrusted off the prototype.
Each PR pins the supported IDL order on its declaring prototypes, including
partial interfaces, against the declaring IDL in the tests for that PR.
The inventory below groups work and does not prescribe property order.

Test own names and descriptors separately from for…in. On a plain instance
isTrusted precedes string expandos, then enumeration visits the nearest
prototype first and skips duplicate names. Check integer keys first and
symbols separately with Reflect.ownKeys. During migration only unmoved
payload keys remain own data, after isTrusted and before later expandos.

## §2. Coupled invariants and delivery

The 29 interfaces in `host/event_shapes.rs::build_precomputed_event_shapes`
add 106 keys across shapes, counting each declaration once across descendants.
104 survive. Two UA Clipboard keys go away. defaultPrevented and srcElement
are outside the count. Two additional builders publish five keys outside the
shape list. Include them before closure. Touch itself is a separate object.

The four invariants are A, one definition and one stored value per attribute,
B, the declaring interface owns exposure and receiver checks, C, dispatch
state flows in one direction per field, and D, wrapper identity survives GC.

| Pair | Where they meet and how to check it |
|---|---|
| A × B | Feed identical scalar inputs through UA and constructor factories. Borrow the declaring getter and check defaults and conversions, including same-named members of unrelated interfaces. |
| A × C | Enter and finish an invocation on a frozen event. Its internal values change exactly once per transition and page shadows stay intact. |
| A × D | Trace typed payload references instead of removed data slots. Retain detail and list identities across collection, then release them with the event. |
| B × C | During retargeting, saved target and srcElement getters agree even under prototype replacement. A forged event cannot enter dispatch. |
| B × D | Retain an event after changing its prototype and collecting. The original getter still recognizes it and returns the same wrapper. |
| C × D | Collect between listeners and after cleanup. The current path survives only during dispatch, and retained or cleared targets follow the final path on both backends. |

One plan covers four successive PRs. Row numbers below identify inventory groups.

| PR | Rows | Boundary |
|---|---|---|
| 1 | 1 | Common state, brand, all core producers, dispatch and browser beforeunload. |
| 2 | 2–4 | Move UI, Mouse, Pointer, Wheel, Drag and Focus together, including both relatedTarget declarations and CustomEvent.detail. |
| 3 | 5–6 | Remaining UI descendants and Clipboard. |
| 4 | 7–12 | Other families and removal of the old machinery. If this exceeds about 2,500 added plus deleted lines including tests, split after row 8 into 4a and 4b. The last delivery always includes removal. |

| Row | Declaring interface and members | Additional paths to exercise |
|---|---|---|
| 1 | Event (9) type, target, currentTarget, eventPhase, bubbles, cancelable, composed, timeStamp, isTrusted. Keep defaultPrevented and add srcElement. BeforeUnloadEvent and ExtendableEvent add zero shape keys. | Every allocator and both dispatch paths. Check BeforeUnloadEvent.returnValue still shadows any inherited member. |
| 2 | UIEvent (2) view, detail. CustomEvent (1) detail. | All UI descendants, UA window versus constructor null, arbitrary CustomEvent values. Replace the existing undefined-returning detail stub. |
| 3 | MouseEvent (13) screenX, screenY, clientX, clientY, ctrlKey, shiftKey, altKey, metaKey, button, buttons, relatedTarget, movementX, movementY. FocusEvent (1) relatedTarget. | Every mouse descendant, focus transitions, UA defaults, shadow boundaries and retained events. |
| 4 | PointerEvent (12) pointerId, width, height, pressure, tangentialPressure, tiltX, tiltY, twist, altitudeAngle, azimuthAngle, pointerType, isPrimary. WheelEvent (4) deltaX, deltaY, deltaZ, deltaMode. DragEvent (1) dataTransfer. | Wheel UA payload and constants, pointer construction, object identity. |
| 5 | KeyboardEvent (9) key, code, location, ctrlKey, shiftKey, altKey, metaKey, repeat, isComposing. TouchEvent (7) touches, targetTouches, changedTouches, ctrlKey, shiftKey, altKey, metaKey. | Modifier collisions across brands, list identity and GC. |
| 6 | InputEvent (4) data, isComposing, inputType, dataTransfer. CompositionEvent (1) data. ClipboardEvent (1) clipboardData. | Remove UA-only dataType and data. No reader found in script or shell. UA clipboardData defaults to null when absent. Preserve the other interfaces’ data. |
| 7 | MessageEvent (5) data, origin, lastEventId, source, ports. CloseEvent (3) code, reason, wasClean. | Worker scope, pending tasks, message channels and WebSocket delivery. |
| 8 | ErrorEvent (5) message, filename, lineno, colno, error. PromiseRejectionEvent (2) promise, reason. ProgressEvent (3) lengthComputable, loaded, total. | Worker errors, rejection payloads, file and network progress. Preserve current cross-thread conversion. |
| 9 | TransitionEvent (3) propertyName, elapsedTime, pseudoElement. AnimationEvent (3) animationName, elapsedTime, pseudoElement. MediaQueryListEvent (2) media, matches. | UA style events and media_query.rs change notifications. |
| 10 | HashChangeEvent (2) oldURL, newURL. PageTransitionEvent (1) persisted. PopStateEvent (1) state. StorageEvent (5) key, oldValue, newValue, url, storageArea. | history_events.rs and storage_event.rs, including nullable fields. |
| 11 | FetchEvent request, clientId, resultingClientId. IDBVersionChangeEvent oldVersion, newVersion. | Outside the 106. Replace service_worker/event.rs define_ro and indexeddb/dispatch.rs extra_props. Test both worker and database realms, null newVersion and request identity. |
| 12 | SubmitEvent (1) submitter. FormDataEvent (1) formData. ToggleEvent (2) oldState, newState. | Dedicated UA builders in event_target_dispatch.rs. Remove the last positional machinery in this PR. |

Move every producer including descendants, internal readers, public getters
and tests together for each declaration. In PR 2 the UI prefix also moves
for rows 5–6. Their own additions wait for PR 3. Preserve existing sources
and constructor availability.

At bd5dc76e3, `rg -n 'P::Clipboard|EventPayload::Clipboard' crates` finds
prototype selection in events_misc.rs:277 and shape selection and writing in
event_shapes.rs:321,424–429. `rg -n 'dataType|\.data_type\b' crates/script crates/shell`
finds the interned name and the shape writer only. As a control,
`rg -n 'clipboardData|dataType|\.data\b' crates/script/elidex-js/src/vm/tests/tests_events_misc.rs`
finds clipboardData reads at 316, 336 and 342 and unrelated data reads at 274
and 457. No Clipboard reader of either extra key was found in these paths.
Test their absence on UA objects and retain the two unrelated data controls.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.7.3 | 12–14 | inherited members and own order | prototype registration, rows 1–12 | yes | yes |
| Web IDL §3.7.6 | define regular and unforgeable attributes, getter invocation | descriptors and receiver errors | realm and instance initialization, rows 1–12 | yes | yes |
| WHATWG DOM §2.2 | Event getters | before, during and after delivery | typed state and aliases, row 1 | yes | yes |
| WHATWG DOM §2.7 | dispatchEvent 1–3 | reject or clear trust and dispatch | public entry, row 1 | yes | yes |
| WHATWG DOM §2.9 | dispatch, invoke and cleanup | retarget, related target, flags and path | both walks, rows 1–4 | yes | yes |
| WHATWG HTML §7.4.2.4 | fire beforeunload step 4 | UA versus script | lifecycle and event factory, row 1 | yes | yes |
| Web IDL §3.8 | internal creation 3.3 | non-object prototype fallback | R-NAT owns this existing gap | no | yes |
| WHATWG HTML §4.13.5 | 11.3–4 | upgrade rejects a different object | event initializer, row 1 | yes | yes |
| WHATWG DOM §4.8 | retarget 1–2 | Node and non-Node endpoints | both walks, row 3 | yes | yes |
| WHATWG HTML §2.7.4 | 21 | Event is a platform object | serialization program owns rejection | no | yes |

## §3.1. One value per attribute

- In `object_kind.rs`, keep the existing event flags, type StringId and
  composed path. Add the timestamp as f64, trust as bool, elidex_plugin::EventPhase and
  nullable target and currentTarget ObjectIds. Map phase to the DOM number
  at read time. srcElement reads target and defaultPrevented reads the canceled flag.
- Define scalar groups once in `crates/core/elidex-plugin/src/event_types.rs`. Re-export them from lib.rs because event_types is private.
  Use generic string records with public aliases for today's String form (for example KeyboardEventInit) and StringId in the VM. Map once without a JS string round trip through UTF-8.
  Keep MouseEventInit and WheelEventInit. Compose missing screen, movement, UI detail, keyboard location, deltaZ, Pointer, Touch modifier, Progress, Toggle and IDB scalar groups there without adding constructor-only cases to EventPayload.
  Extract shared metadata from the inline Message and Storage variants. Convert Message data to IDL any once. Only wrappers, any JsValues and list identities are VM-specific.
  The engine feature gates plugin-dependent EventPhase and payload fields and their GC arms. Keep the unconditional Event kind and existing no-engine stubs free of the optional plugin. Test both builds and engine with compat-webapi.
  Preserve type as StringId. The existing UTF-8 listener lookup in event_target and both walks still conflates lone surrogates with U+FFFD. Test getter fidelity separately.
- Update shell app/{events,inline}, content/{event_handlers,iframe/thread,mod}, key_dispatch, app_key_target_tests, app_user_activation_tests and tests.rs together with the relevant record.
  Update JS benches/event_dispatch.rs, tests_dispatch_integration, tests_create_event_object, tests_event_shape_fold, events_misc, event_shapes and plugin tests in the same PRs.
- Before PR 1 record size_of::<ObjectKind>() on the baseline per target width and feature profile. Pin each measured ceiling with a compile-time assertion. Box large payloads, including transitional state if needed. Compare EventPayload, QueuedEvent, DispatchEvent and allocation counts too.
- PR 1 gives every factory a discriminator. Select UA brand and prototype in
  one match, falling back to Event only for generic payloads. The proposed
  `ObjectKind::implements_event_interface(interface)` (NEW) checks the variant
  and its ancestors, returning false for other kinds. Route existing
  require_event_subclass_receiver and base event checks through this predicate.
  For `#11-vm-host-receiver-brand-check-unification` it supplies the kind
  answer to the shared receiver guard, which owns the TypeError.
  Like serialization's `host/structured_clone.rs::classify(&ObjectKind)`
  (X55), it inspects internal kind without walking prototypes or invoking JS.
- In [R-JS §4.3.1](2026-11-vm-native-construct-r-js.md) terms, Construct(ctor, args, newTarget) selects the brand through the native callee. PR 1 always allocates and returns a new Event. The entry uses that object by return substitution.
  Read the supplied receiver's internal [[Prototype]] once, even for unusual receivers. Never modify the receiver or repeat Get(newTarget, "prototype"). UA call-mode factories supply the declaring prototype directly. R-NAT owns today's incorrect fallback for a non-object prototype.
  ops.rs:723 and NewPromiseCapability via dispatch_class.rs:236 allocate fresh. custom_elements/upgrade.rs:275 supplies a wrapper. Add then delete an expando on an existing x-a and register
  `class X extends HTMLElement { constructor(){ Object.setPrototypeOf(X,Event); super("x") } }`. The result differs from the wrapper, so upgrade.rs rejects it ([HTML §4.13.5](https://html.spec.whatwg.org/multipage/custom-elements.html#upgrades)). Error identity stays with `#11-ce-upgrade-returned-object-typeerror`.
  frame.rs:232 accepts initialized this. Test `const kept={k:7}; class B {constructor(){return kept}} class X extends B {constructor(){super(); Object.setPrototypeOf(X,Event); super("x")}} new X()`. Subsequent this binding belongs to R-JS-3.
  In both cases verify the old object's kind and properties survive. Test different newTarget, forged and replaced prototypes and wrong-receiver TypeError independently.
  Count the extra allocation until R-NAT removes the entry allocation. Report measurements over the construction limit to PM before changing the design.
- Root object inputs across allocation and string conversion. Trace both
  targets, relatedTarget, composed path and every object-bearing payload in
  `gc/trace.rs`, including objects in JsValue and lists. Retain wrappers across
  GC only while reachable. Keep ECS entities in the dispatch algorithm.
  Convert at the VM boundary and preserve VM-only EventTargets without
  inventing an Entity. A null relatedTarget and a non-Node one are distinct.

## §4. Dispatch and migration boundaries

For Node delivery the walk uses session DispatchEvent and EventPathItem entities. For an entity-free EventTarget, dispatch_vm_event and VmDriver
use vm_path and ObjectIds. The same ownership rules apply in both cases.

| State | Authority and writer | Reader and transfer |
|---|---|---|
| type, bubbles, cancelable, composed, timeStamp | UA initializer or constructor seeds the event once. | Getters and dispatch inputs read internal values. UA routing uses the original DispatchEvent inputs. |
| isTrusted | Initializer, then only a successful public dispatch entry clears trust. | Instance getter reads the event. Internal delivery preserves trust. |
| target, currentTarget, phase | The walk selects adjusted target, invocation target and EventPhase. | Typed operations copy to the VM event for getters only. Neither walk reads these copies back. |
| relatedTarget | Initial input comes from the event or UA payload. The walk owns adjustments and cleanup. | Snapshot once per dispatch. Publish the result for getters and future redispatch. VM-only targets retain identity. |
| composed path | The walk builds the path and clears it on exit. | composedPath reads the wrapper snapshot in public order. Routing uses the original path. |
| passive | Listener driver sets on entry and clears on leave. | preventDefault reads the internal bit and cancelable. |
| canceled, stop and immediate stop | Script methods write the VM event. Cleanup resets both stop bits and preserves cancellation. | After callbacks sync_flags_from_event copies to session flags. VM-only traversal reads the event directly, including immediate stop before another callback. |
| dispatch in progress | The dispatch guard inserts and removes the event in dispatched_events on all exits. | The public entry rejects reentry before changing trust on either backend. |

PR 1 gives the browser dispatch in `elidex-shell/src/pipeline/lifecycle.rs`
an explicit EventPayload::BeforeUnload (NEW) marker carried by DispatchEvent.
[HTML §7.4.2.4 step 4](https://html.spec.whatwg.org/multipage/browsing-the-web.html#preventing-navigation)
fires a cancelable BeforeUnloadEvent at Window. Verify its brand, prototype,
initial empty returnValue, setter and cancellation in a navigation listener.
A script-created Event named beforeunload stays an Event. Close only part (a)
of `#11-beforeunload-event-object-and-prompt`. L3 unload PR 3 depends on
PR 1 for the type and owns the prompt and its conditions (step 6). Whichever lands second preserves the marker at the firing site when L3 moves it to document_end.rs.
Move returnValue to the BeforeUnload variant in PR 1. Remove before_unload_return_values, its initialization, GC pruning and root-coverage entry.
Remove the StorageEvent kind overwrite in storage_event.rs:167 and the separate variant in object_kind.rs, gc/trace.rs and host/structured_clone.rs. Both UA and constructor use the Storage discriminator inside Event from PR 1. Test type, isTrusted and clone rejection immediately. Only its five payload attributes wait for row 10.
PR 1 reverses the VM walk's local path into target-first public order, traces it during dispatch and clears it on every exit. Check signal as composedPath()[0], ancestor order, independent arrays, GC between callbacks and [] after return. Filtering closed trees stays with the existing visibility work.

PR 1 routes `create_event_object`, `create_fresh_event_object` and the direct
allocations in event_target_dispatch, dom_selection_proto, worker_scope,
pending_tasks and service_worker/event through one core initializer. Cover
visual viewport, fetch, IndexedDB, history, storage, media and worker callers.
Publish the isTrusted accessor and any remaining own payload in one shape. Remove CORE_KEY_COUNT,
EVENT_SLOT indices and set_event_slot_raw. For remaining shapes use only
unmoved payload keys with the common isTrusted accessor prefix. Keep the
prefix out of payload indexing. Until PR 2, pass the related target from
the typed constructor input to the dispatch initializer before packing the
remaining values. Drop the shape-index subtraction in create_fresh_event_object. Delete each obsolete shape extension and
its positional writer together. The final PR removes PrecomputedEventShapes,
initialization, payload vectors and layout assertions. Preserve general VM
shape support and Touch construction.

Replace raw writes with typed operations on the event. Use set_dispatch_target, enter_invocation
and finish_dispatch on typed state for both paths. At the public
dispatchEvent entry clear trust after rejecting invalid or active events,
before selecting Node or VM dispatch. Internal UA dispatch retains its input
trust. At each invocation set the adjusted target, currentTarget and phase.
At finish clear currentTarget, phase and path and retain or clear the adjusted
target as [DOM §2.9](https://dom.spec.whatwg.org/#concept-event-dispatch)
requires. Preserve the Window load override, empty paths, listener exceptions,
passive cancellation and reentrant rejection. Test the same object on redispatch.

PR 2 replaces related_target_bits and the mirror with one tagged value (absent, Node, other EventTarget). Keep wrapper identity in the VM. Use entities for Node adjustments and an opaque non-Node case in the session. Carry clearTargets independently in FinalTargets.
Apply [DOM retarget](https://dom.spec.whatwg.org/#retarget) to a Node against every invocation target, including a VM object. Snapshot before dispatch, publish each adjustment and apply the final adjustment unless clearing both endpoints (DOM §2.9 steps 4, 6.10–11 and 11, invoke step 4).
Dispatch FocusEvent on a signal with an inner shadow node as relatedTarget. Expect its host during and after delivery. In reverse, dispatch on a Node with the signal as relatedTarget. Retain the signal unless clearTargets requires null. Check both outcomes and redispatch. Remove write_event_data. Dispatch never consults page descriptors.

### §4.1. Other observers and file boundaries

Worker, worker_scope, service_worker/{worker,clients} and history structured_serialize use JSON. Their copies lose the moved enumerable own keys at each row boundary. For CustomEvent, type disappears in PR 1 and detail in PR 2. isTrusted and enumerable expandos remain.
No test pins this copied key set (search `rg -n "(postMessage|pushState|replaceState)\(\s*new \w*Event\(" crates`, plus inspection of worker-parent and messaging tests). Add no interim emulation. The serialization program owns [DataCloneError step 21](https://html.spec.whatwg.org/multipage/structured-data.html#structuredserializeinternal) under `#11-history-state-structured-serialize-fidelity`. structuredClone and Window messaging already reject Events.

The following files already exceed 1,000 lines.
- object_kind.rs keeps the single enum. Put Event state, discriminator checks and payload definitions in a separate module from the outset.
- vm/mod.rs keeps the VmInner field declaration together. Remove the old table and shapes there, with behavior in host modules.
- well_known.rs keeps the single interning macro invocation to generate names and fields together.
- gc/collect.rs keeps the one cfg-aligned prototype root list. Trace event edges in gc/trace.rs.

## §5. Acceptance and closure

1. Replace core_9_slot_order_is_locked and direct expect_data checks in
   tests_event_constructor, tests_create_event_object and tests_event_shape_fold
   with observable order, descriptor and value assertions. Keep each producer's
   defaults and non-defaults. Run equivalent UA and script cases where both exist.
2. On Node and VM targets, define a configurable own data target, dispatch,
   then verify its value and full descriptor are unchanged. Call the saved getter
   during and after dispatch to check internal state. Repeat with throwing
   accessors, deletion, frozen instances and replaced prototype getters.
   Check strict assignment throws, ordinary shadowing works and isTrusted
   resists deletion and redefinition. Verify GC identity and release after drop.
3. Close `#11-event-srcelement-missing` with PR 1 after checking equality with
   target before, during and after dispatch including retargeting and clearing.
   Keep the umbrella slot open through the final PR. Require the full inventory,
   removal of both clipboard extras and all event data mirrors, passing VM,
   script-session and shell regressions, and the performance checks below.
4. Compare release builds on the same machine in 15 alternating AB/BA pairs.
   Use 100 warmups and 10,000 timed dispatches of prebuilt events, verify
   results outside timing. Compare median elapsed time per dispatch to the
   pre-program baseline, including a final cumulative run. For a 32-row list
   with a delegated click reading target once and a canvas pointermove reading
   clientX once, allow at most +100 ns each. For pointermove reading clientX,
   clientY, buttons, pointerId, pressure, width, height and pointerType once
   each allow at most +500 ns. No drawing in the timed loop. Separately time
   construction alone for Event, MouseEvent, PointerEvent and each changed
   family with matched inputs. Time only allocation through publication for UA-only factories. Use 100 warmups and 10,000 timed creations per run in 15 alternating AB/BA pairs with fresh VMs, equal GC settings and live results retained until verification.
   Allow at most +50 ns per construction at the median. If the two pairs adjacent to the median straddle that boundary, repeat once and decide by median instruction ratio ≤1.02.
5. The two-getter prototype experiment on 409727136 added about 58 ns and
   39 ns per dispatch in the single-read cases. Rerun as each path changes.
   Stop a regression at the responsible PR. VM P4 investigates the general
   getter cost separately under `#11-vm-native-getter-read-cost` (2027-01-31).
   Its resolution is independent of this migration.
