//! A press in a text control puts the text entry cursor there.

use elidex_ecs::Entity;
use elidex_form::FormControlState;
use elidex_plugin::{LayoutBox, Point, Rect, Vector};

use super::iframe::{self, IframeHandle};
use super::test_support::{build_test_content_state, by_id, eval, user_key, Browser};
use super::{event_handlers, scroll, ContentState};
use crate::ipc::{ModifierState, MouseClickEvent};
use crate::PipelineResult;

const CSS: &str = "body { margin: 0 } \
    input, textarea { font: 20px Arial, Liberation Sans, DejaVu Sans, Noto Sans; \
                      width: 300px; padding: 0; border: 0 } \
    textarea { height: 100px }";

/// A document whose only control has the id `f`.
fn setup(body: &str) -> (ContentState, Browser) {
    build_test_content_state(&format!("<!doctype html><body>{body}"), CSS)
}

const INPUT: &str = "<input id=f value='type here'>";

fn content_box(pipeline: &PipelineResult, entity: Entity) -> Rect {
    let world = pipeline.dom.world();
    let layout = world.get::<&LayoutBox>(entity).unwrap();
    layout.content
}

fn field(pipeline: &PipelineResult) -> Rect {
    content_box(pipeline, by_id(pipeline, "f"))
}

/// Inside the first line, to the right of all text.
fn after(field: Rect) -> Point {
    Point::new(field.right() - 2., field.origin.y + 5.)
}

fn before(field: Rect) -> Point {
    Point::new(field.origin.x + 0.1, field.origin.y + 5.)
}

fn event(point: Point, button: u8, shift: bool) -> MouseClickEvent {
    MouseClickEvent {
        point,
        client_point: point.to_f64(),
        button,
        mods: ModifierState {
            shift,
            ..ModifierState::default()
        },
        placement_seq: 0,
    }
}

fn press(state: &mut ContentState, point: Point) {
    event_handlers::handle_click(state, &event(point, 0, false));
}

fn shift_press(state: &mut ContentState, point: Point) {
    event_handlers::handle_click(state, &event(point, 0, true));
}

fn read<R>(pipeline: &PipelineResult, read: impl FnOnce(&FormControlState) -> R) -> R {
    let world = pipeline.dom.world();
    let control = world.get::<&FormControlState>(by_id(pipeline, "f"));
    read(&control.unwrap())
}

fn cursor(pipeline: &PipelineResult) -> usize {
    read(pipeline, |control| {
        assert_eq!(control.selection_start(), control.selection_end());
        assert_eq!(control.selection_start(), control.cursor_pos());
        control.cursor_pos()
    })
}

fn value(state: &ContentState) -> String {
    read(&state.pipeline, |control| control.value().into_owned())
}

#[test]
fn typing_after_a_press_behind_the_text_appends() {
    let (mut state, _browser) = setup(INPUT);
    let point = after(field(&state.pipeline));
    press(&mut state, point);
    user_key(&mut state, "a");
    user_key(&mut state, "w");
    assert_eq!(value(&state), "type hereaw");
    user_key(&mut state, "Backspace");
    user_key(&mut state, "Backspace");
    assert_eq!(value(&state), "type here");
    user_key(&mut state, "Backspace");
    assert_eq!(value(&state), "type her");
}

#[test]
fn presses_from_left_to_right_reach_every_position() {
    let (mut state, _browser) = setup(INPUT);
    let field = field(&state.pipeline);
    let mut seen = Vec::new();
    let mut x = field.origin.x + 0.1;
    while x < field.right() {
        press(&mut state, Point::new(x, field.origin.y + 5.));
        seen.push(cursor(&state.pipeline));
        x += 1.;
    }
    assert!(seen.is_sorted(), "{seen:?}");
    seen.dedup();
    assert_eq!(seen, (0..=9).collect::<Vec<_>>());
}

#[test]
fn a_press_with_shift_selects_up_to_the_point() {
    let (mut state, _browser) = setup(INPUT);
    let (left, right) = (
        before(field(&state.pipeline)),
        after(field(&state.pipeline)),
    );
    let selection = |state: &ContentState| {
        read(&state.pipeline, |control| {
            let range = (control.selection_start(), control.selection_end());
            (range, control.cursor_pos())
        })
    };
    press(&mut state, right);
    shift_press(&mut state, left);
    assert_eq!(selection(&state), ((0, 9), 0));
    eval(
        &mut state.pipeline,
        "const direction = document.getElementById('f').selectionDirection; \
         if (direction !== 'backward') throw Error(direction);",
    );
    press(&mut state, left);
    assert_eq!(cursor(&state.pipeline), 0);
    shift_press(&mut state, right);
    assert_eq!(selection(&state), ((0, 9), 9));
    user_key(&mut state, "x");
    assert_eq!(value(&state), "x");
}

