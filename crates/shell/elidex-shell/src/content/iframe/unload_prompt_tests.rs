//! The prompt of `beforeunload` with frames: which documents are asked before it, what
//! waits for its answer, and a navigation of a frame that the user refuses. The cells are
//! those of `docs/plans/2026-12-beforeunload-prompt.md` §10.

use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use elidex_ecs::Entity;
use elidex_plugin::CssColor;
use elidex_render::FrameChange;

use super::unload_tests::{
    log_and_answer, logging_frame, page, stored_log, stub_frame, wait_for, want_prompt_and_log,
    Browser, Log, ASKS, NEXT,
};
use super::*;
use crate::content::error_document_tests::click;
use crate::content::event_loop::pump_turn;
use crate::content::picture_tests::{changes_of, id_of, paints, references};
use crate::content::test_support::{
    base, drain_browser, entity, eval, fire_frame_loads, forget_sends, send, take_sends, url,
};
use crate::content::unload_prompt_tests::{answering, answering_with, pictures, prompts};
use crate::content::ContentState;
use crate::ipc::{BrowserToContent, UnloadAnswer, UnloadPurpose};
use crate::net_test_support::{sent_requests, status_handle};

use UnloadAnswer::{Leave, Stay};
use UnloadPurpose::Navigation;

const TARGET: &str = "<div id='t' style='height: 20px'></div>";

/// A frame in the page's thread whose document logs its events and asks.
fn asking_frame(id: &str) -> String {
    logging_frame(id, &format!("<script>{ASKS}</script>"))
}

/// A page with `html` that the user touched, and with it the frames of its origin.
fn touched(html: &str) -> (ContentState, Browser, Rc<elidex_net::broker::NetworkHandle>) {
    let (mut state, browser, network) = page(&format!("{TARGET}{html}"));
    click(&mut state, "t");
    (state, browser, network)
}

fn navigate() -> BrowserToContent {
    BrowserToContent::Navigate(url(NEXT))
}

fn turn(state: &mut ContentState) {
    assert!(pump_turn(state, &mut Instant::now()).is_continue());
}

/// A frame thread that wants a prompt at its first `beforeunload`.
fn asking_stub(state: &mut ContentState, id: &str) -> (Entity, Log) {
    let log = Log::default();
    let stub_log = Arc::clone(&log);
    let element = stub_frame(state, id, move |end| want_prompt_and_log(&end, &stub_log));
    (element, log)
}

fn in_process<'a>(state: &'a mut ContentState, id: &str) -> &'a mut InProcessIframe {
    let element = entity(state, id);
    match &mut state.iframes.get_mut(element).unwrap().handle {
        IframeHandle::InProcess(frame) => frame,
        IframeHandle::OutOfProcess(_) => panic!("expected an in-process frame"),
    }
}

/// What `log` had when each prompt came. The time before the look is enough for a thread
/// that goes on too early.
fn look_at(log: &Log) -> (Log, impl FnMut() + Send + 'static) {
    let seen = Log::default();
    let (log, into) = (Arc::clone(log), Arc::clone(&seen));
    let look = move || {
        std::thread::sleep(Duration::from_millis(50));
        let line = log.lock().unwrap().join(",");
        into.lock().unwrap().push(line);
    };
    (seen, look)
}

/// C7b: the sandbox of the frame allows no modals.
#[test]
fn a_sandboxed_frame_shows_no_prompt() {
    let html = asking_frame("f").replacen(
        "<iframe",
        "<iframe sandbox='allow-scripts allow-same-origin'",
        1,
    );
    let (mut state, browser, _network) = touched(&html);
    assert!(in_process(&mut state, "f").pipeline.has_sticky_activation());
    let answering = answering(browser, [], [Stay]);

    send(&mut state, navigate());

    assert!(state.pipeline.is_error_document(), "the navigation commits");
    assert_eq!(answering.prompts(), []);
}

/// C8h: the prompt of a frame that the rescan inside a render navigates.
#[test]
fn a_prompt_inside_a_render_shows_the_page_without_the_removed_frame() {
    let (mut state, browser, _network) =
        touched("<iframe id='a'></iframe><iframe id='b'></iframe>");
    let (_, log) = asking_stub(&mut state, "a");
    let removed_log = Log::default();
    let stub_log = Arc::clone(&removed_log);
    let removed = stub_frame(&mut state, "b", move |end| log_and_answer(&end, &stub_log));
    let removed = id_of(&state, removed);
    turn(&mut state);
    state.send_picture();
    drain_browser(&browser);
    let answering = answering(browser, [], [Stay]);

    eval(
        &mut state.pipeline,
        "document.getElementById('b').remove(); document.getElementById('a').src = '/next';",
    );
    turn(&mut state);
    assert!(
        state.pipeline.update_due,
        "the update around the prompt keeps the flag"
    );
    forget_sends(&mut state);
    turn(&mut state);
    assert_eq!(take_sends(&mut state), 1, "the turn updates");
    assert!(!state.pipeline.update_due);

    let (_browser, got) = answering.finish();
    let [before, _] = pictures(&got);
    let [update] = before[..] else {
        panic!("{before:?}");
    };
    assert!(
        matches!(changes_of(update, &removed)[..], [None]),
        "{update:?}"
    );
    let list = update.page.as_ref().expect("a list of the page");
    assert_eq!(references(list).len(), 1);
    assert!(!references(list).contains(&removed));
    assert_eq!(*removed_log.lock().unwrap(), ["Shutdown"]);
    assert_eq!(*log.lock().unwrap(), ["BeforeUnload", "released"]);
}

