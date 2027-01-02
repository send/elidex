//! When a document gets `beforeunload` and `unload`, and how it ends. The listeners of
//! a page append their event to `localStorage` of its origin, because what replaces
//! the document has none of its state.

use std::rc::Rc;
use std::time::Duration;

use elidex_net::broker::NetworkHandle;
use elidex_script_session::{take_script_request, take_window_opens, HostDriver};

use super::error_document_tests::click;
use super::test_support::{
    base, build_test_content_state_with_network, build_test_content_state_with_storage, eval, send,
    settle, url,
};
use super::{message_dispatch, ContentState};
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};
use crate::net_test_support::{pages_handle, sent_requests};

type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;

const FIRST: &str = "https://example.com/first";
const LAST: &str = "https://example.com/last";
const MISSING: &str = "https://example.com/x";

/// A page that logs both events.
const PAGE: &str = r"<script>
    function record(name) {
        localStorage.setItem('log', (localStorage.getItem('log') || '') + name + ',');
    }
    window.addEventListener('beforeunload', () => record('beforeunload'));
    window.addEventListener('unload', () => record('unload'));
</script>";

/// Something to click for each way that a click navigates.
const CONTROLS: &str = r#"<a id="link" style="display: block" href="/x">next</a>
    <a id="mail" style="display: block" href="mailto:someone@example.com">mail</a>
    <a id="script" style="display: block" href="javascript:0">script</a>
    <form action="/x"><button id="get" name="b" value="v">get</button></form>
    <form action="/x" method="post"><button id="post">post</button></form>"#;

/// A state at [`base`] whose document is `html`, over `network`.
fn page_on(html: &str, network: &Rc<NetworkHandle>) -> (ContentState, Browser) {
    let (mut state, browser) = build_test_content_state_with_network(html, base(), network);
    state.nav_controller.push(base());
    (state, browser)
}

/// A network that records what it is sent and answers nothing.
fn silent() -> Rc<NetworkHandle> {
    Rc::new(NetworkHandle::mock_with_responses(Vec::new()))
}

/// History `[FIRST, base(), LAST]` with the cursor on `base()`, whose document logs its
/// events and then has `html`.
fn in_the_middle(html: &str) -> (ContentState, Browser, Rc<NetworkHandle>) {
    let network = silent();
    let (mut state, browser) =
        build_test_content_state_with_network(&format!("{PAGE}{CONTROLS}{html}"), base(), &network);
    for at in [url(FIRST), base(), url(LAST)] {
        state.nav_controller.push(at);
    }
    state.nav_controller.commit_index(1);
    state.pipeline.runtime.set_session_history(1, 3);
    (state, browser, network)
}

fn run(state: &mut ContentState, script: &str) {
    eval(&mut state.pipeline, script);
    settle(state);
}

/// The events that the listeners of [`base`]'s origin logged.
fn log(state: &ContentState) -> String {
    let origin = base().origin().ascii_serialization();
    let log = state.web_storage.local_get(&origin, "log");
    log.unwrap_or_default().trim_end_matches(',').to_owned()
}

/// Dispatch `first`, whose navigation then waits for the service worker and finds
/// `second` in the channel. The browser end closes behind `second`.
fn dispatch_with_a_message_during_the_wait(
    state: &mut ContentState,
    browser: Browser,
    first: BrowserToContent,
    second: BrowserToContent,
) {
    browser.send(second).unwrap();
    drop(browser);
    message_dispatch::handle_message_public(first, state);
}

