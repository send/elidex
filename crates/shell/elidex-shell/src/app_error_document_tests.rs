//! App-mode (legacy inline) mirror of `content_error_document_tests`, and what the
//! browser records of an error document.

use std::sync::Arc;
use std::time::{Duration, Instant};

use elidex_net::broker::{NetworkHandle, NetworkRoot};
use elidex_plugin::Vector;
use elidex_script_session::NavigationType;

use super::tab::TabManager;
use super::test_support::{
    app_at, attr_value, base, current_index, entry_url, eval, history_len,
    seed_cross_document_pair, serve_page, url,
};
use super::App;
use crate::chrome::{ChromeAction, ChromeState};
use crate::ipc::BrowserToContent;
use crate::net_test_support::{sent_requests, status_handle};
use crate::pipeline::error_document::error_text;
use crate::PipelineResult;

const MISSING: &str = "https://example.com/x";
const NO_ANSWER: &str = "The page of example.com could not be loaded: there was no answer.";
const TALL: &str = r#"<body style="margin: 0"><div id="x" style="height: 5000px"></div></body>"#;

fn pipeline(app: &mut App) -> &mut PipelineResult {
    &mut app.interactive.as_mut().unwrap().pipeline
}

fn chrome_address(app: &App) -> &str {
    &app.interactive.as_ref().unwrap().chrome.address_text
}

/// The network records the requests and answers none.
fn no_answers(app: &mut App) {
    pipeline(app).network_handle = std::rc::Rc::new(NetworkHandle::mock_with_responses(Vec::new()));
}

fn requests(app: &mut App) -> Vec<String> {
    sent_requests(&pipeline(app).network_handle)
}

/// A navigation fails, a reload fails, a reload is answered, and a way back fails.
#[test]
fn app_a_failed_load_commits_an_error_document() {
    let mut app = app_at("<p>doc</p>", base());
    no_answers(&mut app);

    app.navigate(&url(MISSING), NavigationType::Push);
    assert_eq!(requests(&mut app), [format!("GET {MISSING}")]);
    assert_eq!(error_text(pipeline(&mut app)), NO_ANSWER);
    assert_eq!(history_len(&app), 2);
    assert_eq!(current_index(&app), 1);
    assert_eq!(entry_url(&app, 1).as_deref(), Some(MISSING));
    assert_eq!(chrome_address(&app), MISSING);
    assert_eq!(
        app.interactive.as_ref().unwrap().window_title,
        format!("elidex \u{2014} {MISSING}")
    );

    app.handle_chrome_action(ChromeAction::Reload);
    assert_eq!(requests(&mut app), [format!("GET {MISSING}")]);
    assert_eq!(error_text(pipeline(&mut app)), NO_ANSWER);
    assert_eq!(history_len(&app), 2);

    serve_page(&mut app, &url(MISSING), "<div doc='answer'></div>");
    app.handle_chrome_action(ChromeAction::Reload);
    assert_eq!(requests(&mut app), [format!("GET {MISSING}")]);
    assert_eq!(attr_value(&app, "div", "doc").as_deref(), Some("answer"));
    assert!(!pipeline(&mut app).is_error_document());
    assert_eq!(history_len(&app), 2);

    app.handle_chrome_action(ChromeAction::Back);
    assert_eq!(requests(&mut app), [format!("GET {}", base())]);
    assert_eq!(error_text(pipeline(&mut app)), NO_ANSWER);
    assert_eq!(current_index(&app), 0);
    assert_eq!(history_len(&app), 2);
    assert_eq!(chrome_address(&app), base().as_str());
}

/// `traverse_to` handled the step, also when its document is an error document.
#[test]
fn app_a_traversal_to_an_error_document_is_handled() {
    let mut app = app_at("<p>doc</p>", base());
    seed_cross_document_pair(&mut app);
    assert!(app.traverse_to(0, &base()));
    assert_eq!(error_text(pipeline(&mut app)), NO_ANSWER);
    assert_eq!(current_index(&app), 0);
}

