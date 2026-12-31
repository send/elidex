//! What the page tells the browser thread to show, and what a frame thread tells the page.

use std::sync::Arc;
use std::time::{Duration, Instant};

use elidex_ecs::NavigableId;
use elidex_plugin::{CssColor, Point, Vector};
use elidex_render::{DisplayItem, DisplayList, FrameChange, Picture, PictureUpdate};

use super::event_loop::pump_turn;
use super::iframe::{BrowserToIframe, IframeHandle, IframeToBrowser, OutOfProcessIframe};
use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{
    base, build_test_content_state_with_url, entity, eval, glyphs, iframe_entity, sent, serve_page,
    take_send_calls, url, wait_after_opportunity, Browser,
};
use super::{
    iframe, message_dispatch, scroll, ContentState, DEFAULT_POLL_INTERVAL, FRAME_INTERVAL,
};
use crate::ipc::BrowserToContent;

/// A frame that shows a red box.
const RED_FRAME: &str =
    "<iframe id=f srcdoc='<div id=c style=\"height:20px;background:red\"></div>'></iframe>";
const RED: CssColor = CssColor::RED;
const LIME: CssColor = CssColor::rgb(0, 255, 0);
const BLUE: CssColor = CssColor::BLUE;

/// The one picture sent since the last call.
#[track_caller]
fn sent_once(browser: &Browser) -> PictureUpdate {
    let mut updates = sent(browser);
    assert_eq!(updates.len(), 1, "{updates:?}");
    updates.remove(0)
}

/// A page whose picture was sent, and that picture.
fn shown(html: &str) -> (ContentState, Browser, Picture) {
    let (mut state, browser) = build_test_content_state_with_url(html, base());
    state.send_picture();
    let mut picture = Picture::default();
    picture.apply(sent_once(&browser));
    (state, browser, picture)
}

fn turn(state: &mut ContentState) {
    assert!(pump_turn(state).is_continue());
}

pub(super) fn id_of(state: &ContentState, element: elidex_ecs::Entity) -> NavigableId {
    let id = state.pipeline.dom.iframe_navigable(element);
    id.expect("a connected frame")
}

/// The frames that a list refers to.
pub(super) fn references(list: &DisplayList) -> Vec<NavigableId> {
    list.iter()
        .filter_map(|item| match item {
            DisplayItem::Frame { navigable, .. } => Some(navigable.clone()),
            _ => None,
        })
        .collect()
}

pub(super) fn paints(list: &DisplayList, wanted: CssColor) -> bool {
    list.iter()
        .any(|item| matches!(item, DisplayItem::SolidRect { color, .. } if *color == wanted))
}

/// The changes of one navigable: `None` for its end, else the list that it shows.
pub(super) fn changes_of<'a>(
    update: &'a PictureUpdate,
    navigable: &NavigableId,
) -> Vec<Option<&'a DisplayList>> {
    let own = update.frames.iter().filter(|(id, _)| id == navigable);
    own.map(|(_, change)| match change {
        FrameChange::Shows(list) => Some(&**list),
        FrameChange::Ended => None,
    })
    .collect()
}

/// R1
#[test]
fn the_page_names_its_frame_and_the_table_has_the_frames_list() {
    let (state, _browser, picture) = shown(RED_FRAME);
    let id = id_of(&state, iframe_entity(&state));
    assert_eq!(references(picture.page()), std::slice::from_ref(&id));
    assert!(!paints(picture.page(), RED));
    assert!(paints(picture.frame(&id).unwrap(), RED));
}

/// R3
#[test]
fn a_page_and_its_frame_that_change_in_one_turn_make_one_message() {
    let (mut state, browser, _) = shown(&format!("<div id=c>x</div>{RED_FRAME}"));
    let element = iframe_entity(&state);
    let id = id_of(&state, element);
    let paint = |color: &str| {
        format!(
            "setTimeout(() => document.getElementById('c')
                 .setAttribute('style', 'height:20px;background:{color}'), 0)"
        )
    };
    eval(&mut state.pipeline, &paint("lime"));
    let IframeHandle::InProcess(frame) = &mut state.iframes.get_mut(element).unwrap().handle else {
        panic!("expected a frame in the page's thread");
    };
    eval(&mut frame.pipeline, &paint("blue"));
    std::thread::sleep(Duration::from_millis(5));
    turn(&mut state);

    let update = sent_once(&browser);
    assert!(paints(update.page.as_ref().unwrap(), LIME));
    let [Some(list)] = changes_of(&update, &id)[..] else {
        panic!("{update:?}");
    };
    assert!(paints(list, BLUE));
}

