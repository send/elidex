# Slice 1 — initial document visibility and continued state maintenance

Follow the [umbrella’s state and identity contract](2026-12-nested-document-visibility-umbrella.md). This slice can land before WebCrypto PR-2. Its observable increment is the correct current state on first script and subsequent reads. The top event keeps its existing intake behavior; nested event delivery follows in slice 2.

## §2. Construction, activation and live updates

Attach delivered visibility with default hidden to every Document entity, including detached documents. Navigable activation installs the current traversable input before any parser script. Both JS accessors resolve the receiver Document through ScriptSession. Retire HostData.tab_hidden (its false default incorrectly exposes visible); use the same ECS read for rendering. Replace the top late copy at navigation.rs:293. Pass visibility/activation independently of optional frame-security inputs: top URL-origin initialization at pipeline.rs:259 still sees its original None. Cover blank, fallback, srcdoc, same-origin load, OOP build and replacement. Keep referrer, sandbox and redirected-origin controls.

Serialize activation with system-input selection on the traversable owner. Construction may prepare an inert pipeline, but cannot run scripts until an activation request is accepted. At acceptance publish (frame, document environment ID, owner), capture current system state, then release first eval with that value. For OOP use activation grant ahead of subsequent messages on its ordered channel; reserve/publish the endpoint before eval, including replacement. A hide before acceptance contributes to the initial value, with no historical event. A hide after acceptance targets the published document and may be pending during first eval. Validate identity before applying an update. Capture activation before any callback on the same-thread path too.

At this landing, fan the existing system-change intake to live documents to maintain their components (inline in-process, ordered update on the OOP owner). Reuse the document write operation; no new descendant event or user-task infrastructure here. Replace this transport-to-write step with slice 2’s queued update; remove its synchronous descendant writes in that change, or equality would suppress every event. Update prompt rendering opportunity separately. Hidden-born children must recover on show at this landing.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum | User-input flow |
| --- | --- | --- | --- | --- | --- |
| WHATWG HTML §7.3.1 | create a new child navigable 3, 8; initialize the navigable 4–6 | initial blank and parent association | iframe/load, document activation | blank, fallback, srcdoc, URL | iframe insertion |
| WHATWG HTML §7.4.6.1 | apply the history step, afterPotentialUnloads 2–5; activate history entry 3, 5–6 | replacement becomes active; same-document retains identity | navigation, iframe lifecycle/thread | top, in-process, OOP | reload, navigation |
| WHATWG HTML §7.4.6.2 / §7.5.2 | update document for history step application 9.4; navigate HTML parser step 3 | scripts permitted after activation | pipeline pre-eval | top and child parser | first script |
| WHATWG HTML §6.2 | set initial visibility 1–2; getters | hidden until initialized; entry receiver below | ECS document and ScriptSession | visible, hidden | hidden / visibilityState |

## §4. Acceptance

For top reload and each direct child placement record both getters in first script, listener count, and origin. Initially hidden expects hidden/true and zero initial events; visible and CSS-hidden-frame controls expect visible/false. Non-navigable creation reads hidden. Rebinding keeps the same document state. Test blank/fallback via first accessible read and label direct OOP Navigate synthetic until a production sender exists. A lazy uncreated child receives no updates; activation gets the latest input. Grandchildren belong to the umbrella's nested-loading receiver.

Use barriers before activation, after acceptance/before eval and before queued owner updates; send hide/show on each side and check first read plus later reads. A child created while parent's delivery is held takes system state. At this slice only top receives change events; at slice 2 assert full per-document sequences. In both placements construct a hidden child with a pending animation, show, advance two eligible frames, and count exactly one deferred event. Test distinct delivered states for two documents sharing one system input. Run targeted shell/script/ECS regressions after Cargo allocation.