/// C11: every document is asked, then the user, once.
#[test]
fn several_documents_that_ask_make_one_prompt() {
    for (message, of_page, of_thread) in [
        (
            navigate(),
            "top:beforeunload;f:beforeunload;",
            "BeforeUnload",
        ),
        (BrowserToContent::Reload, "top:beforeunload;", ""),
    ] {
        let html = format!("{}<iframe id='s'></iframe>", asking_frame("f"));
        let (mut state, browser, _network) = touched(&html);
        eval(&mut state.pipeline, ASKS);
        let (_, log) = asking_stub(&mut state, "s");
        let (seen, mut look) = look_at(&log);
        let events: Arc<Mutex<Option<String>>> = Arc::default();
        let (storage, into) = (Arc::clone(&state.web_storage), Arc::clone(&events));
        let answering = answering_with(browser, [], [Stay], move || {
            look();
            let origin = base().origin().ascii_serialization();
            *into.lock().unwrap() = storage.local_get(&origin, "log");
        });

        send(&mut state, message);

        assert_eq!(answering.prompts(), [Navigation]);
        assert_eq!(events.lock().unwrap().as_deref(), Some(of_page));
        assert_eq!(*seen.lock().unwrap(), [of_thread]);
        assert_eq!(stored_log(&state), of_page);
    }
}

/// C12: only a frame asks, in the page's thread or in one of its own.
#[test]
fn a_frame_alone_makes_the_prompt() {
    let (mut state, browser, network) = touched(&asking_frame("f"));
    let one = answering(browser, [], [Stay]);
    send(&mut state, navigate());
    assert_eq!(one.prompts(), [Navigation]);
    assert!(sent_requests(&network).is_empty());

    let (mut state, browser, network) = touched("<iframe id='s'></iframe>");
    let (_, log) = asking_stub(&mut state, "s");
    let (seen, look) = look_at(&log);
    let one = answering_with(browser, [], [Stay], look);
    send(&mut state, navigate());
    assert_eq!(one.prompts(), [Navigation]);
    assert_eq!(*seen.lock().unwrap(), ["BeforeUnload"], "it is held");
    assert_eq!(wait_for(&log, 2), ["BeforeUnload", "released"]);
    assert!(sent_requests(&network).is_empty());
}

/// C12c: the check is over before the unload, which waits for the threads.
#[test]
fn held_frames_go_on_before_their_unload() {
    let (mut state, browser, _network) =
        touched("<iframe id='r'></iframe><iframe id='s'></iframe>");
    let logs = ["r", "s"].map(|id| asking_stub(&mut state, id).1);
    let answering = answering(browser, [], [Leave]);

    send(&mut state, navigate());

    for log in logs {
        assert_eq!(*log.lock().unwrap(), ["BeforeUnload", "released", "Unload"]);
    }
    assert_eq!(answering.prompts(), [Navigation]);
}

/// C12d: what a listener did to a frame that is held waits for the turn after the answer.
#[test]
fn a_held_frame_that_the_listener_navigates_is_asked_after_the_answer() {
    for (answer, after) in [
        (
            Stay,
            &["BeforeUnload", "released", "BeforeUnload", "Unload"][..],
        ),
        (Leave, &["BeforeUnload", "released", "Unload"]),
    ] {
        let (mut state, browser, _network) = touched("<iframe id='s'></iframe>");
        eval(
            &mut state.pipeline,
            "window.addEventListener('beforeunload', e => {
                 e.preventDefault();
                 document.getElementById('s').src = '/frame';
             });",
        );
        let (_, log) = asking_stub(&mut state, "s");
        let (seen, look) = look_at(&log);
        let answering = answering_with(browser, [], [answer], look);

        send(&mut state, navigate());
        turn(&mut state);

        assert_eq!(*log.lock().unwrap(), after, "{answer:?}");
        assert_eq!(*seen.lock().unwrap(), ["BeforeUnload"], "{answer:?}");
        assert_eq!(answering.prompts(), [Navigation], "{answer:?}");
    }
}

