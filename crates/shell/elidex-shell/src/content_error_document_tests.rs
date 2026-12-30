//! A top-level load that fails commits an error document (HTML §7.4.5 *attempt to
//! populate the history entry's document*, step 5.4), and a URL whose scheme gives no
//! document commits nothing.

use std::rc::Rc;
use std::time::{Duration, Instant};

use elidex_layout::HitTestQuery;
use elidex_navigation::TraversalKind;
use elidex_net::broker::NetworkHandle;
use elidex_plugin::{LayoutBox, Point, Vector};
use elidex_script_session::HostDriver;

use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{
    base, build_test_content_state_with_url, drain_browser, entity, eval, probe_attr, send,
    serve_page, settle, test_web_storage, url,
};
use super::{event_handlers, message_dispatch, ContentState};
use crate::ipc::{
    BrowserToContent, ContentToBrowser, LocalChannel, ModifierState, MouseClickEvent,
};
use crate::net_test_support::{pages_handle, sent_requests, status_handle};
use crate::pipeline::error_document::{error_document, error_text, LoadFailure, NavigableFacts};

pub(super) type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;

pub(super) const FIRST: &str = "https://example.com/first";
pub(super) const LAST: &str = "https://example.com/last";
pub(super) const MISSING: &str = "https://example.com/x";
const NO_ANSWER: &str = "The page of example.com could not be loaded: there was no answer.";
const PAGE: &str = r#"<a id="link" style="display: block" href="/x">next</a>
    <form action="/x"><button id="get" name="b" value="v">get</button></form>
    <form action="/x" method="post"><button id="post">post</button></form>
    <div id="x"></div>"#;
const TALL: &str = r#"<body style="margin: 0"><div id="x" style="height: 5000px"></div></body>"#;

/// History `[FIRST, base(), LAST]` with the cursor on `base()`, whose document is
/// `html`. The network records the requests and answers none.
pub(super) fn in_the_middle(html: &str) -> (ContentState, Browser) {
    let (mut state, browser) = build_test_content_state_with_url(html, base());
    for at in [url(FIRST), base(), url(LAST)] {
        state.nav_controller.push(at);
    }
    state.nav_controller.commit_index(1);
    state.pipeline.runtime.set_session_history(1, 3);
    no_answers(&mut state);
    drain_browser(&browser);
    (state, browser)
}

fn no_answers(state: &mut ContentState) {
    state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
}

fn run(state: &mut ContentState, script: &str) {
    eval(&mut state.pipeline, script);
    settle(state);
}

/// A primary click on the middle of the element `id`.
pub(super) fn click(state: &mut ContentState, id: &str) {
    let target = entity(state, id);
    let bounds = state
        .pipeline
        .dom
        .world()
        .get::<&LayoutBox>(target)
        .expect("the element has a layout box")
        .border_box();
    let point = bounds.center();
    let scroll = state.viewport_scroll.scroll_offset;
    let hit = state.pipeline.hit_test(&HitTestQuery { point, scroll });
    assert_eq!(hit.map(|hit| hit.entity), Some(target), "{bounds:?}");
    event_handlers::handle_click(
        state,
        &MouseClickEvent {
            point,
            client_point: Point::new(f64::from(point.x), f64::from(point.y)),
            button: 0,
            mods: ModifierState::default(),
            placement_seq: 0,
        },
    );
}

pub(super) fn entries(state: &ContentState) -> Vec<&str> {
    (0..state.nav_controller.len())
        .map(|i| state.nav_controller.entry(i).unwrap().url.as_str())
        .collect()
}

/// What the browser got since the last drain.
#[derive(Debug, Default)]
pub(super) struct Sent {
    pub(super) urls: Vec<String>,
    pub(super) failed: Vec<String>,
    pub(super) titles: Vec<String>,
    storage_keys: Vec<Option<String>>,
    history: Option<(bool, bool)>,
}