/// R4
#[test]
fn a_removed_frame_ends_in_the_message_without_its_reference() {
    let (mut state, browser, mut picture) = shown(RED_FRAME);
    let id = id_of(&state, iframe_entity(&state));
    assert!(picture.frame(&id).is_some());
    eval(&mut state.pipeline, "document.getElementById('f').remove()");
    turn(&mut state);

    let update = sent_once(&browser);
    assert!(references(update.page.as_ref().unwrap()).is_empty());
    assert!(changes_of(&update, &id).last().unwrap().is_none());
    picture.apply(update);
    assert!(picture.frame(&id).is_none());
}

/// R5
#[test]
fn the_frames_of_a_page_end_with_the_first_list_of_the_next_page() {
    let (mut state, browser, _) = shown(&format!("{RED_FRAME}<iframe id=g></iframe>"));
    let ids = ["f", "g"].map(|name| id_of(&state, entity(&state, name)));
    let next = url("https://example.com/next");
    serve_page(
        &mut state,
        &next,
        "<div style='height:20px;background:lime'></div>",
    );
    assert!(handle_navigate(
        &mut state,
        &next,
        HistoryCursorOp::Push,
        None
    ));

    let update = sent_once(&browser);
    assert!(paints(update.page.as_ref().unwrap(), LIME));
    for id in &ids {
        assert!(matches!(changes_of(&update, id)[..], [None]), "{update:?}");
    }
}

/// R6: `Ended` for the old document, then what the new one shows, under one id.
#[test]
fn a_frame_that_navigates_ends_and_shows_under_one_id() {
    let (mut state, browser, _) = shown(RED_FRAME);
    let element = iframe_entity(&state);
    let id = id_of(&state, element);
    let next = url("https://example.com/next");
    serve_page(
        &mut state,
        &next,
        "<div style='height:20px;background:blue'></div>",
    );
    iframe::navigate_iframe(&mut state, element, &next);
    state.send_picture();

    let update = sent_once(&browser);
    assert_eq!(id_of(&state, element), id);
    assert_eq!(update.frames.len(), 2, "{update:?}");
    let [None, Some(list)] = changes_of(&update, &id)[..] else {
        panic!("{update:?}");
    };
    assert!(paints(list, BLUE));
}

/// R8
#[test]
fn a_send_with_nothing_new_is_no_message() {
    let (mut state, browser, _) = shown(RED_FRAME);
    take_send_calls(&mut state);
    state.send_picture();
    assert_eq!(take_send_calls(&mut state), 1);
    assert!(browser.try_recv().is_err());
}

/// R9: the first scroll builds the page's list again, the second patches it.
#[test]
fn a_wheel_scroll_sends_the_page_and_leaves_the_frame() {
    let (mut state, browser, mut picture) =
        shown(&format!("{RED_FRAME}<div style='height:3000px'></div>"));
    let id = id_of(&state, iframe_entity(&state));
    let list = Arc::clone(picture.frame(&id).unwrap());
    for offset in [100., 200.] {
        scroll::handle_wheel(&mut state, Vector::new(0., 100.), Point::new(5., 400.));
        let update = sent_once(&browser);
        assert!(update.frames.is_empty());
        picture.apply(update);
        assert_eq!(list_offset(picture.page()), Some(offset));
        assert!(Arc::ptr_eq(picture.frame(&id).unwrap(), &list));
    }
}

/// The offset of the page's list.
pub(super) fn list_offset(list: &DisplayList) -> Option<f32> {
    list.iter().find_map(|item| match item {
        DisplayItem::PushScrollOffset {
            owner: None,
            scroll_offset,
        } => Some(scroll_offset.y),
        _ => None,
    })
}