/// C12j: the prompt of one frame's navigation. Every frame thread is told that nobody reads,
/// also one that is not asked, and the end that it got is dropped with the answer.
#[test]
fn every_frame_thread_knows_how_long_the_page_waits_for_the_user() {
    let (mut state, browser, _network) =
        touched(&format!("{}<iframe id='s'></iframe>", asking_frame("f")));
    let log = Log::default();
    let stub_log = Arc::clone(&log);
    stub_frame(&mut state, "s", move |end| {
        let open = loop {
            match end.recv_timeout(Duration::from_secs(20)) {
                Ok(BrowserToIframe::ParentWaits(open)) => break open,
                Ok(BrowserToIframe::BeforeUnload(_)) => panic!("not asked"),
                Ok(_) => {}
                Err(_) => return,
            }
        };
        stub_log.lock().unwrap().push("waits".to_owned());
        let line = match open.recv_timeout(Duration::from_secs(20)) {
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => "reads",
            _ => "waits to the limit",
        };
        stub_log.lock().unwrap().push(line.to_owned());
    });
    let (seen, look) = look_at(&log);
    let answering = answering_with(browser, [], [Stay], look);

    eval(
        &mut state.pipeline,
        "document.getElementById('f').src = '/frame'",
    );
    assert!(rescan_iframes_by_diff(&mut state));

    assert_eq!(wait_for(&log, 2), ["waits", "reads"]);
    assert_eq!(*seen.lock().unwrap(), ["waits"]);
    assert_eq!(answering.prompts(), [Navigation]);
}

/// C12e: nor does the prompt wait for the thread of a frame that a listener removed.
#[test]
fn a_frame_that_the_listener_removes_ends_after_the_answer() {
    let (mut state, browser, _network) = touched("<iframe id='s'></iframe>");
    eval(
        &mut state.pipeline,
        "window.addEventListener('beforeunload', e => {
             e.preventDefault();
             document.getElementById('s').remove();
         });",
    );
    let log = Log::default();
    let stub_log = Arc::clone(&log);
    stub_frame(&mut state, "s", move |end| log_and_answer(&end, &stub_log));
    let (seen, look) = look_at(&log);
    let answering = answering_with(browser, [], [Stay], look);

    send(&mut state, navigate());
    turn(&mut state);

    assert_eq!(*seen.lock().unwrap(), [""]);
    assert_eq!(*log.lock().unwrap(), ["Shutdown"]);
    assert_eq!(answering.prompts(), [Navigation]);
}

/// C12f
#[test]
fn the_turn_after_a_refusal_shows_what_the_listener_of_a_frame_did() {
    let (mut state, browser, _network) = touched(&logging_frame(
        "f",
        "<script>window.addEventListener('beforeunload', e => {
             e.preventDefault();
             document.body.setAttribute('style', 'background: lime');
         });</script>",
    ));
    let id = id_of(&state, entity(&state, "f"));
    turn(&mut state);
    let answering = answering(browser, [], [Stay]);

    send(&mut state, navigate());
    turn(&mut state);

    let (_browser, got) = answering.finish();
    let [_, after] = pictures(&got);
    let shown = after.iter().flat_map(|update| &update.frames);
    let newest = shown.rev().find(|(of, _)| *of == id);
    let Some((_, FrameChange::Shows(list))) = newest else {
        panic!("{after:?}");
    };
    assert!(paints(list, CssColor::rgb(0, 255, 0)));
}

/// Counts the `load` events of the frame `f`.
fn count_loads(state: &mut ContentState) {
    fire_frame_loads(state);
    eval(
        &mut state.pipeline,
        "globalThis.loads = 0;
         document.getElementById('f').addEventListener('load', () => { loads += 1; });",
    );
}

#[track_caller]
fn assert_loads(state: &mut ContentState, expected: &str) {
    fire_frame_loads(state);
    let loads = state.pipeline.runtime.eval_string("String(loads)");
    assert_eq!(loads, expected);
}

/// C13: a refused `src` is not asked about again.
#[test]
fn a_refused_navigation_of_a_frame_leaves_its_document() {
    let (mut state, browser, network) = touched(&asking_frame("f"));
    count_loads(&mut state);
    let mut answering = answering(browser, [], [Stay]);

    eval(
        &mut state.pipeline,
        "const f = document.getElementById('f'); f.removeAttribute('srcdoc'); f.src = '/b';",
    );
    for _ in 0..3 {
        rescan_iframes_by_diff(&mut state);
    }

    let (browser, got) = answering.finish();
    assert_eq!(prompts(&got), [Navigation]);
    assert!(sent_requests(&network).is_empty());
    assert!(!in_process(&mut state, "f").pipeline.is_error_document());
    assert_eq!(stored_log(&state), "f:beforeunload;");
    assert_loads(&mut state, "0");

    answering = self::answering(browser, [], [Leave]);
    eval(&mut state.pipeline, "f.src = '/c';");
    rescan_iframes_by_diff(&mut state);

    assert_eq!(answering.prompts(), [Navigation]);
    assert_eq!(sent_requests(&network), ["GET https://example.com/c"]);
    assert!(in_process(&mut state, "f").pipeline.is_error_document());
    assert_eq!(
        stored_log(&state),
        "f:beforeunload;f:beforeunload;f:unload;"
    );
    assert_loads(&mut state, "1");
}