impl Sent {
    fn add(&mut self, message: ContentToBrowser) {
        match message {
            ContentToBrowser::UrlChanged { url, .. } => self.urls.push(url.into()),
            ContentToBrowser::NavigationFailed { url, .. } => self.failed.push(url.into()),
            ContentToBrowser::TitleChanged(title) => self.titles.push(title),
            ContentToBrowser::StorageChanged { key, .. } => self.storage_keys.push(key),
            ContentToBrowser::NavigationState {
                can_go_back,
                can_go_forward,
            } => self.history = Some((can_go_back, can_go_forward)),
            _ => {}
        }
    }
}

pub(super) fn sent(browser: &Browser) -> Sent {
    let mut sent = Sent::default();
    while let Ok(message) = browser.try_recv() {
        sent.add(message);
    }
    sent
}

pub(super) type EntryPoint = (&'static str, fn(&mut ContentState));

/// Each entry point of a navigation, in a history with a neighbor on both sides: the
/// failed load commits one error document, and the history moves as for a page.
#[test]
fn every_entry_point_commits_an_error_document() {
    let pushed: &[&str] = &[FIRST, "https://example.com/", MISSING];
    let replaced: &[&str] = &[FIRST, MISSING, LAST];
    let kept: &[&str] = &[FIRST, "https://example.com/", LAST];
    let cases: [(EntryPoint, String, &[&str], usize); 11] = [
        (
            ("address bar", |s| {
                send(s, BrowserToContent::Navigate(url(MISSING)));
            }),
            format!("GET {MISSING}"),
            pushed,
            2,
        ),
        (
            ("link", |s| click(s, "link")),
            format!("GET {MISSING}"),
            pushed,
            2,
        ),
        (
            ("form get", |s| click(s, "get")),
            format!("GET {MISSING}?b=v"),
            &[FIRST, "https://example.com/", "https://example.com/x?b=v"],
            2,
        ),
        (
            ("form post", |s| click(s, "post")),
            format!("POST {MISSING}"),
            pushed,
            2,
        ),
        (
            ("location.href", |s| run(s, "location.href = '/x'")),
            format!("GET {MISSING}"),
            pushed,
            2,
        ),
        (
            ("assign", |s| run(s, "location.assign('/x')")),
            format!("GET {MISSING}"),
            pushed,
            2,
        ),
        (
            ("replace", |s| run(s, "location.replace('/x')")),
            format!("GET {MISSING}"),
            replaced,
            1,
        ),
        (
            ("location.reload", |s| run(s, "location.reload()")),
            format!("GET {}", base()),
            kept,
            1,
        ),
        (
            ("reload message", |s| send(s, BrowserToContent::Reload)),
            format!("GET {}", base()),
            kept,
            1,
        ),
        (
            ("history.back", |s| run(s, "history.back()")),
            format!("GET {FIRST}"),
            kept,
            0,
        ),
        (
            ("back message", |s| send(s, BrowserToContent::GoBack)),
            format!("GET {FIRST}"),
            kept,
            0,
        ),
    ];
    for ((name, start), request, history, index) in cases {
        let (mut state, browser) = in_the_middle(PAGE);
        let network = Rc::clone(&state.pipeline.network_handle);

        start(&mut state);
        settle(&mut state);

        assert_eq!(sent_requests(&network), [request], "{name}");
        assert_eq!(error_text(&state.pipeline), NO_ANSWER, "{name}");
        assert_eq!(entries(&state), history, "{name}");
        assert_eq!(state.nav_controller.current_index(), index, "{name}");
        let sent = sent(&browser);
        assert_eq!(sent.urls, [history[index]], "{name}");
        assert_eq!(sent.failed, [history[index]], "{name}");
        assert_eq!(
            sent.history,
            Some((index > 0, index + 1 < history.len())),
            "{name}"
        );
    }
}

/// The step was handled, also when its document is an error document.
#[test]
fn handle_navigate_reports_an_error_document_as_handled() {
    let (mut state, _browser) = in_the_middle(PAGE);
    assert!(handle_navigate(
        &mut state,
        &url(MISSING),
        HistoryCursorOp::Push,
        None
    ));
}

/// A reload of an error document requests the URL of its entry.
#[test]
fn a_reload_after_a_failed_load_requests_the_url_again() {
    let (mut state, browser) = in_the_middle(PAGE);
    send(&mut state, BrowserToContent::Navigate(url(MISSING)));
    let length = state.nav_controller.len();
    serve_page(&mut state, &url(MISSING), "<div id='x' doc='answer'></div>");
    let network = Rc::clone(&state.pipeline.network_handle);
    drain_browser(&browser);

    send(&mut state, BrowserToContent::Reload);

    assert_eq!(sent_requests(&network), [format!("GET {MISSING}")]);
    assert_eq!(
        probe_attr(&state.pipeline, "x", "doc").as_deref(),
        Some("answer")
    );
    assert!(!state
        .pipeline
        .dom
        .is_error_document(state.pipeline.document));
    assert_eq!(state.nav_controller.len(), length);
    assert!(sent(&browser).failed.is_empty());
}

/// An error document is another document than its neighbors: a traversal from it and to
/// it makes a request.
#[test]
fn traversals_around_an_error_document_make_requests() {
    let (mut state, _browser) = in_the_middle(PAGE);
    click(&mut state, "link");
    state.pipeline.network_handle = pages_handle(&[&[base()]], "<div id='x' doc='first'></div>");
    let network = Rc::clone(&state.pipeline.network_handle);

    // The entries have different documents, whatever URL the pipeline has.
    assert!(matches!(
        state.nav_controller.resolve_traversal(1),
        TraversalKind::Rebuild
    ));
    send(&mut state, BrowserToContent::GoBack);
    assert_eq!(sent_requests(&network), [format!("GET {}", base())]);
    assert_eq!(state.pipeline.url, Some(base()));
    assert_eq!(state.nav_controller.current_index(), 1);

    send(&mut state, BrowserToContent::GoForward);
    assert_eq!(sent_requests(&network), [format!("GET {MISSING}")]);
    assert_eq!(error_text(&state.pipeline), NO_ANSWER);
    assert_eq!(state.nav_controller.current_index(), 2);
}

/// The first load of a tab.
#[test]
fn a_failed_first_load_gives_the_tab_an_error_document() {
    let (browser, content) = crate::ipc::channel_pair();
    let state = super::load_initial_document(
        super::BrowserChannel::new(content, Box::new(|| {})),
        &Rc::new(NetworkHandle::mock_with_responses(Vec::new())),
        std::sync::Arc::new(elidex_net::CookieJar::new()),
        test_web_storage(),
        &url(MISSING),
        default_viewport(),
    )
    .expect("the tab has a document");

    assert_eq!(error_text(&state.pipeline), NO_ANSWER);
    assert_eq!(entries(&state), [MISSING]);
    let sent = sent(&browser);
    assert_eq!(sent.urls, [MISSING]);
    assert_eq!(sent.failed, [MISSING]);
}

/// The first load of a tab at a URL without a document.
#[test]
fn a_first_load_without_a_document_sends_nothing() {
    let (browser, content) = crate::ipc::channel_pair();
    let state = super::load_initial_document(
        super::BrowserChannel::new(content, Box::new(|| {})),
        &Rc::new(NetworkHandle::mock_with_responses(Vec::new())),
        std::sync::Arc::new(elidex_net::CookieJar::new()),
        test_web_storage(),
        &url("mailto:x@example.com"),
        default_viewport(),
    );
    assert!(state.is_none());
    assert!(browser.try_recv().is_err());
}

pub(super) fn default_viewport() -> std::sync::Arc<crate::ipc::ViewportCell> {
    crate::ipc::ViewportCell::new(elidex_plugin::Size::new(
        crate::DEFAULT_VIEWPORT_WIDTH,
        crate::DEFAULT_VIEWPORT_HEIGHT,
    ))
}

/// The content thread goes on after a failed first load, until `Shutdown`.
#[test]
fn the_thread_of_a_failed_first_load_runs_until_shutdown() {
    let (browser, content) = crate::ipc::channel_pair();
    let thread = super::spawn_content_thread_url(
        content,
        (NetworkHandle::mock_with_responses(Vec::new()), None),
        std::sync::Arc::new(elidex_net::CookieJar::new()),
        test_web_storage(),
        url(MISSING),
        default_viewport(),
        Box::new(|| {}),
    );
    // One failure is that of the first load, one that of the reload.
    for _ in 0..2 {
        loop {
            match browser.recv_timeout(Duration::from_secs(20)) {
                Ok(ContentToBrowser::NavigationFailed { url, .. }) => {
                    assert_eq!(url.as_str(), MISSING);
                    break;
                }
                Ok(_) => {}
                Err(e) => panic!("the thread sent no failure: {e}"),
            }
        }
        browser.send(BrowserToContent::Reload).unwrap();
    }
    browser.send(BrowserToContent::Shutdown).unwrap();
    thread.join().unwrap();
}

/// A navigation that starts during the wait of a reload for the service worker, and
/// fails: the error document is that of the navigation, and the reload ends without one.
#[test]
fn a_failed_navigation_during_a_waiting_reload_commits_once() {
    let (mut state, browser) = in_the_middle(PAGE);
    state.pipeline.runtime.seed_sw_client(Some(base()), &[]);
    let network = Rc::clone(&state.pipeline.network_handle);
    // The browser sends the navigation when the first wait begins, and lets every later
    // request pass the service worker.
    let answers = std::thread::spawn(move || {
        let (mut sent, mut waits) = (Sent::default(), 0);
        while let Ok(message) = browser.recv_timeout(Duration::from_secs(20)) {
            let ContentToBrowser::SwFetchRequest { fetch_id, .. } = message else {
                sent.add(message);
                continue;
            };
            waits += 1;
            let _ = browser.send(if waits == 1 {
                BrowserToContent::Navigate(url(MISSING))
            } else {
                BrowserToContent::SwFetchResponse {
                    fetch_id,
                    response: None,
                }
            });
        }
        (sent, waits)
    });

    send(&mut state, BrowserToContent::Reload);
    settle(&mut state);

    assert_eq!(sent_requests(&network), [format!("GET {MISSING}")]);
    assert_eq!(error_text(&state.pipeline), NO_ANSWER);
    assert_eq!(entries(&state), [FIRST, base().as_str(), MISSING]);
    drop(state);
    let (sent, waits) = answers.join().unwrap();
    assert!(waits >= 1, "the reload waited");
    assert_eq!(sent.failed, [MISSING]);
    assert_eq!(sent.urls, [MISSING]);
}

/// The body of an answer with an error status is a document.
#[test]
fn an_answer_with_an_error_status_is_a_document() {
    let (mut state, browser) = in_the_middle(PAGE);
    let target = url(MISSING);
    state.pipeline.network_handle =
        status_handle(404, &target, &[], "<div id='x' doc='missing'></div>");

    send(&mut state, BrowserToContent::Navigate(target.clone()));

    assert!(!state.pipeline.is_error_document());
    assert_eq!(state.pipeline.url, Some(target));
    assert_eq!(
        probe_attr(&state.pipeline, "x", "doc").as_deref(),
        Some("missing")
    );
    assert!(sent(&browser).failed.is_empty());
}

/// A `beforeunload` listener that asks for a reload every time does not start a second
/// load: what the old document queued ends with it.
#[test]
fn a_reload_from_beforeunload_ends_with_the_document() {
    for (message, target) in [
        (BrowserToContent::Navigate(url(MISSING)), url(MISSING)),
        (BrowserToContent::Reload, base()),
    ] {
        let (mut state, browser) = in_the_middle(PAGE);
        eval(
            &mut state.pipeline,
            "window.addEventListener('beforeunload', () => {
                 localStorage.setItem('log', (localStorage.getItem('log') || '') + 'beforeunload;');
                 location.reload();
             });",
        );
        let network = Rc::clone(&state.pipeline.network_handle);

        send(&mut state, message);
        settle(&mut state);

        assert_eq!(sent_requests(&network), [format!("GET {target}")]);
        assert_eq!(error_text(&state.pipeline), NO_ANSWER, "{target}");
        assert_eq!(sent(&browser).failed, [target.as_str()]);
        assert_eq!(stored(&state, "log").as_deref(), Some("beforeunload;"));
    }
}

