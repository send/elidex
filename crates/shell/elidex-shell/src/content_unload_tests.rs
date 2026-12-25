//! When a document gets `beforeunload` and `unload`, and how it ends. The listeners of
//! a page append their event to `localStorage` of its origin, because what replaces
//! the document has none of its state.

use std::rc::Rc;

use elidex_net::broker::NetworkHandle;

use super::test_support::{base, build_test_content_state_with_network};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};

type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;

/// A page that logs both events.
const PAGE: &str = r"<script>
    function record(name) {
        localStorage.setItem('log', (localStorage.getItem('log') || '') + name + ',');
    }
    window.addEventListener('beforeunload', () => record('beforeunload'));
    window.addEventListener('unload', () => record('unload'));
</script>";

/// A state at [`base`] whose document is `html`, over a network that records what it
/// is sent and answers nothing.
fn page(html: &str) -> (ContentState, Browser, Rc<NetworkHandle>) {
    let network = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
    let (mut state, browser) =
        build_test_content_state_with_network(html, base(), Rc::clone(&network));
    state.nav_controller.push(base());
    (state, browser, network)
}

/// The events that the listeners of [`base`]'s origin logged.
fn log(state: &ContentState) -> String {
    let origin = base().origin().ascii_serialization();
    let log = state.web_storage.local_get(&origin, "log");
    log.unwrap_or_default().trim_end_matches(',').to_owned()
}

/// The browser's end of the channel closes without `Shutdown`: the document is
/// destroyed, with its socket, and gets no event.
#[test]
fn a_closed_channel_destroys_the_document_without_events() {
    let socket = "<script>new WebSocket('wss://example.com/socket');</script>";
    let (mut state, browser, network) = page(&format!("{PAGE}{socket}"));
    let _ = network.drain_recorded_outgoing();
    drop(browser);

    super::event_loop::run_event_loop(&mut state);

    assert_eq!(log(&state), "");
    let outgoing = network.drain_recorded_outgoing();
    assert!(
        outgoing.iter().any(|m| m.starts_with("WebSocketClose")),
        "{outgoing:?}"
    );
    assert!(state.pipeline.is_destroyed());
}
