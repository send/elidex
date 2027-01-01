//! The network of a frame (`FrameNetwork`): every kind of document that a load can end
//! in is built from it, and the load uses it.

use std::rc::Rc;
use std::sync::Arc;

use elidex_net::broker::{NetworkHandle, RendererToNetwork};

use super::load::FrameNetwork;
use super::*;
use crate::content::test_support::{
    base, build_test_content_state_with_network, eval, iframe_entity, url,
};
use crate::content::ContentState;
use crate::net_test_support::{page_with_headers, sent_requests};
use crate::PipelineResult;

/// The attributes that give a frame each kind of document, whether the frame is at the
/// nesting limit, and whether its document is an error document.
const KINDS: [(&str, bool, bool); 5] = [
    ("srcdoc='<p>x</p>'", false, false),
    ("src='about:blank'", false, false),
    ("", false, false),
    ("src='data:text/html,x'", false, true),
    ("srcdoc='<p>x</p>'", true, true),
];

/// Loads `<iframe {attributes}>` in the document of `state`.
fn load(state: &mut ContentState, attributes: &str) {
    eval(
        &mut state.pipeline,
        &format!("document.body.innerHTML = \"<iframe {attributes}></iframe>\";"),
    );
    assert!(rescan_iframes_by_diff(state));
}

fn frame(state: &mut ContentState) -> &mut PipelineResult {
    let element = iframe_entity(state);
    match &mut state.iframes.get_mut(element).unwrap().handle {
        IframeHandle::InProcess(frame) => &mut frame.pipeline,
        IframeHandle::OutOfProcess(_) => panic!("the frame has its own thread"),
    }
}

/// A page with a cookie jar, over `network`, that holds a frame of one of [`KINDS`].
fn page_with_frame(
    network: &Rc<NetworkHandle>,
    attributes: &str,
    at_the_limit: bool,
) -> ContentState {
    let (mut state, _browser) =
        build_test_content_state_with_network("<body></body>", base(), network);
    state.pipeline.cookie_jar = Some(Arc::new(elidex_net::CookieJar::new()));
    if at_the_limit {
        let runtime = &mut state.pipeline.runtime;
        runtime.set_iframe_depth(elidex_plugin::MAX_IFRAME_DEPTH - 1);
    }
    load(&mut state, attributes);
    state
}

fn silent() -> Rc<NetworkHandle> {
    Rc::new(NetworkHandle::mock_with_responses(Vec::new()))
}

const MESSAGE: RendererToNetwork = RendererToNetwork::WebSocketClose(7);

#[test]
fn every_document_of_a_credentialless_frame_is_on_the_broker_of_the_frame() {
    for (attributes, at_the_limit, is_error) in KINDS {
        let name = format!("{attributes}, at the limit: {at_the_limit}");
        let network = silent();
        let attributes = format!("credentialless {attributes}");
        let mut state = page_with_frame(&network, &attributes, at_the_limit);

        let document = frame(&mut state);
        assert_eq!(document.is_error_document(), is_error, "{name}");
        assert!(document.cookie_jar.is_none(), "{name}");
        assert!(!document.runtime.web_storage_installed(), "{name}");
        assert!(document.network_handle.send(MESSAGE), "{name}");
        document
            .broker_keepalive
            .take()
            .expect("the broker of the frame")
            .shutdown();
        assert!(!document.network_handle.send(MESSAGE), "{name}");
        assert!(network.drain_recorded_outgoing().is_empty(), "{name}");
    }
}