/// HTML §7.4.2.4 step 6. A handler result requests a prompt, but only
/// a refusal can stop the operation.
#[test]
fn a_beforeunload_return_value_does_not_block_reload_back_or_shutdown() {
    for message in [
        BrowserToContent::Reload,
        BrowserToContent::GoBack,
        BrowserToContent::Shutdown,
    ] {
        let (mut state, _browser) = in_the_middle(PAGE);
        eval(
            &mut state.pipeline,
            r"
            window.onbeforeunload = e => { globalThis.saved = e; return 'stay'; };
            window.addEventListener('unload', () => {
                if (saved.defaultPrevented) localStorage.setItem('during-unload', saved.returnValue);
            });
        ",
        );
        let shutdown = matches!(message, BrowserToContent::Shutdown);
        let back = matches!(message, BrowserToContent::GoBack);
        assert_eq!(
            message_dispatch::handle_message(message, &mut state),
            !shutdown
        );
        assert_eq!(stored(&state, "during-unload").as_deref(), Some("stay"));
        if !shutdown {
            assert!(state.pipeline.is_error_document());
            assert_eq!(state.nav_controller.current_index(), usize::from(!back));
        }
    }
}

/// The value of `key` in the `localStorage` of [`base`].
fn stored(state: &ContentState, key: &str) -> Option<String> {
    let origin = base().origin().ascii_serialization();
    state.web_storage.local_get(&origin, key)
}

