//! Script that runs outside a turn, and what carries its changes to a list.

use elidex_plugin::{SecurityOrigin, Size};
use elidex_script_session::DocumentTarget;

use super::super::error_document_tests::click as click_id;
use super::super::iframe::navigate_iframe;
use super::super::navigation::{handle_navigate, HistoryCursorOp};
use super::super::test_support::{base, eval, glyphs, iframe_entity, send, take_updates, url};
use super::super::unload_prompt_tests::answering;
use super::super::ContentState;
use super::{assert_log, child, number, page, settle, turn, FONT};
use crate::ipc::{BrowserToContent, UnloadAnswer};
use crate::net_test_support::status_handle;

const SET_VALUE: &str = "window.addEventListener('beforeunload', () => {
    document.getElementById('i').value = 'text' })";

/// Answer the next load with a status that gives no document.
fn no_document(state: &mut ContentState) -> url::Url {
    let next = url("https://example.com/next");
    state.pipeline.network_handle = status_handle(204, &next, &[], "");
    next
}

fn input_page() -> String {
    format!("{FONT}<input id=i>")
}

/// T14: the `beforeunload` of a frame sets an input, and the load gives no document.
#[test]
fn what_the_beforeunload_of_a_frame_changes_is_in_its_next_list() {
    let (mut state, _browser) = page(&format!(
        "<iframe id=f srcdoc=\"{}\"></iframe>",
        input_page()
    ));
    eval(child(&mut state, "f"), SET_VALUE);
    let next = no_document(&mut state);
    let element = iframe_entity(&state);
    navigate_iframe(&mut state, element, &next);
    turn(&mut state);

    assert_eq!(glyphs(&child(&mut state, "f").display_list), 4);
}

/// U7: the `beforeunload` of the page sets an input; no prompt and no new document.
#[test]
fn what_the_beforeunload_of_the_page_changes_is_in_a_later_list() {
    let (mut state, _browser) = page(&input_page());
    eval(&mut state.pipeline, SET_VALUE);
    let next = no_document(&mut state);
    handle_navigate(&mut state, &next, HistoryCursorOp::Push, None);
    turn(&mut state);

    assert_eq!(glyphs(&state.pipeline.display_list), 4);
}

/// U8: the `load` listener of an `<iframe>` without `src` sets an input of the page.
#[test]
fn what_the_load_of_an_initial_frame_changes_is_in_a_later_list() {
    let (mut state, _browser) = page(&input_page());
    eval(
        &mut state.pipeline,
        "const f = document.createElement('iframe');
         f.addEventListener('load', () => { document.getElementById('i').value = 'text' });
         document.body.appendChild(f);",
    );
    turn(&mut state);
    turn(&mut state);

    assert_eq!(glyphs(&state.pipeline.display_list), 4);
}

/// T19: the `load` listener of an inserted `<iframe>` adds an element in the rescan.
#[test]
fn what_the_rescan_changes_leaves_the_version_behind_and_is_listed_next() {
    let (mut state, _browser) = page(&input_page());
    eval(
        &mut state.pipeline,
        "const f = document.createElement('iframe');
         f.addEventListener('load', () => {
             const d = document.createElement('div');
             d.setAttribute('style', 'height:10px;background:lime');
             document.body.appendChild(d) });
         document.body.appendChild(f);",
    );
    let lime = elidex_plugin::CssColor::rgb(0, 255, 0);
    turn(&mut state);

    assert!(state.pipeline.listed_version < Some(state.pipeline.tree_version()));
    assert!(!super::has_rect(&state.pipeline.display_list, lime));
    turn(&mut state);
    assert!(super::has_rect(&state.pipeline.display_list, lime));
}

/// T24: a `hashchange` listener sets an input; the page goes to a fragment.
#[test]
fn what_a_hashchange_listener_changes_is_in_a_later_list() {
    let (mut state, _browser) = page(&input_page());
    eval(
        &mut state.pipeline,
        "window.addEventListener('hashchange', () => {
             document.getElementById('i').value = 'text' })",
    );
    let next = url("https://example.com/#x");
    assert!(handle_navigate(
        &mut state,
        &next,
        HistoryCursorOp::Push,
        None
    ));
    turn(&mut state);
    turn(&mut state);

    assert_eq!(glyphs(&state.pipeline.display_list), 4);
}

