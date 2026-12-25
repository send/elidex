//! A navigation that redirects commits the **post-redirect** URL (`LoadedDocument::url`)
//! everywhere: the document URL the VM sees, the session-history entry, the browser
//! notification and the title.
//!
//! Oracle: [`serve_redirected_page`] makes the mock network answer a request for
//! `requested` with a response whose `url` is `landed` (what the network layer
//! returns after following a redirect). The page's initial script records
//! `location.href` into the DOM, so the *initial-script* view of the URL is checked
//! as well as the post-commit view.
//!
//! A redirect also clears the entry's classic history API state
//! (`LoadedDocument::redirected`): those tests start from an entry whose state is
//! non-null, written by the real `replaceState` drain.

use elidex_navigation::DrainCoordinator;
use elidex_script_session::HostDriver;

use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{
    base, build_test_content_state_with_url, drain_browser, eval, probe_attr, serve_page,
    serve_redirected_page, test_web_storage, url,
};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};
use crate::net_test_support::{
    credentialed_redirect, cross_origin_redirect, fragment_redirect, pages_handle,
    same_origin_redirect, sent_requests, HREF_PAGE, PUSH_STATE_PAGE,
};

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
            ContentToBrowser::UrlChanged { url, .. } => urls.push(url),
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
    let (old, new) = same_origin_redirect();
    serve_redirected_page(&mut state, &old, &new, HREF_PAGE);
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
    let (old, new) = same_origin_redirect();
    let other = url("https://example.com/other");
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", other.clone());
    state.nav_controller.push(old.clone()); // index 0
    state.nav_controller.push(other); // index 1, the cursor
    serve_redirected_page(&mut state, &old, &new, HREF_PAGE);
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
    let (old, new) = same_origin_redirect();
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", old.clone());
    state.nav_controller.push(old.clone());
    serve_redirected_page(&mut state, &old, &new, HREF_PAGE);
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
    let (old, new) = fragment_redirect();
    serve_redirected_page(&mut state, &old, &new, HREF_PAGE);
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
    let (old, new) = same_origin_redirect();
    let pushed = url("https://example.com/pushed");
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
// A redirect clears the entry's classic history API state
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
    let (old, new) = cross_origin_redirect();
    let other = url("https://example.com/other");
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
    let (old, new) = cross_origin_redirect();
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

/// A failed load of a traversal moves the cursor to the target entry, which keeps its
/// URL and its state for a later load. The error document does not get the state.
#[test]
fn a_failed_load_moves_the_cursor_and_keeps_the_state_of_the_entry() {
    let (old, other) = (
        url("https://example.com/old"),
        url("https://example.com/other"),
    );
    let (mut state, _browser) = state_with_seeded_entry(&old);
    state.nav_controller.push(other.clone()); // index 1, the cursor
    let before = entry_state(&state, 0);
    // The scaffold's network is disconnected: no response is available.

    assert!(handle_navigate(
        &mut state,
        &old,
        HistoryCursorOp::Commit(0),
        None
    ));

    assert_eq!(state.nav_controller.current_index(), 0);
    assert_eq!(state.nav_controller.entry(0).map(|e| &e.url), Some(&old));
    assert_eq!(entry_state(&state, 0), before);
    assert_eq!(state.nav_controller.entry(1).map(|e| &e.url), Some(&other));
    assert!(state.pipeline.is_error_document());
    assert_eq!(
        state.pipeline.runtime.eval_string("String(history.state)"),
        "null"
    );
}

// ---------------------------------------------------------------------------
// First load
// ---------------------------------------------------------------------------