/// A URL that is refused, and a URL whose scheme gives no document: the page, its script
/// state and the history stay, and nothing says that a load failed.
#[test]
fn a_url_without_a_document_changes_nothing() {
    let mut cases: Vec<(String, bool)> = vec![("javascript:0".to_owned(), true)];
    for target in [
        "mailto:x",
        "tel:1",
        "blob:https://example.com/7c1a6a3e-3f43-4a0e-9d0c-0d6f3f7f6a11",
        "data:text/html,x",
        "about:blank",
    ] {
        cases.push((target.to_owned(), true));
        cases.push((target.to_owned(), false));
    }
    for (target, typed) in cases {
        let (mut state, browser) = in_the_middle(&format!(
            r#"<a id="link" style="display: block" href="{target}">next</a>"#
        ));
        eval(&mut state.pipeline, "globalThis.kept = 'kept'");
        let network = Rc::clone(&state.pipeline.network_handle);

        if typed {
            send(&mut state, BrowserToContent::Navigate(url(&target)));
        } else {
            click(&mut state, "link");
        }
        settle(&mut state);

        assert!(sent_requests(&network).is_empty(), "{target}");
        assert_eq!(
            state.pipeline.runtime.eval_string("globalThis.kept"),
            "kept"
        );
        assert_eq!(state.pipeline.url, Some(base()), "{target}");
        assert_eq!(entries(&state), [FIRST, base().as_str(), LAST], "{target}");
        assert_eq!(state.nav_controller.current_index(), 1, "{target}");
        let sent = sent(&browser);
        assert!(sent.failed.is_empty(), "{target}: {:?}", sent.failed);
        assert!(sent.urls.is_empty(), "{target}: {:?}", sent.urls);
    }
}

