//! App-mode (legacy inline) mirror of `content_redirect_commit_tests`: a navigation
//! that redirects commits the **post-redirect** URL (`LoadedDocument::url`) as the VM
//! document URL, the history entry's URL, the chrome address and the window title
//! (HTML §7.4.5 *create navigation params by fetching*, redirect loop: "Set
//! currentURL to locationURL. Set entry's URL to currentURL.").
//!
//! The mock network answers a request for `requested` with a response whose `url` is
//! `landed` ([`serve_redirected_page`]).

use elidex_script_session::NavigationType;

use super::test_support::{
    activate_seeded_entry, app_at, attr_value, base, current_index, current_url, entry_url,
    history_len, pipeline_url, serve_page, serve_redirected_page, url,
};
use super::App;

/// Records the initial script's view of `location.href` on `#x`.
const PAGE: &str = r#"<div id="x"></div><script>document.getElementById('x').setAttribute('boot', location.href);</script>"#;

/// `expr` evaluated in the live VM after the commit.
fn live(app: &mut App, expr: &str) -> Option<String> {
    let result = app
        .interactive
        .as_mut()
        .unwrap()
        .pipeline
        .eval_script(&format!(
            "document.getElementById('x').setAttribute('after', {expr})"
        ));
    assert!(
        result.outcome.is_ok(),
        "probe script failed: {:?}",
        result.error
    );
    attr_value(app, "div", "after")
}

fn chrome_address(app: &App) -> String {
    app.interactive
        .as_ref()
        .unwrap()
        .chrome
        .address_text
        .clone()
}

fn window_title(app: &App) -> String {
    app.interactive.as_ref().unwrap().window_title.clone()
}

/// A fresh navigation: VM URL, `pipeline.url`, the pushed entry, the chrome address and
/// the window title all carry the final URL.
#[test]
fn app_push_navigation_commits_the_post_redirect_url() {
    let mut app = app_at("<p>doc</p>", base());
    let (old, new) = (
        url("https://example.com/old"),
        url("https://example.com/new"),
    );
    serve_redirected_page(&mut app, &old, &new, PAGE);

    app.navigate(&old, NavigationType::Push);

    assert_eq!(pipeline_url(&app).as_deref(), Some(new.as_str()));
    assert_eq!(
        attr_value(&app, "div", "boot").as_deref(),
        Some(new.as_str())
    );
    assert_eq!(
        live(&mut app, "location.href").as_deref(),
        Some(new.as_str())
    );
    assert_eq!(history_len(&app), 2);
    assert_eq!(current_url(&app).as_deref(), Some(new.as_str()));
    assert_eq!(chrome_address(&app), new.as_str());
    assert_eq!(window_title(&app), format!("elidex \u{2014} {new}"));
}

/// `location.replace()`-style navigation replaces the entry with the final URL.
#[test]
fn app_replace_navigation_commits_the_post_redirect_url() {
    let mut app = app_at("<p>doc</p>", base());
    let (old, new) = (
        url("https://example.com/old"),
        url("https://example.com/new"),
    );
    serve_redirected_page(&mut app, &old, &new, PAGE);

    app.navigate(&old, NavigationType::Replace);

    assert_eq!(history_len(&app), 1);
    assert_eq!(current_url(&app).as_deref(), Some(new.as_str()));
    assert_eq!(
        live(&mut app, "location.href").as_deref(),
        Some(new.as_str())
    );
}

/// A reload of an entry whose URL now redirects rewrites that entry to the final URL.
#[test]
fn app_reload_of_a_redirecting_entry_commits_the_final_url() {
    let (old, new) = (
        url("https://example.com/old"),
        url("https://example.com/new"),
    );
    let mut app = app_at("<p>doc</p>", old.clone());
    serve_redirected_page(&mut app, &old, &new, PAGE);

    app.navigate(&old, NavigationType::Reload);

    assert_eq!(history_len(&app), 1);
    assert_eq!(current_url(&app).as_deref(), Some(new.as_str()));
    assert_eq!(pipeline_url(&app).as_deref(), Some(new.as_str()));
    assert_eq!(
        live(&mut app, "location.href").as_deref(),
        Some(new.as_str())
    );
}

