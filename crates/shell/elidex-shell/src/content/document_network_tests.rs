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

pub(super) fn text_response(at: &url::Url, body: &'static str) -> elidex_net::Response {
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
        checked_cors: None,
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

#[test]
fn an_empty_parser_batch_does_not_repeat_lifecycle_events() {
    let (mut state, _browser) = build_test_content_state_with_network("<body>", base(), &mock(&[]));
    super::test_support::eval(
        &mut state.pipeline,
        "document.addEventListener('DOMContentLoaded', () => document.body.setAttribute('data-log', 'twice'))",
    );
    state.pipeline.run_initial_scripts();
    assert_eq!(log(&mut state, Of::Parent), None);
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
        Some("ran;okload:true;baderror:true;end;")
    );
    run_turn(&mut state, Of::Parent);
    assert_eq!(
        log(&mut state, Of::Parent).as_deref(),
        Some("ran;okload:true;baderror:true;end;emptyerror:true;invaliderror:true;")
    );
}

// HTML §4.12.1.1, execute the script element, steps 2 and 8.
#[test]
fn parser_results_are_consumed_once_even_when_the_node_document_changes() {
    use elidex_script_element::ReadyScript;
    let (mut state, _browser) = build_test_content_state_with_network("<body>", base(), &mock(&[]));
    let page = url("https://example.com/scripts");
    let html = r#"<!doctype html><body><div id=original></div>
        <script>
            const output = document.getElementById('original');
            globalThis.note = x => output.setAttribute('data-log',
                (output.getAttribute('data-log') || '') + x);
            function watch(id) {
                const s = document.getElementById(id);
                s.addEventListener('load', () => note(id + 'L;'));
                s.addEventListener('error', () => note(id + 'E;'));
                return s;
            }
            watch('async');
            watch('detached').remove();
            const other = new DOMParser().parseFromString('', 'text/html');
            other.adoptNode(watch('away'));
            document.adoptNode(other.adoptNode(watch('back')));
        </script>
        <script defer id=detached src="/detached.js"></script>
        <script defer id=away src="/away.js"></script>
        <script defer id=back src="/back.js"></script>
        <script async id=async src="/async.js"></script>
        <script>note('end;')</script>"#;
    let resource = |path: &str, source| {
        let at = page.join(path).unwrap();
        let mut response = text_response(&at, source);
        response.headers[0].1 = "text/javascript".into();
        (at, Ok(response))
    };
    state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(vec![
        (page.clone(), Ok(text_response(&page, html))),
        resource("/detached.js", "note('D;')"),
        resource("/away.js", "note('A;')"),
        resource("/back.js", "note('B;')"),
        resource("/async.js", "note('X;')"),
    ]));
    send(&mut state, BrowserToContent::Navigate(page));
    assert_eq!(
        state
            .pipeline
            .dom
            .world()
            .query::<&ReadyScript>()
            .iter()
            .count(),
        0
    );
    state.pipeline.run_initial_scripts();
    assert_eq!(
        super::test_support::probe_attr(&state.pipeline, "original", "data-log").as_deref(),
        Some("end;D;detachedL;B;backL;")
    );
    run_turn(&mut state, Of::Parent);
    assert_eq!(
        super::test_support::probe_attr(&state.pipeline, "original", "data-log").as_deref(),
        Some("end;D;detachedL;B;backL;X;asyncL;")
    );
}

#[test]
fn parser_scripts_continue_after_a_navigation_request() {
    let html = r"<!doctype html><body>
        <script>location.assign('/next')</script>
        <script>document.body.setAttribute('data-log', 'ran')</script>";
    let (mut state, _browser) = build_test_content_state_with_network(html, base(), &mock(&[]));
    let page = &mut state.pipeline;
    let asked = elidex_script_session::take_script_request(&mut page.dom, page.document);
    assert_eq!(asked.unwrap().url, "https://example.com/next");
    assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("ran"));
}

#[test]
fn parser_script_srcdoc_errors_wait_until_after_listener_removal() {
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
    assert_eq!(log(&mut state, Of::Frame).as_deref(), Some("last;"));
    run_turn(&mut state, Of::Frame);
    assert_eq!(
        log(&mut state, Of::Frame).as_deref(),
        Some("last;bad;empty;")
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
    assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("error;last;"));
}

