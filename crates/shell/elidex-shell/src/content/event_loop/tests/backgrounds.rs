use super::super::{idle_wait_timeout, pump_turn_within, wait_for_browser, ContentState};
use crate::content::frame_clock::test_clock::TestClock;
use crate::content::test_support::{
    build_test_content_state, drain_browser, forget_sends, take_sends,
};
use crate::content::FRAME_INTERVAL;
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
    let start = Instant::now();
    let opportunity = state.frame_clock.last_opportunity;
    while state.pipeline.backgrounds.as_ref().unwrap().busy() {
        assert!(start.elapsed() < Duration::from_secs(10));
        assert!(pump_turn_within(state, Duration::from_millis(100)).is_continue());
    }
    assert_eq!(state.frame_clock.last_opportunity, opportunity);
}

#[test]
fn background_turn_only_paints_new_pixels() {
    let _off = check_off();
    let (mut state, browser) = build_test_content_state(
        "<div id=x></div>",
        &format!("#x{{height:20px;background:url({RED})}}"),
    );
    start(&mut state);
    assert!(idle_wait_timeout(&mut state, Instant::now()).is_zero());
    forget_sends(&mut state);
    drain_browser(&browser);
    let before = (SCREEN_PASSES.get(), SNAPSHOTS.get());
    finish(&mut state);
    assert_eq!(before, (SCREEN_PASSES.get(), SNAPSHOTS.get()));
    assert_eq!(take_sends(&mut state), 1);
    let updates = crate::content::test_support::sent(&browser);
    assert_eq!(updates.len(), 1);
    assert!(updates[0].page.as_ref().unwrap().iter().any(|item|matches!(item,elidex_render::DisplayItem::Image{pixels,..} if pixels.data()==[255,0,0,255])));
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
    forget_sends(&mut state);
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
        state.page_changed();
        let script = if read {
            "let x=document.getElementById('x'); x.style.setProperty('height','4000px'); x.innerText"
        } else {
            "document.getElementById('x').style.setProperty('height','4000px')"
        };
        assert!(state.pipeline.eval_script(script).outcome.is_ok());
        let before = SCREEN_PASSES.get();
        crate::content::scroll::handle_wheel(&mut state, Vector::new(0., 100.), Point::new(1., 1.));
        assert!(state.pipeline.scroll_offset().y > 0.);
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
    state.page_changed();
    assert!(state.pipeline.background_current());
    assert!(state
        .pipeline
        .eval_script("history.pushState(null, '', '/b/doc')")
        .outcome
        .is_ok());
    assert!(!state.pipeline.background_current());
    let before = SCREEN_PASSES.get();
    assert!(state.refresh_backgrounds());
    assert!(state.pipeline.update_due);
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
    state.page_changed();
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
    state.page_changed();
    let page = &state.pipeline;
    let x = page.dom.find_by_id(page.document, "x").unwrap();
    assert!(page.dom.background_source(x).image(0).is_none());
    assert!(!image(page));
}

/// The selection takes a second update, because an update does not lay out again after the
/// callbacks of the resize observers. When it does (HTML §8.1.7.3 "update the rendering"
/// step 16.2, `#11-resize-observer-no-loop-back`), one update is enough here again.
#[test]
fn live_background_focus_from_resize_changes_selection() {
    let _off = check_off();
    let (mut state, _browser) = build_test_content_state(
        "<button id=x>go</button>",
        "button:focus{background-image:url(data:,focused)}",
    );
    state.pipeline.backgrounds = Some(Box::default());
    assert!(state.pipeline.eval_script("let target=document.getElementById('x'); new ResizeObserver(()=>target.focus()).observe(target)").outcome.is_ok());
    state.page_changed();
    let x = state
        .pipeline
        .dom
        .find_by_id(state.pipeline.document, "x")
        .unwrap();
    assert_eq!(
        elidex_dom_api::focus::current_focus(&state.pipeline.dom, state.pipeline.document),
        Some(x)
    );
    assert!(state.pipeline.update_due);
    state.update_documents();
    assert!(!state.pipeline.update_due);
    assert!(state.pipeline.backgrounds.as_ref().unwrap().busy());
}