/// A cross-document traversal to an entry whose URL now redirects: the entry, the VM
/// URL, the chrome address and the title all carry the final URL.
#[test]
fn app_traversal_to_a_redirecting_entry_commits_the_final_url() {
    let (old, other, new) = (
        url("https://example.com/old"),
        url("https://example.com/other"),
        url("https://example.com/new"),
    );
    let mut app = app_at("<p>doc</p>", old.clone()); // index 0
    app.interactive
        .as_mut()
        .unwrap()
        .nav_controller
        .push(other.clone()); // index 1, the cursor
    activate_seeded_entry(&mut app, other);
    serve_redirected_page(&mut app, &old, &new, PAGE);

    assert!(app.traverse_to(0, &old));

    assert_eq!(history_len(&app), 2, "a traversal adds no entry");
    assert_eq!(entry_url(&app, 0).as_deref(), Some(new.as_str()));
    assert_eq!(pipeline_url(&app).as_deref(), Some(new.as_str()));
    assert_eq!(
        live(&mut app, "location.href").as_deref(),
        Some(new.as_str())
    );
    assert_eq!(chrome_address(&app), new.as_str());
    assert_eq!(window_title(&app), format!("elidex \u{2014} {new}"));
}

/// The VM reads the final URL's fragment, not the requested one's.
#[test]
fn app_location_hash_reads_the_final_urls_fragment() {
    let mut app = app_at("<p>doc</p>", base());
    let (old, new) = (
        url("https://example.com/old#s"),
        url("https://example.com/new#t"),
    );
    serve_redirected_page(&mut app, &old, &new, PAGE);

    app.navigate(&old, NavigationType::Push);

    assert_eq!(live(&mut app, "location.hash").as_deref(), Some("#t"));
}

/// Calls `pushState` from an initial script.
const PUSH_STATE_PAGE: &str =
    r#"<div id="x"></div><script>history.pushState(null, '', '/pushed');</script>"#;

/// An initial script's `pushState` survives the commit: the VM URL stays the pushed
/// one, the entry pushed for the navigation is the loaded document's URL, and the
/// history drain then applies the `pushState` as a further same-document entry.
#[test]
fn app_initial_script_push_state_survives_the_commit() {
    let mut app = app_at("<p>doc</p>", base());
    let (old, new, pushed) = (
        url("https://example.com/old"),
        url("https://example.com/new"),
        url("https://example.com/pushed"),
    );
    serve_redirected_page(&mut app, &old, &new, PUSH_STATE_PAGE);

    app.navigate(&old, NavigationType::Push);

    assert_eq!(
        live(&mut app, "location.href").as_deref(),
        Some(pushed.as_str()),
        "the commit must not undo the initial script's pushState"
    );
    assert_eq!(entry_url(&app, 1).as_deref(), Some(new.as_str()));

    let _ = app.process_pending_navigation();

    assert_eq!(history_len(&app), 3);
    assert_eq!(entry_url(&app, 1).as_deref(), Some(new.as_str()));
    assert_eq!(current_url(&app).as_deref(), Some(pushed.as_str()));
}

// ---------------------------------------------------------------------------
// A redirect clears the entry's classic history API state (HTML §7.4.5 step 21.17)
// ---------------------------------------------------------------------------

/// Give the entry at `index` a non-null classic history API state. App mode seeds
/// no state into the rebuilt document, so only the entry's own state is observable.
fn set_entry_state(app: &mut App, index: usize) {
    let controller = &mut app.interactive.as_mut().unwrap().nav_controller;
    let cursor = controller.current_index();
    controller.commit_index(index);
    controller.set_current_state(Some(b"s".to_vec()));
    controller.commit_index(cursor);
}