/// T21: a `versionchange` listener of the page sets an input; no other thing changes.
#[test]
fn what_a_versionchange_listener_changes_is_in_the_next_list() {
    let (mut state, _browser) = page(&input_page());
    eval(
        &mut state.pipeline,
        "indexedDB.open('db', 1).onsuccess = e => {
             e.target.result.onversionchange = () => {
                 document.getElementById('i').value = 'text' };
             localStorage.setItem('log', 'open') };",
    );
    for _ in 0..4 {
        turn(&mut state);
    }
    assert_log(&mut state.pipeline, "open");
    take_updates(&mut state);
    turn(&mut state);
    assert_eq!(take_updates(&mut state).0, 0, "the page is idle");
    let target = DocumentTarget::Origin(SecurityOrigin::from_url(&base()));
    send(
        &mut state,
        BrowserToContent::IdbVersionChange {
            target,
            request_id: 1,
            db_name: "db".into(),
            old_version: 1,
            new_version: Some(2),
        },
    );
    turn(&mut state);

    assert_eq!(glyphs(&state.pipeline.display_list), 4);
}

/// U14: a `hashchange` listener, which runs after the update of its navigation, calls
/// `history.pushState`. That changes the base of the relative URL of a background image and
/// nothing in the tree.
#[test]
fn a_new_base_is_a_reason_for_an_update_of_the_background_images() {
    let (mut state, browser) = page("<div style='height:10px;background-image:url(tile)'></div>");
    state.nav_controller.push(base());
    state.pipeline.backgrounds = Some(Box::default());
    state.page_changed();
    settle(&mut state, &browser);
    eval(
        &mut state.pipeline,
        "window.addEventListener('hashchange', () => history.pushState(null, '', '/b/doc'))",
    );
    let next = url("https://example.com/#x");
    assert!(handle_navigate(
        &mut state,
        &next,
        HistoryCursorOp::Push,
        None
    ));
    assert!(!state.pipeline.background_current());
    take_updates(&mut state);
    turn(&mut state);

    assert_eq!(take_updates(&mut state).0, 1);
    assert!(state.pipeline.background_current());
    turn(&mut state);
    assert_eq!(state.pipeline.url.as_ref().unwrap().path(), "/b/doc");
    assert_eq!(take_updates(&mut state).0, 0);
}

/// U3: the target of a resize observer changed, the page only cancels `beforeunload`, and
/// the user stays. The change is one of the viewport, which the version does not show.
#[test]
fn the_update_after_a_refused_prompt_calls_the_observer() {
    let (mut state, browser) = page("<div id=t style='width:100%;height:10px'></div>");
    eval(
        &mut state.pipeline,
        "globalThis.n = 0; window.addEventListener('beforeunload', e => e.preventDefault());
         new ResizeObserver(() => { n++ }).observe(document.getElementById('t'));",
    );
    settle(&mut state, &browser);
    click_id(&mut state, "t");
    settle(&mut state, &browser);
    assert_eq!(number(&mut state.pipeline, "n"), 1.0);
    state.pipeline.viewport = Size::new(500.0, 500.0);
    let answering = answering(browser, [], [UnloadAnswer::Stay]);
    let next = url("https://example.com/next");
    send(&mut state, BrowserToContent::Navigate(next));
    let (_browser, got) = answering.finish();
    assert_eq!(super::super::unload_prompt_tests::prompts(&got).len(), 1);
    take_updates(&mut state);
    turn(&mut state);

    assert_eq!(take_updates(&mut state).0, 1);
    assert_eq!(number(&mut state.pipeline, "n"), 2.0);
}

#[test]
fn bounding_rect_is_local_to_the_child_viewport() {
    let (mut state, _browser) = page(
        r#"<iframe id=f style="margin-left:100px; transform:scale(2)"
            srcdoc="<body style='margin:0'><div id=d style='width:20px;height:10px'></div>"></iframe>"#,
    );
    eval(
        child(&mut state, "f"),
        "const rect = document.getElementById('d').getBoundingClientRect();
         if (rect.x !== 0 || rect.width !== 20) throw Error('wrong viewport')",
    );
}