type EntryPoint = (&'static str, fn(&mut ContentState));

/// Every way to leave the document asks it once and unloads it once, also when the load
/// fails: the unload is then at the commit of the error document.
#[test]
fn each_entry_point_fires_each_event_once() {
    let cases: [EntryPoint; 13] = [
        ("link", |s| click(s, "link")),
        ("form get", |s| click(s, "get")),
        ("form post", |s| click(s, "post")),
        ("location.href", |s| run(s, "location.href = '/x'")),
        ("assign", |s| run(s, "location.assign('/x')")),
        ("replace", |s| run(s, "location.replace('/x')")),
        ("location.reload", |s| run(s, "location.reload()")),
        ("history.go(0)", |s| run(s, "history.go(0)")),
        ("history.back", |s| run(s, "history.back()")),
        ("address bar", |s| {
            send(s, BrowserToContent::Navigate(url(MISSING)));
        }),
        ("reload message", |s| send(s, BrowserToContent::Reload)),
        ("back message", |s| send(s, BrowserToContent::GoBack)),
        ("forward message", |s| send(s, BrowserToContent::GoForward)),
    ];
    for (name, start) in cases {
        let (mut state, _browser, network) = in_the_middle("");

        start(&mut state);
        settle(&mut state);

        assert_eq!(sent_requests(&network).len(), 1, "{name}");
        assert!(state.pipeline.is_error_document(), "{name}");
        assert_eq!(log(&state), "beforeunload,unload", "{name}");
    }
}

/// `beforeunload` runs before the fetch of the navigation; `unload` after the answer
/// and before the new document fetches its sub-resources.
#[test]
fn the_events_bracket_the_fetch() {
    let next = url("https://example.com/next");
    let network = pages_handle(
        &[std::slice::from_ref(&next)],
        "<link rel='stylesheet' href='/s.css'>",
    );
    let (mut state, _browser) = page_on(
        "<a id='link' style='display: block' href='/next'>next</a><script>
            window.addEventListener('beforeunload', () => { fetch('/b'); });
            window.addEventListener('unload', () => { fetch('/u'); });
        </script>",
        &network,
    );
    let _ = sent_requests(&network);

    click(&mut state, "link");
    settle(&mut state);

    assert_eq!(
        sent_requests(&network),
        ["b", "next", "u", "s.css"].map(|path| format!("GET https://example.com/{path}"))
    );
}

/// A navigation that another one supersedes during its wait is asked about, and the
/// document is unloaded only once, by the one that commits.
#[test]
fn a_superseded_reload_does_not_unload() {
    let (mut state, browser, _network) = in_the_middle("");
    state.pipeline.runtime.seed_sw_client(Some(base()), &[]);

    dispatch_with_a_message_during_the_wait(
        &mut state,
        browser,
        BrowserToContent::Reload,
        BrowserToContent::GoBack,
    );

    assert_eq!(log(&state), "beforeunload,beforeunload,unload");
}

/// A `Shutdown` during the wait asks again and unloads; the navigation then sends
/// nothing.
#[test]
fn a_shutdown_during_a_wait_unloads_once() {
    let (mut state, browser, network) = in_the_middle("");
    state.pipeline.runtime.seed_sw_client(Some(base()), &[]);

    dispatch_with_a_message_during_the_wait(
        &mut state,
        browser,
        BrowserToContent::Reload,
        BrowserToContent::Shutdown,
    );

    assert_eq!(log(&state), "beforeunload,beforeunload,unload");
    assert!(sent_requests(&network).is_empty());
    assert!(state.pipeline.is_destroyed());
}

/// The reload is stopped by a Back within the same document: the document was asked
/// once, and stays.
#[test]
fn a_reload_stopped_within_the_document_unloads_nothing() {
    let (mut state, browser, network) = in_the_middle("");
    run(&mut state, "history.pushState(null, '', '#x')");
    state.pipeline.runtime.seed_sw_client(Some(base()), &[]);

    dispatch_with_a_message_during_the_wait(
        &mut state,
        browser,
        BrowserToContent::Reload,
        BrowserToContent::GoBack,
    );

    assert!(sent_requests(&network).is_empty());
    assert_eq!(log(&state), "beforeunload");
    assert!(!state.pipeline.is_destroyed());
}

/// HTML §7.5.9 *unload a document and its descendants*: a frame before its parent.
#[test]
fn a_close_unloads_the_frame_before_the_document() {
    let frame = "<iframe srcdoc=\"<script>
        for (const type of ['beforeunload', 'unload']) window.addEventListener(type, () => {
            localStorage.setItem('log', localStorage.getItem('log') + 'frame:' + type + ',');
        });
    </script>\"></iframe>";
    let (mut state, _browser, _network) = in_the_middle(frame);

    assert!(!message_dispatch::handle_message(
        BrowserToContent::Shutdown,
        &mut state
    ));

    assert_eq!(
        log(&state),
        "beforeunload,frame:beforeunload,frame:unload,unload"
    );
}

/// A canceled `beforeunload` stops neither a navigation nor a close of a page that the user
/// has not touched.
#[test]
fn a_canceled_beforeunload_does_not_stop_the_document_from_ending() {
    for message in [
        BrowserToContent::Navigate(url(MISSING)),
        BrowserToContent::Reload,
        BrowserToContent::GoBack,
        BrowserToContent::Shutdown,
    ] {
        let (mut state, _browser, _network) = in_the_middle("");
        eval(
            &mut state.pipeline,
            "window.addEventListener('beforeunload', e => e.preventDefault());",
        );
        let shutdown = matches!(message, BrowserToContent::Shutdown);

        assert_eq!(
            message_dispatch::handle_message(message, &mut state),
            !shutdown
        );

        assert_eq!(log(&state), "beforeunload,unload");
        assert_eq!(state.pipeline.is_error_document(), !shutdown);
    }
}

/// An entry without a document is asked about, and the page stays with its script
/// state; a later navigation asks again.
#[test]
fn a_url_without_a_document_is_asked_about_and_does_not_unload() {
    let (mut state, _browser, network) = in_the_middle("");
    eval(&mut state.pipeline, "window.kept = 1;");

    click(&mut state, "mail");
    settle(&mut state);

    assert_eq!(log(&state), "beforeunload");
    assert!(sent_requests(&network).is_empty());
    eval(&mut state.pipeline, "if (window.kept !== 1) throw 'lost';");

    click(&mut state, "link");
    settle(&mut state);

    assert_eq!(log(&state), "beforeunload,beforeunload,unload");
}

/// A navigation within the document, and a `javascript:` URL, fire nothing.
#[test]
fn a_navigation_that_keeps_the_document_fires_nothing() {
    let (mut state, _browser, network) = in_the_middle("");

    send(
        &mut state,
        BrowserToContent::Navigate(url("https://example.com/#frag")),
    );
    run(&mut state, "history.pushState(null, '', '#pushed')");
    run(&mut state, "history.back()");
    send(&mut state, BrowserToContent::Navigate(url("javascript:0")));
    click(&mut state, "script");
    settle(&mut state);

    assert_eq!(log(&state), "");
    assert!(sent_requests(&network).is_empty());
}

/// A reload that a `beforeunload` listener asks for every time does not become a second
/// request: it ends with the document that asked.
#[test]
fn a_reload_from_beforeunload_sends_one_request() {
    let reload =
        "<script>window.addEventListener('beforeunload', () => location.reload());</script>";
    let cases: [EntryPoint; 2] = [
        ("link", |s| click(s, "link")),
        ("timer", |s| {
            eval(&mut s.pipeline, "setTimeout(() => location.reload(), 0);");
            for _ in 0..3 {
                assert!(super::event_loop::pump_turn(s).is_continue());
            }
        }),
    ];
    for (name, start) in cases {
        let (mut state, _browser, network) = in_the_middle(reload);

        start(&mut state);
        settle(&mut state);

        assert_eq!(sent_requests(&network).len(), 1, "{name}");
    }
}

/// `unload` runs once, and a destroyed document gets no event.
#[test]
fn a_destroyed_document_gets_no_event() {
    let html = "<body><script>
        function record(e) {
            const log = document.body.getAttribute('data-log') || '';
            document.body.setAttribute('data-log', log + e.type + ',');
        }
        window.addEventListener('beforeunload', record);
        window.addEventListener('unload', record);
    </script></body>";
    let log = |p: &crate::PipelineResult| {
        let body = p.dom.query_by_tag("body")[0];
        let value = p.dom.get_attribute(body, "data-log")?;
        value.as_scalar().map(str::to_owned)
    };

    let mut unloaded = crate::build_pipeline_interactive(html, "");
    let _ = unloaded.unload();
    let _ = unloaded.unload();
    assert!(!unloaded.fire_beforeunload());
    assert_eq!(log(&unloaded).as_deref(), Some("unload,"));

    let mut destroyed = crate::build_pipeline_interactive(html, "");
    destroyed.destroy();
    let _ = destroyed.unload();
    assert_eq!(log(&destroyed), None);
}

/// The browser's end of the channel closes without `Shutdown`: the document is
/// destroyed, with its socket, and gets no event.
#[test]
fn a_closed_channel_destroys_the_document_without_events() {
    let socket = "<script>new WebSocket('wss://example.com/socket');</script>";
    let network = silent();
    let (mut state, browser) = page_on(&format!("{PAGE}{socket}"), &network);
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

/// A page whose `unload` listener stores a key and posts to its service worker, and a
/// link out of the worker's scope.
const LEAVING: &str = r#"<a id="link" style="display: block" href="/x">next</a><script>
    window.addEventListener('unload', () => {
        localStorage.setItem('left', 'yes');
        navigator.serviceWorker.controller.postMessage('left');
    });
</script>"#;

/// `LEAVING` under the control of a service worker, with its storage on `profile`.
fn controlled_leaving(profile: std::path::PathBuf) -> (ContentState, Browser) {
    let (mut state, browser) = build_test_content_state_with_storage(
        LEAVING,
        base(),
        &silent(),
        std::sync::Arc::new(elidex_storage_core::WebStorageManager::new(profile)),
    );
    state.nav_controller.push(base());
    let scope = url("https://example.com/app/");
    state.pipeline.runtime.seed_sw_client(
        Some(scope.clone()),
        &[(
            scope,
            elidex_api_sw::SwWorkerSnapshot {
                script_url: "https://example.com/app/sw.js".to_owned(),
                state: elidex_api_sw::SwState::Activated,
            },
        )],
    );
    (state, browser)
}

/// The number of storage notices for `key`, and of service worker messages, that the
/// browser got.
fn notices(messages: impl IntoIterator<Item = ContentToBrowser>, key: &str) -> (usize, usize) {
    let (mut storage, mut posts) = (0, 0);
    for message in messages {
        match message {
            ContentToBrowser::StorageChanged { key: Some(k), .. } if k == key => storage += 1,
            ContentToBrowser::SwPostMessage { .. } => posts += 1,
            _ => {}
        }
    }
    (storage, posts)
}

/// What an `unload` listener queued is handed on once, at a commit and at a close; the
/// close also writes the storage to disk.
#[test]
fn what_unload_queued_is_handed_on_once() {
    for close in [false, true] {
        let profile = std::env::temp_dir().join(format!("elidex-left-{}", uuid::Uuid::new_v4()));
        let (mut state, browser) = controlled_leaving(profile.clone());

        if close {
            assert!(!message_dispatch::handle_message(
                BrowserToContent::Shutdown,
                &mut state
            ));
        } else {
            click(&mut state, "link");
            settle(&mut state);
        }

        let got = notices(std::iter::from_fn(|| browser.try_recv().ok()), "left");
        assert_eq!(got, (1, 1), "close: {close}");
        if close {
            let on_disk = elidex_storage_core::WebStorageManager::new(profile);
            let origin = base().origin().ascii_serialization();
            assert_eq!(on_disk.local_get(&origin, "left").as_deref(), Some("yes"));
        }
    }
}

/// What a `beforeunload` listener queued is handed on by the turn, when the navigation
/// is superseded and the document stays.
#[test]
fn what_beforeunload_queued_is_handed_on_by_the_turn() {
    let (mut state, browser, _network) = in_the_middle("");
    eval(
        &mut state.pipeline,
        "window.addEventListener('beforeunload', () => localStorage.setItem('asked', 'yes'));",
    );
    run(&mut state, "history.pushState(null, '', '#x')");
    state.pipeline.runtime.seed_sw_client(Some(base()), &[]);
    // The browser answers the request of the wait with a Back within the document.
    let answers = std::thread::spawn(move || {
        let mut got = Vec::new();
        while let Ok(message) = browser.recv_timeout(Duration::from_secs(20)) {
            if matches!(message, ContentToBrowser::SwFetchRequest { .. }) {
                browser.send(BrowserToContent::GoBack).unwrap();
            }
            got.push(message);
        }
        got
    });

    send(&mut state, BrowserToContent::Reload);
    assert!(super::event_loop::pump_turn(&mut state).is_continue());

    drop(state);
    let got = answers.join().unwrap();
    assert_eq!(notices(got, "asked").0, 1);
}

/// A state at [`base`] whose `beforeunload` and `unload` listeners run `body`.
fn listening(body: &str) -> (ContentState, Browser, Rc<NetworkHandle>) {
    let network = silent();
    let html = format!(
        "<body><script>
            for (const type of ['beforeunload', 'unload']) window.addEventListener(type, () => {{
                {body}
            }});
        </script></body>"
    );
    let (state, browser) = page_on(&html, &network);
    (state, browser, network)
}

type Fire = (&'static str, fn(&mut crate::PipelineResult));

/// Each way to run one of the two events on a document.
const FIRE: [Fire; 2] = [
    ("beforeunload", |p| {
        let _ = p.fire_beforeunload();
    }),
    ("unload", |p| {
        let _ = p.unload();
    }),
];

/// HTML §7.4.2.2 *navigate* step 10: a listener of either event starts no navigation,
/// also none to a fragment. The same script starts one before the event.
#[test]
fn a_listener_of_either_event_starts_no_navigation() {
    for body in ["location.href = '/x';", "location.hash = 'y';"] {
        for (name, fire) in FIRE {
            let (mut state, _browser, _network) = listening(body);
            let page = &mut state.pipeline;
            eval(page, body);
            let asked = take_script_request(&mut page.dom, page.document);
            assert!(asked.is_some(), "{name}: {body}");

            fire(page);

            let asked = take_script_request(&mut page.dom, page.document);
            assert!(asked.is_none(), "{name}: {body}");
        }
    }
}

/// HTML §7.2.2.1 *window open steps* step 1: `window.open` returns null there, before
/// it reads its URL. Before the event, a call opens one.
#[test]
fn a_listener_of_either_event_opens_no_window() {
    let body = "try {
            const opened = window.open('https://[');
            window.open('/p');
            document.body.setAttribute('data-opened', String(opened));
        } catch (e) {
            document.body.setAttribute('data-opened', 'threw');
        }";
    for (name, fire) in FIRE {
        let (mut state, _browser, _network) = listening(body);
        let page = &mut state.pipeline;
        eval(page, "window.open('/p')");
        let opens = take_window_opens(&mut page.dom, page.document);
        assert_eq!(opens.len(), 1, "{name}");

        fire(page);

        let body = page.dom.query_by_tag("body")[0];
        let opened = page.dom.get_attribute(body, "data-opened");
        assert_eq!(
            opened
                .as_ref()
                .and_then(elidex_plugin::DomString::as_scalar),
            Some("null"),
            "{name}"
        );
        let opens = take_window_opens(&mut page.dom, page.document);
        assert!(opens.is_empty(), "{name}: {opens:?}");
    }
}

/// After the event, the document navigates as before.
#[test]
fn a_document_navigates_after_beforeunload() {
    let (mut state, _browser, network) = listening("");
    let _ = state.pipeline.fire_beforeunload();

    run(&mut state, "location.href = '/z'");

    assert_eq!(sent_requests(&network), ["GET https://example.com/z"]);
}
