//! Lifecycle event dispatch for the pipeline builders.

use elidex_ecs::{EcsDom, Entity};
use elidex_js::ElidexJsEngine;
use elidex_script_session::{DispatchEvent, HostDriver, ScriptContext, SessionCore};

use super::flush_with_ce_reactions;

impl crate::PipelineResult {
    /// An event within an ongoing operation. Run the script checkpoint,
    /// leaving queued tasks for the outer turn.
    pub(crate) fn dispatch_during_turn(&mut self, event: &mut DispatchEvent) -> bool {
        self.bind_layout_reader();
        dispatch_event_bracketed(
            &mut self.runtime,
            &mut self.session,
            &mut self.dom,
            self.document,
            event,
        )
    }
}

/// Dispatch without allowing queued tasks to interrupt parsing or unload.
#[allow(unsafe_code)]
pub(super) fn dispatch_event_bracketed(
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
            let prevented =
                elidex_script_session::script_dispatch_event_core(engine, event, ctx, active);
            engine.script_checkpoint();
            prevented
        })
    }
}

/// Deliver the stylesheet notifications and queue completion events.
#[allow(unsafe_code)]
pub(super) fn dispatch_lifecycle_events(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
    completions: Vec<elidex_navigation::loader::StylesheetCompletion>,
) {
    // HTML §4.6.8.23, process a linked resource steps 2, 4.2 and 5.
    // Synchronous fetches finish before a runtime exists. Deliver once
    // after initial scripts, before releasing the document's load event.
    for completion in completions {
        if !completion.is_current(dom, document) {
            continue;
        }
        let name = if completion.loaded { "load" } else { "error" };
        let mut event = DispatchEvent::new(name, completion.source.entity);
        event.bubbles = false;
        event.cancelable = false;
        dispatch_event_bracketed(runtime, session, dom, document, &mut event);
        flush_with_ce_reactions(runtime, session, dom, document);
    }

    let mut ctx = ScriptContext::new(session, dom, document);
    // SAFETY: the context outlives this bracket and only the bound engine
    // accesses the document while queuing completion tasks.
    unsafe {
        runtime.with_bound(&mut ctx, |engine, _| engine.finish_parsing(document));
    }
}
