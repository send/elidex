//! The framing check of a document in a frame (HTML §7.7, CSP3 §6.4.2.1). It runs on the
//! response, before the document is made, so a refused document causes no request for
//! its style sheets, scripts and images (HTML §7.4.5).

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use elidex_net::broker::{spawn_network_process, NetworkHandle};
use elidex_plugin::{SandboxingFlagSet, SecurityOrigin};
use elidex_script_session::HostDriver;

use super::iframe::IframeHandle;
use super::iframe_error_document_tests::{
    assert_failed_navigation, client, error_document, load_frame, load_frame_with,
    navigation_target, observed,
};
use super::test_support::{
    base, build_test_content_state_with_url, iframe_entity, in_process_entry, url,
};
use super::ContentState;
use crate::net_test_support::{
    page_with_headers, requests_of_resource_page, sent_requests, RESOURCE_PAGE,
};

/// Loads a frame at `page`, served as a [`RESOURCE_PAGE`] with `headers`, in a
/// document at [`base`]. `sandbox` is the attribute's value.
fn framed(
    page: &url::Url,
    headers: &[(&str, &str)],
    sandbox: Option<&str>,
) -> (ContentState, Rc<NetworkHandle>) {
    framed_by(SecurityOrigin::from_url(&base()), page, headers, sandbox)
}

/// [`framed`] in a document at [`base`] whose origin is `parent_origin`.
fn framed_by(
    parent_origin: SecurityOrigin,
    page: &url::Url,
    headers: &[(&str, &str)],
    sandbox: Option<&str>,
) -> (ContentState, Rc<NetworkHandle>) {
    let (mut state, _browser) = build_test_content_state_with_url("<body></body>", base());
    state.pipeline.runtime.set_origin(parent_origin);
    let network = page_with_headers(page, headers, RESOURCE_PAGE);
    state.pipeline.network_handle = Rc::clone(&network);
    let setup = sandbox.map_or(String::new(), |value| {
        format!("f.setAttribute('sandbox', '{value}');")
    });
    load_frame_with(&mut state, page.as_str(), &setup);
    (state, network)
}

/// The frame shows an error document and only `page` was requested.
#[track_caller]
fn assert_refused(page: &url::Url, headers: &[(&str, &str)], sandbox: Option<&str>) {
    let (state, network) = framed(page, headers, sandbox);
    assert_eq!(sent_requests(&network), [format!("GET {page}")]);
    assert_eq!(observed(&state), error_document());
    let frame = &in_process_entry(&state).pipeline;
    assert!(frame.dom.find_by_id(frame.document, "x").is_none());
}

fn same_origin_page() -> url::Url {
    url("https://example.com/page")
}

fn cross_origin_page() -> url::Url {
    url("https://child.example/page")
}

#[test]
fn frame_refused_by_frame_ancestors_requests_only_the_document() {
    let headers = [("Content-Security-Policy", "frame-ancestors 'none'")];
    assert_refused(&cross_origin_page(), &headers, None);
}

#[test]
fn frame_refused_by_x_frame_options_requests_only_the_document() {
    assert_refused(
        &cross_origin_page(),
        &[("X-Frame-Options", "SAMEORIGIN")],
        None,
    );
}

#[test]
fn frame_refused_by_two_x_frame_options_lines_requests_only_the_document() {
    let headers = [
        ("X-Frame-Options", "SAMEORIGIN"),
        ("X-Frame-Options", "foo"),
    ];
    assert_refused(&same_origin_page(), &headers, None);
}

#[test]
fn frame_refused_by_the_second_policy_of_a_line_requests_only_the_document() {
    let headers = [(
        "Content-Security-Policy",
        "default-src 'self', frame-ancestors 'none'",
    )];
    assert_refused(&same_origin_page(), &headers, None);
}

/// `SAMEORIGIN` compares the parent with the origin the document will have, which
/// is opaque in this sandbox.
#[test]
fn sameorigin_refuses_a_frame_sandboxed_into_an_opaque_origin() {
    assert_refused(
        &same_origin_page(),
        &[("X-Frame-Options", "SAMEORIGIN")],
        Some("allow-scripts"),
    );
}

#[test]
fn sameorigin_allows_a_sandboxed_frame_that_keeps_its_origin() {
    let page = same_origin_page();
    let (state, network) = framed(
        &page,
        &[("X-Frame-Options", "SAMEORIGIN")],
        Some("allow-scripts allow-same-origin"),
    );
    let frame = &in_process_entry(&state).pipeline;
    assert!(frame.dom.find_by_id(frame.document, "x").is_some());
    assert_eq!(sent_requests(&network), requests_of_resource_page(&page));
}

/// The origin of a sandboxed document is opaque, whatever its URL is.
#[test]
fn sameorigin_refuses_a_frame_in_a_document_with_an_opaque_origin() {
    let page = same_origin_page();
    let (state, network) = framed_by(
        SecurityOrigin::opaque(),
        &page,
        &[("X-Frame-Options", "SAMEORIGIN")],
        None,
    );
    assert_eq!(sent_requests(&network), [format!("GET {page}")]);
    assert_eq!(observed(&state), error_document());
}