/// The first load commits the landed URL: the only `UrlChanged` and the entry carry
/// it, and a later Back through the chrome's `GoBack` dispatch requests it, not the
/// URL the tab was opened with.
#[test]
fn first_load_commits_the_landed_url_and_back_requests_it() {
    let (requested, landed) = same_origin_redirect();
    let other = url("https://example.com/other");
    let (browser, content) = crate::ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let viewport = elidex_plugin::Size::new(
        crate::DEFAULT_VIEWPORT_WIDTH,
        crate::DEFAULT_VIEWPORT_HEIGHT,
    );
    let mut state = super::load_initial_document(
        crate::content::BrowserChannel::new(content, Box::new(|| {})),
        crate::net_test_support::redirected_page_handle(
            &[requested.clone(), landed.clone()],
            "<p>first</p>",
        ),
        std::sync::Arc::new(elidex_net::CookieJar::new()),
        test_web_storage(),
        &requested,
        crate::ipc::ViewportCell::new(viewport),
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
// URL, origin and cookies of the new document
// ---------------------------------------------------------------------------

/// Records the initial script's URL, cookies and `localStorage` value on `#x`, and
/// writes a cookie.
const WHO_PAGE: &str = r#"<div id="x"></div><script>
var x = document.getElementById('x');
x.setAttribute('boot', [location.href, document.cookie, localStorage.getItem('who')].join('|'));
document.cookie = 'written=1';
</script>"#;

/// Each host has a cookie and a `localStorage` value that name it.
fn per_host_data(
    storage: &elidex_storage_core::WebStorageManager,
    hosts: [&url::Url; 2],
) -> std::sync::Arc<elidex_net::CookieJar> {
    let jar = elidex_net::CookieJar::new();
    for at in hosts {
        let host = at.host_str().unwrap();
        jar.set_cookie_from_script(at, &format!("who={host}"));
        storage
            .local_set(&at.origin().ascii_serialization(), "who", host)
            .unwrap();
    }
    std::sync::Arc::new(jar)
}

/// The document at `landed` sees its own URL, origin, cookies and storage, in its
/// first script and later, and its writes reach `landed` only.
fn assert_landed(
    state: &mut ContentState,
    jar: &elidex_net::CookieJar,
    requested: &url::Url,
    landed: &url::Url,
) {
    let host = landed.host_str().unwrap();
    assert_eq!(
        probe_attr(&state.pipeline, "x", "boot"),
        Some(format!("{landed}|who={host}|{host}"))
    );
    eval(&mut state.pipeline, "document.cookie = 'late=1'");
    assert_eq!(
        live(
            state,
            "[location.href, document.cookie, localStorage.getItem('who')].join('|')"
        ),
        Some(format!("{landed}|who={host}; written=1; late=1|{host}"))
    );
    assert_vm_at(state, landed);
    assert_eq!(
        jar.cookies_for_script(requested),
        format!("who={}", requested.host_str().unwrap())
    );
}

/// A redirect to another origin, in both directions, for a first load and for a
/// navigation from a document at the requested origin.
#[test]
fn a_redirected_document_has_the_landed_origins_url_and_data() {
    let (a, b) = cross_origin_redirect();
    for (requested, landed) in [(&a, &b), (&b, &a)] {
        let chain = [requested.clone(), landed.clone()];

        let (_browser, content) = crate::ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
        let storage = test_web_storage();
        let jar = per_host_data(&storage, [requested, landed]);
        let mut state = super::load_initial_document(
            crate::content::BrowserChannel::new(content, Box::new(|| {})),
            crate::net_test_support::redirected_page_handle(&chain, WHO_PAGE),
            std::sync::Arc::clone(&jar),
            storage,
            requested,
            crate::ipc::ViewportCell::new(elidex_plugin::Size::new(
                crate::DEFAULT_VIEWPORT_WIDTH,
                crate::DEFAULT_VIEWPORT_HEIGHT,
            )),
        )
        .expect("the first load succeeds");
        assert_landed(&mut state, &jar, requested, landed);

        let (mut state, _browser) =
            build_test_content_state_with_url("<p>doc</p>", requested.clone());
        state.nav_controller.push(requested.clone());
        let jar = per_host_data(&state.web_storage, [requested, landed]);
        state.pipeline.cookie_jar = Some(std::sync::Arc::clone(&jar));
        serve_redirected_page(&mut state, requested, landed, WHO_PAGE);
        assert!(handle_navigate(
            &mut state,
            requested,
            HistoryCursorOp::Push,
            None
        ));
        assert_landed(&mut state, &jar, requested, landed);
    }
}

// ---------------------------------------------------------------------------
// No credentials where the URL is shown
// ---------------------------------------------------------------------------

/// A redirect to `https://user:pw@...`: the title omits the credentials; the document
/// URL, the entry and `UrlChanged` keep the full URL.
#[test]
fn redirect_to_a_credentialed_url_keeps_the_credentials_out_of_the_title() {
    let (mut state, browser) = seeded_at_base();
    let (old, new) = credentialed_redirect();
    serve_redirected_page(&mut state, &old, &new, HREF_PAGE);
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

// ---------------------------------------------------------------------------
// Another navigation during the service-worker wait
// ---------------------------------------------------------------------------

/// The document in the service worker's scope, whose navigation waits.
fn controlled() -> url::Url {
    url("https://example.com/app/a")
}

/// The controlled document: `doc` tells it from a document that was loaded again.
const CONTROLLED_PAGE: &str = r#"<div id="x" doc="controlled"></div>"#;

/// History `[first, controlled()]` with the cursor on the second entry, whose
/// document was loaded by a navigation and is controlled by a service worker. The
/// first entry's state is `{n: 7}`.
fn controlled_after(
    first: &url::Url,
) -> (
    ContentState,
    LocalChannel<BrowserToContent, ContentToBrowser>,
) {
    let (mut state, browser) = state_with_seeded_entry(first);
    serve_page(&mut state, &controlled(), CONTROLLED_PAGE);
    assert!(handle_navigate(
        &mut state,
        &controlled(),
        HistoryCursorOp::Push,
        None
    ));
    state
        .pipeline
        .runtime
        .seed_sw_client(Some(url("https://example.com/app/")), &[]);
    assert_still_controlled(&state, &controlled());
    drain_browser(&browser);
    (state, browser)
}

/// The document [`controlled_after`] loaded is still the current one, at `at`.
fn assert_still_controlled(state: &ContentState, at: &url::Url) {
    assert_eq!(
        probe_attr(&state.pipeline, "x", "doc").as_deref(),
        Some("controlled")
    );
    assert_eq!(state.pipeline.url.as_ref(), Some(at));
    assert_vm_at(state, at);
}

/// The VM has the URL `at` and its origin.
fn assert_vm_at(state: &ContentState, at: &url::Url) {
    assert_eq!(state.pipeline.runtime.current_url().as_ref(), Some(at));
    assert_eq!(
        state.pipeline.runtime.origin(),
        elidex_plugin::SecurityOrigin::from_url(at)
    );
}

/// Dispatch `first`, whose navigation then waits for the service worker and finds
/// `second` in the channel. The browser end closes behind `second`, so a wait that
/// goes on ends without a response.
fn dispatch_with_a_message_during_the_wait(
    state: &mut ContentState,
    browser: LocalChannel<BrowserToContent, ContentToBrowser>,
    first: BrowserToContent,
    second: BrowserToContent,
) {
    browser.send(second).unwrap();
    drop(browser);
    super::message_dispatch::handle_message_public(first, state);
}

/// A reload of entry 1 waits; a Back to entry 0, on another origin, commits. The
/// reload stops: entry 0 keeps its URL and state, its document stays, and entry 1 is
/// not loaded. `landed` is where the reload would have arrived.
fn back_during_a_reload(landed: &url::Url) {
    let other = url("https://other.example/b");
    let (mut state, browser) = controlled_after(&other);
    let before = entry_state(&state, 0);
    state.pipeline.network_handle = pages_handle(
        &[
            std::slice::from_ref(&other),
            &[controlled(), landed.clone()],
        ],
        STATE_PAGE,
    );
    let network = std::rc::Rc::clone(&state.pipeline.network_handle);

    dispatch_with_a_message_during_the_wait(
        &mut state,
        browser,
        BrowserToContent::Reload,
        BrowserToContent::GoBack,
    );

    assert_eq!(state.nav_controller.current_index(), 0);
    assert_eq!(state.nav_controller.entry(0).map(|e| &e.url), Some(&other));
    assert_eq!(entry_state(&state, 0), before);
    assert_eq!(
        state.nav_controller.entry(1).map(|e| &e.url),
        Some(&controlled())
    );
    assert_eq!(state.pipeline.url.as_ref(), Some(&other));
    assert_vm_at(&state, &other);
    assert_eq!(boot_state(&state).as_deref(), Some("7"));
    let requested: Vec<_> = network
        .drain_recorded_requests()
        .into_iter()
        .map(|r| r.url)
        .collect();
    assert_eq!(requested, [other], "the stopped reload fetches nothing");
}

#[test]
fn a_back_during_a_redirecting_reload_stops_the_reload() {
    back_during_a_reload(&url("https://third.example/c"));
}

#[test]
fn a_back_during_a_reload_without_a_redirect_stops_the_reload() {
    back_during_a_reload(&controlled());
}

/// A Back within the same document moves the cursor without a new document; it
/// stops the reload too.
#[test]
fn a_same_document_back_during_a_reload_stops_the_reload() {
    let (mut state, browser) = controlled_after(&base());
    let pushed = url("https://example.com/app/a#x");
    eval(&mut state.pipeline, "history.pushState(null, '', '#x')");
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    assert_eq!(state.nav_controller.current_index(), 2);
    assert_still_controlled(&state, &pushed);
    serve_page(&mut state, &pushed, STATE_PAGE);

    dispatch_with_a_message_during_the_wait(
        &mut state,
        browser,
        BrowserToContent::Reload,
        BrowserToContent::GoBack,
    );

    assert_eq!(state.nav_controller.current_index(), 1);
    assert_eq!(state.nav_controller.current_url(), Some(&controlled()));
    assert_still_controlled(&state, &controlled());
}

/// The Back's load fails, and the reload still stops: the document is the error document
/// of the Back's entry, and nothing requests the reload's URL.
#[test]
fn a_failed_back_during_a_reload_still_stops_the_reload() {
    let other = url("https://other.example/b");
    let (mut state, browser) = controlled_after(&other);
    serve_page(&mut state, &controlled(), STATE_PAGE);
    let network = std::rc::Rc::clone(&state.pipeline.network_handle);

    dispatch_with_a_message_during_the_wait(
        &mut state,
        browser,
        BrowserToContent::Reload,
        BrowserToContent::GoBack,
    );

    assert_eq!(state.nav_controller.current_index(), 0);
    assert_eq!(state.nav_controller.current_url(), Some(&other));
    assert!(state.pipeline.is_error_document());
    assert_eq!(sent_requests(&network), [format!("GET {other}")]);
}

/// Cancel every `beforeunload` after the first.
const CANCEL_THE_SECOND: &str = "let asked = 0; \
     window.addEventListener('beforeunload', e => { if (++asked > 1) e.preventDefault(); });";

/// A reload waits; the `beforeunload` of `second` cancels it. Returns the state after.
fn canceled_during_a_reload(second: BrowserToContent) -> ContentState {
    let (mut state, browser) = controlled_after(&url("https://other.example/b"));
    eval(&mut state.pipeline, CANCEL_THE_SECOND);
    serve_page(&mut state, &controlled(), STATE_PAGE);
    dispatch_with_a_message_during_the_wait(&mut state, browser, BrowserToContent::Reload, second);
    assert_eq!(state.nav_controller.current_index(), 1);
    state
}

/// *navigate* sets the ongoing navigation (step 21) before it checks for cancelation
/// (step 25.1): a canceled navigation still ends the reload that waits.
#[test]
fn a_canceled_navigation_during_a_reload_still_stops_the_reload() {
    let next = url("https://third.example/c");
    let state = canceled_during_a_reload(BrowserToContent::Navigate(next));
    assert_still_controlled(&state, &controlled());
}

/// *apply the history step* checks (step 5) before it sets the ongoing navigation
/// (step 8.4): a canceled Back or reload ends nothing, and the first reload goes on.
#[test]
fn a_canceled_history_step_during_a_reload_does_not_stop_it() {
    for second in [BrowserToContent::GoBack, BrowserToContent::Reload] {
        let state = canceled_during_a_reload(second);
        assert_eq!(boot_state(&state).as_deref(), Some("null"));
        assert_vm_at(&state, &controlled());
    }
}

/// Only the response to this navigation's own request ends the wait.
#[test]
fn the_wait_ends_with_its_own_response_only() {
    let (mut state, browser) = controlled_after(&base());
    serve_page(&mut state, &controlled(), STATE_PAGE);
    let answer = std::thread::spawn(move || {
        let asked = loop {
            match browser.recv_timeout(std::time::Duration::from_secs(20)) {
                Ok(ContentToBrowser::SwFetchRequest { fetch_id, .. }) => break fetch_id,
                Ok(_) => {}
                Err(e) => panic!("no request to the service worker: {e:?}"),
            }
        };
        let respond = |fetch_id| {
            browser
                .send(BrowserToContent::SwFetchResponse {
                    fetch_id,
                    response: None,
                })
                .unwrap();
        };
        respond(asked + 1000);
        browser
            .send(BrowserToContent::Navigate(url(
                "https://example.com/app/a#x",
            )))
            .unwrap();
        respond(asked);
        browser
    });
    let start = std::time::Instant::now();

    super::message_dispatch::handle_message_public(BrowserToContent::Reload, &mut state);

    assert!(start.elapsed() < std::time::Duration::from_secs(20));
    let _browser = answer.join().unwrap();
    assert_eq!(
        state.nav_controller.len(),
        3,
        "the message between the two responses was handled during the wait"
    );
    assert_eq!(boot_state(&state).as_deref(), Some("null"));
    assert_vm_at(&state, &controlled());
}

/// A Forward waits; a fragment navigation replaces its target entry. The Forward
/// stops and does not write the entry that took the target's place.
#[test]
fn a_forward_whose_target_entry_was_replaced_stops() {
    let (mut state, browser) = controlled_after(&base());
    let (next, fragment) = (
        url("https://example.com/app/next"),
        url("https://example.com/app/a#x"),
    );
    state.nav_controller.push(next.clone()); // index 2
    state.nav_controller.commit_index(1);
    serve_page(&mut state, &next, STATE_PAGE);

    dispatch_with_a_message_during_the_wait(
        &mut state,
        browser,
        BrowserToContent::GoForward,
        BrowserToContent::Navigate(fragment.clone()),
    );

    assert_eq!(state.nav_controller.current_index(), 2);
    assert_eq!(state.nav_controller.current_url(), Some(&fragment));
    assert_still_controlled(&state, &fragment);
}

/// A fragment navigation does not stop a reload that waits: the reload commits the
/// entry it started from.
#[test]
fn a_fragment_navigation_during_a_reload_does_not_stop_it() {
    let (mut state, browser) = controlled_after(&base());
    let fragment = url("https://example.com/app/a#x");
    serve_page(&mut state, &controlled(), STATE_PAGE);

    dispatch_with_a_message_during_the_wait(
        &mut state,
        browser,
        BrowserToContent::Reload,
        BrowserToContent::Navigate(fragment.clone()),
    );

    assert_eq!(boot_state(&state).as_deref(), Some("null"));
    assert_eq!(state.pipeline.url.as_ref(), Some(&controlled()));
    assert_eq!(state.nav_controller.current_index(), 1);
    assert_eq!(state.nav_controller.current_url(), Some(&controlled()));
    assert_eq!(
        state.nav_controller.entry(2).map(|e| &e.url),
        Some(&fragment)
    );
}