/// A scheme that elidex does not know gives an error document, without a request.
#[test]
fn an_unknown_scheme_commits_an_error_document() {
    let (mut state, browser) =
        in_the_middle(r#"<a id="link" style="display: block" href="foo:x">next</a>"#);
    let network = Rc::clone(&state.pipeline.network_handle);

    click(&mut state, "link");

    assert!(sent_requests(&network).is_empty());
    assert_eq!(
        error_text(&state.pipeline),
        "The page could not be loaded: this kind of address is not supported."
    );
    assert_eq!(entries(&state), [FIRST, base().as_str(), "foo:x"]);
    assert_eq!(sent(&browser).failed, ["foo:x"]);
}

/// The entry keeps the scroll offset of its page while an error document stands for it.
#[test]
fn a_failed_load_keeps_the_scroll_offset_of_the_entry() {
    let scrolled = Vector::new(0.0, 500.0);
    // A reload fails.
    let (mut state, _browser) = in_the_middle(TALL);
    state.viewport_scroll.scroll_offset = scrolled;
    send(&mut state, BrowserToContent::Reload);
    serve_page(&mut state, &base(), TALL);
    send(&mut state, BrowserToContent::Reload);
    assert_eq!(state.pipeline.url, Some(base()));
    assert_eq!(state.viewport_scroll.scroll_offset, scrolled);

    // The way back to the page fails.
    let (mut state, _browser) = in_the_middle(TALL);
    state.viewport_scroll.scroll_offset = scrolled;
    serve_page(&mut state, &url(MISSING), "<p>next</p>");
    send(&mut state, BrowserToContent::Navigate(url(MISSING)));
    send(&mut state, BrowserToContent::GoBack);
    assert_eq!(state.nav_controller.current_index(), 1);
    assert_eq!(state.viewport_scroll.scroll_offset, Vector::new(0.0, 0.0));
    serve_page(&mut state, &base(), TALL);
    send(&mut state, BrowserToContent::Reload);
    assert_eq!(state.pipeline.url, Some(base()));
    assert_eq!(state.viewport_scroll.scroll_offset, scrolled);
}

/// The document that is left hands on the storage changes it queued, once.
#[test]
fn a_storage_change_of_the_click_that_leaves_is_sent_once() {
    let (mut state, browser) = in_the_middle(PAGE);
    eval(
        &mut state.pipeline,
        "document.getElementById('link').addEventListener('click',
             () => localStorage.setItem('key', 'value'));",
    );

    click(&mut state, "link");
    let _ = super::event_loop::pump_turn(&mut state, &mut Instant::now());

    assert_eq!(sent(&browser).storage_keys, [Some("key".to_owned())]);
    assert_eq!(stored(&state, "key").as_deref(), Some("value"));
}

