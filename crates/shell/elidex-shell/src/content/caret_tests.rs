//! A press in a text control puts the text entry cursor there.

use elidex_ecs::Entity;
use elidex_form::FormControlState;
use elidex_plugin::{LayoutBox, Point, Rect, Vector};

use super::iframe::{self, BrowserToIframe, IframeHandle};
use super::test_support::{build_test_content_state, by_id, eval, user_key, Browser};
use super::user_activation_tests::move_to_thread;
use super::{event_handlers, scroll, ContentState};
use crate::ipc::{ModifierState, MouseClickEvent};
use crate::screen_list::ShowCursor;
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
fn a_press_leaves_the_cursor_of_a_control_whose_fieldset_its_listener_disables() {
    let (mut state, _browser) = setup(&format!("<fieldset id=set>{INPUT}</fieldset>"));
    let point = after(field(&state.pipeline));
    eval(
        &mut state.pipeline,
        "document.getElementById('f').addEventListener('mousedown', () => \
         document.getElementById('set').setAttribute('disabled', ''));",
    );
    press(&mut state, point);
    assert_eq!(cursor(&state.pipeline), 0);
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

/// `clientX` and `clientY` are doubles, and 100.1 is not an f32.
#[test]
fn a_press_in_a_frame_keeps_the_precision_of_its_client_coordinates() {
    // The f32 next to 100.1 is not the one next to 300.1, less 200.
    for left in [100_i16, -200] {
        let (mut state, _browser) = setup(&format!(
            "<iframe id=frame style='position: absolute; left: {left}px; top: 100px; \
             width: 400px; height: 200px; border: 0' srcdoc=\"<!doctype html>\
             <body style='margin: 0'><div id=f style='height: 100px'></div>\"></iframe>",
        ));
        let frame = by_id(&state.pipeline, "frame");
        let origin = content_box(&state.pipeline, frame).origin;
        assert_eq!(origin, Point::new(f32::from(left), 100.));
        eval(
            frame_pipeline(&mut state, frame),
            "document.getElementById('f').addEventListener('mousedown', function (e) { \
             this.title = e.clientX + ' ' + e.clientY });",
        );
        let client_point = Point::new(100.1_f64, 130.7);
        let click = MouseClickEvent {
            client_point,
            ..event(client_point.to_f32(), 0, false)
        };
        event_handlers::handle_click(&mut state, &click);
        eval(
            frame_pipeline(&mut state, frame),
            &format!(
                "const seen = document.getElementById('f').title, \
                 expected = (100.1 - ({left})) + ' ' + (130.7 - 100); \
                 if (seen !== expected) throw Error(seen);"
            ),
        );
    }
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

/// The parent maps the press through the transform of the frame before it sends it.
#[test]
fn a_press_in_a_transformed_frame_of_another_thread_moves_the_cursor() {
    let (mut state, _browser) = build_test_content_state(
        "<!doctype html><body><iframe id=frame style='display: block; width: 400px; \
         height: 200px; border: 0; transform-origin: 0 0; \
         transform: translate(100px, 50px) scale(2)' srcdoc=''></iframe>",
        CSS,
    );
    let child = move_to_thread(&mut state, "frame");
    let (mut thread, _browser) = setup(INPUT);
    let field = field(&thread.pipeline);
    for (point, expected) in [(after(field), 9), (before(field), 0)] {
        press(
            &mut state,
            Point::new(100. + 2. * point.x, 50. + 2. * point.y),
        );
        let clicks = std::iter::from_fn(|| child.try_recv().ok());
        let sent = clicks.filter_map(|message| match message {
            BrowserToIframe::MouseClick(click) => Some(click),
            _ => None,
        });
        let [sent] = &sent.collect::<Vec<_>>()[..] else {
            panic!("one click is sent to the frame thread")
        };
        let error = sent.point - point;
        assert!(error.x.abs() < 0.01 && error.y.abs() < 0.01, "{sent:?}");
        let error = sent.client_point - point.to_f64();
        assert!(error.x.abs() < 0.01 && error.y.abs() < 0.01, "{sent:?}");
        iframe::dispatch_click_in_pipeline(&mut thread.pipeline, sent);
        assert_eq!(cursor(&thread.pipeline), expected);
    }
}

/// Run `script`, then press behind the text of the first of two controls, `f` and `g`: in
/// the top document, in a frame of this thread, and in the document of a frame thread.
fn press_on_every_path(script: &str, check: impl Fn(&mut PipelineResult)) {
    const BODY: &str = "<input id=f value='type here'><input id=g>";
    let script = format!(
        "const f = document.getElementById('f'), g = document.getElementById('g'); {script}"
    );

    let (mut top, _browser) = setup(BODY);
    eval(&mut top.pipeline, &script);
    let point = after(field(&top.pipeline));
    press(&mut top, point);
    check(&mut top.pipeline);

    let (mut page, _browser) = setup(&format!(
        "<iframe id=frame style='width: 600px; height: 200px' srcdoc=\"{BODY}\"></iframe>"
    ));
    let frame = by_id(&page.pipeline, "frame");
    let origin = content_box(&page.pipeline, frame).origin;
    let child = frame_pipeline(&mut page, frame);
    eval(child, &script);
    let point = after(field(child));
    press(
        &mut page,
        Point::new(origin.x + point.x, origin.y + point.y),
    );
    check(frame_pipeline(&mut page, frame));

    let (mut thread, _browser) = setup(BODY);
    eval(&mut thread.pipeline, &script);
    let point = after(field(&thread.pipeline));
    iframe::dispatch_click_in_pipeline(&mut thread.pipeline, &event(point, 0, false));
    // The thread does this before it sends the list.
    thread.pipeline.update_frame();
    check(&mut thread.pipeline);
}

fn check_active(pipeline: &mut PipelineResult, id: &str) {
    eval(
        pipeline,
        &format!("{{ const at = document.activeElement.id; if (at !== '{id}') throw Error(at) }}"),
    );
}

#[test]
fn what_a_focus_listener_selects_stays_after_the_press() {
    press_on_every_path(
        "f.addEventListener('focus', () => f.select());",
        |pipeline| {
            check_active(pipeline, "f");
            let selection = read(pipeline, |f| (f.selection_start(), f.selection_end()));
            assert_eq!(selection, (0, 9));
        },
    );
}

#[test]
fn a_canceled_press_leaves_the_focus() {
    press_on_every_path(
        "g.focus(); f.addEventListener('mousedown', e => e.preventDefault());",
        |pipeline| {
            check_active(pipeline, "g");
            assert_eq!(cursor(pipeline), 0);
        },
    );
}

#[test]
fn a_press_focuses_its_target_after_the_mousedown_listeners() {
    press_on_every_path(
        "f.addEventListener('mousedown', () => g.focus());",
        |pipeline| {
            check_active(pipeline, "f");
            assert_eq!(cursor(pipeline), 9);
        },
    );
}

#[test]
fn a_press_on_a_target_that_its_listener_removes_leaves_the_focus() {
    press_on_every_path(
        "g.focus(); f.addEventListener('mousedown', () => f.remove());",
        |pipeline| check_active(pipeline, "g"),
    );
}

#[test]
fn a_canceled_press_in_the_page_leaves_the_focus_in_the_frame() {
    let (mut state, _browser) = setup(
        "<input id=f value='type here'><iframe id=frame style='width: 400px; height: 200px' \
         srcdoc=\"<input id=f value='type here'>\"></iframe>",
    );
    let frame = by_id(&state.pipeline, "frame");
    let origin = content_box(&state.pipeline, frame).origin;
    let in_frame = after(field(frame_pipeline(&mut state, frame)));
    let in_page = after(field(&state.pipeline));
    press(
        &mut state,
        Point::new(origin.x + in_frame.x, origin.y + in_frame.y),
    );
    check_active(frame_pipeline(&mut state, frame), "f");
    eval(
        &mut state.pipeline,
        "document.getElementById('f').addEventListener('mousedown', \
         e => { if (!e.shiftKey) e.preventDefault() });",
    );
    press(&mut state, in_page);
    assert_eq!(state.focused_iframe, Some(frame));
    check_active(&mut state.pipeline, "frame");
    check_active(frame_pipeline(&mut state, frame), "f");
    // The same press without the cancellation.
    shift_press(&mut state, in_page);
    assert_eq!(state.focused_iframe, None);
    check_active(&mut state.pipeline, "f");
    check_active(frame_pipeline(&mut state, frame), "");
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

/// Listeners can change the width of the control and its selection after the press put the
/// cursor. The scroll follows from what they left, on every path.
#[test]
fn the_painted_cursor_is_inside_the_control_that_the_listeners_left() {
    // The left and the right edge of the cursor in the control, and its scroll.
    let caret = |pipeline: &PipelineResult| {
        assert_eq!(
            pipeline.dom.world().query::<&ShowCursor>().iter().count(),
            0
        );
        let f = by_id(pipeline, "f");
        let caret = elidex_render::text_field_caret(&pipeline.dom, &pipeline.font_db, f).unwrap();
        let scroll = read(pipeline, |control| control.scroll_offset_x);
        (caret.left - scroll, caret.right - scroll, scroll)
    };
    for event in ["mousedown", "focus"] {
        let script =
            format!("f.addEventListener('{event}', () => f.setAttribute('style', 'width: 40px'));");
        press_on_every_path(&script, |pipeline| {
            assert_eq!(cursor(pipeline), 9);
            assert_eq!(field(pipeline).size.width, 40.);
            let (left, right, scroll) = caret(pipeline);
            assert!(
                left >= 0. && right <= 40.01 && scroll > 0.,
                "{event}: {right}"
            );
        });
    }
    press_on_every_path(
        "f.addEventListener('mousedown', () => f.setAttribute('style', 'width: 40px')); \
         f.addEventListener('focus', () => f.setSelectionRange(0, 0));",
        |pipeline| {
            assert_eq!(cursor(pipeline), 0);
            assert_eq!(caret(pipeline).2, 0.);
        },
    );
}

#[test]
fn a_control_without_a_box_is_not_scrolled_later() {
    for change in [
        "f.setAttribute('style', 'display: none')",
        "f.type = 'checkbox'",
    ] {
        press_on_every_path(
            &format!("f.addEventListener('focus', () => {{ {change} }});"),
            |pipeline| {
                assert_eq!(
                    pipeline.dom.world().query::<&ShowCursor>().iter().count(),
                    0
                );
                assert_eq!(read(pipeline, |control| control.scroll_offset_x), 0.);
            },
        );
    }
}

/// A field that is scrolled to the end of its text, without the focus. Returns its scroll.
fn setup_scrolled_field(script: &str) -> (ContentState, Browser, f32) {
    let long = "i".repeat(200);
    let (mut state, browser) = setup(&format!("<input id=f value='{long}'><input id=g>"));
    let field = field(&state.pipeline);
    press(&mut state, before(field));
    user_key(&mut state, "End");
    let scroll = read(&state.pipeline, |control| control.scroll_offset_x);
    assert!(scroll > 0.);
    let script = format!(
        "const f = document.getElementById('f'); document.getElementById('g').focus(); {script}"
    );
    eval(&mut state.pipeline, &script);
    (state, browser, scroll)
}

#[test]
fn a_scrolled_control_goes_back_to_a_cursor_that_a_listener_moved() {
    let (mut state, _browser, _) =
        setup_scrolled_field("f.addEventListener('focus', () => f.setSelectionRange(0, 0));");
    let field = field(&state.pipeline);
    press(&mut state, after(field));
    assert_eq!(cursor(&state.pipeline), 0);
    let scroll = read(&state.pipeline, |control| control.scroll_offset_x);
    assert_eq!(scroll, 0.);
}

#[test]
fn a_scrolled_control_without_a_box_keeps_its_scroll() {
    let (mut state, _browser, scroll) = setup_scrolled_field(
        "f.addEventListener('focus', () => { \
           f.setSelectionRange(0, 0); f.setAttribute('style', 'display: none') });",
    );
    let field = field(&state.pipeline);
    press(&mut state, after(field));
    let world = state.pipeline.dom.world();
    assert_eq!(world.query::<&ShowCursor>().iter().count(), 0);
    let kept = read(&state.pipeline, |control| control.scroll_offset_x);
    assert_eq!(kept, scroll);
}

#[test]
fn a_key_scrolls_to_the_cursor_in_the_width_that_the_listeners_left() {
    let (mut state, _browser) = setup(INPUT);
    let field = field(&state.pipeline);
    press(&mut state, after(field));
    assert_eq!(read(&state.pipeline, |control| control.scroll_offset_x), 0.);
    eval(
        &mut state.pipeline,
        "const f = document.getElementById('f'); \
         f.addEventListener('input', () => f.setAttribute('style', 'width: 40px'));",
    );
    user_key(&mut state, "a");
    assert_eq!(cursor(&state.pipeline), 10);
    assert!(read(&state.pipeline, |control| control.scroll_offset_x) > 0.);
}
