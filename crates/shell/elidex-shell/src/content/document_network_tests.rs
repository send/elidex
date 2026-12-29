//! Each document has its own receiver of network events: its `NetworkHandle`, a client
//! of its own at the broker.

use std::rc::Rc;

use elidex_net::broker::{NetworkHandle, NetworkToRenderer};
use elidex_net::ws::WsEvent;

use super::iframe::{run_frame_turn, IframeHandle};
use super::test_support::{
    base, build_test_content_state_with_network, iframe_entity, probe_body_attr, send, settle, url,
};
use super::ContentState;
use crate::ipc::BrowserToContent;
use crate::PipelineResult;

/// Which of the two documents on the content thread.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Of {
    Parent,
    Frame,
}

/// Both orders in which the two documents can take their turns.
const ORDERS: [[Of; 2]; 2] = [[Of::Parent, Of::Frame], [Of::Frame, Of::Parent]];

fn document(state: &mut ContentState, of: Of) -> &mut PipelineResult {
    if of == Of::Parent {
        return &mut state.pipeline;
    }
    let element = iframe_entity(state);
    match &mut state.iframes.get_mut(element).unwrap().handle {
        IframeHandle::InProcess(frame) => &mut frame.pipeline,
        IframeHandle::OutOfProcess(_) => panic!("the frame has its own thread"),
    }
}

/// One turn of the document, as the loop runs it.
fn run_turn(state: &mut ContentState, of: Of) {
    let pipeline = document(state, of);
    match of {
        Of::Parent => {
            pipeline.pump_host_turn();
        }
        Of::Frame => {
            run_frame_turn(pipeline);
        }
    }
}

fn log(state: &mut ContentState, of: Of) -> Option<String> {
    probe_body_attr(document(state, of), "data-log")
}

fn text_response(at: &url::Url, body: &'static str) -> elidex_net::Response {
    elidex_net::Response {
        status: 200,
        headers: vec![("content-type".into(), "text/html".into())],
        body: body.into(),
        url: at.clone(),
        version: elidex_net::HttpVersion::H1,
        url_list: vec![at.clone()],
        encoded_size: None,
        status_message: std::borrow::Cow::Borrowed(&[]),
        is_redirect_tainted: false,
    }
}

