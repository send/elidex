//! What the browser records of an error document.

use std::sync::Arc;
use std::time::{Duration, Instant};

use elidex_net::broker::NetworkHandle;

use super::tab::TabManager;
use super::test_support::{app_at, base, url};
use super::App;
use crate::chrome::ChromeState;
use crate::ipc::BrowserToContent;

const MISSING: &str = "https://example.com/x";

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
                is_redirect_tainted: false,
                credentialed_network: false,
            }),
        )
    });
    let (browser, content) = crate::ipc::channel_pair();
    let web_storage = Arc::new(elidex_storage_core::WebStorageManager::new(
        std::env::temp_dir().join(format!("elidex-visits-{}", uuid::Uuid::new_v4())),
    ));
    let thread = crate::content::spawn_content_thread_url(
        content,
        NetworkHandle::mock_with_responses(answers.into()),
        Arc::new(elidex_net::CookieJar::new()),
        web_storage,
        first.clone(),
        crate::ipc::ViewportCell::new(elidex_plugin::Size::new(800.0, 600.0)),
        Box::new(|| {}),
    );
    let profile = std::env::temp_dir().join(format!("elidex-visits-{}", uuid::Uuid::new_v4()));
    let mut app = app_at("<p>idle</p>", base());
    app.browser_db = Some(elidex_storage_core::BrowserDb::open(&profile).unwrap());
    let mut tabs = TabManager::new();
    tabs.create_tab(browser, thread, ChromeState::new(None), String::new());
    app.tab_manager = Some(tabs);

    let origin = Some(base().origin().ascii_serialization());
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
    let _ = std::fs::remove_dir_all(profile);
}