/// The host is text, not HTML. `url::Url` refuses such hosts, so the maker gets them here.
#[test]
fn the_host_in_an_error_document_is_text() {
    let (state, _browser) = in_the_middle(PAGE);
    let old = &state.pipeline;
    for host in ["a<b>.example", "a&lt;b&gt;.example"] {
        let pipeline = error_document(
            NavigableFacts::top_level(),
            LoadFailure::NoResponse,
            Some(host),
            &old.font_db,
            crate::DocumentInput::for_test(&old.network_handle),
            old.registry.clone(),
            None,
            old.viewport,
            crate::ipc::DeviceFacts::default(),
            crate::DocumentActivation::new(true),
        );
        assert_eq!(
            error_text(&pipeline),
            format!("The page of {host} could not be loaded: there was no answer.")
        );
    }
}

fn check_text_subresources(status: u16) {
    let (mut state, _browser) = in_the_middle(PAGE);
    let target = url(MISSING);
    let resource = |path: &str, code: u16, mime: &str, body: &'static str| {
        let at = target.join(path).unwrap();
        let response = elidex_net::Response {
            status: code,
            headers: vec![("content-type".into(), mime.into())],
            body: body.into(),
            url: at.clone(),
            version: elidex_net::HttpVersion::H1,
            url_list: vec![at.clone()],
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(&[]),
            is_redirect_tainted: false,
            checked_cors: None,
        };
        (at, Ok(response))
    };
    state.pipeline.network_handle = Rc::new(NetworkHandle::mock_with_responses(vec![
        resource(
            MISSING,
            200,
            "text/html",
            r#"<!doctype html>
            <link rel="stylesheet" href="/sheet.css"><style>#y { column-count: 4 }</style>
            <div id="x"></div><div id="y"></div>
            <script src="/code.js"></script>
            <script>document.getElementById('x').setAttribute('local', 'ran')</script>"#,
        ),
        resource("/sheet.css", status, "text/css", "#x { column-count: 3 }"),
        resource(
            "/code.js",
            status,
            "text/javascript",
            "document.getElementById('x').setAttribute('remote', 'ran')",
        ),
    ]));
    send(&mut state, BrowserToContent::Navigate(target));
    let columns = |id| {
        state
            .pipeline
            .dom
            .world()
            .get::<&elidex_plugin::ComputedStyle>(entity(&state, id))
            .unwrap()
            .column_count
    };
    assert_eq!(
        probe_attr(&state.pipeline, "x", "local").as_deref(),
        Some("ran")
    );
    assert_eq!(columns("y"), Some(4));
    assert_eq!(
        (
            probe_attr(&state.pipeline, "x", "remote").as_deref(),
            columns("x")
        ),
        if status == 200 {
            (Some("ran"), Some(3))
        } else {
            (None, None)
        }
    );
}