/// The pipeline that owns the network process passes it to the next document.
#[test]
fn app_the_network_process_outlives_the_document() {
    let process = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let mut app = app_at("<p>doc</p>", base());
    no_answers(&mut app);
    pipeline(&mut app).broker_keepalive = Some(process);

    app.navigate(&url(MISSING), NavigationType::Push);
    assert!(pipeline(&mut app).is_error_document());
    assert!(pipeline(&mut app).broker_keepalive.is_some());

    serve_page(&mut app, &url(MISSING), "<p>next</p>");
    app.navigate(&url(MISSING), NavigationType::Reload);
    assert!(!pipeline(&mut app).is_error_document());
    assert!(pipeline(&mut app).broker_keepalive.is_some());
}

/// A URL that is refused, and a URL whose scheme gives no document: the page, its script
/// state and the history stay. An unknown scheme gives an error document.
#[test]
fn app_only_an_unknown_scheme_commits_an_error_document() {
    for target in [
        "javascript:document.body.id='ran'",
        "mailto:x",
        "tel:1",
        "blob:https://example.com/7c1a6a3e-3f43-4a0e-9d0c-0d6f3f7f6a11",
        "data:text/html,x",
        "about:blank",
    ] {
        for typed in [true, false] {
            let mut app = app_at("<p>doc</p>", base());
            no_answers(&mut app);
            eval(&mut app, "globalThis.kept = 'kept'");
            if typed {
                app.handle_chrome_action(ChromeAction::Navigate(target.to_owned()));
            } else if !target.starts_with("javascript:") {
                app.navigate(&url(target), NavigationType::Push);
            }
            assert!(requests(&mut app).is_empty(), "{target}");
            let page = pipeline(&mut app);
            assert_eq!(
                page.runtime.eval_string("globalThis.kept"),
                "kept",
                "{target}"
            );
            assert_eq!(page.url, Some(base()), "{target}");
            assert_eq!(history_len(&app), 1, "{target}");
        }
    }

    let mut app = app_at("<p>doc</p>", base());
    no_answers(&mut app);
    app.navigate(&url("foo:x"), NavigationType::Push);
    assert!(requests(&mut app).is_empty());
    assert_eq!(
        error_text(pipeline(&mut app)),
        "The page could not be loaded: this kind of address is not supported."
    );
    assert_eq!(entry_url(&app, 1).as_deref(), Some("foo:x"));
}

/// An answer with status 204 or 205 (HTML §7.4.5 step 5.6): the document that is open
/// stays, with its history, its address and its title, and gets no `unload`.
#[test]
fn app_an_answer_without_a_document_changes_nothing() {
    for status in [204, 205] {
        for reload in [false, true] {
            let mut app = app_at("<p>doc</p>", base());
            eval(
                &mut app,
                "globalThis.kept = 'kept';
                 window.addEventListener('unload', () => { kept = 'unloaded'; });",
            );
            let target = if reload { base() } else { url(MISSING) };
            pipeline(&mut app).network_handle = status_handle(status, &target, &[], "");
            let title = app.interactive.as_ref().unwrap().window_title.clone();
            let address = chrome_address(&app).to_owned();

            if reload {
                app.handle_chrome_action(ChromeAction::Reload);
            } else {
                app.navigate(&target, NavigationType::Push);
            }

            assert_eq!(requests(&mut app), [format!("GET {target}")], "{status}");
            let page = pipeline(&mut app);
            assert_eq!(page.runtime.eval_string("kept"), "kept", "{status}");
            assert_eq!(page.url, Some(base()), "{status}");
            assert_eq!(history_len(&app), 1, "{status}");
            assert_eq!(chrome_address(&app), address, "{status}");
            assert_eq!(app.interactive.as_ref().unwrap().window_title, title);
        }
    }
}

