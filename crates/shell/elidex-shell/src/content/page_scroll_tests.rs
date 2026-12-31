//! The scroll offset of a page: each way to scroll ends in one committed offset.

use elidex_ecs::ScrollState;
use elidex_plugin::{JsValue, Point, Vector};
use elidex_render::DisplayItem;
use elidex_script_session::{DomApiHandler, SessionCore};

use super::iframe::{dispatch_click_in_pipeline, IframeHandle};
use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{
    base, build_test_content_state_with_url, by_id, entity, eval, forget_sends, iframe_entity,
    send, serve_page, take_sends, Browser,
};
use super::{event_handlers, scroll, ContentState};
use crate::ipc::{BrowserToContent, ModifierState, MouseClickEvent};
use crate::PipelineResult;

/// The viewport is 768px high, so this page scrolls by 100px at most.
pub(crate) const PAGE: &str = "<body style='margin:0'>\
    <div id=x style='height:868px'></div><div id=end></div></body>";

/// [`PAGE`] with a script that scrolls to 30px during the load.
pub(crate) const SCROLLS_TO_30: &str = "<body style='margin:0'>\
    <div id=x style='height:868px'></div><script>scrollTo(0, 30)</script></body>";

/// 50px of `a` over `b`. A click leaves the id of its target in `hit`.
const TWO_BOXES: &str = "<body style='margin:0'><div id=a style='height:50px'></div>\
    <div id=b style='height:2000px'></div>\
    <script>globalThis.hit = '';\
    document.addEventListener('click', e => { hit = e.target.id })</script></body>";

/// The vertical offset of the page, which the Document, script and the list agree on.
#[track_caller]
pub(crate) fn offset(p: &mut PipelineResult) -> f32 {
    let state = p.dom.world().get::<&ScrollState>(p.document);
    let committed = state.expect("a committed offset").scroll_offset;
    let listed = p.display_list.iter().find_map(|item| match item {
        DisplayItem::PushScrollOffset {
            owner: None,
            scroll_offset,
        } => Some(*scroll_offset),
        _ => None,
    });
    assert_eq!(listed.unwrap_or(Vector::<f32>::ZERO), committed, "the list");
    let told = p.runtime.eval_f64("scrollY");
    assert_eq!(told, f64::from(committed.y), "scrollY");
    committed.y
}

fn page() -> (ContentState, Browser) {
    let (mut state, browser) = build_test_content_state_with_url(PAGE, base());
    state.nav_controller.push(base());
    (state, browser)
}

fn height(px: u32) -> String {
    format!("document.getElementById('x').style.height = '{px}px';")
}

fn click_at(x: f32, y: f32) -> MouseClickEvent {
    MouseClickEvent {
        point: Point::new(x, y),
        client_point: Point::new(f64::from(x), f64::from(y)),
        button: 0,
        mods: ModifierState::default(),
        placement_seq: 0,
    }
}

#[test]
fn the_offset_is_clamped_to_the_layout_that_follows_the_script() {
    let (mut state, _browser) = page();
    assert_eq!(offset(&mut state.pipeline), 0.);
    for (script, expected) in [
        ("scrollTo(0, 99999)".to_string(), 100.),
        ("scrollTo(0, 99999)".to_string(), 100.),
        (height(818), 50.),
        (height(868) + "scrollTo(0, 100)", 100.),
        (height(1068) + "scrollTo(0, 250)", 250.),
        ("scrollBy(0, -999)".to_string(), 0.),
    ] {
        eval(&mut state.pipeline, &script);
        state.page_changed();
        assert_eq!(offset(&mut state.pipeline), expected, "{script}");
    }
    eval(
        &mut state.pipeline,
        "document.documentElement.scrollTop = 99999",
    );
    state.page_changed();
    assert_eq!(offset(&mut state.pipeline), 300.);
    eval(&mut state.pipeline, "if (document.documentElement.scrollTop !== 300) throw 'root clamp'; document.documentElement.scrollTop = 0");
    state.page_changed();
    assert_eq!(offset(&mut state.pipeline), 0.);
    for (delta, expected) in [(30., 30.), (999., 300.), (999., 300.), (-50., 250.)] {
        scroll::handle_wheel(&mut state, Vector::new(0., delta), Point::new(5., 5.));
        assert_eq!(offset(&mut state.pipeline), expected, "wheel {delta}");
    }
}