#[test]
fn live_background_wakes_after_deadline_leave_idle_timeline_alone() {
    use elidex_css_anim::timeline::DocumentTimeline;
    let (mut state, _browser) = build_test_content_state(
        "<div id=x></div>",
        "#x{height:20px;background-image:url(data:,bad)}",
    );
    let clock = |page: &crate::PipelineResult| {
        page.dom
            .world()
            .get::<&DocumentTimeline>(page.document)
            .unwrap()
            .current_time()
    };
    let before = clock(&state.pipeline);
    for _ in 0..3 {
        start(&mut state);
        let deadline = Instant::now() + Duration::from_secs(10);
        while state.pipeline.backgrounds.as_ref().unwrap().busy() {
            assert!(Instant::now() < deadline);
            assert!(pump_turn_within(&mut state, Duration::from_millis(100)).is_continue());
            assert_eq!(clock(&state.pipeline), before);
        }
        let p = &mut state.pipeline;
        let _ = p.dom.reconcile_backgrounds(p.document, []);
    }
}

#[test]
fn live_background_reuses_selection_until_a_release() {
    let _off = check_off();
    let (mut state, _browser) = build_test_content_state(
        "<div id=x></div>",
        "#x{height:20px;background-image:url(data:,bad)}",
    );
    state.pipeline.backgrounds = Some(Box::default());
    state.page_changed();
    let p = &mut state.pipeline;
    let generation = p.dom.published_screen_generation().unwrap();
    let selected =
        |p: &crate::PipelineResult| p.background_frame.as_ref().unwrap().selected_generation;
    assert_eq!(selected(p), Some(generation));
    p.rebuild_screen_list();
    assert_eq!(selected(p), Some(generation));
    let x = p.dom.find_by_id(p.document, "x").unwrap();
    assert!(p.dom.despawn_subtree(x));
    assert!(p.dom.has_background_releases(p.document));
    assert_eq!(p.dom.published_screen_generation(), Some(generation));
    assert_eq!(selected(p), Some(generation));
    p.select_backgrounds();
    assert!(!p.dom.has_background_releases(p.document));
}

fn live_child_page() -> (ContentState, crate::content::test_support::Browser) {
    live_frames(image_frame())
}