#[test]
fn only_an_uncanceled_primary_press_moves_the_cursor() {
    let (mut state, _browser) = setup(INPUT);
    let point = after(field(&state.pipeline));
    event_handlers::handle_click(&mut state, &event(point, 2, false));
    assert_eq!(cursor(&state.pipeline), 0);
    eval(
        &mut state.pipeline,
        "document.getElementById('f').addEventListener('mousedown', e => e.preventDefault());",
    );
    press(&mut state, point);
    assert_eq!(cursor(&state.pipeline), 0);
}

#[test]
fn a_disabled_control_keeps_its_cursor_and_a_readonly_one_does_not() {
    for (attribute, expected) in [("disabled", 0), ("readonly", 9)] {
        let (mut state, _browser) = setup(&format!("<input id=f value='type here' {attribute}>"));
        let point = after(field(&state.pipeline));
        press(&mut state, point);
        assert_eq!(cursor(&state.pipeline), expected, "{attribute}");
    }
}

#[test]
fn a_press_acts_on_what_the_mousedown_listener_left() {
    for (script, expected) in [
        ("f.value = 'abc'", 3),
        ("f.disabled = true", 0),
        ("f.remove()", 0),
    ] {
        let (mut state, _browser) = setup(INPUT);
        let control = by_id(&state.pipeline, "f");
        eval(
            &mut state.pipeline,
            &format!(
                "document.getElementById('f').addEventListener('mousedown', function () {{ \
                 const f = this; {script}; f.setSelectionRange(0, 0) }});"
            ),
        );
        let point = after(field(&state.pipeline));
        press(&mut state, point);
        let world = state.pipeline.dom.world();
        let control = world.get::<&FormControlState>(control).unwrap();
        assert_eq!(control.selection_start(), expected, "{script}");
    }
}

#[test]
fn a_press_in_a_textarea_picks_the_line() {
    let (mut state, _browser) = setup("<textarea id=f>ab\ncd</textarea>");
    let first = after(field(&state.pipeline));
    press(&mut state, first);
    assert_eq!(cursor(&state.pipeline), 2);
    // Lines are 1.2 times the font size apart.
    press(&mut state, first + Vector::new(0., 24.));
    assert_eq!(cursor(&state.pipeline), 5);
}

#[test]
fn a_press_follows_the_transform_of_the_control() {
    let (mut state, _browser) = setup(
        "<input id=f value='type here' style='display: block; \
         transform-origin: 0 0; transform: translate(150px, 50px) scale(2)'>",
    );
    let field = field(&state.pipeline);
    let shown = |x: f32| Point::new(field.origin.x + 150. + 2. * x, field.origin.y + 50. + 10.);
    press(&mut state, shown(field.size.width - 2.));
    assert_eq!(cursor(&state.pipeline), 9);
    press(&mut state, shown(0.1));
    assert_eq!(cursor(&state.pipeline), 0);
}

#[test]
fn a_press_follows_the_scroll_of_the_page() {
    let (mut state, _browser) = setup(
        "<div style='height: 1000px'></div><textarea id=f style='display: block'>ab\ncd</textarea>\
         <div style='height: 3000px'></div>",
    );
    scroll::handle_wheel(&mut state, Vector::new(0., 900.), Point::new(5., 5.));
    let scrolled = state.viewport_scroll.scroll_offset;
    assert!(scrolled.y > 0.);
    let second = after(field(&state.pipeline)) + Vector::new(0., 24.) - scrolled;
    press(&mut state, second);
    assert_eq!(cursor(&state.pipeline), 5);
}

#[test]
fn a_press_in_a_frame_of_this_thread_moves_the_cursor() {
    let (mut state, _browser) = build_test_content_state(
        "<!doctype html><body><iframe id=frame style='width: 400px; height: 200px; border: 0' \
         srcdoc=\"<!doctype html><body style='margin: 0'>\
         <input id=f style='width: 300px' value='type here'>\"></iframe>",
        CSS,
    );
    let frame = by_id(&state.pipeline, "frame");
    let origin = content_box(&state.pipeline, frame).origin;
    let child = |state: &mut ContentState, read: fn(&PipelineResult) -> Rect| {
        let entry = state.iframes.get_mut(frame).unwrap();
        let IframeHandle::InProcess(child) = &mut entry.handle else {
            panic!("the frame is in this thread")
        };
        (read(&child.pipeline), cursor(&child.pipeline))
    };
    let (field, at) = child(&mut state, field);
    assert_eq!(at, 0);
    let in_page = |point: Point| Point::new(origin.x + point.x, origin.y + point.y);
    press(&mut state, in_page(after(field)));
    assert_eq!(child(&mut state, self::field).1, 9);
    press(&mut state, in_page(before(field)));
    assert_eq!(child(&mut state, self::field).1, 0);
}

