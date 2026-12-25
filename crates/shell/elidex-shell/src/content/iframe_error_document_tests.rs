//! The error document of a frame (HTML §7.4.5, §7.5.7): what a frame shows when
//! its load fails, its response refuses framing, or it is nested too deep.

use std::rc::Rc;

use elidex_net::broker::{spawn_network_process, NetworkHandle};
use elidex_net::{NetClient, NetClientConfig, TransportConfig};
use elidex_plugin::{SandboxingFlagSet, SecurityOrigin};
use elidex_script_session::HostDriver;

use super::iframe::{self, IframeToBrowser};
use super::test_support::{
    base, build_test_content_state_with_url, capture_routes, eval, fire_frame_loads,
    in_process_entry, probe_body_attr, url,
};
use super::ContentState;
use crate::net_test_support::{page_with_headers, sent_requests};
use crate::pipeline::error_document::error_text;

/// Adds an `<iframe src>` to the document of `state` and loads it. The body's
/// `data-log` lists the `load` and `error` events of the element.
pub(super) fn load_frame(state: &mut ContentState, src: &str) {
    load_frame_with(state, src, "");
}

/// [`load_frame`] with a script that sets up the element `f` before its load.
pub(super) fn load_frame_with(state: &mut ContentState, src: &str, setup: &str) {
    eval(
        &mut state.pipeline,
        &format!(
            "let f = document.createElement('iframe');
             let log = (e) => document.body.setAttribute('data-log',
                 (document.body.getAttribute('data-log') || '') + e.type + ';');
             f.addEventListener('load', log);
             f.addEventListener('error', log);
             {setup}
             f.src = '{src}';
             document.body.appendChild(f);"
        ),
    );
    assert!(iframe::rescan_iframes_by_diff(state));
    fire_frame_loads(state);
}

/// What a page can tell about the frame, and the frame's own origin and URL.
pub(super) fn observed(state: &ContentState) -> (Option<String>, String, Option<String>) {
    let frame = &in_process_entry(state).pipeline;
    let origin = match frame.runtime.origin() {
        SecurityOrigin::Opaque(_) => "opaque".to_owned(),
        tuple @ SecurityOrigin::Tuple { .. } => tuple.serialize(),
    };
    (
        probe_body_attr(&state.pipeline, "data-log"),
        origin,
        frame.url.as_ref().map(url::Url::to_string),
    )
}

/// `load` once, `error` never, an opaque origin, no URL.
pub(super) fn error_document() -> (Option<String>, String, Option<String>) {
    (Some("load;".to_owned()), "opaque".to_owned(), None)
}

#[track_caller]
fn assert_refused(name: &str, value: &str) {
    let child = url("https://child.example/page");
    let (mut state, _browser) = build_test_content_state_with_url("<body></body>", base());
    state.pipeline.network_handle =
        page_with_headers(&child, &[(name, value)], "<div id=\"x\"></div>");
    load_frame(&mut state, child.as_str());
    assert_eq!(observed(&state), error_document());
    let frame = &in_process_entry(&state).pipeline;
    assert_eq!(
        error_text(frame),
        "The page of child.example does not allow other pages to show it in a frame."
    );
    assert!(frame.dom.find_by_id(frame.document, "x").is_none());
}

#[test]
fn frame_refused_by_x_frame_options_shows_an_error_document() {
    assert_refused("x-frame-options", "DENY");
}

#[test]
fn frame_refused_by_frame_ancestors_shows_an_error_document() {
    assert_refused("content-security-policy", "frame-ancestors 'none'");
}

/// Loads `src` through a network process that serves `client`. The frame says `text`.
#[track_caller]
fn assert_load_fails(client: NetClient, src: &str, text: &str) {
    let process = spawn_network_process(client);
    let (mut state, _browser) = build_test_content_state_with_url("<body></body>", base());
    state.pipeline.network_handle = Rc::new(process.create_renderer_handle());
    load_frame(&mut state, src);
    assert_eq!(observed(&state), error_document());
    assert_eq!(error_text(&in_process_entry(&state).pipeline), text);
}

const UNSUPPORTED: &str = "The page could not be loaded: this kind of address is not supported.";
const NO_ANSWER: &str = "The page of 127.0.0.1 could not be loaded: there was no answer.";

pub(super) fn client(allow_private_ips: bool) -> NetClient {
    NetClient::with_config(NetClientConfig {
        transport: TransportConfig {
            allow_private_ips,
            ..Default::default()
        },
        ..Default::default()
    })
}

#[test]
fn data_url_frame_shows_an_error_document() {
    assert_load_fails(client(false), "data:text/html,<p>x</p>", UNSUPPORTED);
}

#[test]
fn blob_url_frame_shows_an_error_document() {
    assert_load_fails(
        client(false),
        "blob:https://example.com/7c1a6a3e-3f43-4a0e-9d0c-0d6f3f7f6a11",
        UNSUPPORTED,
    );
}

#[test]
fn file_url_frame_shows_an_error_document() {
    assert_load_fails(client(false), "file:///tmp/page.html", UNSUPPORTED);
}

/// A local URL that no server listens on.
fn unserved_url() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}/", listener.local_addr().unwrap())
}

#[test]
fn frame_at_a_blocked_address_shows_an_error_document() {
    assert_load_fails(client(false), &unserved_url(), NO_ANSWER);
}