#[test]
fn every_document_of_another_frame_is_on_the_network_of_the_parent() {
    for (attributes, at_the_limit, is_error) in KINDS {
        let name = format!("{attributes}, at the limit: {at_the_limit}");
        let network = silent();
        let mut state = page_with_frame(&network, attributes, at_the_limit);
        let jar = state.pipeline.cookie_jar.clone().unwrap();

        let document = frame(&mut state);
        assert_eq!(document.is_error_document(), is_error, "{name}");
        let frame_jar = document.cookie_jar.as_ref().expect("a cookie jar");
        assert!(Arc::ptr_eq(frame_jar, &jar), "{name}");
        // An error document has an origin of its own, and so nothing to store.
        assert_eq!(
            document.runtime.web_storage_installed(),
            !is_error,
            "{name}"
        );
        assert!(document.broker_keepalive.is_none(), "{name}");
        let _ = network.drain_recorded_outgoing();
        document.network_handle.send(MESSAGE);
        assert_eq!(
            network.drain_recorded_outgoing(),
            ["WebSocketClose(7)"],
            "{name}"
        );
    }
}

/// The document of a URL has its own thread here, so the load is what can be seen: the
/// network of the parent would answer it.
#[test]
fn the_load_of_a_frame_uses_the_network_of_the_frame() {
    // A local address, which the network of a `credentialless` frame does not reach.
    let target = url("http://127.0.0.1:9/page");
    for credentialless in [true, false] {
        let network = page_with_headers(&target, &[], "<p>x</p>");
        let attribute = if credentialless { "credentialless" } else { "" };
        let mut state = page_with_frame(&network, &format!("{attribute} src='{target}'"), false);

        if credentialless {
            assert!(sent_requests(&network).is_empty());
            assert!(frame(&mut state).is_error_document());
        } else {
            assert_eq!(sent_requests(&network), [format!("GET {target}")]);
        }
        state.iframes.destroy_all(&mut state.pipeline.dom);
    }
}

#[test]
fn a_frame_whose_broker_cannot_be_started_has_no_network() {
    assert!(FrameNetwork::own(&silent(), || Err(std::io::Error::other("no thread"))).is_err());
}

#[test]
fn the_tab_retires_existing_and_late_credentialless_frames() {
    let process = elidex_net::broker::spawn_network_process(crate::net_test_support::client(true));
    let (owner, handle) = process.create_root();
    let root = Rc::new(handle);
    let attributes = "credentialless srcdoc='<p>x</p>'";
    let mut existing = page_with_frame(&root, attributes, false);
    assert!(frame(&mut existing).network_handle.send(MESSAGE));
    let (mut late, _browser) =
        build_test_content_state_with_network("<body></body>", base(), &root);
    owner.end();
    load(&mut late, attributes);
    let existing_closed = !frame(&mut existing)
        .network_handle
        .create_sibling_handle()
        .send(MESSAGE);
    assert!(existing_closed);
    assert!(late.iframes.is_empty());
    assert!(late.iframes.take_changes().is_empty());
}

#[derive(Clone, Copy)]
pub(super) enum StartFailure {
    Spawn,
    Activate,
}

thread_local! {
    pub(super) static FAIL_NEXT: std::cell::Cell<Option<StartFailure>> = const { std::cell::Cell::new(None) };
}

/// Drop the actual body (including the receiving endpoint) before returning
/// the handle. No race between Activate and a child that is about to exit.
pub(super) fn spawn_frame(
    body: impl FnOnce() + Send + 'static,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    match FAIL_NEXT.take() {
        Some(StartFailure::Spawn) => Err(std::io::Error::other("no frame thread")),
        Some(StartFailure::Activate) => {
            drop(body);
            elidex_plugin::try_spawn_script_thread(|| {})
        }
        None => elidex_plugin::try_spawn_script_thread(body),
    }
}

#[test]
fn a_refused_thread_leaves_one_local_document_and_can_retry() {
    check_failed_start(StartFailure::Spawn);
}

#[test]
fn a_lost_receiver_leaves_one_local_document_and_can_retry() {
    check_failed_start(StartFailure::Activate);
}