/// C8f of `docs/plans/2026-12-beforeunload-prompt.md`: the page is at the top, so the list
/// that was sent before records a zero translation.
#[test]
fn a_scroll_by_script_is_in_the_list_of_its_turn() {
    let (mut state, browser, picture) = shown("<div style='height:3000px'></div>");
    assert_eq!(list_offset(picture.page()), Some(0.));
    eval(&mut state.pipeline, "window.scrollTo(0, 100)");
    turn(&mut state);
    let page = sent_once(&browser).page.expect("a list of the page");
    assert_eq!(list_offset(&page), Some(100.));
}

/// C8i: the document has the scroll state of the layout that followed the script, whether that
/// layout clamped the offset or not. `scrollIntoView` reads the sizes there.
#[test]
fn a_scroll_by_script_leaves_the_document_the_new_sizes() {
    for (to, clamped) in [(100., false), (99_999., true)] {
        let (mut state, _browser, _) = shown("<p>x</p>");
        let script = format!(
            "const tall = document.createElement('div');
             tall.style.height = '3000px';
             document.body.appendChild(tall);
             window.scrollTo(0, {to});"
        );
        eval(&mut state.pipeline, &script);
        turn(&mut state);

        let document = state.pipeline.document;
        let world = state.pipeline.dom.world();
        let told = world.get::<&elidex_ecs::ScrollState>(document).unwrap();
        assert!(told.scroll_size().height >= 3000., "{told:?}");
        assert_eq!(told.scroll_offset.y < to, clamped, "{told:?}");
        assert_eq!(
            list_offset(&state.pipeline.display_list),
            Some(told.scroll_offset.y)
        );
    }
}

/// R10: inline mode loads no frame. Its picture has the reference and an empty table. R2
/// has the drawing half.
#[test]
fn the_picture_of_inline_mode_has_no_list_for_a_frame() {
    let page = crate::build_pipeline_interactive(RED_FRAME, "");
    let id = page
        .dom
        .iframe_navigable(page.dom.query_by_tag("iframe")[0]);
    let picture = Picture::new(page.display_list);
    assert_eq!(references(picture.page()), [id.clone().unwrap()]);
    assert!(picture.frame(&id.unwrap()).is_none());
}

/// R14
#[test]
fn the_first_list_of_a_new_frame_comes_with_its_reference() {
    let (mut state, browser, _) = shown("<p>x</p>");
    eval(
        &mut state.pipeline,
        "const f = document.createElement('iframe');
         f.srcdoc = '<div style=\"height:20px;background:red\"></div>';
         document.body.appendChild(f);",
    );
    turn(&mut state);

    let id = id_of(&state, iframe_entity(&state));
    let updates = sent(&browser);
    let named = updates
        .iter()
        .find(|update| {
            (update.page.as_ref()).is_some_and(|page| references(page) == std::slice::from_ref(&id))
        })
        .expect("a list with the reference");
    let last = changes_of(named, &id).pop().flatten();
    assert!(paints(last.expect("the frame's list"), RED));
}

/// R15
#[test]
fn a_frame_that_gets_no_document_keeps_its_list() {
    let (mut state, browser, mut picture) = shown(RED_FRAME);
    let element = iframe_entity(&state);
    let id = id_of(&state, element);
    let next = url("https://example.com/next");
    state.pipeline.network_handle = crate::net_test_support::status_handle(204, &next, &[], "");
    iframe::navigate_iframe(&mut state, element, &next);
    state.page_changed();
    state.send_picture();

    let update = sent_once(&browser);
    assert!(changes_of(&update, &id).iter().all(Option::is_some));
    picture.apply(update);
    assert!(paints(picture.frame(&id).unwrap(), RED));
}

/// R16
#[test]
fn a_frame_that_is_put_back_has_a_new_id_and_the_old_one_ends() {
    let (mut state, browser, mut picture) = shown(RED_FRAME);
    let element = iframe_entity(&state);
    let old = id_of(&state, element);
    eval(
        &mut state.pipeline,
        "const f = document.getElementById('f'); f.remove(); document.body.appendChild(f);",
    );
    turn(&mut state);

    let new = id_of(&state, element);
    assert_ne!(old, new);
    let update = sent_once(&browser);
    assert!(changes_of(&update, &old).last().unwrap().is_none());
    assert!(changes_of(&update, &new).last().unwrap().is_some());
    picture.apply(update);
    assert_eq!(references(picture.page()), std::slice::from_ref(&new));
    assert!(picture.frame(&old).is_none());
    assert!(paints(picture.frame(&new).unwrap(), RED));
}