fn mock(answers: &[(&str, &'static str)]) -> Rc<NetworkHandle> {
    let answers = answers
        .iter()
        .map(|(at, body)| (url(at), Ok(text_response(&url(at), body))))
        .collect();
    Rc::new(NetworkHandle::mock_with_responses(answers))
}

/// Opens a socket, and appends each message of it to the body's `data-log`.
const SOCKET: &str = "<body><script>
    const socket = new WebSocket('wss://example.com/socket');
    socket.onmessage = (e) => document.body.setAttribute('data-log',
        (document.body.getAttribute('data-log') || '') + e.data + ';');
</script></body>";

/// Puts the events of the first socket of a document into `handle`: it opens and gets
/// `text`.
fn arrive(handle: &NetworkHandle, text: &str) {
    let connected = WsEvent::Connected {
        protocol: String::new(),
        extensions: String::new(),
    };
    handle.rebuffer_events(vec![
        NetworkToRenderer::WebSocketEvent(0, connected),
        NetworkToRenderer::WebSocketEvent(0, WsEvent::TextMessage(text.to_owned())),
    ]);
}

#[test]
fn the_parent_and_a_frame_each_get_the_answer_to_their_own_fetch() {
    let fetching = |path: &str| {
        format!(
            "<body><script>
                fetch('https://example.com/{path}').then((r) => r.text())
                    .then((text) => document.body.setAttribute('data-log', text));
            </script></body>"
        )
    };
    for order in ORDERS {
        let network = mock(&[
            ("https://example.com/parent", "for the parent"),
            ("https://example.com/frame", "for the frame"),
        ]);
        let html = format!(
            "{}<iframe srcdoc=\"{}\"></iframe>",
            fetching("parent"),
            fetching("frame")
        );
        let (mut state, _browser) = build_test_content_state_with_network(&html, base(), &network);

        let mut got = Vec::new();
        for of in order {
            run_turn(&mut state, of);
            got.push([Of::Parent, Of::Frame].map(|of| log(&mut state, of)));
        }

        let (parent, frame) = (
            Some("for the parent".to_owned()),
            Some("for the frame".to_owned()),
        );
        let after_one = match order[0] {
            Of::Parent => [parent.clone(), None],
            Of::Frame => [None, frame.clone()],
        };
        assert_eq!(got, [after_one, [parent, frame]], "{order:?}");
    }
}

#[test]
fn the_parent_and_a_frame_each_get_the_messages_of_their_own_socket() {
    for order in ORDERS {
        let html = format!("{SOCKET}<iframe srcdoc=\"{SOCKET}\"></iframe>");
        let (mut state, _browser) =
            build_test_content_state_with_network(&html, base(), &mock(&[]));
        arrive(&document(&mut state, Of::Parent).network_handle, "parent");
        arrive(&document(&mut state, Of::Frame).network_handle, "frame");

        for of in order {
            run_turn(&mut state, of);
        }

        assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("parent;"));
        assert_eq!(log(&mut state, Of::Frame).as_deref(), Some("frame;"));
    }
}

/// The navigation cancels what the old document asked for. What still arrives for it is
/// not an event of the new document, whose first socket has the same number.
#[test]
fn a_navigation_ends_the_requests_of_the_old_document() {
    const NEXT: &str = "https://example.com/next";
    let old_page = format!("{SOCKET}<script>fetch('/slow');</script>");
    let (mut state, _browser) =
        build_test_content_state_with_network(&old_page, base(), &mock(&[(NEXT, SOCKET)]));
    state.nav_controller.push(base());
    let old = Rc::clone(&state.pipeline.network_handle);
    let _ = old.drain_recorded_outgoing();

    send(&mut state, BrowserToContent::Navigate(url(NEXT)));
    settle(&mut state);

    assert_eq!(state.pipeline.url, Some(url(NEXT)));
    let kinds: Vec<_> = old
        .drain_recorded_outgoing()
        .iter()
        .map(|message| message.split(['(', ' ']).next().unwrap().to_owned())
        .collect();
    assert_eq!(kinds, ["CancelFetch", "WebSocketClose", "WebSocketOpen"]);

    arrive(&old, "old");
    run_turn(&mut state, Of::Parent);
    assert_eq!(log(&mut state, Of::Parent), None);

    arrive(&state.pipeline.network_handle, "new");
    run_turn(&mut state, Of::Parent);
    assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("new;"));
}

#[test]
fn a_failed_registration_publishes_nothing_and_the_next_navigation_can_retry() {
    use crate::document_activation::REJECT_NEXT;
    use crate::net_test_support::sent_requests;
    use elidex_net::broker::RegistrationError;
    use elidex_script_session::HostDriver;
    const FIRST: &str = "https://example.com/first";
    const NEXT: &str = "https://example.com/next";
    for failure in [RegistrationError::Timeout, RegistrationError::Disconnected] {
        let source = mock(&[
            (
                FIRST,
                "<link rel=stylesheet href='/first.css'><script>fetch('/first.js')</script>",
            ),
            (
                NEXT,
                "<body><script>document.body.setAttribute('data-log','ran')</script>",
            ),
        ]);
        let (mut state, _browser) =
            build_test_content_state_with_network("<body>", base(), &source);
        state.nav_controller.push(base());
        let first = state.pipeline.generation;
        REJECT_NEXT.set(Some(failure));
        send(&mut state, BrowserToContent::Navigate(url(FIRST)));
        assert_eq!(sent_requests(&source), [format!("GET {FIRST}")]);
        let failed = state.pipeline.generation;
        assert_ne!(failed, first);
        assert!(state.pipeline.is_error_document());
        assert!(matches!(
            state.pipeline.runtime.origin(),
            elidex_plugin::SecurityOrigin::Opaque(_)
        ));
        assert!(state
            .pipeline
            .network_handle
            .try_create_sibling_handle()
            .unwrap()
            .is_none());
        send(&mut state, BrowserToContent::Navigate(url(NEXT)));
        assert_eq!(sent_requests(&source), [format!("GET {NEXT}")]);
        assert_ne!(state.pipeline.generation, failed);
        assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("ran"));
        assert!(state.pipeline.retry_source.is_none());
    }
}