fn check_failed_start(failure: StartFailure) {
    let first = url("https://other.example/first");
    let next = url("https://other.example/retry");
    let network = crate::net_test_support::pages_handle(
        &[std::slice::from_ref(&first), std::slice::from_ref(&next)],
        "<p>child</p>",
    );
    let mut state = page_with_frame(&network, "", false);
    let entity = iframe_entity(&state);
    let id = state.pipeline.dom.iframe_navigable(entity).unwrap();
    let _ = state.iframes.take_changes();
    let references = Arc::strong_count(&state.pipeline.transition_generation);
    FAIL_NEXT.set(Some(failure));
    navigate_iframe(&mut state, entity, &first);
    assert!(FAIL_NEXT.take().is_none());
    assert_eq!(state.iframes.len(), 1);
    let document = frame(&mut state);
    assert!(document.is_error_document());
    assert!(document.broker_keepalive.is_none());
    assert!(!document.network_handle.send(MESSAGE));
    let list = Arc::clone(&document.display_list);
    assert_eq!(
        Arc::strong_count(&state.pipeline.transition_generation),
        references
    );
    let changes = state.iframes.take_changes();
    assert!(changes.iter().all(|(target, _)| target == &id));
    let (shown, ended) = changes.split_last().unwrap();
    assert!(matches!(&shown.1, FrameChange::Shows(actual) if Arc::ptr_eq(actual, &list)));
    assert_eq!(
        ended.len(),
        if matches!(failure, StartFailure::Spawn) {
            1
        } else {
            2
        }
    );
    assert!(ended
        .iter()
        .all(|(_, change)| matches!(change, FrameChange::Ended)));
    assert_eq!(sent_requests(&network), [format!("GET {first}")]);
    navigate_iframe(&mut state, entity, &next);
    let entry = state.iframes.get(entity).unwrap();
    assert_eq!(entry.navigable.as_ref(), Some(&id));
    assert!(matches!(entry.handle, IframeHandle::OutOfProcess(_)));
    assert_eq!(sent_requests(&network), [format!("GET {next}")]);
    state.iframes.destroy_all(&mut state.pipeline.dom);
    assert!(state.iframes.is_empty());
}

pub(in crate::content) fn make_out_of_process_entry(
    loaded: elidex_navigation::LoadedDocument,
    state: crate::PreEvalFrameState,
    device_facts: crate::ipc::DeviceFacts,
    transition_generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    parent_origin: elidex_plugin::SecurityOrigin,
) -> IframeEntry {
    super::load::try_make_out_of_process_entry(
        loaded,
        state,
        elidex_plugin::Size::new(
            crate::DEFAULT_VIEWPORT_WIDTH,
            crate::DEFAULT_VIEWPORT_HEIGHT,
        ),
        device_facts,
        transition_generation,
        crate::DocumentInput::offline(),
        parent_origin,
    )
    .unwrap()
}

#[test]
fn reattaching_during_a_load_preserves_the_new_connection_and_its_picture() {
    let mut state = page_with_frame(&silent(), "id='child'", false);
    let entity = iframe_entity(&state);
    let old = state.pipeline.dom.iframe_navigable(entity).unwrap();
    let data = (*state
        .pipeline
        .dom
        .world()
        .get::<&elidex_ecs::IframeData>(entity)
        .unwrap())
    .clone();
    eval(
        &mut state.pipeline,
        "const e = document.getElementById('child'); e.remove(); document.body.appendChild(e);",
    );
    assert!(rescan_iframes_by_diff(&mut state));
    let current = state.pipeline.dom.iframe_navigable(entity).unwrap();
    assert_ne!(old, current);
    let picture = Arc::clone(&frame(&mut state).display_list);
    let _ = state.iframes.take_changes();

    super::lifecycle::finish_load(
        &mut state,
        entity,
        old,
        &data,
        Some(|| panic!("published the old response")),
    );

    assert_eq!(
        state.iframes.get(entity).unwrap().navigable.as_ref(),
        Some(&current)
    );
    assert!(Arc::ptr_eq(&picture, &frame(&mut state).display_list));
    assert!(state.iframes.take_changes().is_empty());
}

mod encoding;
