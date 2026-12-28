use super::super::{idle_wait_timeout, pump_turn_within, wait_for_browser, ContentState};
use crate::content::test_support::{build_test_content_state, take_sends};
use crate::ipc::BrowserToContent;
use crate::screen::check::{check_off, SCREEN_PASSES};
use crate::task_turn::SNAPSHOTS;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

// One opaque red pixel.
const RED: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";

fn start(state: &mut ContentState) {
    let page = &mut state.pipeline;
    let x = page.dom.find_by_id(page.document, "x").unwrap();
    let changes = page.dom.reconcile_backgrounds(page.document, [(x, 0)]);
    assert_eq!(changes.pending.len(), 1);
    page.backgrounds
        .get_or_insert_with(Default::default)
        .update(changes);
}

fn finish(state: &mut ContentState) {
    let frame = Instant::now();
    let mut last = frame;
    while state.pipeline.backgrounds.as_ref().unwrap().busy() {
        assert!(frame.elapsed() < Duration::from_secs(10));
        assert!(pump_turn_within(state, &mut last, Duration::from_millis(100)).is_continue());
    }
    assert_eq!(last, frame);
}

#[test]
fn background_turn_only_paints_new_pixels() {
    let _off = check_off();
    let (mut state, _browser) = build_test_content_state(
        "<div id=x></div>",
        &format!("#x{{height:20px;background:url({RED})}}"),
    );
    start(&mut state);
    let now = Instant::now();
    assert!(idle_wait_timeout(&mut state, now, now).is_zero());
    take_sends(&mut state);
    let before = (SCREEN_PASSES.get(), SNAPSHOTS.get());
    finish(&mut state);
    assert_eq!(before, (SCREEN_PASSES.get(), SNAPSHOTS.get()));
    assert_eq!(take_sends(&mut state), 1);
    let page = &state.pipeline;
    assert_eq!(page.dom.image_paint_revision(page.document), 1);
    let x = page.dom.find_by_id(page.document, "x").unwrap();
    assert_eq!(
        page.dom
            .background_source(x)
            .image(0)
            .unwrap()
            .pixels
            .data(),
        &[255, 0, 0, 255]
    );
}

#[test]
fn due_background_work_never_displaces_browser_input_and_destroy_retires_it() {
    let (mut state, browser) = build_test_content_state(
        "<div id=x></div>",
        "#x{background:url(data:,bad);height:20px}",
    );
    start(&mut state);
    browser
        .send(BrowserToContent::VisibilityChanged { visible: false })
        .unwrap();
    assert!(matches!(
        wait_for_browser(&state, Instant::now()),
        ControlFlow::Continue(Some(BrowserToContent::VisibilityChanged { visible: false }))
    ));
    state.pipeline.destroy();
    assert!(state.pipeline.backgrounds.is_none());
}

#[test]
fn terminal_background_failure_does_not_send_a_picture() {
    let (mut state, _browser) = build_test_content_state(
        "<div id=x></div>",
        "#x{background:url(data:,bad);height:20px}",
    );
    start(&mut state);
    take_sends(&mut state);
    finish(&mut state);
    assert_eq!(take_sends(&mut state), 0);
}