// HTML §4.12.1.1. The parser script records the value before it returns,
// so executing the inserted source at the next checkpoint is too late.
#[test]
fn inserted_inline_script_runs_before_append_returns() {
    let html = r#"<body><script>
        const s=document.createElement('script');
        s.textContent="globalThis.ran=1";
        document.body.appendChild(s);
        document.body.setAttribute('data-log',s.isConnected+':'+String(globalThis.ran));
    </script>"#;
    let (mut state, _browser) = build_test_content_state_with_network(html, base(), &mock(&[]));
    assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("true:1"));
}

fn check_inserted_inline_script(before: &str, body: &str, expected: &str) {
    let html = format!(
        r"<!doctype html><body id=page>{before}<script>
        globalThis.note = x => document.body.setAttribute('data-log',
            (document.body.getAttribute('data-log') || '') + x + ';');
        globalThis.make = text => {{
            const s = document.createElement('script');
            s.textContent = text;
            return s;
        }};
        {body}
    </script>"
    );
    let (state, _browser) = build_test_content_state_with_network(&html, base(), &mock(&[]));
    // DOMParser creates another body in the same World.
    let dom = &state.pipeline.dom;
    let body = dom.find_by_id(state.pipeline.document, "page").unwrap();
    let attrs = dom.world().get::<&elidex_ecs::Attributes>(body).unwrap();
    assert_eq!(
        attrs.get("data-log").and_then(|v| v.as_scalar()),
        Some(expected)
    );
}

#[test]
fn inserted_inline_script_keeps_the_outer_stack_and_rechecks_connection() {
    check_inserted_inline_script(
        "",
        r#"
        const outer = document.currentScript;
        globalThis.two = make("note('wrong')");
        globalThis.one = make("note(two.isConnected); two.remove(); note(document.currentScript === one)");
        document.body.append(one,two);
        note(document.currentScript === outer);
        one.remove();
        document.body.append(one);
        queueMicrotask(() => note('first'));
        document.body.append(make("note('a'); document.body.append(make('note(3)')); queueMicrotask(() => note(4))"), make("note('b')"));
        note('outer');
    "#,
        "true;true;true;a;3;b;outer;first;4;",
    );
}

#[test]
fn inserted_inline_script_throws_after_removal_and_restores_the_outer_element() {
    check_inserted_inline_script(
        "",
        r#"
        const outer = document.currentScript;
        const s = make("document.currentScript.remove(); note('ran'); throw 1");
        note(document.body.appendChild(s) === s);
        note(document.currentScript === outer);
        const host = document.createElement('div');
        const shadow = host.attachShadow({mode:'open'});
        shadow.append(make("note(document.currentScript === null)"));
        document.body.append(host);
        shadow.append(make("note(document.currentScript === null)"));
    "#,
        "ran;true;true;true;true;",
    );
}

#[test]
fn inserted_inline_script_runs_parent_once_before_descendants() {
    check_inserted_inline_script(
        "",
        r#"
        const p = make('');
        document.body.append(p);
        p.append("note('parent')", make("note('child')"));
        globalThis.t = make('');
        t.type = 'x';
        document.body.append(t);
        t.append("note('wrong')",make("t.removeAttribute('type'); note('inner')"),document.createComment(''));
        note('last');
    "#,
        "parent;child;inner;last;",
    );
}

#[test]
fn inserted_inline_script_distinguishes_templates_and_inert_fragments() {
    check_inserted_inline_script(
        "<template id=t><script>note('clone')</script></template>",
        r"
        const t = document.getElementById('t');
        document.body.append(t.content.cloneNode(true));
        document.body.append(document.importNode(t.content,true));
        document.body.append(t.content.firstChild);
        const div = document.createElement('div');
        document.body.append(div);
        div.innerHTML = '<script>note(0)<\/script>';
        document.body.append(div.firstChild.cloneNode(true),div.firstChild);
        const d = new DOMParser().parseFromString('<body><script>note(1)<\/script><script><\/script><script type=x>note(3)<\/script>', 'text/html');
        const [a,b,c] = d.body.childNodes;
        b.textContent = 'note(2)';
        c.removeAttribute('type');
        document.body.append(a,b,c);
    ",
        "clone;clone;clone;3;",
    );
}