/// A wheel that moves nothing leaves the offset that a script asked for as script sees it.
#[test]
fn a_wheel_at_the_end_keeps_what_a_script_asked_for() {
    let (mut state, _browser) = page();
    eval(&mut state.pipeline, "scrollTo(0, 100)");
    state.page_changed();
    eval(&mut state.pipeline, "scrollTo(0, 30)");
    scroll::handle_wheel(&mut state, Vector::new(0., 10.), Point::new(5., 5.));
    assert_eq!(state.pipeline.runtime.eval_f64("scrollY"), 30.);
    state.page_changed();
    assert_eq!(offset(&mut state.pipeline), 30.);
}

/// Script can scroll a page whose viewport hides its overflow, the wheel cannot (CSS Overflow
/// 3 §3.1).
#[test]
fn a_wheel_does_not_scroll_a_viewport_that_hides_its_overflow() {
    let html = format!("<html style='overflow:hidden'>{PAGE}</html>");
    let (mut state, _browser) = build_test_content_state_with_url(&html, base());
    eval(&mut state.pipeline, "scrollTo(0, 40)");
    state.page_changed();
    assert_eq!(offset(&mut state.pipeline), 40.);
    forget_sends(&mut state);
    scroll::handle_wheel(&mut state, Vector::new(0., 30.), Point::new(5., 5.));
    assert_eq!(offset(&mut state.pipeline), 40.);
    assert_eq!(take_sends(&mut state), 0);
}

#[test]
fn the_first_list_has_the_committed_offset() {
    for (html, expected) in [(PAGE, 0.), (SCROLLS_TO_30, 30.)] {
        let mut p = crate::build_pipeline_interactive(html, "");
        assert_eq!(offset(&mut p), expected);
        let world = p.dom.world();
        let sizes = world.get::<&ScrollState>(p.document).unwrap();
        assert_eq!(
            (sizes.scroll_size().height, sizes.client_size.height),
            (868., 768.)
        );
    }
}

/// That the `popstate` listener wins is a defect (`#11-popstate-scroll-overrides-restored-offset`).
#[test]
fn a_fragment_and_history_are_clamped_and_a_listener_wins() {
    for (script, expected) in [
        (String::new(), 50.),
        (height(788), 20.),
        (
            "addEventListener('popstate', () => scrollTo(0, 30), { once: true })".to_string(),
            30.,
        ),
    ] {
        let (mut state, _browser) = page();
        eval(&mut state.pipeline, "scrollTo(0, 50)");
        state.page_changed();
        let end = base().join("#end").unwrap();
        assert!(handle_navigate(
            &mut state,
            &end,
            HistoryCursorOp::Push,
            None
        ));
        assert_eq!(offset(&mut state.pipeline), 100., "the fragment");
        eval(&mut state.pipeline, &script);
        send(&mut state, BrowserToContent::GoBack);
        assert_eq!(state.nav_controller.current_index(), 0);
        assert_eq!(offset(&mut state.pipeline), expected, "{script}");
    }
}

#[test]
fn a_reload_restores_the_offset_unless_the_new_page_scrolls() {
    for (html, expected) in [(PAGE, 50.), (SCROLLS_TO_30, 30.)] {
        let (mut state, _browser) = page();
        eval(&mut state.pipeline, "scrollTo(0, 50)");
        state.page_changed();
        serve_page(&mut state, &base(), html);
        send(&mut state, BrowserToContent::Reload);
        assert!(!state.pipeline.is_error_document());
        assert_eq!(offset(&mut state.pipeline), expected, "{html}");
    }
}