#[test]
fn initial_html_runs_once_when_the_owner_installs_the_document() {
    use super::test_support::test_web_storage;
    let source = mock(&[]);
    let viewport = elidex_plugin::Size::new(640., 480.);
    let storage = test_web_storage();
    let pipeline = crate::build_pipeline_interactive_with_network(
        "<body><script>document.body.setAttribute('data-log', (document.body.getAttribute('data-log') || '') + 'ran');</script>",
        "", source.clone(), std::sync::Arc::default(), storage.clone(), viewport, crate::ipc::DeviceFacts::default(),
    );
    let generation = pipeline.generation;
    assert_ne!(pipeline.network_handle.client_id(), source.client_id());
    assert_eq!(probe_body_attr(&pipeline, "data-log"), None);
    let (_browser, content) = crate::ipc::channel_pair();
    let mut state = ContentState::new(
        super::BrowserChannel::new(content, Box::new(|| {})),
        elidex_navigation::NavigationController::new(),
        pipeline,
        storage,
        crate::ipc::ViewportCell::new(viewport),
        0,
        0,
    );
    assert_eq!(state.pipeline.generation, generation);
    assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("ran"));
    state.pipeline.run_initial_scripts();
    assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("ran"));
}

#[test]
fn a_failure_follows_the_navigation_once() {
    use crate::document_activation::REJECT_NEXT;
    use crate::ipc::ContentToBrowser;
    use elidex_net::broker::RegistrationError;
    const NEXT: &str = "https://example.com/next";
    for failure in [
        None,
        Some(RegistrationError::Timeout),
        Some(RegistrationError::Disconnected),
    ] {
        let source = if failure.is_some() {
            mock(&[(NEXT, "<body>")])
        } else {
            mock(&[])
        };
        let (mut state, browser) = build_test_content_state_with_network("<body>", base(), &source);
        state.nav_controller.push(base());
        super::test_support::drain_browser(&browser);
        REJECT_NEXT.set(failure);
        send(&mut state, BrowserToContent::Navigate(url(NEXT)));
        let mut notices = Vec::new();
        while let Ok(message) = browser.try_recv() {
            match message {
                ContentToBrowser::NavigationState { .. } => notices.push("navigation"),
                ContentToBrowser::NavigationFailed { url: failed, .. } => {
                    assert_eq!(failed, url(NEXT));
                    notices.push("failure");
                }
                _ => {}
            }
        }
        assert_eq!(notices, ["navigation", "failure"]);
    }
}

#[test]
fn a_retry_source_has_no_unread_document_replies() {
    use crate::document_activation::{publish_top_level, REJECT_NEXT};
    let source = mock(&[("https://example.com/old", "old"), (base().as_str(), "new")]);
    let _ = source.fetch_async(elidex_net::Request {
        url: url("https://example.com/old"),
        ..Default::default()
    });
    assert!(source.has_events());
    arrive(&source, "old");
    let accepted = elidex_navigation::receive_document(&base(), None, &source)
        .and_then(|response| response.accept(elidex_navigation::Embedding::TopLevel))
        .transpose()
        .unwrap();
    assert!(accepted.is_ok());
    REJECT_NEXT.set(Some(elidex_net::broker::RegistrationError::Timeout));
    let published = publish_top_level(&source, accepted).unwrap();
    let retained = published.retry_source.unwrap();
    assert!(Rc::ptr_eq(&source, &retained));
    assert!(!retained.has_events());
    assert!(retained.drain_events().is_empty());
}