#[test]
fn inserted_inline_script_runs_before_outer_reactions() {
    check_inserted_inline_script(
        "",
        r#"
        customElements.define('x-test',class extends HTMLElement {
            static get observedAttributes() { return ['a'] }
            connectedCallback() { note(this.id) }
            attributeChangedCallback() { note('attr') }
        });
        globalThis.x = document.createElement('x-test');
        x.id='x';
        globalThis.y = document.createElement('x-test');
        y.id='y';
        document.body.append(x,make("document.body.append(y);note('after-y')"),make("x.setAttribute('a','1');note('after-x')"));
        note('outer');
    "#,
        "y;after-y;x;attr;after-x;outer;",
    );
}

#[test]
fn inserted_inline_script_filled_while_detached_runs_after_adoption() {
    check_inserted_inline_script(
        "",
        r"
        const d = new DOMParser().parseFromString('<body><script><\/script>', 'text/html');
        const s = d.body.firstChild;
        s.remove();
        s.textContent = 'note(4)';
        document.body.append(s);
    ",
        "4;",
    );
}

// #11-multi-insert-native-runs-scripts-after-the-last. At present a single
// native observes the final text. DOM §4.2.3 remove step 17 would run the
// old text after removing the comment in each operation.
#[test]
fn inserted_inline_script_currently_observes_only_the_end_of_successive_removals() {
    check_inserted_inline_script(
        "",
        r#"
        function setup() {
            const s = make('');
            s.type = 'x';
            s.append(document.createComment(''),"note('old')");
            document.body.append(s);
            s.removeAttribute('type');
            return s;
        }
        setup().replaceChildren();
        note('between');
        setup().textContent = "note('new')";
    "#,
        "between;new;",
    );
}

#[test]
fn parser_classic_scripts_apply_html_muted_errors() {
    check_classic_script_errors(false);
}

#[test]
fn inserted_classic_scripts_apply_html_muted_errors() {
    check_classic_script_errors(true);
}

fn check_classic_script_errors(inserted: bool) {
    let (mut state, _browser) = build_test_content_state_with_network("<body>", base(), &mock(&[]));
    let page = url("https://example.com/scripts");
    let setup = r"<!doctype html><body>
        <script>
            const note = x => document.body.setAttribute('data-log',
                (document.body.getAttribute('data-log') || '') + x);
            window.addEventListener('unhandledrejection', e => {
                e.preventDefault();
                note(e.reason);
            });
        </script>";
    let scripts = if inserted {
        r"<script>
            for (const path of ['https://other.test/a.js', '/b.js']) {
                const script = document.createElement('script');
                script.setAttribute('src', path);
                document.body.appendChild(script);
            }
        </script>"
    } else {
        r#"<script src="https://other.test/a.js"></script>
        <script src="/b.js"></script>"#
    };
    let mut page_response = text_response(&page, "");
    page_response.body = format!("{setup}{scripts}").into();
    let resource = |path: &str, source| {
        let at = page.join(path).unwrap();
        let mut response = text_response(&at, source);
        response.headers[0].1 = "text/javascript".into();
        (at, Ok(response))
    };
    state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(vec![
        (page.clone(), Ok(page_response)),
        resource("https://other.test/a.js", "note('a'); Promise.reject('1')"),
        resource("/b.js", "note('b'); Promise.reject('2')"),
    ]));
    send(&mut state, BrowserToContent::Navigate(page));
    run_turn(&mut state, Of::Parent);
    run_turn(&mut state, Of::Parent);
    assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("ab2"));
}

#[test]
fn inserted_external_script_fetches_and_runs_in_a_later_turn() {
    let at = url("https://example.com/inserted.js");
    let mut response = text_response(&at, "document.body.setAttribute('data-log','ran')");
    response.headers[0].1 = "text/javascript".into();
    let network = NetworkHandle::mock_with_responses(vec![(at.clone(), Ok(response))]);
    let html = r"<body><script>
        const s=document.createElement('script');
        s.setAttribute('src','/inserted.js');
        document.body.appendChild(s);
        document.body.setAttribute('data-log',s.isConnected+':'+s.getAttribute('src'));
    </script>";
    let (mut state, _browser) = build_test_content_state_with_network(html, base(), &network);
    assert_eq!(
        log(&mut state, Of::Parent).as_deref(),
        Some("true:/inserted.js")
    );
    run_turn(&mut state, Of::Parent);
    let sent = crate::net_test_support::sent_requests(&network);
    assert_eq!(
        (sent, log(&mut state, Of::Parent)),
        (vec![format!("GET {at}")], Some("ran".to_owned()))
    );
}

