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
//!
//! A redirect also clears the entry's classic history API state (step 21.17 of the
//! same loop, `LoadedDocument::redirected`): those tests start from an entry whose
//! state is non-null, written by the real `replaceState` drain.

use elidex_navigation::DrainCoordinator;

use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{
    base, build_test_content_state_with_url, drain_browser, eval, probe_attr, serve_page,
    serve_redirected_page, test_web_storage, url,
};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};

/// Records the initial script's view of `location.href` on `#x`.
const PAGE: &str = r#"<div id="x"></div><script>document.getElementById('x').setAttribute('boot', location.href);</script>"#;

/// Calls `pushState` from an initial script.
const PUSH_STATE_PAGE: &str =
    r#"<div id="x"></div><script>history.pushState(null, '', '/pushed');</script>"#;

/// `expr` evaluated in the live VM after the commit.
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
/// `commit_rebuilt_document`).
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

// ---------------------------------------------------------------------------
// A redirect clears the entry's classic history API state (HTML §7.4.5 step 21.17)
// ---------------------------------------------------------------------------

/// Records the initial script's view of `history.state` (`n` of the stored object,
/// or `null`) on `#x`.
const STATE_PAGE: &str = r#"<div id="x"></div><script>document.getElementById('x').setAttribute('boot_state', history.state === null ? 'null' : String(history.state.n));</script>"#;

/// A state with one entry at `at` whose classic history API state is `{n: 7}`,
/// written by the real `replaceState` drain.
fn state_with_seeded_entry(
    at: &url::Url,
) -> (
    ContentState,
    LocalChannel<BrowserToContent, ContentToBrowser>,
) {
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", at.clone());
    state.nav_controller.push(at.clone());
    eval(&mut state.pipeline, "history.replaceState({n: 7}, '')");
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    assert!(
        entry_state(&state, 0).is_some(),
        "the fixture entry must start with a non-null state"
    );
    drain_browser(&browser);
    (state, browser)
}

fn entry_state(state: &ContentState, index: usize) -> Option<Vec<u8>> {
    state
        .nav_controller
        .entry(index)
        .and_then(|e| e.classic_history_api_state.clone())
}

fn boot_state(state: &ContentState) -> Option<String> {
    probe_attr(&state.pipeline, "x", "boot_state")
}

/// A cross-document traversal and a following reload, each through a redirect to
/// another origin: the first script sees `null`, the entry takes the final URL and
/// loses its state, and a reload with no redirect keeps it `null`.
#[test]
fn traversal_through_a_redirect_clears_the_entry_state() {
    let (old, other, new) = (
        url("https://example.com/old"),
        url("https://example.com/other"),
        url("https://other.example/new"),
    );
    let (mut state, browser) = state_with_seeded_entry(&old);
    state.nav_controller.push(other); // index 1, the cursor
    serve_redirected_page(&mut state, &old, &new, STATE_PAGE);

    assert!(handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Commit(0),
        None
    ));

    assert_eq!(boot_state(&state).as_deref(), Some("null"));
    assert_eq!(state.nav_controller.current_index(), 0);
    assert_eq!(state.nav_controller.entry(0).map(|e| &e.url), Some(&new));
    assert_eq!(entry_state(&state, 0), None);
    let _ = notifications(&browser);

    // A reload of the committed entry, with no redirect now.
    serve_page(&mut state, &new, STATE_PAGE);
    assert!(handle_navigate(
        &mut state,
        &new,
        HistoryCursorOp::Keep,
        None
    ));
    assert_eq!(boot_state(&state).as_deref(), Some("null"));
    assert_eq!(entry_state(&state, 0), None);
}

/// A reload through a redirect clears the state as well.
#[test]
fn reload_through_a_redirect_clears_the_entry_state() {
    let (old, new) = (
        url("https://example.com/old"),
        url("https://other.example/new"),
    );
    let (mut state, _browser) = state_with_seeded_entry(&old);
    serve_redirected_page(&mut state, &old, &new, STATE_PAGE);

    assert!(handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Keep,
        None
    ));

    assert_eq!(boot_state(&state).as_deref(), Some("null"));
    assert_eq!(state.nav_controller.current_url(), Some(&new));
    assert_eq!(entry_state(&state, 0), None);
}

/// A chain that returns to the requested URL (A -> B -> A) is still a redirect: the
/// URL comparison cannot tell, `LoadedDocument::redirected` does.
#[test]
fn a_chain_returning_to_the_requested_url_clears_the_entry_state() {
    let (a, b) = (url("https://example.com/a"), url("https://other.example/b"));
    let (mut state, _browser) = state_with_seeded_entry(&a);
    state.pipeline.network_handle =
        crate::net_test_support::redirected_page_handle(&[a.clone(), b, a.clone()], STATE_PAGE);

    assert!(handle_navigate(&mut state, &a, HistoryCursorOp::Keep, None));

    assert_eq!(boot_state(&state).as_deref(), Some("null"));
    assert_eq!(state.nav_controller.current_url(), Some(&a));
    assert_eq!(entry_state(&state, 0), None);
}

