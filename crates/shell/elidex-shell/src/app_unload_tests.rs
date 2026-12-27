//! `beforeunload` and `unload` in app mode, at its navigations and at the close of its
//! window.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use elidex_net::broker::NetworkHandle;
use elidex_script_session::NavigationType;
use elidex_storage_core::WebStorageManager;

use super::test_support::{base, serve_page, url};
use super::App;

/// A page that logs both events, and writes a key while it is unloaded.
const PAGE: &str = r"<script>
    function record(name) {
        localStorage.setItem('log', (localStorage.getItem('log') || '') + name + ',');
    }
    window.addEventListener('beforeunload', () => record('beforeunload'));
    window.addEventListener('unload', () => {
        record('unload');
        localStorage.setItem('left', 'yes');
    });
</script>";

/// An `App` at [`base`] whose document is `html`, over `network`, with a storage
/// manager on a directory of its own.
fn app_on(html: &str, network: Rc<NetworkHandle>) -> (App, Arc<WebStorageManager>, PathBuf) {
    let profile = std::env::temp_dir().join(format!("elidex-unload-{}", uuid::Uuid::new_v4()));
    let owner = elidex_storage_core::OriginStorageManager::new(profile.clone());
    let storage = Arc::clone(owner.web_storage());
    let pipeline = crate::build_pipeline_interactive_shared(
        html,
        Some(base()),
        Arc::clone(elidex_text::FontDatabase::system()),
        network,
        Arc::new(crate::create_css_property_registry()),
        None,
        Some(Arc::clone(&storage)),
        elidex_plugin::Size::new(1024.0, 768.0),
        crate::ipc::DeviceFacts::default(),
        crate::DocumentActivation::new(true),
        None,
    );
    let mut app = App::new_interactive_with_url(pipeline, "elidex".to_string());
    app.origin_storage = owner;
    (app, storage, profile)
}

fn silent() -> Rc<NetworkHandle> {
    Rc::new(NetworkHandle::mock_with_responses(Vec::new()))
}

fn item(storage: &WebStorageManager, key: &str) -> Option<String> {
    storage.local_get(&base().origin().ascii_serialization(), key)
}

/// A navigation, a traversal and a failed navigation each ask and unload once.
#[test]
fn each_app_navigation_fires_each_event_once() {
    let (mut app, storage, _profile) = app_on(PAGE, silent());
    let next = url("https://example.com/next");

    serve_page(&mut app, &next, PAGE);
    app.navigate(&next, NavigationType::Push);
    serve_page(&mut app, &base(), PAGE);
    assert!(app.traverse_to(0, &base()));
    app.navigate(&url("https://example.com/missing"), NavigationType::Push);

    assert_eq!(
        item(&storage, "log").as_deref(),
        Some("beforeunload,unload,beforeunload,unload,beforeunload,unload,")
    );
}

/// The close of the window asks and unloads, and what `unload` stored is on the disk.
#[test]
fn a_close_of_the_window_unloads_and_writes_the_storage() {
    let (mut app, storage, profile) = app_on(PAGE, silent());

    app.close_documents();

    assert_eq!(
        item(&storage, "log").as_deref(),
        Some("beforeunload,unload,")
    );
    let on_disk = WebStorageManager::new(profile);
    assert_eq!(item(&on_disk, "left").as_deref(), Some("yes"));
}

/// A drop without a close destroys the document, with its socket, and runs no script.
#[test]
fn a_drop_destroys_the_document_without_events() {
    let network = silent();
    let socket = "<script>new WebSocket('wss://example.com/socket');</script>";
    let (app, storage, _profile) = app_on(&format!("{PAGE}{socket}"), Rc::clone(&network));
    let _ = network.drain_recorded_outgoing();

    drop(app);

    assert_eq!(item(&storage, "log"), None);
    let outgoing = network.drain_recorded_outgoing();
    assert!(
        outgoing.iter().any(|m| m.starts_with("WebSocketClose")),
        "{outgoing:?}"
    );
}
