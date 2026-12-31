//! HTML §13.2.7, the end. No DOM borrow spans a call into script.
use elidex_ecs::{DocumentLoading, Entity, ParserScripts};

use crate::ScriptHost;

/// Operations needed only by a host that drives a browsing context.
pub trait DocumentHost: ScriptHost {
    fn bound_document(&self) -> Option<Entity>;
    fn window(&self) -> Option<Entity>;
    fn allows_scripts(&self) -> bool;
    fn checkpoint(&mut self);
    fn queue_content_loaded(&mut self, doc: Entity);
    fn queue_parser_result(&mut self, doc: Entity, element: Entity);
    fn queue_load(&mut self, doc: Entity);
    fn fire_content_loaded(&mut self, doc: Entity);
    fn fire_window_load(&mut self, window: Entity, pageshow: bool);
}

fn live(host: &mut impl DocumentHost, doc: Entity) -> bool {
    host.bound_document() == Some(doc) && host.dom().contains(doc) && !host.dom().is_destroyed(doc)
}

fn live_window(host: &mut impl DocumentHost, doc: Entity) -> Option<Entity> {
    if !live(host, doc) {
        return None;
    }
    let window = host.window()?;
    host.dom().contains(window).then_some(window)
}

/// HTML §13.2.6.4.8 and §13.2.7 steps 4–7. Check the binding even
/// for an empty list. A sandboxed document still advances to interactive.
pub fn run_parser_scripts(host: &mut impl DocumentHost, doc: Entity, scripts: ParserScripts) {
    if !live(host, doc) || host.dom().document_loading(doc) != Some(DocumentLoading::Parsing) {
        return;
    }
    for (deferred, list) in [(false, scripts.ordinary), (true, scripts.deferred)] {
        if deferred {
            if !live(host, doc)
                || !host
                    .dom()
                    .advance_document_loading(doc, DocumentLoading::Deferred)
            {
                return;
            }
            host.fire(doc, "readystatechange");
            host.checkpoint();
        }
        for entity in list {
            if !live(host, doc) {
                return;
            }
            if host.allows_scripts() {
                crate::external::parser_step(host, doc, entity);
            }
        }
    }
}

/// HTML §4.12.1.1 prepare 37.2. Deliver an already available result.
pub fn parser_result(host: &mut impl DocumentHost, doc: Entity, element: Entity) {
    if live(host, doc) {
        crate::external::run_async(host, doc, element);
        check_load(host, doc);
    }
}

/// HTML §13.2.7 step 8. Waiting for load does not delay DOMContentLoaded.
pub fn finish_parsing(host: &mut impl DocumentHost, doc: Entity) {
    if live(host, doc)
        && host
            .dom()
            .advance_document_loading(doc, DocumentLoading::Waiting)
    {
        host.queue_content_loaded(doc);
        check_load(host, doc);
    }
}

/// HTML §13.2.7 steps 9–10, after parsing or a script's settlement.
pub fn check_load(host: &mut impl DocumentHost, doc: Entity) {
    if live(host, doc) && crate::queue_load_if_ready(host.dom(), doc) {
        host.queue_load(doc);
    }
}

/// Deliver the task queued by step 8.
pub fn content_loaded(host: &mut impl DocumentHost, doc: Entity) {
    if live(host, doc)
        && matches!(
            host.dom().document_loading(doc),
            Some(DocumentLoading::Waiting | DocumentLoading::LoadQueued)
        )
    {
        host.fire_content_loaded(doc);
    }
}

/// HTML §13.2.7 steps 11–12. Recheck after each callback and its checkpoint.
pub fn finish_load(host: &mut impl DocumentHost, doc: Entity) {
    if !live(host, doc)
        || !host
            .dom()
            .advance_document_loading(doc, DocumentLoading::Notifying)
    {
        return;
    }
    host.fire(doc, "readystatechange");
    host.checkpoint();
    let Some(window) = live_window(host, doc) else {
        return;
    };
    host.fire_window_load(window, false);
    host.checkpoint();
    if live_window(host, doc) != Some(window)
        || !host
            .dom()
            .advance_document_loading(doc, DocumentLoading::Showing)
    {
        return;
    }
    host.fire_window_load(window, true);
    host.checkpoint();
    if live_window(host, doc) == Some(window) {
        let _ = host
            .dom()
            .advance_document_loading(doc, DocumentLoading::Finished);
    }
}

/// HTML §7.5.8, the element task queued for a completely loaded child.
/// The shell checks the document generation when it accepts the report.
/// Check both lifetimes again when the task runs. Reloading can keep
/// the connection while replacing its registered document.
#[derive(Clone, Debug)]
pub struct FrameLoad {
    element: Entity,
    connection: std::sync::Weak<dyn Send + Sync>,
    registration: std::sync::Weak<()>,
}

impl FrameLoad {
    #[must_use]
    pub fn new(
        dom: &elidex_ecs::EcsDom,
        element: Entity,
        registration: std::sync::Weak<()>,
    ) -> Self {
        Self {
            element,
            registration,
            connection: dom.iframe_connection_lifetime(element),
        }
    }

    pub fn run(self, host: &mut impl ScriptHost) {
        if self.registration.strong_count() != 0 && self.connection.strong_count() != 0 {
            host.fire(self.element, "load");
        }
    }
}