/// T1
#[test]
fn an_end_alone_is_sent_without_the_page() {
    let (mut state, browser, _) = shown(RED_FRAME);
    let element = iframe_entity(&state);
    let id = id_of(&state, element);
    assert!(state
        .iframes
        .remove(element, &mut state.pipeline.dom)
        .is_some());
    state.send_picture();

    let update = sent_once(&browser);
    assert!(update.page.is_none());
    assert!(matches!(changes_of(&update, &id)[..], [None]));
}

/// A replaced entry ends too.
#[test]
fn an_entry_that_is_written_over_ends() {
    let (mut state, browser, _) = shown("<iframe id=f></iframe><iframe id=g></iframe>");
    let [f, g] = ["f", "g"].map(|name| entity(&state, name));
    let [first, second] = [f, g].map(|element| id_of(&state, element));
    let moved = state.iframes.remove(f, &mut state.pipeline.dom).unwrap();
    state.iframes.insert(g, moved, true, &mut state.pipeline);
    state.send_picture();
    let update = sent_once(&browser);
    assert!(matches!(changes_of(&update, &first)[..], [None]));
    assert!(matches!(changes_of(&update, &second)[..], [None]));
}

/// An `<input>` with a font that the test machines have.
const INPUT: &str = "<style>* { font-family: Arial, Liberation Sans, DejaVu Sans, Noto Sans }
    </style><input id=i>";

/// T2: the `load` event of a frame that keeps its initial document fires after the page's
/// list of the turn was built.
#[test]
fn what_a_load_listener_changes_is_in_the_next_list() {
    let (mut state, browser, picture) = shown(INPUT);
    assert_eq!(glyphs(picture.page()), 0);
    eval(
        &mut state.pipeline,
        "const f = document.createElement('iframe');
         f.addEventListener('load', () => { document.getElementById('i').value = 'text'; });
         document.body.appendChild(f);",
    );
    turn(&mut state);

    let page = sent_once(&browser).page.unwrap();
    assert_eq!(references(&page).len(), 1);
    assert_eq!(glyphs(&page), 0);
    turn(&mut state);
    assert_eq!(glyphs(&sent_once(&browser).page.unwrap()), 4);
}

/// T2b
#[test]
fn a_destroyed_document_sends_no_end_of_its_frames() {
    let (mut state, browser, _) = shown(&format!("{RED_FRAME}<iframe id=g></iframe>"));
    assert!(!message_dispatch::handle_message(
        BrowserToContent::Shutdown,
        &mut state
    ));
    assert!(state.pipeline.is_destroyed());
    state.send_picture();
    assert!(sent(&browser).is_empty());
}

/// T2c
#[test]
fn the_end_of_a_frame_comes_before_the_list_with_what_an_observer_changed() {
    let (mut state, browser, _) = shown(&format!(
        "{INPUT}<div id=box style='height:10px'></div>{RED_FRAME}"
    ));
    let id = id_of(&state, iframe_entity(&state));
    eval(
        &mut state.pipeline,
        "globalThis.armed = false;
         new ResizeObserver(() => {
             if (armed) document.getElementById('i').value = 'text';
         }).observe(document.getElementById('box'));",
    );
    // The first report of the target.
    state.page_changed();
    state.send_picture();
    assert_eq!(glyphs(&sent_once(&browser).page.unwrap()), 0);

    eval(
        &mut state.pipeline,
        "armed = true; document.getElementById('box').setAttribute('style', 'height:20px');
         document.getElementById('f').remove();",
    );
    turn(&mut state);
    let update = sent_once(&browser);
    assert!(changes_of(&update, &id).last().unwrap().is_none());
    let page = update.page.unwrap();
    assert!(references(&page).is_empty());
    assert_eq!(glyphs(&page), 0);
    turn(&mut state);
    assert_eq!(glyphs(&sent_once(&browser).page.unwrap()), 4);
}