/// The layout for the background images commits an offset too. A scroll by script that it
/// takes is still a reason for an update.
#[test]
fn a_layout_for_backgrounds_commits_the_offset() {
    for (script, expected) in [
        (height(818), 50.),
        (
            height(1068) + "document.getElementById('x').innerText; scrollTo(0, 250)",
            250.,
        ),
    ] {
        let (mut state, _browser) = page();
        state.pipeline.backgrounds = Some(Box::default());
        eval(&mut state.pipeline, "scrollTo(0, 100)");
        state.page_changed();
        assert_eq!(offset(&mut state.pipeline), 100.);
        eval(&mut state.pipeline, &script);
        assert!(state.refresh_backgrounds());
        assert_eq!(offset(&mut state.pipeline), expected, "{script}");
        assert!(state.pipeline.update_due, "{script}");
    }
}

/// Scroll the frame by script, update it, and check what `click` hits.
fn check_frame(p: &mut PipelineResult, to: f32, expected: f32) {
    eval(p, &format!("scrollTo(0, {to})"));
    p.update_frame();
    assert_eq!(offset(p), expected);
    assert_eq!(top_of(p, "a"), -expected, "the rect of the first box");
}

/// The top of the rect of `id` in the viewport. Script has no `getBoundingClientRect` yet, so
/// this calls its handler.
fn top_of(p: &mut PipelineResult, id: &str) -> f32 {
    let element = by_id(p, id);
    let rect = elidex_dom_api::GetBoundingClientRect
        .invoke(element, &[], &mut SessionCore::new(), &mut p.dom)
        .unwrap();
    let JsValue::String(rect) = rect else {
        panic!("a rect")
    };
    rect.to_scalar().split(',').nth(1).unwrap().parse().unwrap()
}

#[test]
fn a_click_in_a_scrolled_frame_of_this_thread_hits_what_is_painted() {
    let html = format!("<body style='margin:0'><iframe id=f srcdoc=\"{TWO_BOXES}\"></iframe>");
    let (mut state, _browser) = build_test_content_state_with_url(&html, base());
    let element = iframe_entity(&state);
    assert_eq!(element, entity(&state, "f"));
    for (to, hit) in [(0., "a"), (50., "b")] {
        frame(&mut state, |p| check_frame(p, to, to));
        // 20px below the top edge of the frame's box, and more for its border.
        event_handlers::handle_click(&mut state, &click_at(20., 20.));
        frame(&mut state, |p| {
            eval(p, &format!("if (hit !== '{hit}') throw Error(hit)"));
        });
    }
    frame(&mut state, |p| {
        // The content ends at 2050, and a frame without a stated size is 150 high.
        check_frame(p, 99999., 2050. - 150.);
    });
}

fn frame(state: &mut ContentState, act: impl FnOnce(&mut PipelineResult)) {
    let element = iframe_entity(state);
    match &mut state.iframes.get_mut(element).unwrap().handle {
        IframeHandle::InProcess(frame) => act(&mut frame.pipeline),
        IframeHandle::OutOfProcess(_) => panic!("expected a frame of this thread"),
    }
}

/// What the thread of a frame does with the message for a click.
#[test]
fn a_click_in_a_scrolled_frame_of_another_thread_hits_what_is_painted() {
    let mut p = crate::build_pipeline_interactive(TWO_BOXES, "");
    for (to, hit) in [(0., "a"), (50., "b")] {
        check_frame(&mut p, to, to);
        dispatch_click_in_pipeline(&mut p, &click_at(20., 20.));
        eval(&mut p, &format!("if (hit !== '{hit}') throw Error(hit)"));
    }
    check_frame(&mut p, 99999., 2050. - 768.);
}

fn assert_repaint_matches(page: &PipelineResult) {
    assert_eq!(
        format!("{:?}", page.display_list),
        format!("{:?}", page.paint_screen_list())
    );
}

