//! `location.replace()`: the navigation takes the place of the current
//! session-history entry (HTML §7.4.2.3.1 *finalize a cross-document navigation*
//! step 9, §7.4.2.3.3 *navigate to a fragment* steps 7 and 8).

use elidex_navigation::DrainCoordinator;

use super::test_support::{
    base, build_test_content_state_with_url, drain_browser, eval, serve_page, url,
};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};

type Browser = LocalChannel<BrowserToContent, ContentToBrowser>;

const FIRST: &str = "https://example.com/first";
const LAST: &str = "https://example.com/last";

/// History `[FIRST, base(), LAST]` with the cursor on `base()`, whose entry has a
/// classic history API state.
fn in_the_middle() -> (ContentState, Browser) {
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", base());
    state.nav_controller.push(url(FIRST));
    state.nav_controller.push(base());
    state.nav_controller.push(url(LAST));
    state.nav_controller.commit_index(1);
    eval(&mut state.pipeline, "history.replaceState({n: 7}, '')");
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    assert!(state_of_current(&state).is_some());
    drain_browser(&browser);
    (state, browser)
}

fn run(state: &mut ContentState, script: &str) {
    eval(&mut state.pipeline, script);
    let _ = DrainCoordinator::drain_synchronous_phase(state);
}

fn entries(state: &ContentState) -> Vec<&str> {
    (0..state.nav_controller.len())
        .map(|i| state.nav_controller.entry(i).unwrap().url.as_str())
        .collect()
}

fn state_of_current(state: &ContentState) -> Option<&Vec<u8>> {
    let index = state.nav_controller.current_index();
    let entry = state.nav_controller.entry(index).unwrap();
    entry.classic_history_api_state.as_ref()
}

/// Another document, and a fragment of the current one: the entry has the new URL
/// and no state, and its neighbors stay.
#[test]
fn location_replace_replaces_the_current_entry() {
    for target in ["https://example.com/next", "https://example.com/#x"] {
        let (mut state, _browser) = in_the_middle();
        serve_page(&mut state, &url(target), "<p>next</p>");

        run(&mut state, &format!("location.replace('{target}')"));

        assert_eq!(state.pipeline.url, Some(url(target)));
        assert_eq!(entries(&state), [FIRST, target, LAST]);
        assert_eq!(state.nav_controller.current_index(), 1, "{target}");
        assert_eq!(state_of_current(&state), None, "{target}");
        assert_eq!(
            state
                .pipeline
                .runtime
                .eval_string("history.length + '|' + history.state"),
            "3|null",
            "{target}"
        );
    }
}

/// The same navigations with `location.assign()` push, which drops the entry after
/// the current one.
#[test]
fn location_assign_pushes_an_entry() {
    for target in ["https://example.com/next", "https://example.com/#x"] {
        let (mut state, _browser) = in_the_middle();
        serve_page(&mut state, &url(target), "<p>next</p>");

        run(&mut state, &format!("location.assign('{target}')"));

        assert_eq!(entries(&state), [FIRST, base().as_str(), target]);
        assert_eq!(state.nav_controller.current_index(), 2, "{target}");
    }
}

/// A replacement in another document is a new document for a later traversal, and a
/// fragment replacement is not.
#[test]
fn only_another_document_changes_the_entrys_document() {
    for (target, same) in [
        ("https://example.com/next", false),
        ("https://example.com/#x", true),
    ] {
        let (mut state, _browser) = in_the_middle();
        let before = state.nav_controller.current_document_sequence();
        serve_page(&mut state, &url(target), "<p>next</p>");

        run(&mut state, &format!("location.replace('{target}')"));

        let after = state.nav_controller.current_document_sequence();
        assert_eq!(after == before, same, "{target}");
    }
}

/// A load that fails replaces the entry too: the error document has an entry with the
/// requested URL and no state, and the neighbors stay.
#[test]
fn a_failed_location_replace_replaces_the_entry() {
    let (mut state, _browser) = in_the_middle();

    run(&mut state, "location.replace('/missing')");

    assert!(state.pipeline.is_error_document());
    assert_eq!(
        entries(&state),
        [FIRST, "https://example.com/missing", LAST]
    );
    assert_eq!(state.nav_controller.current_index(), 1);
    assert_eq!(state_of_current(&state), None);
}
