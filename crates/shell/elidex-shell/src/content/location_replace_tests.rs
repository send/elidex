//! `location.replace()`: the navigation takes the place of the current
//! session-history entry (HTML §7.4.2.3.1 *finalize a cross-document navigation*
//! step 9, §7.4.2.3.3 *navigate to a fragment* steps 7 and 8), as one to the URL of the
//! document does.

use elidex_navigation::DrainCoordinator;

use super::focus::set_focus;
use super::message_dispatch::handle_message;
use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{
    base, build_test_content_state_with_url, by_id, count_pictures, drain_browser, entity, eval,
    forget_sends, serve_page, take_send_calls, take_updates, url, user_key,
};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};
use crate::net_test_support::{sent_requests, status_handle};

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

/// HTML §7.4.2.2 step 14.1: a navigation to the URL of the document loads it again in
/// place of its entry.
#[test]
fn location_assign_to_the_same_url_replaces_the_entry() {
    let (mut state, _browser) = in_the_middle();
    serve_page(&mut state, &base(), "<p>again</p>");
    let before = state.nav_controller.current_document_sequence();

    run(&mut state, &format!("location.assign('{}')", base()));

    assert_eq!(entries(&state), [FIRST, base().as_str(), LAST]);
    assert_eq!(state.nav_controller.current_index(), 1);
    assert_ne!(state.nav_controller.current_document_sequence(), before);
}

/// The same for a form, whatever its method: step 14 does not read the body. The URL is
/// the one of the submission, so with its fragment and with the `?` of an empty query.
#[test]
fn a_submission_to_the_same_url_replaces_the_entry() {
    let page = |s: &str| format!("https://example.com{s}");
    for (form, at, to, replaces) in [
        ("<form method=post>", "/p?q", "/p?q", true),
        ("<form method=post>", "/p#x", "/p#x", true),
        ("<form method=post action='/p#x'>", "/p", "/p#x", false),
        ("<form method=post action='/p'>", "/p#x", "/p", false),
        ("<form>", "/p", "/p?", false),
        ("<form>", "/p?", "/p?", true),
        ("<form><input name=q value=1>", "/p?q=1", "/p?q=1", true),
        ("<form><input name=q value=2>", "/p?q=1", "/p?q=2", false),
    ] {
        let html = format!("{form}<button id=b>go</button></form>");
        let (at, to) = (page(at), page(to));
        let (mut state, _browser) = build_test_content_state_with_url(&html, url(&at));
        state.nav_controller.push(url(&at));
        serve_page(&mut state, &url(&to), "<p id=again>again</p>");
        press_the_button(&mut state);
        let _loaded = by_id(&state.pipeline, "again");
        let after: &[&str] = if replaces { &[&to] } else { &[&at, &to] };
        assert_eq!(entries(&state), after, "{form} on {at}");
    }
}

const A: &str = "https://example.com/a";
const B: &str = "https://example.com/b";
const S: &str = "https://example.com/s";

/// A `submit` listener changes the history before the submission navigates, also behind a
/// traversal that goes nowhere.
#[test]
fn a_submission_comes_after_the_history_updates_of_its_listener() {
    for (script, action, target, after) in [
        ("history.pushState(1, '', '/s')", "/s", S, vec![A, S]),
        ("history.replaceState(1, '', '/s')", "/s", S, vec![S]),
        ("history.pushState(1, '', '/s')", "/a", A, vec![A, S, A]),
        ("history.replaceState(1, '', '/s')", "/a", A, vec![S, A]),
        ("history.replaceState(1, '', '/s')", "", S, vec![S]),
        (
            "history.go(999); history.pushState(1, '', '/s')",
            "/s",
            S,
            vec![A, S],
        ),
        (
            "history.replaceState(1, '', '/b'); history.go(999); history.pushState(1, '', '/s')",
            "",
            S,
            vec![B, S],
        ),
    ] {
        let (mut state, _browser) = submission_page(action, script);
        serve_page(&mut state, &url(target), "<p id=again>again</p>");
        press_the_button(&mut state);
        let _loaded = by_id(&state.pipeline, "again");
        assert_eq!(entries(&state), after, "{script} to {action}");
    }
}

