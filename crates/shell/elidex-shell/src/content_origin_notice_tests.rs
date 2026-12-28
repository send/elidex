//! What is broadcast to an origin (HTML §12.2.1 *broadcast*, IndexedDB `versionchange`)
//! names that origin, and each document that receives it compares it with its own.

use elidex_plugin::SecurityOrigin;
use elidex_script_session::DocumentTarget;

use super::message_dispatch::handle_message;
use super::test_support::{build_test_content_state_with_url, probe_attr, serve_page};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};

/// Records on `#x` every `storage` event, and every `versionchange` of its own open
/// database `db`.
const PAGE: &str = r#"<div id="x"></div><script>
var x = document.getElementById('x');
window.addEventListener('storage', function (e) { x.setAttribute('storage', e.newValue); });
indexedDB.open('db', 1).onsuccess = function (e) {
  x.setAttribute('db', 'open');
  e.target.result.onversionchange = function (ev) {
    x.setAttribute('versionchange', ev.oldVersion + ':' + ev.newVersion);
  };
};
</script>"#;

type BrowserEnd = LocalChannel<BrowserToContent, ContentToBrowser>;

fn page_a() -> url::Url {
    url::Url::parse("https://example.com/a").unwrap()
}

fn page_b() -> url::Url {
    url::Url::parse("https://other.example/b").unwrap()
}

fn tab_at_a() -> (ContentState, BrowserEnd) {
    let (mut state, browser) = build_test_content_state_with_url(PAGE, page_a());
    state.nav_controller.push(page_a());
    assert_eq!(recorded(&mut state, "db").as_deref(), Some("open"));
    (state, browser)
}

fn navigate(state: &mut ContentState, url: &url::Url) {
    serve_page(state, url, PAGE);
    assert!(handle_message(
        BrowserToContent::Navigate(url.clone()),
        state
    ));
    assert_eq!(state.pipeline.url.as_ref(), Some(url), "the page must load");
}

/// Send the tab both notices, for `origin`.
fn send_notices(browser: &BrowserEnd, origin: &SecurityOrigin) {
    let target = DocumentTarget::Origin(origin.clone());
    browser
        .send(BrowserToContent::StorageEvent {
            target: target.clone(),
            key: Some("k".into()),
            old_value: None,
            new_value: Some("new".into()),
            url: "https://example.com/other".into(),
        })
        .unwrap();
    browser
        .send(BrowserToContent::IdbVersionChange {
            target,
            request_id: 1,
            db_name: "db".into(),
            old_version: 1,
            new_version: Some(2),
        })
        .unwrap();
}

/// Handle every message that waits for the tab. Returns how many there were.
fn deliver(state: &mut ContentState) -> usize {
    let mut count = 0;
    while let Ok(message) = state.channel.try_recv() {
        assert!(handle_message(message, state));
        count += 1;
    }
    count
}

/// What the page recorded under `attr`.
fn recorded(state: &mut ContentState, attr: &str) -> Option<String> {
    state.page_changed();
    probe_attr(&state.pipeline, "x", attr)
}

/// `versionchange` is `None` because a page's connections do not outlive its turn yet
/// (`#11-idb-transaction-turn-spanning`). The change that keeps them turns it into
/// `Some("1:2")`.
#[test]
fn a_document_of_the_origin_gets_the_notices() {
    let (mut state, browser) = tab_at_a();
    send_notices(&browser, &SecurityOrigin::from_url(&page_a()));

    assert_eq!(deliver(&mut state), 2);

    assert_eq!(recorded(&mut state, "storage").as_deref(), Some("new"));
    assert_eq!(recorded(&mut state, "versionchange"), None);
}

/// The comparison is with the document that is there when the notice arrives, so the next
/// page of the origin gets it too. That is a defect against HTML §12.2.1 *broadcast*, which
/// takes the `Storage` objects of the moment of the change
/// (`#11-storage-broadcast-per-document-recipient`).
///
/// The rows for `versionchange` test nothing until a page's connections outlive its turn
/// (see [`a_document_of_the_origin_gets_the_notices`]).
#[test]
fn the_notices_are_for_the_documents_that_receive_them() {
    for (next, storage) in [
        (page_a().join("/next").unwrap(), Some("new")),
        (page_b(), None),
    ] {
        let (mut state, browser) = tab_at_a();
        send_notices(&browser, &SecurityOrigin::from_url(&page_a()));
        navigate(&mut state, &next);

        assert_eq!(deliver(&mut state), 2, "{next}");

        assert_eq!(recorded(&mut state, "db").as_deref(), Some("open"));
        assert_eq!(
            recorded(&mut state, "storage").as_deref(),
            storage,
            "{next}"
        );
        assert_eq!(recorded(&mut state, "versionchange"), None, "{next}");
    }
}

/// Each notice is answered once, also by a document that it is not for: whoever waits for
/// the connections to close must not wait for a document that has none.
#[test]
fn every_receiver_answers_a_version_change() {
    for origin in [
        SecurityOrigin::from_url(&page_a()),
        SecurityOrigin::opaque(),
    ] {
        let (mut state, browser) = tab_at_a();
        send_notices(&browser, &origin);
        deliver(&mut state);

        let mut answers = 0;
        while let Ok(message) = browser.try_recv() {
            if let ContentToBrowser::IdbConnectionsClosed {
                request_id,
                db_name,
            } = message
            {
                assert_eq!((request_id, db_name.as_str()), (1, "db"));
                answers += 1;
            }
        }
        assert_eq!(answers, 1, "{origin:?}");
    }
}
