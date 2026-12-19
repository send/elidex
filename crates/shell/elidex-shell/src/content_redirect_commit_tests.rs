//! A navigation that redirects commits the **post-redirect** URL (`LoadedDocument::url`)
//! everywhere: the document URL the VM sees, the session-history entry, the browser
//! notification and the title (HTML §7.4.5 *create navigation params by fetching*,
//! redirect loop: "Set currentURL to locationURL. Set entry's URL to currentURL.").
//!
//! Oracle: [`serve_redirected_page`] makes the mock network answer a request for
//! `requested` with a response whose `url` is `landed` (what the network layer
//! returns after following a redirect). The page's initial script records
//! `location.href` into the DOM, so the *initial-script* view of the URL is checked
//! as well as the post-commit view.

use elidex_navigation::DrainCoordinator;

use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{
    base, build_test_content_state_with_url, drain_browser, eval, probe_attr, serve_redirected_page,
};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};

fn url(s: &str) -> url::Url {
    url::Url::parse(s).unwrap()
}

/// Records the initial script's view of `location.href` on `#x`.
const PAGE: &str = r#"<div id="x"></div><script>document.getElementById('x').setAttribute('boot', location.href);</script>"#;

/// Calls `pushState` from an initial script.
const PUSH_STATE_PAGE: &str =
    r#"<div id="x"></div><script>history.pushState(null, '', '/pushed');</script>"#;

/// `location.<prop>` read back from the live VM after the commit.
fn live(state: &mut ContentState, expr: &str) -> Option<String> {
    eval(
        &mut state.pipeline,
        &format!("document.getElementById('x').setAttribute('after', {expr})"),
    );
    probe_attr(&state.pipeline, "x", "after")
}

/// `(UrlChanged urls, TitleChanged titles)` shipped since the last drain.
fn notifications(
    browser: &LocalChannel<BrowserToContent, ContentToBrowser>,
) -> (Vec<url::Url>, Vec<String>) {
    let (mut urls, mut titles) = (Vec::new(), Vec::new());
    while let Ok(msg) = browser.try_recv() {
        match msg {
            ContentToBrowser::UrlChanged(u) => urls.push(u),
            ContentToBrowser::TitleChanged(t) => titles.push(t),
            _ => {}
        }
    }
    (urls, titles)
}

fn seeded_at_base() -> (
    ContentState,
    LocalChannel<BrowserToContent, ContentToBrowser>,
) {
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", base());
    state.nav_controller.push(base());
    (state, browser)
}

/// A fresh navigation: VM URL, `pipeline.url`, the pushed entry, `UrlChanged` and the
/// title all carry the final URL.
#[test]
fn push_navigation_commits_the_post_redirect_url() {
    let (mut state, browser) = seeded_at_base();
    let (old, new) = (
        url("https://example.com/old"),
        url("https://example.com/new"),
    );
    serve_redirected_page(&mut state, &old, &new, PAGE);
    drain_browser(&browser);

    assert!(handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Push,
        None
    ));

    assert_eq!(state.pipeline.url.as_ref(), Some(&new));
    assert_eq!(
        probe_attr(&state.pipeline, "x", "boot").as_deref(),
        Some(new.as_str())
    );
    assert_eq!(
        live(&mut state, "location.href").as_deref(),
        Some(new.as_str())
    );
    assert_eq!(state.nav_controller.len(), 2);
    assert_eq!(state.nav_controller.current_url(), Some(&new));
    let (urls, titles) = notifications(&browser);
    assert_eq!(urls.last(), Some(&new));
    assert!(!urls.contains(&old));
    assert_eq!(titles.last(), Some(&format!("elidex \u{2014} {new}")));
}