#[test]
fn frame_with_a_refused_connection_shows_an_error_document() {
    assert_load_fails(client(true), &unserved_url(), NO_ANSWER);
}

#[test]
fn frame_at_the_nesting_limit_shows_an_error_document() {
    let child = url("https://example.com/child");
    let (mut state, _browser) = build_test_content_state_with_url("<body></body>", base());
    state.pipeline.network_handle = page_with_headers(&child, &[], "<div id=\"x\"></div>");
    state
        .pipeline
        .runtime
        .set_iframe_depth(elidex_plugin::MAX_IFRAME_DEPTH - 1);
    load_frame(&mut state, child.as_str());
    assert_eq!(observed(&state), error_document());
    assert_eq!(
        error_text(&in_process_entry(&state).pipeline),
        "The page of example.com was not loaded: too many frames are inside each other."
    );
    assert!(state
        .pipeline
        .network_handle
        .drain_recorded_requests()
        .is_empty());
}

/// The URL that [`assert_failed_navigation`] navigates to.
pub(super) fn navigation_target() -> url::Url {
    url("https://child.example/next")
}

/// Navigates a frame, through the frame thread's handler, to
/// [`navigation_target`]. The parent's origin is that of [`base`], and `network`
/// gives no response or one that refuses framing; the frame then says `text`.
#[track_caller]
pub(super) fn assert_failed_navigation(
    network: &Rc<NetworkHandle>,
    sandbox_flags: SandboxingFlagSet,
    credentialless: bool,
    text: &str,
) {
    let target = navigation_target();
    let referrer = Some(base());
    let (mut state, _browser) =
        build_test_content_state_with_url("<div id='old'></div>", url("https://child.example/"));
    let frame = &mut state.pipeline;
    frame.runtime.set_sandbox_flags(sandbox_flags);
    frame.runtime.set_iframe_depth(3);
    frame.credentialless = credentialless;
    frame.referrer.clone_from(&referrer);
    let old_generation = frame.generation;
    let old_origin = frame.runtime.origin();
    let activation = crate::DocumentActivation::new(false);
    let (parent, child) = crate::ipc::channel_pair();

    iframe::thread::handle_navigate(
        frame,
        &target,
        activation,
        &child,
        &capture_routes().0,
        &SecurityOrigin::from_url(&base()),
        |url, viewport, grant, inputs| {
            crate::document_activation::build_url_with_handle(
                url,
                viewport,
                grant,
                inputs,
                Rc::clone(network),
                std::sync::Arc::default(),
            )
        },
    );

    assert_eq!(sent_requests(network), [format!("GET {target}")]);
    assert!(frame.dom.find_by_id(frame.document, "old").is_none());
    assert_eq!(frame.generation, activation.generation);
    assert_ne!(frame.generation, old_generation);
    assert!(!frame.is_visible());
    let origin = frame.runtime.origin();
    assert!(matches!(origin, SecurityOrigin::Opaque(_)), "{origin:?}");
    assert_ne!(origin, old_origin);
    assert_eq!(error_text(frame), text);
    assert_eq!(frame.runtime.sandbox_flags(), sandbox_flags);
    assert_eq!(frame.runtime.iframe_depth(), 3);
    assert_eq!(frame.credentialless, credentialless);
    assert_eq!(frame.referrer, referrer);
    assert!(matches!(
        parent.try_recv(),
        Ok(IframeToBrowser::DisplayListReady { .. })
    ));
    assert!(matches!(
        parent.try_recv(),
        Ok(IframeToBrowser::DocumentLoaded(generation)) if generation == activation.generation
    ));
    assert!(parent.try_recv().is_err());
}

/// What a frame says when [`navigation_target`] does not answer.
const TARGET_NO_ANSWER: &str =
    "The page of child.example could not be loaded: there was no answer.";

fn no_responses() -> Rc<NetworkHandle> {
    Rc::new(NetworkHandle::mock_with_responses(Vec::new()))
}

#[test]
fn failed_navigation_of_a_frame_replaces_its_document() {
    assert_failed_navigation(
        &no_responses(),
        SandboxingFlagSet::unsandboxed(),
        false,
        TARGET_NO_ANSWER,
    );
}

#[test]
fn failed_navigation_of_a_sandboxed_credentialless_frame_keeps_the_frame_facts() {
    assert_failed_navigation(
        &no_responses(),
        elidex_plugin::parse_sandboxing_directive("allow-scripts"),
        true,
        TARGET_NO_ANSWER,
    );
}

/// `srcdoc`, `about:blank`, no `src` and a `src` that does not parse make no
/// request and have the parent's origin.
#[test]
fn srcdoc_and_blank_frames_have_the_origin_of_the_parent() {
    for attributes in [
        "srcdoc='<p>x</p>'",
        "src='about:blank'",
        "",
        "src='http://['",
    ] {
        let (mut state, _browser) = build_test_content_state_with_url("<body></body>", base());
        state.pipeline.network_handle = no_responses();
        eval(
            &mut state.pipeline,
            &format!("document.body.innerHTML = \"<iframe {attributes}></iframe>\";"),
        );
        assert!(iframe::rescan_iframes_by_diff(&mut state));
        assert_eq!(
            in_process_entry(&state).pipeline.runtime.origin(),
            state.pipeline.runtime.origin(),
            "{attributes}"
        );
        assert!(
            state
                .pipeline
                .network_handle
                .drain_recorded_requests()
                .is_empty(),
            "{attributes}"
        );
    }
}