/// C20b: a frame gets an error document for a URL that is not fetched, so its document would
/// be unloaded, and the user is asked.
#[test]
fn a_url_without_a_document_shows_a_prompt_for_a_frame() {
    let (mut state, browser, _network) = touched(&asking_frame("f"));
    let answering = answering(browser, [], [Stay]);

    eval(
        &mut state.pipeline,
        "const f = document.getElementById('f'); f.removeAttribute('srcdoc'); f.src = 'mailto:x';",
    );
    rescan_iframes_by_diff(&mut state);

    assert_eq!(answering.prompts(), [Navigation]);
    assert!(!in_process(&mut state, "f").pipeline.is_error_document());
    assert_eq!(stored_log(&state), "f:beforeunload;");
}

/// The page of C13b to C13d: the frame `f` is named and asks. It is outside the viewport
/// until `tall` has no height.
fn far_frame() -> (ContentState, Browser, Rc<elidex_net::broker::NetworkHandle>) {
    let (mut state, browser, network) = touched(&format!(
        "<div id='tall' style='height: 5000px'></div>{}",
        asking_frame("f")
    ));
    eval(
        &mut state.pipeline,
        "globalThis.f = document.getElementById('f'); f.setAttribute('name', 'f');",
    );
    (state, browser, network)
}

fn come_near(state: &mut ContentState) {
    eval(
        &mut state.pipeline,
        "document.getElementById('tall').setAttribute('style', 'height: 0');",
    );
    for _ in 0..3 {
        turn(state);
    }
}

/// C13b: the navigation of `window.open` is in the place of the one that `src` started
/// before it (*navigate* step 21), and a refusal does not bring that one back.
#[test]
fn a_refused_window_open_does_not_bring_back_an_earlier_src() {
    let (mut state, browser, network) = far_frame();
    let answering = answering(browser, [], [Stay]);

    eval(
        &mut state.pipeline,
        "f.removeAttribute('srcdoc'); f.src = '/b'; window.open('/c', 'f');",
    );
    for _ in 0..3 {
        turn(&mut state);
    }

    assert_eq!(answering.prompts(), [Navigation]);
    assert!(sent_requests(&network).is_empty());
    assert!(!in_process(&mut state, "f").pipeline.is_error_document());
    assert_eq!(stored_log(&state), "f:beforeunload;");
}

const LAZY: &str = "f.removeAttribute('srcdoc'); f.setAttribute('loading', 'lazy'); f.src = '/b';";

/// C13c: *navigate* step 12 ends the lazy loading before the check, whatever its result.
#[test]
fn a_navigation_without_a_result_ends_the_lazy_loading() {
    for answer in [Stay, Leave] {
        let (mut state, browser, _network) = far_frame();
        let network = status_handle(204, &url("https://example.com/c"), &[], "");
        state.pipeline.network_handle = Rc::clone(&network);
        let answering = answering(browser, [], [answer]);

        eval(&mut state.pipeline, LAZY);
        turn(&mut state);
        assert!(state.iframes.has_lazy_pending());
        eval(&mut state.pipeline, "window.open('/c', 'f');");
        turn(&mut state);
        come_near(&mut state);

        assert_eq!(answering.prompts(), [Navigation], "{answer:?}");
        let sent = sent_requests(&network);
        assert_eq!(sent.len(), usize::from(answer == Leave), "{sent:?}");
        assert!(!in_process(&mut state, "f").pipeline.is_error_document());
        assert_eq!(stored_log(&state), "f:beforeunload;", "{answer:?}");
    }
}

/// C13d
#[test]
fn a_refused_lazy_load_is_not_asked_about_again() {
    let (mut state, browser, network) = far_frame();
    let answering = answering(browser, [], [Stay]);

    eval(&mut state.pipeline, LAZY);
    turn(&mut state);
    assert!(state.iframes.has_lazy_pending());
    come_near(&mut state);

    assert_eq!(answering.prompts(), [Navigation]);
    assert!(sent_requests(&network).is_empty());
    assert!(!in_process(&mut state, "f").pipeline.is_error_document());
}
