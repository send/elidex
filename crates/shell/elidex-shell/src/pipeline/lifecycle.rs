//! Lifecycle event dispatch for the pipeline builders and navigation.

use elidex_ecs::{EcsDom, Entity};
use elidex_js::ElidexJsEngine;
use elidex_script_session::{DispatchEvent, HostDriver, ScriptContext, SessionCore};

use super::flush_with_ce_reactions;

/// Dispatch one UA/lifecycle event through the §4.1 batch-bind bracket — the
/// free-function analog of [`crate::PipelineResult::dispatch_event`] for the pipeline
/// builders (`transition_ready_state` / `dispatch_lifecycle_events`), which hold
/// `session`/`dom`/`document` as separate `&mut` params rather than as a
/// `PipelineResult`. Under the VM, `script_dispatch_event` → `call_listener`
/// asserts the VM BOUND for every listener kind; a bare (unbracketed) dispatch
/// panics "call_listener while unbound".
/// So every dispatch is bracketed exactly like `dispatch_event`: build
/// `ScriptContext` ONCE, bind, drive `script_dispatch_event` under the SAME
/// `&mut ctx`, unbind (RAII-guarded, panic-safe). The post-dispatch
/// microtask/CE-reaction checkpoint is owned by `script_dispatch_event` (it
/// drains after the listener walk), so this fn must NOT drain again — a second
/// checkpoint would run a reaction-queued task (e.g. `postMessage`) in THIS
/// dispatch turn instead of the next. Sequential brackets (this + a following
/// `flush_with_ce_reactions`) never overlap, so the bound `*mut dom` aliasing
/// contract holds.
#[allow(unsafe_code)]
/// Returns `true` if a listener called `preventDefault()` (for the cancelable
/// `beforeunload` gate; the non-cancelable UA/lifecycle callers ignore it).
fn dispatch_event_bracketed(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
    event: &mut DispatchEvent,
) -> bool {
    let mut ctx = ScriptContext::new(session, dom, document);
    // SAFETY: mirrors `PipelineResult::dispatch_event` — `ctx` outlives the
    // bracket and neither this fn nor the trait methods touch `ctx.session` /
    // `ctx.dom` through a `&mut` while bound (they use the bound pointers).
    unsafe {
        runtime.with_bound(&mut ctx, |engine, ctx| {
            let active = engine.active_document();
            elidex_script_session::script_dispatch_event(engine, event, ctx, active)
        })
    }
}

/// Dispatch lifecycle events on the document per the HTML spec.
///
/// Sequence:
/// 1. `readystatechange` (Interactive) — document transitions to "interactive"
/// 2. `DOMContentLoaded` — HTML parsing and script execution complete
/// 3. `readystatechange` (Complete) — document transitions to "complete"
/// 4. `load` — all sub-resources have loaded
///
/// The Document is completely loaded after that (HTML §13.2.7 *the end* step 11.12).
pub(super) fn dispatch_lifecycle_events(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
) {
    // 1. Transition to "interactive" and fire readystatechange.
    transition_ready_state(
        runtime,
        session,
        dom,
        document,
        elidex_script_session::ReadyState::Interactive,
    );

    // 2. DOMContentLoaded: bubbles, not cancelable.
    let mut dcl_event = DispatchEvent::new("DOMContentLoaded", document);
    dcl_event.cancelable = false;
    dispatch_event_bracketed(runtime, session, dom, document, &mut dcl_event);
    flush_with_ce_reactions(runtime, session, dom, document);

    // 3. Transition to "complete" and fire readystatechange.
    transition_ready_state(
        runtime,
        session,
        dom,
        document,
        elidex_script_session::ReadyState::Complete,
    );

    // 4. load: does NOT bubble (spec), not cancelable.
    //
    // Per HTML "the end" processing model, the document `load` event fires at
    // the **Window**. After the VM flip `window.onload` /
    // `window.addEventListener('load', …)` register on the dedicated Window
    // entity. Document's get the parent returns null for load (DOM §4.5),
    // so even Window capture listeners need this direct dispatch.
    let window_target = runtime.window_entity().unwrap_or(document);
    let mut load_event = DispatchEvent::new("load", window_target);
    load_event.bubbles = false;
    load_event.cancelable = false;
    // HTML §13.2.7 step 11.5: legacy target override flag set, so `event.target`
    // is the Document.
    load_event.legacy_target_override = true;
    dispatch_event_bracketed(runtime, session, dom, document, &mut load_event);

    dom.mark_completely_loaded(document);
}

/// Transition `document.readyState` and dispatch `readystatechange`.
///
/// Per HTML spec §3.1.5: The `readystatechange` event fires on the Document
/// object each time the readyState attribute's value changes.
fn transition_ready_state(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
    new_state: elidex_script_session::ReadyState,
) {
    session.document_ready_state = new_state;
    let mut event = DispatchEvent::new("readystatechange", document);
    event.bubbles = false;
    event.cancelable = false;
    dispatch_event_bracketed(runtime, session, dom, document, &mut event);
    flush_with_ce_reactions(runtime, session, dom, document);
}

/// Dispatch `beforeunload` and `unload` events before navigation or shutdown.
///
/// `beforeunload` is cancelable, so it can prevent the navigation (HTML
/// §7.4.2.4); `unload` is not cancelable (HTML §7.5.9). Both fire on the
/// **Window** — after the VM flip
/// `window.addEventListener('beforeunload'|'unload', …)` / `window.onbeforeunload`
/// record their listeners against the dedicated Window entity. Dispatch
/// there for the at-target phase (DOM §2.9),
/// falling back to `document` pre-bind (`window_entity() == None`).
///
/// Returns `true` if navigation should proceed (beforeunload not cancelled).
pub(crate) fn dispatch_unload_events(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
) -> bool {
    // Event TARGET = the VM Window entity (so window-registered listeners fire);
    // the ScriptContext still binds to `document` (the active document), exactly
    // like the `resize` dispatch (event target Window, binding document).
    let window_target = runtime.window_entity().unwrap_or(document);
    // beforeunload: cancelable (returnValue or preventDefault can block navigation).
    let mut beforeunload = DispatchEvent::new("beforeunload", window_target);
    beforeunload.payload = elidex_plugin::EventPayload::BeforeUnload;
    beforeunload.cancelable = true;
    beforeunload.bubbles = false;
    let prevented = dispatch_event_bracketed(runtime, session, dom, document, &mut beforeunload);
    // Always flush mutations from beforeunload handlers, regardless of
    // whether the event was prevented, so the page state remains consistent.
    flush_with_ce_reactions(runtime, session, dom, document);
    if prevented {
        return false; // Navigation blocked by beforeunload handler.
    }

    // unload: not cancelable, not bubble.
    let mut unload = DispatchEvent::new("unload", window_target);
    unload.bubbles = false;
    unload.cancelable = false;
    // HTML §7.5.9 *unload* a Document, step 12: legacy target override flag set.
    unload.legacy_target_override = true;
    dispatch_event_bracketed(runtime, session, dom, document, &mut unload);
    flush_with_ce_reactions(runtime, session, dom, document);
    true
}