/// The updates stay if the submission gives no document, and the turn sends one picture.
#[test]
fn a_submission_without_a_document_keeps_the_history_updates() {
    let (mut state, _browser) = submission_page("/s", "history.pushState(1, '', '/s')");
    state.pipeline.network_handle = status_handle(204, &url(S), &[], "");
    take_send_calls(&mut state);
    press_the_button(&mut state);
    assert_eq!(entries(&state), [A, S]);
    assert_eq!(take_send_calls(&mut state), 1);
}

/// The target is decided when the `submit` event is over: a `replaceState()` of an observer
/// callback, which runs in the update after it, does not change it. The turn makes no more
/// updates and pictures than the `open()` and the `replaceState()` need.
#[test]
fn the_target_of_a_submission_is_decided_before_an_observer_runs() {
    let script = "new ResizeObserver(() => { history.replaceState(1, '', '/b') })\
                  .observe(document.getElementById('b')); open('/w', 'f')";
    let (mut state, browser) = submission_page("", script);
    state.pipeline.network_handle = status_handle(204, &url(A), &[], "");
    forget_sends(&mut state);
    drain_browser(&browser);
    let _ = (take_send_calls(&mut state), take_updates(&mut state));

    press_the_button(&mut state);

    let sent = sent_requests(&state.pipeline.network_handle);
    assert_eq!(
        sent,
        ["POST https://example.com/a", "GET https://example.com/w"]
    );
    assert_eq!(entries(&state), [B]);
    let turn = (
        take_send_calls(&mut state),
        count_pictures(&browser),
        take_updates(&mut state),
    );
    assert_eq!(turn, (1, 1, (1, 1)));
}

/// A traversal that waits suppresses the submission, as it does `location.assign()`. It and
/// `open()` run once.
#[test]
fn a_traversal_of_the_listener_suppresses_the_submission() {
    let script = "history.pushState(1, '', '/s'); history.back(); open('/w')";
    let (mut state, browser) = submission_page("/s", script);
    let document = state.nav_controller.current_document_sequence();
    press_the_button(&mut state);
    assert_eq!(entries(&state), [A, S]);
    assert_eq!(state.nav_controller.current_index(), 1);
    for _ in 0..2 {
        let _ = DrainCoordinator::run_deferred_traversals(&mut state);
        assert_eq!(state.nav_controller.current_index(), 0);
    }
    assert_eq!(state.nav_controller.current_document_sequence(), document);
    assert_eq!(opened_tabs(&browser), 1);
}

fn opened_tabs(browser: &Browser) -> usize {
    std::iter::from_fn(|| browser.try_recv().ok())
        .filter(|message| matches!(message, ContentToBrowser::OpenNewTab(_)))
        .count()
}

/// A script's navigation to a fragment is applied after the history updates that came
/// later, and does not take their entry away.
#[test]
fn a_fragment_navigation_of_a_script_leaves_a_later_entry() {
    let at = url("https://example.com/a#x");
    for (script, after) in [
        ("location.assign('#x')", vec![at.as_str()]),
        (
            "location.assign('#x'); history.pushState(1, '', '/b')",
            vec![at.as_str(), B, at.as_str()],
        ),
    ] {
        let (mut state, _browser) = build_test_content_state_with_url("<p>doc</p>", at.clone());
        state.nav_controller.push(at.clone());
        serve_page(&mut state, &at, "<p>again</p>");
        run(&mut state, script);
        assert_eq!(entries(&state), after, "{script}");
    }
}

/// The reference is resolved against the base URL, and the result is compared with the URL
/// of the document.
#[test]
fn a_reference_on_another_base_is_not_the_url_of_the_document() {
    let page = url("https://example.com/a/p");
    let target = url("https://example.com/b/p");
    let html = "<base href=/b/><form method=post action=p><button id=b>go</button></form>";
    let (mut state, _browser) = build_test_content_state_with_url(html, page.clone());
    state.nav_controller.push(page.clone());
    serve_page(&mut state, &target, "<p id=again>again</p>");
    press_the_button(&mut state);
    let _loaded = by_id(&state.pipeline, "again");
    assert_eq!(entries(&state), [page.as_str(), target.as_str()]);
}

