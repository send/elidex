//! Lifecycle event dispatch for the pipeline builders.

use elidex_ecs::{EcsDom, Entity};
use elidex_js::ElidexJsEngine;
use elidex_script_session::{DispatchEvent, HostDriver, ScriptContext, ScriptEngine, SessionCore};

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

enum Step<'a> {
    Parser(elidex_ecs::ParserScripts),
    Event(&'a mut DispatchEvent),
    StaleSheet,
}

/// Dispatch without allowing queued tasks to interrupt parsing or unload.
pub(super) fn dispatch_event_bracketed(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
    event: &mut DispatchEvent,
) -> bool {
    run_step(runtime, session, dom, document, Step::Event(event), false)
}

#[allow(unsafe_code)]
fn run_step(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
    step: Step<'_>,
    last: bool,
) -> bool {
    let mut ctx = ScriptContext::new(session, dom, document);
    // SAFETY: the context outlives the bracket. No step accesses the DOM
    // or session except through the bound engine and the dispatch contract.
    unsafe {
        runtime.with_bound(&mut ctx, |engine, ctx| {
            let prevented = match step {
                Step::Parser(scripts) => {
                    // HTML §13.2.6.4.8, script end tag.
                    engine.run_microtasks(ctx);
                    engine.run_parser_scripts(document, scripts);
                    false
                }
                Step::Event(event) => {
                    let active = engine.active_document();
                    let prevented = elidex_script_session::script_dispatch_event_core(
                        engine, event, ctx, active,
                    );
                    engine.script_checkpoint();
                    prevented
                }
                Step::StaleSheet => false,
            };
            if last {
                engine.finish_parsing(document);
            }
            prevented
        })
    }
}

/// Run parser scripts, then notify initial sheets. Queue completion in
/// the last step even if a listener invalidates the last stylesheet.
pub(super) fn dispatch_lifecycle_events(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
    scripts: elidex_ecs::ParserScripts,
    completions: Vec<elidex_navigation::loader::StylesheetCompletion>,
) {
    run_step(
        runtime,
        session,
        dom,
        document,
        Step::Parser(scripts),
        completions.is_empty(),
    );
    flush_with_ce_reactions(runtime, session, dom, document);
    // HTML §4.6.8.23, process a linked resource steps 2, 4.2 and 5.
    let mut sheets = completions.into_iter();
    while let Some(completion) = sheets.next() {
        let last = sheets.len() == 0;
        let mut event;
        let step = if completion.is_current(dom, document) {
            let name = if completion.loaded { "load" } else { "error" };
            event = DispatchEvent::new(name, completion.source.entity);
            event.bubbles = false;
            event.cancelable = false;
            Step::Event(&mut event)
        } else if last {
            Step::StaleSheet
        } else {
            continue;
        };
        run_step(runtime, session, dom, document, step, last);
        flush_with_ce_reactions(runtime, session, dom, document);
    }
}
