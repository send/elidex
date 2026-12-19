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
    activate_seeded_entry, app_at, attr_value, base, current_url, entry_url, history_len,
    pipeline_url, serve_redirected_page, url,
};
use super::App;

/// Records the initial script's view of `location.href` on `#x`.
const PAGE: &str = r#"<div id="x"></div><script>document.getElementById('x').setAttribute('boot', location.href);</script>"#;

/// `expr` read back from the live VM after the commit.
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