/// `/a` with a POST form to `action` whose `submit` listener runs `script`.
fn submission_page(action: &str, script: &str) -> (ContentState, Browser) {
    let html = format!(
        "<form method=post action='{action}'><button id=b>go</button></form>\
         <iframe name=f></iframe>\
         <script>document.querySelector('form').addEventListener('submit', () => {{ {script} }})\
         </script>"
    );
    let (mut state, browser) = build_test_content_state_with_url(&html, url(A));
    state.nav_controller.push(url(A));
    (state, browser)
}

fn press_the_button(state: &mut ContentState) {
    let button = entity(state, "b");
    set_focus(&mut state.pipeline, button);
    user_key(state, "Enter");
}

/// The address bar.
#[test]
fn the_address_bar_replaces_the_entry_of_the_same_url() {
    for (target, after) in [
        (base(), vec![FIRST, "https://example.com/", LAST]),
        (
            url("https://example.com/#x"),
            vec![FIRST, "https://example.com/", "https://example.com/#x"],
        ),
    ] {
        let (mut state, _browser) = in_the_middle();
        serve_page(&mut state, &target, "<p>again</p>");
        handle_message(BrowserToContent::Navigate(target), &mut state);
        assert_eq!(entries(&state), after);
    }
}

/// The history handling is decided when the script asks: a `replaceState()` after
/// `location.assign()` does not make the two URLs equal.
#[test]
fn a_later_replace_state_does_not_change_the_history_handling() {
    let (mut state, _browser) = in_the_middle();
    serve_page(&mut state, &url("https://example.com/b"), "<p>b</p>");
    run(
        &mut state,
        "location.assign('/b'); history.replaceState(1, '', '/b')",
    );
    let b = "https://example.com/b";
    assert_eq!(entries(&state), [FIRST, b, b]);
}

/// The URL of the document is the one of its last `pushState()`, and a traversal to an entry
/// with the URL of the document moves to that entry.
#[test]
fn a_replacement_needs_the_url_of_now_and_no_traversal() {
    let (mut state, _browser) = in_the_middle();
    serve_page(&mut state, &base(), "<p>again</p>");
    run(
        &mut state,
        &format!(
            "history.pushState(null, '', '/s'); location.assign('{}')",
            base()
        ),
    );
    let page = base();
    let pushed = [FIRST, page.as_str(), "https://example.com/s", page.as_str()];
    assert_eq!(entries(&state), pushed);

    handle_navigate(&mut state, &base(), HistoryCursorOp::Commit(1), None);
    assert_eq!(entries(&state), pushed);
    assert_eq!(state.nav_controller.current_index(), 1);
}

/// HTML §4.6.5: an empty `href` is a link to the base URL without its fragment.
#[test]
fn a_link_with_an_empty_href_is_followed() {
    const PAGE: &str = "https://example.com/dir/p?q";
    const FRAGMENT: &str = "https://example.com/dir/p?q#x";
    const BASE: &str = "https://example.com/b/";
    for (page, base_element, expected) in [
        (PAGE, "", vec![PAGE]),
        (FRAGMENT, "", vec![FRAGMENT, PAGE]),
        (PAGE, "<base href=/b/>", vec![PAGE, BASE]),
    ] {
        let html = format!("{base_element}<a id=l href=''>x</a>");
        let (mut state, _browser) = build_test_content_state_with_url(&html, url(page));
        state.nav_controller.push(url(page));
        serve_page(
            &mut state,
            &url(expected.last().unwrap()),
            "<p id=again>again</p>",
        );
        let link = entity(&state, "l");
        set_focus(&mut state.pipeline, link);
        user_key(&mut state, "Enter");
        let _loaded = by_id(&state.pipeline, "again");
        assert_eq!(entries(&state), expected, "{page} {base_element}");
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