/// A scrolled page with a frame whose document is a textarea at the origin.
/// Returns the origin of the frame's viewport in the viewport of the page.
fn setup_frame_in_scrolled_page() -> (ContentState, Browser, Entity, Point) {
    let (mut state, browser) = build_test_content_state(
        "<!doctype html><body><div style='height: 1000px'></div>\
         <iframe id=frame style='display: block; width: 400px; height: 200px; border: 0' \
         srcdoc=\"<!doctype html><body style='margin: 0'>\
         <textarea id=f style='display: block; width: 300px; height: 100px; padding: 0; \
         border: 0; font: 20px Arial, Liberation Sans, DejaVu Sans, Noto Sans'>ab\ncd</textarea>\">\
         </iframe><div style='height: 3000px'></div>",
        CSS,
    );
    scroll::handle_wheel(&mut state, Vector::new(0., 900.), Point::new(5., 5.));
    let scrolled = state.viewport_scroll.scroll_offset;
    assert!(scrolled.y > 0.);
    let frame = by_id(&state.pipeline, "frame");
    let origin = content_box(&state.pipeline, frame).origin - scrolled;
    (state, browser, frame, origin)
}

fn frame_pipeline(state: &mut ContentState, frame: Entity) -> &mut PipelineResult {
    let IframeHandle::InProcess(child) = &mut state.iframes.get_mut(frame).unwrap().handle else {
        panic!("the frame is in this thread")
    };
    &mut child.pipeline
}

#[test]
fn a_press_in_a_frame_follows_the_scroll_of_the_page_around_it() {
    let (mut state, _browser, frame, origin) = setup_frame_in_scrolled_page();
    for (x, y, expected) in [(290., 5., 2), (290., 29., 5), (0., 29., 3)] {
        press(&mut state, origin + Vector::new(x, y));
        assert_eq!(cursor(frame_pipeline(&mut state, frame)), expected);
    }
}

/// CSSOM View §10: `clientX` and `clientY` are relative to the origin of the viewport,
/// here that of the frame.
#[test]
fn a_press_in_a_frame_has_client_coordinates_in_the_viewport_of_the_frame() {
    let (mut state, _browser, frame, origin) = setup_frame_in_scrolled_page();
    eval(
        frame_pipeline(&mut state, frame),
        "document.getElementById('f').addEventListener('mousedown', function (e) { \
         this.setAttribute('title', e.clientX + ' ' + e.clientY) });",
    );
    press(&mut state, origin + Vector::new(30., 29.));
    eval(
        frame_pipeline(&mut state, frame),
        "const seen = document.getElementById('f').getAttribute('title'); \
         if (seen !== '30 29') throw Error(seen);",
    );
}

#[test]
fn a_press_in_a_frame_of_another_thread_moves_the_cursor() {
    // The pipeline stands for the one that the thread of the frame owns.
    let (mut thread, _browser) = setup(INPUT);
    let (left, right) = (
        before(field(&thread.pipeline)),
        after(field(&thread.pipeline)),
    );
    iframe::dispatch_click_in_pipeline(&mut thread.pipeline, &event(right, 0, false));
    assert_eq!(cursor(&thread.pipeline), 9);
    iframe::dispatch_click_in_pipeline(&mut thread.pipeline, &event(left, 0, true));
    read(&thread.pipeline, |control| {
        assert_eq!((control.selection_start(), control.selection_end()), (0, 9));
        assert_eq!(control.cursor_pos(), 0);
    });
}

#[test]
fn the_scroll_of_a_control_keeps_its_cursor_inside() {
    let (mut state, _browser) = setup(&format!("<input id=f value='{}'>", "i".repeat(200)));
    let field = field(&state.pipeline);
    press(&mut state, before(field));
    let offset = |state: &ContentState| read(&state.pipeline, |control| control.scroll_offset_x);
    assert_eq!(offset(&state), 0.);
    user_key(&mut state, "End");
    let end = offset(&state);
    assert!(end > 0.);
    // The end of the text is at the right edge, so a press there is a press behind it.
    press(&mut state, after(field));
    assert_eq!(cursor(&state.pipeline), 200);
    assert_eq!(offset(&state), end);
    // Shorter text leaves no empty room behind it.
    user_key(&mut state, "Backspace");
    assert!(offset(&state) < end);
    user_key(&mut state, "Home");
    assert_eq!(offset(&state), 0.);
}