/// The origin of a document can be another one than its URL's, as in a `srcdoc` frame.
#[test]
fn sameorigin_allows_a_frame_with_the_origin_of_the_document_it_is_in() {
    let page = cross_origin_page();
    let (state, network) = framed_by(
        SecurityOrigin::from_url(&page),
        &page,
        &[("X-Frame-Options", "SAMEORIGIN")],
        None,
    );
    let frame = &in_process_entry(&state).pipeline;
    assert!(frame.dom.find_by_id(frame.document, "x").is_some());
    assert_eq!(sent_requests(&network), requests_of_resource_page(&page));
}

/// `'self'` is the origin of the URL, not the opaque origin of the document
/// (CSP3 §2.2.2 step 4).
#[test]
fn frame_ancestors_self_allows_a_frame_sandboxed_into_an_opaque_origin() {
    let page = same_origin_page();
    let (state, network) = framed(
        &page,
        &[("Content-Security-Policy", "frame-ancestors 'self'")],
        Some("allow-scripts"),
    );
    // An allowed document whose origin is not the parent's has a thread of its own.
    let entry = state.iframes.get(iframe_entity(&state)).unwrap();
    assert!(matches!(entry.handle, IframeHandle::OutOfProcess(_)));
    assert_eq!(sent_requests(&network), requests_of_resource_page(&page));
}

/// `X-Frame-Options` is not read when a policy has `frame-ancestors` (HTML §7.7
/// step 2). Each request is a plain GET, in the order of the document.
#[test]
fn allowed_frame_loads_and_requests_its_resources_in_order() {
    let page = same_origin_page();
    let (state, network) = framed(
        &page,
        &[
            (
                "Content-Security-Policy",
                "frame-ancestors https://example.com",
            ),
            ("X-Frame-Options", "DENY"),
        ],
        None,
    );
    let frame = &in_process_entry(&state).pipeline;
    assert_eq!(frame.url.as_ref(), Some(&page));
    assert!(frame.dom.find_by_id(frame.document, "x").is_some());
    let requests: Vec<_> = network
        .drain_recorded_requests()
        .into_iter()
        .map(|r| (r.method, r.url.to_string(), r.headers, r.body.to_vec()))
        .collect();
    let get = |url: &str| ("GET".to_owned(), url.to_owned(), Vec::new(), Vec::new());
    assert_eq!(
        requests,
        [
            get("https://example.com/page"),
            get("https://example.com/a.css"),
            get("https://example.com/a.js"),
            get("https://example.com/a.png"),
        ]
    );
}

/// The response has the origin of the document it replaces, not the parent's.
#[test]
fn refused_navigation_of_a_frame_replaces_its_document() {
    let network = page_with_headers(
        &navigation_target(),
        &[("X-Frame-Options", "SAMEORIGIN")],
        RESOURCE_PAGE,
    );
    assert_failed_navigation(
        &network,
        SandboxingFlagSet::unsandboxed(),
        false,
        "The page of child.example does not allow other pages to show it in a frame.",
    );
}

/// The requests of all servers of one test, in order: `<server> <request line>`.
type Log = Arc<Mutex<Vec<String>>>;

/// Starts an HTTP server on a local port, which answers every request with one
/// response until the test process ends, and returns its URL. `head` is the status
/// line and the header lines, each with its CRLF.
fn serve(name: &'static str, log: &Log, head: String, body: &'static str) -> url::Url {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = url(&format!("http://{}/", listener.local_addr().unwrap()));
    let log = Arc::clone(log);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let Some(line) = request_line(&mut stream) else {
                continue;
            };
            log.lock().unwrap().push(format!("{name} {line}"));
            let length = body.len();
            let _ = write!(
                stream,
                "{head}Content-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
        }
    });
    url
}

/// Reads one request head. `None` if the connection closes before its end.
fn request_line(stream: &mut TcpStream) -> Option<String> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).ok()? == 0 {
            return None;
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap();
    head.lines().next().map(str::to_owned)
}

/// The check uses the URL after the redirect, which is not the parent's origin.
#[test]
fn frame_redirected_to_another_origin_is_checked_against_the_final_url() {
    let log = Log::default();
    let other = serve(
        "other",
        &log,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nX-Frame-Options: SAMEORIGIN\r\n".into(),
        RESOURCE_PAGE,
    );
    let location = other.join("page").unwrap();
    let parent = serve(
        "parent",
        &log,
        format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\n"),
        "",
    );
    let process = spawn_network_process(client(true));
    let (mut state, _browser) = build_test_content_state_with_url("<body></body>", parent.clone());
    state.pipeline.network_handle = Rc::new(process.create_renderer_handle());

    load_frame(&mut state, parent.join("hop").unwrap().as_str());

    assert_eq!(
        *log.lock().unwrap(),
        ["parent GET /hop HTTP/1.1", "other GET /page HTTP/1.1"]
    );
    assert_eq!(observed(&state), error_document());
}

#[test]
fn refused_response_stores_its_cookies() {
    let log = Log::default();
    let server = serve(
        "server",
        &log,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nSet-Cookie: a=1\r\n\
         Content-Security-Policy: frame-ancestors 'none'\r\n"
            .into(),
        RESOURCE_PAGE,
    );
    let process = spawn_network_process(client(true));
    let (mut state, _browser) = build_test_content_state_with_url("<body></body>", base());
    state.pipeline.network_handle = Rc::new(process.create_renderer_handle());

    load_frame(&mut state, server.as_str());

    assert_eq!(*log.lock().unwrap(), ["server GET / HTTP/1.1"]);
    assert_eq!(observed(&state), error_document());
    assert_eq!(
        process.cookie_jar().cookie_header_for_url(&server),
        Some("a=1".to_owned())
    );
}
