//! The page as the host of activation behavior, and the navigation of a submitted form.

use elidex_ecs::{EcsDom, Entity};
use elidex_navigation::DrainCoordinator;
use elidex_plugin::SandboxingFlagSet;
use elidex_script_session::{
    take_form_request, ActivationHost, DispatchEvent, HostDriver, MutationRecord,
};
use url::Url;

use super::navigation::{handle_navigate, HistoryCursorOp};
use super::ContentState;
use crate::app::navigation::nav_scheme_allowed;

impl ActivationHost for ContentState {
    fn dom(&mut self) -> &mut EcsDom {
        &mut self.pipeline.dom
    }

    fn document(&self) -> Entity {
        self.pipeline.document
    }

    fn fire(&mut self, event: &mut DispatchEvent) -> bool {
        !self.pipeline.dispatch_during_turn(event) // It says whether the event was canceled.
    }

    fn deliver_records(&mut self, records: &[MutationRecord]) {
        self.pipeline.deliver_records_and_drain(records);
    }

    fn sandbox_flags(&self) -> SandboxingFlagSet {
        self.pipeline.runtime.sandbox_flags()
    }

    fn document_url(&self) -> Url {
        self.pipeline.document_url()
    }

    fn allows_navigation(&self, url: &Url) -> bool {
        nav_scheme_allowed(url)
    }
}

/// Perform the navigation that the form submitted just now asks for, if it does. The
/// history updates of the listeners come before it.
pub(super) fn perform_form_request(state: &mut ContentState) {
    let pipeline = &mut state.pipeline;
    let Some(form) = take_form_request(&mut pipeline.dom, pipeline.document) else {
        return;
    };
    let Ok(target) = Url::parse(&form.navigation.url) else {
        return;
    };
    let now = pipeline.runtime.current_url();
    let nav_type = elidex_navigation::script_history_handling(&form.navigation, &target, now);
    let cursor_op = HistoryCursorOp::of_resolved(nav_type);
    let request = form.post.map(|post| {
        tracing::debug!(
            url = %elidex_net::display_url(&target),
            bytes = post.bytes.len(),
            "POST form submission"
        );
        elidex_net::Request {
            method: "POST".to_string(),
            url: target.clone(),
            headers: vec![("Content-Type".to_string(), post.content_type.to_string())],
            body: bytes::Bytes::from(post.bytes),
            ..Default::default()
        }
    });
    DrainCoordinator::navigate_after_updates(state, |state| {
        handle_navigate(state, &target, cursor_op, request)
    });
}