// HTML §4.12.1.1, execute the script element, steps 4, 6 and 8.
#[test]
fn parser_script_events_distinguish_a_throw_from_a_failed_fetch() {
    let (mut state, _browser) = build_test_content_state_with_network("<body>", base(), &mock(&[]));
    let page = url("https://example.com/scripts");
    let html = r#"<!doctype html><body>
        <script>
            const note = x => document.body.setAttribute('data-log',
                (document.body.getAttribute('data-log') || '') + x);
            for (const id of ['ok','bad','empty','invalid']) {
                const s = document.getElementById(id);
                for (const type of ['load','error']) {
                    s.addEventListener(type, () => note(id + type + ':' + (document.currentScript === null) + ';'));
                }
            }
        </script>
        <script id=ok src="/ok.js"></script>
        <script id=bad src="/bad.js"></script>
        <script id=empty src=""></script>
        <script id=invalid src="http://["></script>
        <script>note('end;')</script>"#;
    let resource = |path: &str, status, source| {
        let at = page.join(path).unwrap();
        let mut response = text_response(&at, source);
        response.status = status;
        response.headers[0].1 = "text/javascript".into();
        (at, Ok(response))
    };
    state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(vec![
        (page.clone(), Ok(text_response(&page, html))),
        resource("/ok.js", 200, "note('ran;'); throw 1"),
        resource("/bad.js", 404, "note('wrong;')"),
    ]));
    send(&mut state, BrowserToContent::Navigate(page));
    assert_eq!(
        log(&mut state, Of::Parent).as_deref(),
        Some("ran;okload:true;baderror:true;end;emptyerror:true;invaliderror:true;")
    );
}

#[test]
fn parser_scripts_continue_after_a_navigation_request() {
    use elidex_script_session::HostDriver;
    let html = r"<!doctype html><body>
        <script>location.assign('/next')</script>
        <script>document.body.setAttribute('data-log', 'ran')</script>";
    let (mut state, _browser) = build_test_content_state_with_network(html, base(), &mock(&[]));
    assert!(state.pipeline.runtime.take_pending_navigation().is_some());
    assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("ran"));
}

#[test]
fn parser_script_srcdoc_preparation_errors_follow_scripts_but_messages_still_settle() {
    let html = r#"<!doctype html><iframe srcdoc="<!doctype html><body>
        <script>
          const note = x => document.body.setAttribute('data-log',
              (document.body.getAttribute('data-log') || '') + x);
          const listen = () => note('message;');
          window.addEventListener('message', listen);
          window.postMessage(1, '*');
          for (const id of ['bad', 'empty', 'valid', 'relative']) {
            document.getElementById(id).addEventListener('error', () => note(id + ';'));
          }
        </script>
        <script id=bad src='http://['></script>
        <script id=empty src=''></script>
        <script id=relative src='a.js'></script>
        <script id=valid src='https://example.com/valid.js'></script>
        <script>window.removeEventListener('message', listen); note('last;')</script>
        "></iframe>"#;
    let (mut state, _browser) = build_test_content_state_with_network(html, base(), &mock(&[]));
    assert_eq!(
        log(&mut state, Of::Frame).as_deref(),
        Some("message;last;bad;empty;")
    );
}

#[test]
fn parser_script_fetch_failure_fires_error_without_an_extra_message_turn() {
    let (mut state, _browser) = build_test_content_state_with_network("<body>", base(), &mock(&[]));
    let page = url("https://example.com/scripts");
    let html = r#"<!doctype html><body>
        <script>
          const note = x => document.body.setAttribute('data-log',
              (document.body.getAttribute('data-log') || '') + x);
          const listen = e => {
            note(e.data + ';');
            if (e.data === 1) window.postMessage(2, '*');
          };
          window.addEventListener('message', listen);
          window.postMessage(1, '*');
          document.getElementById('bad').addEventListener('error', () => note('error;'));
        </script>
        <script id=bad src="/bad.js"></script>
        <script>window.removeEventListener('message', listen); note('last;')</script>"#;
    let bad = page.join("/bad.js").unwrap();
    let mut response = text_response(&bad, "");
    response.status = 404;
    state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(vec![
        (page.clone(), Ok(text_response(&page, html))),
        (bad, Ok(response)),
    ]));
    send(&mut state, BrowserToContent::Navigate(page));
    assert_eq!(
        log(&mut state, Of::Parent).as_deref(),
        Some("1;error;last;")
    );
}