fn image_frame() -> &'static str {
    static FRAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    FRAME.get_or_init(|| format!(r#"<iframe id="frame" srcdoc="<div style='height:20px;background:url({RED})'></div>"></iframe>"#))
}

fn live_frames(html: &'static str) -> (ContentState, crate::content::test_support::Browser) {
    use crate::content::test_support::{base, build_test_content_state_with_url, send, serve_page};
    let (mut state, browser) = build_test_content_state_with_url("", base());
    state.nav_controller.push(base());
    let next = base().join("with-frame").unwrap();
    serve_page(&mut state, &next, html);
    send(&mut state, BrowserToContent::Navigate(next));
    crate::content::test_support::fire_frame_loads(&mut state);
    state.update_documents();
    state.send_picture();
    drain_browser(&browser);
    (state, browser)
}

#[test]
fn live_child_background_wakes_and_ships_only_child_pixels() {
    use crate::content::test_support::{in_process_entry, sent};
    let _off = check_off();
    let (mut state, browser) = live_child_page();
    let busy = |s: &ContentState| {
        in_process_entry(s)
            .pipeline
            .backgrounds
            .as_ref()
            .expect("registered child")
            .busy()
    };
    assert!(busy(&state));
    let start = Instant::now();
    let clock = TestClock::start();
    clock.advance(Duration::from_secs(1));
    let opportunity = state.frame_clock.last_opportunity;
    assert!(idle_wait_timeout(&mut state, start).is_zero());
    let before = (SCREEN_PASSES.get(), SNAPSHOTS.get());
    while busy(&state) {
        assert!(start.elapsed() < Duration::from_secs(10));
        assert!(pump_turn_within(&mut state, Duration::from_millis(100)).is_continue());
    }
    assert_eq!(state.frame_clock.last_opportunity, opportunity);
    assert_eq!(before, (SCREEN_PASSES.get(), SNAPSHOTS.get()));
    let pictures = sent(&browser);
    assert_eq!(pictures.len(), 1);
    assert!(pictures[0].page.is_none());
    let [(_, elidex_render::FrameChange::Shows(display))] = &pictures[0].frames[..] else {
        panic!("expected one frame")
    };
    assert!(display.iter().any(|item|matches!(item,elidex_render::DisplayItem::Image{pixels,..} if pixels.data()==[255,0,0,255])));
}

#[test]
fn live_child_background_disconnect_excludes_pending_work_before_rescan() {
    use crate::content::iframe;
    use crate::content::test_support::{entity, eval, in_process_entry, sent};
    let _off = check_off();
    let (mut state, browser) = live_child_page();
    let frame = entity(&state, "frame");
    let old = state.pipeline.dom.iframe_navigable(frame).unwrap();
    assert_eq!(super::super::image_work(&state).count(), 1);
    eval(
        &mut state.pipeline,
        "const f = document.getElementById('frame'); f.remove(); document.body.appendChild(f);",
    );
    assert_ne!(state.pipeline.dom.iframe_navigable(frame).unwrap(), old);
    assert_eq!(super::super::image_work(&state).count(), 0);
    iframe::run_frame_turns(&mut state);
    iframe::render_frames(&mut state);
    state.send_picture();
    assert!(sent(&browser).is_empty());
    let child = &in_process_entry(&state).pipeline;
    assert_eq!(child.dom.image_paint_revision(child.document), 0);
    assert!(child.backgrounds.as_ref().unwrap().busy());
    state.update_documents();
    state.send_picture();
    for picture in sent(&browser) {
        assert!(!picture.frames.iter().any(
            |(id, change)| id == &old && matches!(change, elidex_render::FrameChange::Shows(_))
        ));
    }
}

#[test]
fn live_child_background_and_page_can_ship_together() {
    use crate::content::{
        iframe,
        test_support::{in_process_entry, sent},
    };
    let _off = check_off();
    let (mut state, browser) = live_child_page();
    let start = Instant::now();
    while in_process_entry(&state)
        .pipeline
        .backgrounds
        .as_ref()
        .unwrap()
        .busy()
    {
        assert!(start.elapsed() < Duration::from_secs(10));
        iframe::run_frame_turns(&mut state);
        std::thread::yield_now();
    }
    state.page_changed();
    state.send_picture();
    let updates = sent(&browser);
    assert_eq!(updates.len(), 1);
    assert!(updates[0].page.is_some());
    assert!(updates[0].frames.iter().any(|(_, change)| matches!(change,elidex_render::FrameChange::Shows(list) if list.iter().any(|item| matches!(item,elidex_render::DisplayItem::Image{pixels,..} if pixels.data()==[255,0,0,255])))));
}

#[test]
fn live_child_background_offscreen_in_a_hidden_tab_wakes_among_idle_siblings() {
    use crate::content::test_support::{entity, send, sent};
    static PAGE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let _off = check_off();
    let page = PAGE.get_or_init(|| {
        let mut page = r#"<iframe srcdoc="idle"></iframe>"#.repeat(99);
        page.push_str("<div style='height:10000px'></div>");
        page.push_str(image_frame());
        page
    });
    let (mut state, browser) = live_frames(page);
    assert_eq!(state.iframes.len(), 100);
    let frame = entity(&state, "frame");
    let current = state.pipeline.dom.iframe_navigable(frame).unwrap();
    send(
        &mut state,
        BrowserToContent::VisibilityChanged { visible: false },
    );
    state.update_documents();
    state.send_picture();
    drain_browser(&browser);
    assert_eq!(super::super::image_work(&state).count(), 1);
    let start = Instant::now();
    let clock = TestClock::start();
    clock.advance(Duration::from_secs(1));
    let opportunity = state.frame_clock.last_opportunity;
    while super::super::image_work(&state).next().is_some() {
        assert!(start.elapsed() < Duration::from_secs(10));
        assert!(pump_turn_within(&mut state, Duration::from_millis(100)).is_continue());
    }
    assert_eq!(state.frame_clock.last_opportunity, opportunity);
    let pictures = sent(&browser);
    assert_eq!(pictures.len(), 1);
    assert!(pictures[0].page.is_none());
    assert!(
        matches!(&pictures[0].frames[..], [(id, elidex_render::FrameChange::Shows(_))] if *id == current)
    );
}

#[test]
fn live_child_background_later_batches_keep_the_registration_lifetime() {
    use crate::content::{iframe::IframeHandle, test_support::entity};
    let _off = check_off();
    let (mut state, _browser) = live_frames(
        r#"<iframe id="frame" srcdoc="<div id='x' style='height:20px;background:url(https://example.test/a)'></div>"></iframe>"#,
    );
    let frame = entity(&state, "frame");
    let IframeHandle::InProcess(ip) = &mut state.iframes.get_mut(frame).unwrap().handle else {
        panic!("expected same-thread frame");
    };
    let child = &mut ip.pipeline;
    let x = child.dom.find_by_id(child.document, "x").unwrap();
    let requests = child.backgrounds.as_mut().unwrap();
    let _ = child.network_handle.drain_recorded_requests();
    requests.step(&mut child.dom, &child.network_handle);
    assert_eq!(child.network_handle.drain_recorded_requests().len(), 1);
    assert!(!requests.busy());

    requests.update(child.dom.reconcile_backgrounds(child.document, []));
    requests.update(child.dom.reconcile_backgrounds(child.document, [(x, 0)]));
    assert!(requests.busy());
    let dom = &mut state.pipeline.dom;
    let parent = dom.get_parent(frame).unwrap();
    assert!(dom.remove_child(parent, frame));
    assert!(dom.append_child(parent, frame));
    // Exercise admission directly, without the shell's own current-frame check.
    requests.step(&mut child.dom, &child.network_handle);
    assert!(child.network_handle.drain_recorded_requests().is_empty());
    assert!(!requests.busy());
}

#[test]
fn live_child_background_does_not_move_the_animation_deadline_on_a_timer_paint() {
    use crate::content::test_support::{entity, eval};
    let _off = check_off();
    let (mut state, _browser) = live_frames(
        r#"<style>@keyframes a {from {opacity:0} to {opacity:1}} #x {animation:a 4s linear infinite}</style><div id=x>x</div><iframe srcdoc="<div style='height:20px;background:url(data:,bad)'></div>"></iframe>"#,
    );
    let clock = TestClock::start();
    clock.advance(FRAME_INTERVAL);
    state.page_changed();
    let opportunity = state.frame_clock.last_opportunity;
    assert_eq!(
        opportunity,
        Some(crate::content::frame_clock::now()),
        "the deadline is an interval from here"
    );
    assert!(state.pipeline.needs_animation_frame());
    assert_eq!(super::super::image_work(&state).count(), 1);
    eval(
        &mut state.pipeline,
        "setTimeout(() => document.getElementById('x').setAttribute('tick','yes'), 0)",
    );
    // This turn is before the deadline.
    clock.advance(Duration::from_millis(5));
    assert!(pump_turn_within(&mut state, Duration::ZERO).is_continue());
    assert_eq!(
        state
            .pipeline
            .dom
            .get_attribute(entity(&state, "x"), "tick"),
        Some("yes".into())
    );
    assert_eq!(state.frame_clock.last_opportunity, opportunity);
}

#[test]
fn live_child_background_reply_is_in_the_browser_wait_set() {
    use crate::content::{
        iframe::IframeHandle,
        test_support::{entity, eval},
    };
    use std::io::{BufRead, BufReader, Write};
    let _off = check_off();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let process = elidex_net::broker::spawn_network_process(crate::net_test_support::client(true));
    let (_owner, network) = process.create_root();
    let (mut state, _browser) =
        live_frames(r#"<iframe id="frame" srcdoc="<div id='x'>x</div>"></iframe>"#);
    let frame = entity(&state, "frame");
    let IframeHandle::InProcess(ip) = &mut state.iframes.get_mut(frame).unwrap().handle else {
        panic!("expected same-thread frame");
    };
    ip.pipeline.network_handle = std::rc::Rc::new(network);
    eval(&mut ip.pipeline, &format!("document.getElementById('x').setAttribute('style','height:20px;background:url(http://{address}/image)')"));
    state.update_documents();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut stream = loop {
        assert!(Instant::now() < deadline);
        crate::content::iframe::run_frame_turns(&mut state);
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::yield_now(),
            Err(e) => panic!("{e}"),
        }
    };
    // Accepted sockets can inherit the listener’s nonblocking mode.
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut request = BufReader::new(&stream);
    let mut header = String::new();
    while !header.ends_with("\r\n\r\n") {
        assert_ne!(request.read_line(&mut header).unwrap(), 0);
    }
    crate::content::iframe::run_frame_turns(&mut state);
    {
        let (mut wait, browser) = super::super::wait_sources(&state);
        assert!(wait.try_ready().is_err());
        stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .unwrap();
        assert_ne!(wait.ready_deadline(deadline).unwrap(), browser);
    }
    process.shutdown();
}

#[test]
fn a_background_reply_repaints_at_both_committed_offsets() {
    use crate::content::{scroll::handle_wheel, test_support::entity};
    use elidex_plugin::{Point, Vector};

    let _off = check_off();
    let (mut state, _browser) = build_test_content_state(
        "<div id=port><div id=x></div></div><div id=tail></div>",
        &format!("body{{margin:0}} #port{{overflow:auto;height:100px}} #x{{height:300px;background:url({RED})}} #tail{{height:1200px}}"),
    );
    let port = entity(&state, "port");
    let check = |page: &crate::PipelineResult| {
        assert_eq!(
            format!("{:?}", page.display_list),
            format!("{:?}", page.paint_screen_list())
        );
    };
    check(&state.pipeline);
    for y in [5., 110.] {
        handle_wheel(&mut state, Vector::new(0., 50.), Point::new(5., y));
        check(&state.pipeline);
    }
    start(&mut state);
    finish(&mut state);
    let page = &state.pipeline;
    assert_eq!(page.scroll_offset().y, 50.);
    assert_eq!(elidex_ecs::scroll_offset(&page.dom, port).y, 50.);
    assert!(page
        .display_list
        .iter()
        .any(|item| matches!(item, elidex_render::DisplayItem::Image { .. })));
    check(page);
}

#[test]
fn incomplete_list_reselects_backgrounds_on_the_same_publication() {
    use elidex_render::DisplayItem;
    use elidex_stack::test_seam::with_rendering_space;

    let _off = check_off();
    let (mut state, _browser) = build_test_content_state(
        "<div id=x></div><div><span><b>text</b></span></div>",
        &format!("#x{{height:20px;background:url({RED})}} div{{opacity:.5;overflow:hidden}} span{{display:inline-block}}"),
    );
    state.pipeline.backgrounds = Some(Box::default());
    state.page_changed();
    finish(&mut state);
    let p = &mut state.pipeline;
    let generation = p.dom.published_screen_generation().unwrap();
    let x = p.dom.find_by_id(p.document, "x").unwrap();
    let mut saw_first_sibling = false;
    // Try each check in turn, including those inside an open group.
    for skip in 0..128 {
        assert_eq!(
            p.background_frame.as_ref().unwrap().selected_generation,
            Some(p.dom.published_screen_generation().unwrap())
        );
        with_rendering_space(skip, 0, || p.rebuild_screen_list());
        let mut groups = Vec::new();
        let mut painted = false;
        for item in p.display_list.iter() {
            match item {
                DisplayItem::PushOpacity { .. } => groups.push("opacity"),
                DisplayItem::PopOpacity => assert_eq!(groups.pop(), Some("opacity")),
                DisplayItem::PushClip { .. } => groups.push("clip"),
                DisplayItem::PopClip => assert_eq!(groups.pop(), Some("clip")),
                DisplayItem::Image { .. } => painted = true,
                _ => {}
            }
        }
        assert!(groups.is_empty());
        if p.background_current() {
            assert!(skip > 0 && saw_first_sibling && painted);
            return;
        }
        saw_first_sibling |= painted;
        p.select_backgrounds();
        assert_eq!(
            p.background_frame.as_ref().unwrap().selected_generation,
            Some(p.dom.published_screen_generation().unwrap())
        );
        assert!(!p.background_current());
        assert!(p.dom.background_source(x).image(0).is_some());
        p.rebuild_screen_list();
        assert_eq!(p.dom.published_screen_generation(), Some(generation));
        assert!(p.background_current());
        assert_eq!(
            p.background_frame.as_ref().unwrap().selected_generation,
            None
        );
        p.select_backgrounds();
        assert!(p
            .display_list
            .iter()
            .any(|item| matches!(item, DisplayItem::Image { .. })));
    }
    panic!("no complete list");
}

fn select_first_image(p: &mut crate::PipelineResult) {
    use elidex_stack::test_seam::with_rendering_space;
    let _ = p.dom.reconcile_backgrounds(p.document, []);
    p.backgrounds = Some(Box::default());
    for skip in 0..64 {
        with_rendering_space(skip, 0, || p.rebuild_screen_list());
        assert!(!p.background_current());
        p.select_backgrounds();
        if p.backgrounds.as_ref().unwrap().busy() {
            return;
        }
    }
    panic!("first image was not selected");
}

fn assert_both_images(p: &crate::PipelineResult) {
    assert!(p.background_current());
    assert_eq!(
        p.background_frame.as_ref().unwrap().selected_generation,
        Some(p.dom.published_screen_generation().unwrap())
    );
    for id in ["x", "y"] {
        let node = p.dom.find_by_id(p.document, id).unwrap();
        assert!(p.dom.background_source(node).image(0).is_some(), "{id}");
    }
}

fn two_images() -> String {
    let other = RED.replace("image/png", "image/png;charset=utf-8");
    format!("<div id=x style='height:20px;background:url({RED})'></div><div id=y style='height:20px;background:url({other})'></div>")
}

#[test]
fn page_pixel_turn_selects_the_second_image() {
    let _off = check_off();
    let (mut state, _browser) = build_test_content_state(&two_images(), "");
    select_first_image(&mut state.pipeline);
    let before = SCREEN_PASSES.get();
    finish(&mut state);
    assert_eq!(before, SCREEN_PASSES.get());
    assert_both_images(&state.pipeline);
}

#[test]
fn child_pixel_turn_selects_the_second_image() {
    use crate::content::{
        iframe::IframeHandle,
        test_support::{entity, in_process_entry},
    };
    static PAGE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let _off = check_off();
    let page =
        PAGE.get_or_init(|| format!(r#"<iframe id="frame" srcdoc="{}"></iframe>"#, two_images()));
    let (mut state, _browser) = live_frames(page);
    let frame = entity(&state, "frame");
    let IframeHandle::InProcess(ip) = &mut state.iframes.get_mut(frame).unwrap().handle else {
        panic!("expected same-thread frame");
    };
    select_first_image(&mut ip.pipeline);
    let before = SCREEN_PASSES.get();
    let start = Instant::now();
    while in_process_entry(&state)
        .pipeline
        .backgrounds
        .as_ref()
        .unwrap()
        .busy()
    {
        assert!(start.elapsed() < Duration::from_secs(10));
        assert!(pump_turn_within(&mut state, Duration::from_millis(100)).is_continue());
    }
    assert_eq!(before, SCREEN_PASSES.get());
    assert_both_images(&in_process_entry(&state).pipeline);
}

const BLOCK: &str = "<div id=x></div><div>next</div>";
const INLINE: &str = "<p><span id=x>text</span></p><div>next</div>";

fn requests_after_image_changes(html: &str, values: &[&str]) -> Vec<usize> {
    use elidex_render::DisplayItem;
    use elidex_stack::test_seam::with_rendering_space;
    let _off = check_off();
    let (mut state, _browser) =
        build_test_content_state(html, "div#x { height:20px; background-color:red }");
    let p = &mut state.pipeline;
    p.backgrounds = Some(Box::default());
    let mut counts = Vec::new();
    for value in values {
        assert!(p
            .eval_script(&format!(
                "document.getElementById('x').style.setProperty('background-image','{value}')"
            ))
            .outcome
            .is_ok());
        p.refresh_layout(elidex_layout::LayoutEntry::capture());
        for skip in 0..64 {
            with_rendering_space(skip, 0, || p.rebuild_screen_list());
            // Stop just after the target, even when the inline is transparent.
            if p.display_list.iter().any(|item| match item {
                DisplayItem::SolidRect { color, .. } => *color == elidex_plugin::CssColor::RED,
                DisplayItem::Text { .. } => html == INLINE,
                _ => false,
            }) {
                break;
            }
        }
        assert!(!p.background_current());
        p.select_backgrounds();
        let requests = p.backgrounds.as_mut().unwrap();
        counts.push(usize::from(requests.busy()));
        requests.step(&mut p.dom, &p.network_handle);
        assert!(!requests.busy());
    }
    counts
}

#[test]
fn restoring_a_removed_background_retries_it() {
    let image = "url(https://example.test/a)";
    assert_eq!(
        requests_after_image_changes(BLOCK, &[image, "none", image]),
        [1, 0, 1]
    );
}

#[test]
fn moving_a_background_keeps_its_attempt() {
    let image = "url(https://example.test/a)";
    assert_eq!(
        requests_after_image_changes(BLOCK, &[image, &format!("none,{image}")]),
        [1, 0]
    );
}

#[test]
fn restoring_a_removed_inline_background_retries_it() {
    let image = "url(https://example.test/a)";
    assert_eq!(
        requests_after_image_changes(INLINE, &[image, "none", image]),
        [1, 0, 1]
    );
}

#[test]
fn moving_an_inline_background_keeps_its_attempt() {
    let image = "url(https://example.test/a)";
    assert_eq!(
        requests_after_image_changes(INLINE, &[image, &format!("none,{image}")]),
        [1, 0]
    );
}

#[test]
fn repeated_background_checks_keep_a_settled_selection() {
    use elidex_ecs::Attributes;
    use elidex_plugin::{ComputedStyle, Display};
    use std::sync::Arc;
    let _off = check_off();
    let (mut state, _browser) = build_test_content_state("<div id=x></div>", "#x{height:20px}");
    let p = &mut state.pipeline;
    let mut parent = p.dom.find_by_id(p.document, "x").unwrap();
    for _ in 0..elidex_layout::MAX_LAYOUT_DEPTH {
        let node = p
            .dom
            .create_element_ownerless_fixture("span", Attributes::default());
        assert!(p.dom.append_child(parent, node));
        p.dom
            .world_mut()
            .insert_one(
                node,
                ComputedStyle {
                    display: Display::Contents,
                    ..Default::default()
                },
            )
            .unwrap();
        parent = node;
    }
    let text = p.dom.create_text_ownerless_fixture("end");
    assert!(p.dom.append_child(parent, text));
    p.backgrounds = Some(Box::default());
    p.rebuild_screen_list();
    assert!(!p.background_settled());
    p.select_backgrounds();
    assert!(!p.background_current());
    let list = Arc::clone(&p.display_list);
    for _ in 0..2 {
        assert!(!state.refresh_backgrounds());
        state.pipeline.settle_backgrounds();
        assert!(Arc::ptr_eq(&list, &state.pipeline.display_list));
    }
    assert!(state.pipeline.dom.remove_child(parent, text));
    assert!(!state.pipeline.background_settled());
}
