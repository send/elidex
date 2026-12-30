//! The VM side of HTML §4.12.1.1, execute the script element.
use elidex_ecs::{EcsDom, Entity};
use elidex_script_element::ScriptHost;

use super::super::{value::NativeContext, VmInner};
use super::pending_tasks::PendingTask;

impl ScriptHost for VmInner {
    fn dom(&mut self) -> &mut EcsDom {
        // Binding check: git grep -A10 "pub fn execute_script_element" -- crates/script/elidex-js/src/engine.rs
        self.host_data
            .as_deref_mut()
            .expect("bound script host")
            .dom()
    }

    fn run_classic(&mut self, script: elidex_script_element::ClassicScript<'_>) {
        // HTML §8.1.4.4, run a classic script and clean up after running script.
        if let Err(error) = self.evaluate_classic_script(script.source, script.muted_errors) {
            self.push_temp_root(error.thrown_value())
                .report_exception("JS Script Error", &error);
        }
        if self.execution_context_stack_is_empty() {
            self.drain_microtasks();
        }
    }

    fn script_origin(&self) -> elidex_plugin::SecurityOrigin {
        self.document_origin()
    }

    fn base_url(&self) -> url::Url {
        self.api_base_url()
    }

    fn fetch_script(&mut self, element: Entity, request: elidex_net::Request) {
        let id = self.submission_client().fetch_script(request);
        self.pending_fetches
            .insert(id, super::fetch::FetchDestination::Script(element));
    }

    fn queue_error(&mut self, element: Entity) {
        self.queue_task(PendingTask::ScriptError(element));
    }

    fn fire(&mut self, element: Entity, event: &'static str) {
        let name = self.strings.intern(event);
        let mut ctx = NativeContext::new_call(self);
        let _ = super::event_target_dispatch::dispatch_simple_event(
            &mut ctx, element, name, false, false,
        );
    }
}
