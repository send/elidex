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

#[test]
fn replacement_enables_backgrounds_only_for_the_loaded_page() {
    use crate::content::test_support::{base, build_test_content_state_with_url, send, serve_page};
    let _off = check_off();
    let (mut state, _browser) = build_test_content_state_with_url("<div id=x></div>", base());
    assert!(state.pipeline.backgrounds.is_none());
    state.nav_controller.push(base());
    let next = base().join("next").unwrap();
    serve_page(
        &mut state,
        &next,
        "<div id=x style='background:url(data:,bad);height:20px'></div>",
    );
    send(&mut state, BrowserToContent::Navigate(next.clone()));
    assert_eq!(state.pipeline.url, Some(next));
    assert!(state.pipeline.backgrounds.as_ref().unwrap().busy());
    assert!(state.pipeline.background_current());
}

#[test]
fn first_wheel_observes_a_new_extent_and_an_open_read_is_enough() {
    use elidex_plugin::{Point, Vector};
    let _off = check_off();
    for read in [false, true] {
        let (mut state, _browser) =
            build_test_content_state("<div id=x>text</div>", "#x{height:2px}");
        state.pipeline.backgrounds = Some(Box::default());
        state.re_render();
        let script = if read {
            "let x=document.getElementById('x'); x.style.setProperty('height','4000px'); x.innerText"
        } else {
            "document.getElementById('x').style.setProperty('height','4000px')"
        };
        assert!(state.pipeline.eval_script(script).outcome.is_ok());
        let before = SCREEN_PASSES.get();
        crate::content::scroll::handle_wheel(&mut state, Vector::new(0., 100.), Point::new(1., 1.));
        assert!(state.viewport_scroll.scroll_offset.y > 0.);
        assert_eq!(SCREEN_PASSES.get() - before, u32::from(!read));
        assert!(state.pipeline.background_current());
    }
}

#[test]
fn callback_changes_the_effective_base_without_changing_a_frame() {
    use crate::content::test_support::build_test_content_state_with_url;
    let _off = check_off();
    let url = url::Url::parse("https://example.test/a/doc").unwrap();
    let (mut state, _browser) = build_test_content_state_with_url(
        "<div id=x style='height:20px;background-image:url(tile)'></div>",
        url.clone(),
    );
    state.nav_controller.push(url);
    state.pipeline.backgrounds = Some(Box::default());
    state.re_render();
    assert!(state.pipeline.background_current());
    assert!(state
        .pipeline
        .eval_script("history.pushState(null, '', '/b/doc')")
        .outcome
        .is_ok());
    assert!(!state.pipeline.background_current());
    let before = SCREEN_PASSES.get();
    assert!(state.refresh_backgrounds());
    assert!(state.render_owed);
    assert!(state.pipeline.background_current());
    assert_eq!(SCREEN_PASSES.get(), before + 1);
    assert!(!state.refresh_backgrounds());
    let x = state
        .pipeline
        .dom
        .find_by_id(state.pipeline.document, "x")
        .unwrap();
    let style = state
        .pipeline
        .dom
        .world()
        .get::<&elidex_plugin::ComputedStyle>(x)
        .unwrap();
    assert!(
        matches!(&style.background_lists.as_ref().unwrap().images.values()[0],
        elidex_plugin::background::BackgroundImage::Url(value) if value=="https://example.test/b/tile")
    );
}

#[test]
fn removing_a_ready_layer_removes_its_pixels_and_last_binding() {
    let _off = check_off();
    let (mut state, _browser) = build_test_content_state(
        "<div id=x></div>",
        &format!("#x{{height:20px;background:url({RED})}}"),
    );
    state.pipeline.backgrounds = Some(Box::default());
    state.re_render();
    finish(&mut state);
    let image = |p: &crate::PipelineResult| {
        p.display_list
            .iter()
            .any(|item| matches!(item, elidex_render::DisplayItem::Image { .. }))
    };
    assert!(image(&state.pipeline));
    assert!(state
        .pipeline
        .eval_script("document.getElementById('x').style.setProperty('background-image','none')")
        .outcome
        .is_ok());
    state.re_render();
    let page = &state.pipeline;
    let x = page.dom.find_by_id(page.document, "x").unwrap();
    assert!(page.dom.background_source(x).image(0).is_none());
    assert!(!image(page));
}