#[test]
fn wheel_moves_content_then_chains_at_the_edge() {
    let (mut state, _browser) = build_test_content_state_with_url(
        "<body style='margin:0'><div id=port style='overflow:auto;height:100px'>\
        <div style='height:50px'></div><div id=target style='height:250px;background:red'></div>\
        </div><div style='height:1300px'></div>",
        base(),
    );
    let port = entity(&state, "port");
    let target = entity(&state, "target");
    let point = Point::new(5., 5.);
    eval(
        &mut state.pipeline,
        "document.getElementById('port').scrollTop = 60",
    );
    state.page_changed();
    assert_eq!(state.pipeline.hit_test(point).unwrap().box_entity, target);
    assert_eq!(top_of(&mut state.pipeline, "target"), -10.);
    assert_repaint_matches(&state.pipeline);
    for (delta, inner, outer) in [(-10., 50., 0.), (300., 200., 0.), (50., 200., 50.)] {
        scroll::handle_wheel(&mut state, Vector::new(0., delta), point);
        let page = &mut state.pipeline;
        assert_eq!(elidex_ecs::scroll_offset(&page.dom, port).y, inner);
        eval(
            page,
            &format!(
                "if (document.getElementById('port').scrollTop !== {inner}) throw 'wheel offset';"
            ),
        );
        assert_eq!(offset(page), outer);
        let hit = page.hit_test(point).unwrap();
        assert_eq!(hit.box_entity, target);
        assert_eq!(top_of(page, "target"), 50. - inner - outer);
        assert_eq!(hit.point.y, 5. + inner + outer);
        assert_repaint_matches(page);
    }
}

#[test]
fn nested_scrollers_take_independent_axes_over_text() {
    let (mut state, _browser) = build_test_content_state_with_url(
        "<body style='margin:0;overflow:hidden'><div id=outer style='height:100px;overflow:auto'>\
         <div id=inner style='width:100px;height:220px;overflow:scroll clip'>text\
         <div style='width:200px;height:350px'></div></div></div>",
        base(),
    );
    let inner = entity(&state, "inner");
    let outer = entity(&state, "outer");
    scroll::handle_wheel(&mut state, Vector::new(12., 25.), Point::new(5., 5.));
    let page = &mut state.pipeline;
    assert_eq!(
        elidex_ecs::scroll_offset(&page.dom, inner),
        Vector::new(12., 0.)
    );
    assert_eq!(
        elidex_ecs::scroll_offset(&page.dom, outer),
        Vector::new(0., 25.)
    );
    assert_eq!(offset(page), 0.);
    assert_repaint_matches(page);
}

#[test]
fn hidden_scrollers_pass_the_wheel_to_the_outer_box() {
    for css in ["overflow:hidden", "visibility:hidden;overflow:auto"] {
        let html = format!("<body style='margin:0'><div id=outer style='height:100px;overflow:auto'>\
             <div id=inner style='height:200px;{css}'><div style='height:400px;visibility:visible'></div></div></div>");
        let (mut state, _browser) = build_test_content_state_with_url(&html, base());
        scroll::handle_wheel(&mut state, Vector::new(0., 20.), Point::new(5., 5.));
        for (id, y) in [("inner", 0.), ("outer", 20.)] {
            assert_eq!(
                elidex_ecs::scroll_offset(&state.pipeline.dom, entity(&state, id)).y,
                y,
                "{css} {id}"
            );
        }
        assert_repaint_matches(&state.pipeline);
    }
}

#[test]
fn a_wheel_rebuilds_an_older_list_after_an_independent_scroll() {
    let (mut state, _browser) = build_test_content_state_with_url(
        "<body style='margin:0'><div id=a style='height:100px;overflow:auto'><div style='height:300px'></div></div>\
         <div id=b style='height:100px;overflow:auto'><div style='height:300px'></div></div>", base());
    let a = entity(&state, "a");
    let b = entity(&state, "b");
    assert!(elidex_ecs::scroll_to(
        &mut state.pipeline.dom,
        a,
        Vector::new(0., 31.)
    ));
    assert!(state.pipeline.needs_update());
    scroll::handle_wheel(&mut state, Vector::new(0., 25.), Point::new(5., 105.));
    let page = &state.pipeline;
    assert_eq!(elidex_ecs::scroll_offset(&page.dom, b).y, 25.);
    assert_eq!(page.listed_scroll, page.scroll_revision());
    assert_repaint_matches(page);
}

