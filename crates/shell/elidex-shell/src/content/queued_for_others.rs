//! What the page asks of others: the browser, the disk and named frames.

use elidex_script_session::take_window_opens;

use super::ContentState;
use crate::ipc::ContentToBrowser;
use crate::pipeline::QueuedForOthers;

impl ContentState {
    /// Hand on what the page asked of others since the last call, and put its storage on the
    /// disk. A turn calls this before its update, while a frame that a task named still
    /// exists, and after it, for what script of the update asked.
    pub(super) fn collect_for_others(&mut self) {
        // The natives write to the shared `WebStorageManager`.
        self.web_storage.flush_dirty();
        self.hand_on_requests();
    }

    /// The same without the disk. A rendering opportunity calls this after its animation
    /// events, while a frame that a listener named still exists.
    pub(super) fn hand_on_requests(&mut self) {
        let queued = self.pipeline.take_queued_for_others();
        send_queued_for_others(self, queued);

        // The same ordered routing as in the drains, for the opens that script made. A
        // frame that a named open navigated has a new document, which was never listed and
        // so needs an update.
        let window_opens = take_window_opens(&mut self.pipeline.dom, self.pipeline.document);
        super::navigation::route_window_opens(self, window_opens);
    }
}

/// Send the browser what the document queued for others: the focus request, storage
/// changes, `IndexedDB` version changes and service-worker messages. Each turn does this,
/// and so do the commit of the next document and the close, with what
/// [`crate::PipelineResult::unload`] returned.
pub(super) fn send_queued_for_others(state: &ContentState, queued: QueuedForOthers) {
    if queued.focus {
        state.notify_browser(ContentToBrowser::FocusWindow);
    }

    for change in queued.storage_changes {
        let _ = state.channel.send(ContentToBrowser::StorageChanged {
            origin: change.origin,
            key: change.key,
            old_value: change.old_value,
            new_value: change.new_value,
            url: change.url,
        });
    }

    for req in queued.idb_versionchange_requests {
        let _ = state
            .channel
            .send(ContentToBrowser::IdbVersionChangeRequest {
                request_id: req.request_id,
                origin: req.origin,
                db_name: req.db_name,
                old_version: req.old_version,
                new_version: req.new_version,
            });
    }

    // Drain all four `ServiceWorkerContainer`/`ServiceWorkerRegistration`/
    // `ServiceWorker` client requests and route each onto its browser IPC.
    // The VM queues all four arms and settles their promises via
    // `deliver_sw_client_update`, so dropping any arm would HANG its
    // promise (§8). A page with no current_url cannot own SW requests.
    if let Some(current_url) = queued.url {
        for req in queued.sw_client_requests {
            match req {
                elidex_api_sw::SwClientRequest::Register {
                    script_url,
                    scope,
                    update_via_cache,
                } => {
                    // URLs are already resolved against the doc base
                    // (canonical) — parse verbatim, no join/default_scope.
                    let (Ok(script_url), Ok(scope)) =
                        (url::Url::parse(&script_url), url::Url::parse(&scope))
                    else {
                        continue;
                    };
                    let origin = current_url.origin().unicode_serialization();
                    let _ = state.channel.send(ContentToBrowser::SwRegister {
                        script_url,
                        scope,
                        origin,
                        page_url: current_url.clone(),
                        update_via_cache,
                    });
                }
                elidex_api_sw::SwClientRequest::Update { scope } => {
                    let Ok(scope) = url::Url::parse(&scope) else {
                        continue;
                    };
                    let _ = state.channel.send(ContentToBrowser::SwUpdate { scope });
                }
                elidex_api_sw::SwClientRequest::Unregister { scope } => {
                    let Ok(scope) = url::Url::parse(&scope) else {
                        continue;
                    };
                    let _ = state.channel.send(ContentToBrowser::SwUnregister { scope });
                }
                elidex_api_sw::SwClientRequest::PostMessage { scope, data } => {
                    let Ok(scope) = url::Url::parse(&scope) else {
                        continue;
                    };
                    let origin = current_url.origin().unicode_serialization();
                    let client_id = state.client_id.clone();
                    let _ = state.channel.send(ContentToBrowser::SwPostMessage {
                        scope,
                        data,
                        origin,
                        client_id,
                    });
                }
            }
        }
    }
}