/// A cross-document traversal to an entry whose URL now redirects: the entry's URL is
/// rewritten to the final URL (identity and URL written together by
/// `restamp_current_document`).
#[test]
fn traversal_to_a_redirecting_entry_commits_the_final_url() {
    let (old, other, new) = (
        url("https://example.com/old"),
        url("https://example.com/other"),
        url("https://example.com/new"),
    );
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", other.clone());
    state.nav_controller.push(old.clone()); // index 0
    state.nav_controller.push(other); // index 1, the cursor
    serve_redirected_page(&mut state, &old, &new, PAGE);
    drain_browser(&browser);

    assert!(handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Commit(0),
        None
    ));

    assert_eq!(state.nav_controller.current_index(), 0);
    assert_eq!(state.nav_controller.len(), 2, "a traversal adds no entry");
    assert_eq!(state.nav_controller.entry(0).map(|e| &e.url), Some(&new));
    assert_eq!(state.pipeline.url.as_ref(), Some(&new));
    assert_eq!(
        live(&mut state, "location.href").as_deref(),
        Some(new.as_str())
    );
    let (urls, _) = notifications(&browser);
    assert_eq!(urls.last(), Some(&new));
    assert!(!urls.contains(&old));
}

/// A reload (`Keep`) of an entry whose URL now redirects replaces that entry's URL in
/// place and adds no entry.
#[test]
fn reload_of_a_redirecting_entry_commits_the_final_url() {
    let (old, new) = (
        url("https://example.com/old"),
        url("https://example.com/new"),
    );
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", old.clone());
    state.nav_controller.push(old.clone());
    serve_redirected_page(&mut state, &old, &new, PAGE);
    drain_browser(&browser);

    assert!(handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Keep,
        None
    ));

    assert_eq!(state.nav_controller.len(), 1);
    assert_eq!(state.nav_controller.current_url(), Some(&new));
    assert_eq!(state.pipeline.url.as_ref(), Some(&new));
    assert_eq!(
        live(&mut state, "location.href").as_deref(),
        Some(new.as_str())
    );
    let (urls, _) = notifications(&browser);
    assert_eq!(urls.last(), Some(&new));
}

/// The fragment of the final URL (what a redirect that inherits or sets one produces)
/// is the document's: `location.hash` reads the final URL's, not the requested one's.
#[test]
fn location_hash_reads_the_final_urls_fragment() {
    let (mut state, browser) = seeded_at_base();
    let (old, new) = (
        url("https://example.com/old#s"),
        url("https://example.com/new#t"),
    );
    serve_redirected_page(&mut state, &old, &new, PAGE);
    drain_browser(&browser);

    assert!(handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Push,
        None
    ));

    assert_eq!(live(&mut state, "location.hash").as_deref(), Some("#t"));
    assert_eq!(state.nav_controller.current_url(), Some(&new));
}

/// An initial script's `pushState` survives the commit: the VM URL stays the pushed
/// one (the commit does not overwrite it), the entry pushed for the navigation is the
/// loaded document's URL, and the history drain then applies the `pushState` as a
/// further same-document entry.
#[test]
fn initial_script_push_state_survives_the_commit() {
    let (mut state, browser) = seeded_at_base();
    let (old, new, pushed) = (
        url("https://example.com/old"),
        url("https://example.com/new"),
        url("https://example.com/pushed"),
    );
    serve_redirected_page(&mut state, &old, &new, PUSH_STATE_PAGE);
    drain_browser(&browser);

    assert!(handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Push,
        None
    ));

    assert_eq!(
        live(&mut state, "location.href").as_deref(),
        Some(pushed.as_str()),
        "the commit must not undo the initial script's pushState"
    );
    assert_eq!(
        state.nav_controller.current_url(),
        Some(&new),
        "the navigation's entry is the loaded document's URL, not the VM's"
    );

    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);

    assert_eq!(state.nav_controller.len(), 3);
    assert_eq!(state.nav_controller.entry(1).map(|e| &e.url), Some(&new));
    assert_eq!(state.nav_controller.current_url(), Some(&pushed));
}