#[test]
fn a_positioned_box_escapes_only_the_scrollports_outside_its_chain() {
    for (position, port_style, moves) in [
        ("absolute", "", false),
        ("fixed", "", false),
        ("absolute", "position:relative", true),
    ] {
        let html = format!("<body style='margin:0'><div id=port style='overflow:auto;height:100px;{port_style}'>\
          <div style='opacity:0.5'><div style='height:120px;background:blue'></div>\
          <div id=box style='position:{position};top:60px;left:0;width:30px;height:20px;background:red'></div>\
          <div style='height:180px;background:green'></div></div></div>");
        let (mut state, _browser) = build_test_content_state_with_url(&html, base());
        let port = entity(&state, "port");
        let target = entity(&state, "box");
        scroll::handle_wheel(&mut state, Vector::new(0., 50.), Point::new(5., 5.));
        let page = &mut state.pipeline;
        let y = if moves { 10. } else { 60. };
        assert_eq!(top_of(page, "box"), y);
        let hit = page.hit_test(Point::new(5., y + 5.)).unwrap();
        assert_eq!(hit.box_entity, target, "{position} {port_style}");
        assert_eq!(hit.point.y, 65.);
        let offsets: Vec<_> = page
            .display_list
            .iter()
            .filter_map(|item| match item {
                DisplayItem::PushScrollOffset {
                    owner: Some(node),
                    scroll_offset,
                } if *node == port => Some(scroll_offset.y),
                _ => None,
            })
            .collect();
        assert!(offsets.len() >= if moves { 1 } else { 3 }, "{offsets:?}");
        assert!(offsets.iter().all(|&y| y == 50.));
        assert_repaint_matches(page);
    }
}

#[test]
fn the_scroll_translation_is_inside_the_transform() {
    let (mut state, _browser) = build_test_content_state_with_url(
        "<body style='margin:0'><div style='transform:scale(2);transform-origin:0 0'>\
         <div style='overflow:auto;height:100px'><div style='height:50px'></div>\
         <div id=target style='height:220px;background:red'></div></div></div>",
        base(),
    );
    let point = Point::new(10., 10.);
    let target = entity(&state, "target");
    scroll::handle_wheel(&mut state, Vector::new(0., 50.), point);
    let hit = state.pipeline.hit_test(point).unwrap();
    assert_eq!(hit.box_entity, target);
    assert_eq!(hit.point, Point::new(5., 55.));
    assert_repaint_matches(&state.pipeline);
}

#[test]
fn a_signed_range_keeps_its_zero_edge_and_chains_the_first_wheel() {
    let (mut state, _browser) = build_test_content_state_with_url(
        "<body style='margin:0'><div id=port style='overflow:auto;height:100px;padding-bottom:0.2px'>\
        <div id=target style='height:300px;background:red'></div></div><div style='height:1300px'></div>",
        base(),
    );
    let port = entity(&state, "port");
    let target = entity(&state, "target");
    let page = &mut state.pipeline;
    let client = page
        .dom
        .world()
        .get::<&ScrollState>(port)
        .unwrap()
        .client_size;
    let range = elidex_ecs::ScrollRange::new(Vector::new(0., -200.), Vector::new(0., 0.));
    assert!(!elidex_ecs::commit_scroll(
        &mut page.dom,
        port,
        range,
        client,
        None
    ));
    let before = page.scroll_revision();
    let point = Point::new(5., 50.);
    scroll::handle_wheel(&mut state, Vector::new(0., 10.), point);
    let page = &mut state.pipeline;
    assert_eq!(elidex_ecs::scroll_offset(&page.dom, port).y, 0.);
    assert_eq!(offset(page), 10.);
    assert_eq!(page.scroll_revision(), before + 1);
    scroll::handle_wheel(&mut state, Vector::new(0., -20.), point);
    let page = &mut state.pipeline;
    assert_eq!(elidex_ecs::scroll_offset(&page.dom, port).y, -20.);
    assert_eq!(top_of(page, "target"), 10.);
    let hit = page.hit_test(point).unwrap();
    assert_eq!(hit.box_entity, target);
    assert_eq!(hit.point.y, 40.);
    assert_repaint_matches(page);
}