#[test]
fn inserted_scripts_resolve_against_base_and_consume_the_first_connected_src() {
    let network = mock(&[
        ("https://example.com/assets/one.js", "note('1'); throw 1"),
        ("https://example.com/assets/two.js", "note('2')"),
    ]);
    let html = r#"<base href="https://example.com/assets/"><body><script>
        function note(x) {
            document.body.setAttribute('data-log', (document.body.getAttribute('data-log') || '') + x);
        }
        function add(src) {
            const s = document.createElement('script');
            s.addEventListener('load', () => note('L'));
            s.addEventListener('error', () => note('E'));
            document.body.appendChild(s);
            s.setAttribute('src', src);
            s.setAttribute('src', 'never.js');
            s.removeAttribute('src');
        }
        add('one.js');
        add('missing.js');
        add('two.js');
        add('data:text/javascript,note(3)');
        note('S');
    </script>"#;
    let (mut state, _browser) = build_test_content_state_with_network(html, base(), &network);
    assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("S"));
    run_turn(&mut state, Of::Parent);
    assert_eq!(log(&mut state, Of::Parent).as_deref(), Some("S1LE2L3L"));
    assert_eq!(
        crate::net_test_support::sent_requests(&network),
        [
            "GET https://example.com/assets/one.js",
            "GET https://example.com/assets/missing.js",
            "GET https://example.com/assets/two.js"
        ]
    );
}

#[test]
fn a_parent_and_a_frame_receive_only_their_own_scripts() {
    for order in ORDERS {
        let network = mock(&[
            (
                "https://example.com/parent.js",
                "document.body.setAttribute('data-log','p')",
            ),
            (
                "https://example.com/frame.js",
                "document.body.setAttribute('data-log','f')",
            ),
        ]);
        let insert = |name: &str| {
            format!("<body><script>const s=document.createElement('script');s.setAttribute('src','https://example.com/{name}.js');document.body.appendChild(s);</script>")
        };
        let html = format!(
            "{}<iframe srcdoc=\"{}\"></iframe>",
            insert("parent"),
            insert("frame")
        );
        let (mut state, _browser) = build_test_content_state_with_network(&html, base(), &network);
        for of in order {
            run_turn(&mut state, of);
            assert_eq!(
                log(&mut state, of).as_deref(),
                Some(match of {
                    Of::Parent => "p",
                    Of::Frame => "f",
                })
            );
        }
    }
}

#[test]
fn classic_script_queries_use_the_document_encoding() {
    let (mut state, _browser) = build_test_content_state_with_network("<body>", base(), &mock(&[]));
    let page = url("https://example.com/scripts");
    let html = r#"<body>
        <script src="/a.js?q=&#128512;&amp;x=&#12354;;"></script>
        <script>
            const s = document.createElement('script');
            s.setAttribute('src', '/b.js?q=\uD83D\uDE00&x=\u3042;');
            document.body.appendChild(s);
        </script>"#;
    let mut response = text_response(&page, html);
    response.headers[0].1 = "text/html;charset=Shift_JIS".into();
    let network = Rc::new(NetworkHandle::mock_with_responses(vec![(
        page.clone(),
        Ok(response),
    )]));
    state.pipeline.network_handle = network.clone();
    send(&mut state, BrowserToContent::Navigate(page));
    run_turn(&mut state, Of::Parent);
    let requests = crate::net_test_support::sent_requests(&network);
    for name in ["a", "b"] {
        let expected = format!("GET https://example.com/{name}.js?q=%26%23128512%3B&x=%82%A0;");
        assert!(requests.contains(&expected), "{requests:?}");
    }
}