fn entry_state(app: &App, index: usize) -> Option<Vec<u8>> {
    app.interactive
        .as_ref()
        .unwrap()
        .nav_controller
        .entry(index)
        .and_then(|e| e.classic_history_api_state.clone())
}

/// A reload through a redirect clears the entry's state, also when the chain
/// returns to the requested URL; without a redirect the state is kept.
#[test]
fn app_reload_clears_the_entry_state_only_through_a_redirect() {
    let (a, b) = (url("https://example.com/a"), url("https://other.example/b"));
    let mut app = app_at("<p>doc</p>", a.clone());
    set_entry_state(&mut app, 0);

    serve_page(&mut app, &a, PAGE);
    app.navigate(&a, NavigationType::Reload);
    assert_eq!(entry_state(&app, 0).as_deref(), Some(b"s".as_slice()));

    app.interactive.as_mut().unwrap().pipeline.network_handle =
        crate::net_test_support::redirected_page_handle(&[a.clone(), b, a.clone()], PAGE);
    app.navigate(&a, NavigationType::Reload);
    assert_eq!(entry_state(&app, 0), None);
    assert_eq!(current_url(&app).as_deref(), Some(a.as_str()));

    set_entry_state(&mut app, 0);
    let landed = url("https://other.example/new");
    serve_redirected_page(&mut app, &a, &landed, PAGE);
    app.navigate(&a, NavigationType::Reload);
    assert_eq!(entry_state(&app, 0), None);
    assert_eq!(current_url(&app).as_deref(), Some(landed.as_str()));
}

/// A cross-document traversal through a redirect clears the target entry's state;
/// without a redirect it is kept.
#[test]
fn app_traversal_clears_the_entry_state_only_through_a_redirect() {
    let (old, other, new) = (
        url("https://example.com/old"),
        url("https://example.com/other"),
        url("https://other.example/new"),
    );
    let mut app = app_at("<p>doc</p>", old.clone()); // index 0
    app.interactive
        .as_mut()
        .unwrap()
        .nav_controller
        .push(other.clone()); // index 1, the cursor
    activate_seeded_entry(&mut app, other.clone());
    set_entry_state(&mut app, 0);

    serve_page(&mut app, &old, PAGE);
    assert!(app.traverse_to(0, &old));
    assert_eq!(current_index(&app), 0);
    assert_eq!(entry_state(&app, 0).as_deref(), Some(b"s".as_slice()));

    // Back to the other entry, then traverse to entry 0 again through a redirect.
    app.interactive
        .as_mut()
        .unwrap()
        .nav_controller
        .commit_index(1);
    activate_seeded_entry(&mut app, other);
    serve_redirected_page(&mut app, &old, &new, PAGE);
    assert!(app.traverse_to(0, &old));
    assert_eq!(entry_state(&app, 0), None);
    assert_eq!(entry_url(&app, 0).as_deref(), Some(new.as_str()));
}

// ---------------------------------------------------------------------------
// No credentials where the URL is shown
// ---------------------------------------------------------------------------

/// A redirect to `https://user:pw@...`: the chrome address and the title omit the
/// credentials; the document URL and the entry keep the full URL.
#[test]
fn app_redirect_to_a_credentialed_url_keeps_the_credentials_out_of_the_chrome() {
    let mut app = app_at("<p>doc</p>", base());
    let (old, new) = (
        url("https://example.com/old"),
        url("https://user:pw@example.com/new"),
    );
    serve_redirected_page(&mut app, &old, &new, PAGE);

    app.navigate(&old, NavigationType::Push);

    assert_eq!(chrome_address(&app), "https://example.com/new");
    assert_eq!(
        window_title(&app),
        "elidex \u{2014} https://example.com/new"
    );
    assert_eq!(pipeline_url(&app).as_deref(), Some(new.as_str()));
    assert_eq!(current_url(&app).as_deref(), Some(new.as_str()));
}