#[test]
fn text_subresources_ok() {
    check_text_subresources(200);
}

#[test]
fn text_subresources_not_found() {
    check_text_subresources(404);
}

#[test]
fn text_subresources_redirect_without_location() {
    check_text_subresources(302);
}

thread_local! {
    pub(super) static RETIRE_BEFORE_INSTALL: std::cell::Cell<Option<elidex_net::broker::NetworkRoot>> =
        const { std::cell::Cell::new(None) };
}

#[test]
fn a_first_document_is_installed_only_in_a_live_tab() {
    let process = elidex_net::broker::spawn_network_process(crate::net_test_support::client(false));
    let (owner, source) = process.create_root();
    let (browser, content) = crate::ipc::channel_pair();
    // The offline error document cannot signal retirement of the original source.
    crate::document_activation::REJECT_NEXT
        .set(Some(elidex_net::broker::RegistrationError::Timeout));
    RETIRE_BEFORE_INSTALL.set(Some(owner));
    let state = super::load_initial_document(
        super::BrowserChannel::new(content, Box::new(|| {})),
        &Rc::new(source),
        std::sync::Arc::new(elidex_net::CookieJar::new()),
        test_web_storage(),
        &url("http://127.0.0.1/"),
        default_viewport(),
    );
    assert!(crate::document_activation::REJECT_NEXT.take().is_none());
    assert!(RETIRE_BEFORE_INSTALL.take().is_none());
    assert!(state.is_none());
    assert!(browser.try_recv().is_err());
}

#[test]
fn document_shaping_lifetime() {
    use elidex_text::{shape_text, FontDatabase, FontStyle};
    use std::sync::Arc;

    let (state, _browser) = in_the_middle(PAGE);
    let old = &state.pipeline;
    let data = include_bytes!("../../../text/elidex-shaping/tests/fixtures/latin.ttf");
    let fonts = Arc::new(FontDatabase::from_fixtures(&[data], "Straße Å").for_document());
    let id = fonts.query(&["serif"], 400, FontStyle::Normal).unwrap();
    let draw = |db: &FontDatabase| shape_text(db, id, 17.25, "AAA").unwrap();
    let expected = draw(&fonts);
    let mut pipeline = error_document(
        NavigableFacts::top_level(),
        LoadFailure::NoResponse,
        None,
        &fonts,
        crate::DocumentInput::for_test(&old.network_handle),
        old.registry.clone(),
        None,
        old.viewport,
        crate::ipc::DeviceFacts::default(),
        crate::DocumentActivation::new(true),
    );
    let current = Arc::clone(&pipeline.font_db);
    assert!(!Arc::ptr_eq(&fonts, &current));
    let before = current.shaping_hits();
    assert_eq!(draw(&current), expected);
    assert_eq!(current.shaping_hits(), before);
    assert_eq!(draw(&current), expected);
    assert_eq!(current.shaping_hits(), before + 1);
    pipeline.destroy();
    let retired = current.shaping_hits();
    assert_eq!(draw(&current), expected);
    assert_eq!(draw(&current), expected);
    assert_eq!(current.shaping_hits(), retired);
    assert_eq!(draw(&fonts), expected);
    assert_eq!(fonts.shaping_hits(), 1);
}