#[test]
fn linked_stylesheets_apply_and_expose_their_cssom_interfaces() {
    use elidex_net::broker::spawn_network_process;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    let local = TcpListener::bind("127.0.0.1:0").unwrap();
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let page = url(&format!("http://{}/", local.local_addr().unwrap()));
    let remote = format!("http://{}", other.local_addr().unwrap());
    let html = format!(
        r"<!doctype html>
        <link rel=stylesheet href='/a.css'>
        <link rel=stylesheet href='{remote}/b.css'>
        <link rel=stylesheet crossorigin href='{remote}/c.css'>
        <link rel=stylesheet href='/start'>
        <body><script>
        const values = [];
        for (let i=0;i<document.styleSheets.length;++i) {{
            const sheet=document.styleSheets[i];
            try {{ values.push(sheet.cssRules.length); }} catch(e) {{ values.push(e.name); }}
        }}
        values.push(getComputedStyle(document.body).width);
        document.body.setAttribute('data-log', values.join(','));
        </script>"
    );
    let back = page.join("d.css").unwrap();
    let mut servers = Vec::new();
    for (listener, requests) in [(local, 4), (other, 3)] {
        let hop = format!("{remote}/hop");
        let html = html.clone();
        let back = back.clone();
        servers.push(std::thread::spawn(move || {
            for stream in listener.incoming().take(requests) {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(&stream).lines();
                let request = lines.next().unwrap().unwrap();
                for line in lines {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                let path = request.split_whitespace().nth(1).unwrap();
                let (head, body) = match path {
                    "/" => (
                        "200 OK\r\nContent-Type: text/html".to_owned(),
                        html.as_str(),
                    ),
                    "/start" => (format!("302 Found\r\nLocation: {hop}"), ""),
                    "/hop" => (format!("302 Found\r\nLocation: {back}"), ""),
                    "/b.css" => (
                        "200 OK\r\nContent-Type: text/css".into(),
                        "body{width:123px}",
                    ),
                    _ => (
                        "200 OK\r\nContent-Type: text/css\r\nAccess-Control-Allow-Origin: *".into(),
                        "div{width:123px}",
                    ),
                };
                write!(
                    stream,
                    "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        }));
    }
    let process = spawn_network_process(crate::net_test_support::client(true));
    let (mut state, _browser) = build_test_content_state_with_network("<body>", base(), &mock(&[]));
    state.pipeline.network_handle = Rc::new(process.create_renderer_handle());
    send(&mut state, BrowserToContent::Navigate(page));
    run_turn(&mut state, Of::Parent);
    assert_eq!(
        log(&mut state, Of::Parent).as_deref(),
        Some("1,SecurityError,1,SecurityError,123px")
    );
    for server in servers {
        server.join().unwrap();
    }
}

#[test]
fn frame_stylesheets_use_the_frames_document_origin() {
    use super::iframe_error_document_tests::load_frame_with;
    let page = url("https://example.com/frame");
    let css = page.join("a.css").unwrap();
    let html = r"<!doctype html><link rel=stylesheet href='a.css'><body><script>
        try { parent.postMessage(String(document.styleSheets[0].cssRules.length),'*'); }
        catch(e) { parent.postMessage(e.name,'*'); }
        </script>";
    for (setup, expected) in [
        ("", "1"),
        (
            "f.setAttribute('sandbox','allow-scripts');",
            "SecurityError",
        ),
        (
            "f.setAttribute('sandbox','allow-scripts allow-same-origin');",
            "1",
        ),
    ] {
        let mut sheet = text_response(&css, "div{}");
        sheet.headers[0].1 = "text/css".into();
        let network = Rc::new(NetworkHandle::mock_with_responses(vec![
            (page.clone(), Ok(text_response(&page, html))),
            (css.clone(), Ok(sheet)),
        ]));
        let (mut state, _browser) =
            build_test_content_state_with_network("<body>", base(), &network);
        super::test_support::eval(&mut state.pipeline,
            "window.addEventListener('message', e => document.body.setAttribute('data-result', e.data));");
        load_frame_with(&mut state, page.as_str(), setup);
        super::document_turn_tests::pump_until(&mut state, setup, |state| {
            probe_body_attr(&state.pipeline, "data-result").is_some()
        });
        assert_eq!(
            probe_body_attr(&state.pipeline, "data-result").as_deref(),
            Some(expected),
            "{setup}"
        );
    }
}