/// T3
#[test]
fn a_frame_thread_that_is_gone_asks_for_no_animation_frame() {
    let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
    let element = iframe_entity(&state);
    let mut entry = state
        .iframes
        .remove(element, &mut state.pipeline.dom)
        .unwrap();
    let (parent, child) = crate::ipc::channel_pair();
    entry.handle = IframeHandle::OutOfProcess(OutOfProcessIframe {
        generation: crate::DocumentGeneration::fresh(),
        needs_animation_frame: true,
        frame_requested: None,
        admitted: false,
        sent_viewport: elidex_plugin::Size::ZERO,
        channel: parent,
        thread: None,
    });
    state
        .iframes
        .insert(element, entry, true, &mut state.pipeline);
    state.page_changed();
    state.iframes.drain_frames(&state.pipeline.dom, true);
    assert_eq!(wait_after_opportunity(&mut state), FRAME_INTERVAL);

    // What was sent before the end does not outlive it.
    child
        .send(IframeToBrowser::WantsAnimationFrame(true))
        .unwrap();
    drop(child);
    state.iframes.drain_frames(&state.pipeline.dom, true);
    assert_eq!(wait_after_opportunity(&mut state), DEFAULT_POLL_INTERVAL);
}

/// R17
#[test]
fn a_frame_thread_tells_each_change_of_its_wish_once() {
    const AT_LOAD: &str = "<style>@keyframes k { to { opacity: 0 } }
        div { animation: k 60ms linear }</style><div></div>";
    const LATER: &str = "<style>@keyframes k { to { opacity: 0 } }
        .on { animation: k 60ms linear }</style><div id=x></div>
        <script>window.addEventListener('message', () => {
            document.getElementById('x').className = 'on' })</script>";
    let url = url("https://child.example/page");
    for (page, expected) in [(AT_LOAD, &[false][..]), (LATER, &[false, true, false][..])] {
        let (mut state, _browser) = build_test_content_state_with_url("<div></div>", base());
        serve_page(&mut state, &url, page);
        eval(
            &mut state.pipeline,
            "let f = document.createElement('iframe'); f.src = 'https://child.example/page';
             document.body.appendChild(f);",
        );
        state.page_changed();
        let element = iframe_entity(&state);
        let IframeHandle::OutOfProcess(oop) = &mut state.iframes.get_mut(element).unwrap().handle
        else {
            panic!("expected a frame thread");
        };
        // The test stands between the thread and the page, and passes every message on.
        let (page_end, relay) = crate::ipc::channel_pair();
        let thread_end = std::mem::replace(&mut oop.channel, page_end);
        let thread = oop.thread.take().unwrap();
        assert_eq!(wait_after_opportunity(&mut state), FRAME_INTERVAL);

        let mut told = Vec::new();
        let mut lists_after = 0;
        let deadline = Instant::now() + Duration::from_secs(20);
        // Lists that follow the last change show that it is not told again.
        while lists_after < 5 {
            assert!(Instant::now() < deadline, "told {told:?}");
            if let Ok(message) = thread_end.recv_timeout(FRAME_INTERVAL) {
                match &message {
                    IframeToBrowser::WantsAnimationFrame(wish) => {
                        if told.is_empty() {
                            // Only the second page listens.
                            thread_end
                                .send(BrowserToIframe::TestWindowMessage {
                                    data: "1".to_owned(),
                                    origin: "https://example.com".to_owned(),
                                })
                                .unwrap();
                        }
                        told.push(*wish);
                        lists_after = 0;
                    }
                    IframeToBrowser::Picture(_) if told.len() >= expected.len() => {
                        lists_after += 1;
                    }
                    _ => {}
                }
                relay.send(message).unwrap();
            }
            assert!(pump_turn(&mut state).is_continue());
            while let Ok(answer) = relay.try_recv() {
                thread_end.send(answer).unwrap();
            }
        }
        assert_eq!(told, expected);
        assert_eq!(wait_after_opportunity(&mut state), DEFAULT_POLL_INTERVAL);

        thread_end.send(BrowserToIframe::Shutdown).unwrap();
        thread.join().unwrap();
    }
}