/// No redirect: the state reaches the first script and stays on the entry, for a
/// reload and for a traversal.
#[test]
fn without_a_redirect_the_entry_state_is_kept() {
    let (old, other) = (
        url("https://example.com/old"),
        url("https://example.com/other"),
    );
    let (mut state, _browser) = state_with_seeded_entry(&old);
    let before = entry_state(&state, 0);
    serve_page(&mut state, &old, STATE_PAGE);

    assert!(handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Keep,
        None
    ));

    assert_eq!(boot_state(&state).as_deref(), Some("7"));
    assert_eq!(entry_state(&state, 0), before);

    state.nav_controller.push(other); // index 1, the cursor
    serve_page(&mut state, &old, STATE_PAGE);

    assert!(handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Commit(0),
        None
    ));

    assert_eq!(boot_state(&state).as_deref(), Some("7"));
    assert_eq!(state.nav_controller.current_index(), 0);
    assert_eq!(entry_state(&state, 0), before);
}

/// A load that fails leaves the entry (URL and state) alone and the cursor where it
/// was.
#[test]
fn a_failed_load_leaves_the_entry_and_the_cursor_untouched() {
    let (old, other) = (
        url("https://example.com/old"),
        url("https://example.com/other"),
    );
    let (mut state, _browser) = state_with_seeded_entry(&old);
    state.nav_controller.push(other.clone()); // index 1, the cursor
    let before = entry_state(&state, 0);
    // The scaffold's network is disconnected: no response is available.

    assert!(!handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Commit(0),
        None
    ));

    assert_eq!(state.nav_controller.current_index(), 1);
    assert_eq!(state.nav_controller.entry(0).map(|e| &e.url), Some(&old));
    assert_eq!(entry_state(&state, 0), before);
    assert_eq!(state.nav_controller.current_url(), Some(&other));
}

// ---------------------------------------------------------------------------
// First load
// ---------------------------------------------------------------------------

/// The first load commits the landed URL: the only `UrlChanged` and the entry carry
/// it, and a later Back through the chrome's `GoBack` dispatch requests it, not the
/// URL the tab was opened with.
#[test]
fn first_load_commits_the_landed_url_and_back_requests_it() {
    let (requested, landed, other) = (
        url("https://example.com/old"),
        url("https://example.com/new"),
        url("https://example.com/other"),
    );
    let (browser, content) = crate::ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let viewport = elidex_plugin::Size::new(
        crate::DEFAULT_VIEWPORT_WIDTH,
        crate::DEFAULT_VIEWPORT_HEIGHT,
    );
    let mut state = super::load_initial_document(
        content,
        crate::net_test_support::redirected_page_handle(
            &[requested.clone(), landed.clone()],
            "<p>first</p>",
        ),
        std::sync::Arc::new(elidex_net::CookieJar::new()),
        test_web_storage(),
        &requested,
        crate::ipc::ViewportCell::new(viewport),
        Box::new(|| {}),
    )
    .expect("the first load succeeds");

    let (urls, _) = notifications(&browser);
    assert_eq!(
        urls,
        std::slice::from_ref(&landed),
        "the only UrlChanged is the landed URL"
    );
    assert_eq!(state.nav_controller.len(), 1);
    assert_eq!(state.nav_controller.current_url(), Some(&landed));

    serve_page(&mut state, &other, "<p>other</p>");
    assert!(handle_navigate(
        &mut state,
        &other,
        HistoryCursorOp::Push,
        None
    ));
    assert_eq!(state.nav_controller.len(), 2);

    // The mock answers only a request for the landed URL.
    serve_page(&mut state, &landed, "<p>back</p>");
    super::message_dispatch::handle_message_public(BrowserToContent::GoBack, &mut state);

    assert_eq!(state.nav_controller.current_index(), 0);
    assert_eq!(state.pipeline.url.as_ref(), Some(&landed));
    assert_eq!(state.nav_controller.current_url(), Some(&landed));
}

// ---------------------------------------------------------------------------
// No credentials where the URL is shown
// ---------------------------------------------------------------------------

/// A redirect to `https://user:pw@...`: the title omits the credentials; the document
/// URL, the entry and `UrlChanged` keep the full URL.
#[test]
fn redirect_to_a_credentialed_url_keeps_the_credentials_out_of_the_title() {
    let (mut state, browser) = seeded_at_base();
    let (old, new) = (
        url("https://example.com/old"),
        url("https://user:pw@example.com/new"),
    );
    serve_redirected_page(&mut state, &old, &new, PAGE);
    drain_browser(&browser);

    assert!(handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Push,
        None
    ));

    let (urls, titles) = notifications(&browser);
    assert_eq!(
        titles.last().map(String::as_str),
        Some("elidex \u{2014} https://example.com/new")
    );
    assert_eq!(urls.last(), Some(&new));
    assert_eq!(state.pipeline.url.as_ref(), Some(&new));
    assert_eq!(state.nav_controller.current_url(), Some(&new));
}