/// The entry keeps the scroll offset of its page while an error document stands for it.
#[test]
fn app_a_failed_load_keeps_the_scroll_offset_of_the_entry() {
    let scrolled = Vector::new(0.0, 500.0);
    // A reload fails.
    let mut app = app_at(TALL, base());
    no_answers(&mut app);
    pipeline(&mut app).commit_page_scroll(Some(scrolled));
    app.handle_chrome_action(ChromeAction::Reload);
    serve_page(&mut app, &base(), TALL);
    app.handle_chrome_action(ChromeAction::Reload);
    assert!(!pipeline(&mut app).is_error_document());
    assert_eq!(pipeline(&mut app).scroll_offset(), scrolled);

    // The way back to the page fails.
    let mut app = app_at(TALL, base());
    pipeline(&mut app).commit_page_scroll(Some(scrolled));
    serve_page(&mut app, &url(MISSING), "<p>next</p>");
    app.navigate(&url(MISSING), NavigationType::Push);
    app.handle_chrome_action(ChromeAction::Back);
    assert_eq!(current_index(&app), 0);
    assert_eq!(pipeline(&mut app).scroll_offset(), Vector::new(0.0, 0.0));
    serve_page(&mut app, &base(), TALL);
    app.handle_chrome_action(ChromeAction::Reload);
    assert!(!pipeline(&mut app).is_error_document());
    assert_eq!(pipeline(&mut app).scroll_offset(), scrolled);
}

/// Handle the messages of the one tab until its address is `address`.
#[track_caller]
fn drain_until_address(app: &mut App, address: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        app.drain_content_messages();
        let tab = &app.tab_manager.as_ref().unwrap().tabs()[0];
        if tab.chrome.address_text == address {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the address is {}",
            tab.chrome.address_text
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A tab with a page, a failed load and another page: the address is that of each, the
/// failed load is no visit, and the tab has no origin during it.
#[test]
fn an_error_document_is_no_visit_and_has_no_origin() {
    let pages = ["https://example.com/a", "https://example.com/c"];
    let [first, last] = pages.map(url);
    let answers = [&first, &last].map(|at| {
        (
            at.clone(),
            Ok(elidex_net::Response {
                status: 200,
                headers: vec![("content-type".into(), "text/html".into())],
                body: "<p>page</p>".into(),
                url: at.clone(),
                version: elidex_net::HttpVersion::H1,
                url_list: vec![at.clone()],
                encoded_size: None,
                status_message: std::borrow::Cow::Borrowed(&[]),
                is_redirect_tainted: false,
                checked_cors: None,
            }),
        )
    });
    let (browser, content) = crate::ipc::channel_pair();
    let web_storage = Arc::new(elidex_storage_core::WebStorageManager::new(
        std::env::temp_dir().join(format!("elidex-visits-{}", uuid::Uuid::new_v4())),
    ));
    let thread = crate::content::spawn_content_thread_url(
        content,
        (NetworkHandle::mock_with_responses(answers.into()), None),
        Arc::new(elidex_net::CookieJar::new()),
        web_storage,
        first.clone(),
        crate::ipc::ViewportCell::new(elidex_plugin::Size::new(800.0, 600.0)),
        Box::new(|| {}),
    );
    let profile = elidex_storage_core::ProfileRoot::temporary().unwrap();
    let mut app = app_at("<p>idle</p>", base());
    app.browser_db = Some(elidex_storage_core::BrowserDb::open(&profile).unwrap());
    let mut tabs = TabManager::new();
    tabs.create_tab(
        browser,
        thread,
        ChromeState::new(None),
        String::new(),
        NetworkRoot::disconnected(),
    );
    app.tab_manager = Some(tabs);

    let origin = Some(elidex_plugin::SecurityOrigin::from_url(&base()));
    for (at, expected) in [
        (first, origin.clone()),
        (url(MISSING), None),
        (last, origin),
    ] {
        let tab = &app.tab_manager.as_ref().unwrap().tabs()[0];
        // The first load is that of the thread.
        if at.as_str() != pages[0] {
            tab.channel
                .send(BrowserToContent::Navigate(at.clone()))
                .unwrap();
        }
        drain_until_address(&mut app, at.as_str());
        let tab = &app.tab_manager.as_ref().unwrap().tabs()[0];
        assert_eq!(tab.current_origin, expected, "{at}");
    }
    let mut visits: Vec<_> = app
        .browser_db
        .as_ref()
        .unwrap()
        .history()
        .query("example.com", 10)
        .unwrap()
        .into_iter()
        .map(|entry| (entry.url, entry.visit_count))
        .collect();
    visits.sort();
    assert_eq!(visits, pages.map(|page| (page.to_owned(), 1)));

    app.tab_manager.take().unwrap().shutdown_all();
    drop(app);
}
