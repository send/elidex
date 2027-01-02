//! Compare the listener's promise and self-post at the next observable step.
use super::test_support::{
    base, build_test_content_state_with_url, entity, eval, press_button, probe_body_attr, user_key,
};
use super::{focus, form_input, iframe, ime, ContentState};
use crate::ipc::{BrowserToContent, ImeKind, MouseClickEvent};
use crate::PipelineResult;
use std::cell::Cell;

const HTML: &str = r"<body style='margin:0'><div id=hit style='height:60px'>press</div>
    <dialog open id=d><form id=f method=dialog>
    <input id=t><label id=l for=c>check</label><input type=checkbox id=c>
    <button id=b type=submit>ok</button><button id=r type=reset>no</button></form></dialog>";

fn page() -> ContentState {
    let (mut state, _browser) = build_test_content_state_with_url(HTML, base());
    state.pipeline.run_queued_tasks();
    state
}

fn listen(p: &mut PipelineResult, target: &str, name: &str) {
    eval(
        p,
        &format!(
            "const note = s => document.body.setAttribute('data-order',
             (document.body.getAttribute('data-order') || '') + s);
         window.addEventListener('message', () => note('M'));
         {target}.addEventListener('{name}', e => {{
             note('E');
             window.postMessage(1, '*');
             Promise.resolve().then(() => note('P'));
         }});"
        ),
    );
}

fn log(p: &PipelineResult) -> String {
    probe_body_attr(p, "data-order").unwrap_or_default()
}

fn verify(p: &mut PipelineResult, name: &str, outer: bool) {
    assert_eq!(log(p), if outer { "EPM" } else { "EP" }, "{name}");
    p.run_queued_tasks();
    assert_eq!(log(p), "EPM", "{name}");
}

#[test]
fn focus_and_form_actions_leave_posts_for_the_outer_turn() {
    for (id, name) in [
        ("t", "focus"),
        ("t", "change"),
        ("c", "click"),
        ("c", "change"),
        ("t", "input"),
        ("f", "submit"),
        ("d", "close"),
        ("f", "reset"),
    ] {
        let mut state = page();
        let t = entity(&state, "t");
        let c = entity(&state, "c");
        let l = entity(&state, "l");
        let submit = entity(&state, "b");
        let reset = entity(&state, "r");
        if (id, name) == ("t", "change") {
            focus::set_focus(&mut state.pipeline, t);
            user_key(&mut state, "x");
        }
        listen(
            &mut state.pipeline,
            &format!("document.getElementById('{id}')"),
            name,
        );
        match (id, name) {
            (_, "focus") => focus::set_focus(&mut state.pipeline, t),
            ("t", "change") => focus::blur_current(&mut state.pipeline),
            (_, "click") => form_input::handle_label_click(&mut state, l, false),
            (_, "change") => form_input::dispatch_state_change_events(&mut state, c),
            (_, "input") => form_input::dispatch_input_event(&mut state, t),
            (_, "submit" | "close") => press_button(&mut state, submit),
            (_, "reset") => press_button(&mut state, reset),
            _ => unreachable!(),
        }
        verify(&mut state.pipeline, name, false);
    }
}

#[test]
fn key_and_window_events_use_their_own_turn_boundaries() {
    for (name, outer) in [
        ("keydown", true),
        ("click", false),
        ("resize", false),
        ("storage", true),
    ] {
        let mut state = page();
        let button = entity(&state, "b");
        focus::set_focus(&mut state.pipeline, button);
        let target = if matches!(name, "keydown" | "click") {
            "document.getElementById('b')"
        } else {
            "window"
        };
        listen(&mut state.pipeline, target, name);
        match name {
            "storage" => {
                super::dispatch_storage_event(&mut state, None, None, None, base().to_string());
            }
            "resize" => {
                state
                    .pipeline
                    .set_viewport(elidex_plugin::Size::new(410., 310.));
                assert!(state.pipeline.run_resize_steps());
            }
            _ => {
                let _ = state.pipeline.dispatch_key_event(
                    "keydown",
                    elidex_plugin::KeyboardEventInit {
                        key: "Enter".into(),
                        ..Default::default()
                    },
                );
            }
        }
        verify(&mut state.pipeline, name, outer);
    }
}

// Painting can drain another generation. Read the DOM before that happens.
thread_local! {
    static BEFORE_PAINT: Cell<Option<String>> = const { Cell::new(None) };
}

pub(super) fn before_paint(page: &PipelineResult) {
    BEFORE_PAINT.with(|slot| {
        if let Some(previous) = slot.take() {
            slot.set(Some(if previous.is_empty() {
                log(page)
            } else {
                previous
            }));
        }
    });
}

fn click() -> MouseClickEvent {
    let point = elidex_plugin::Point::new(15., 15.);
    MouseClickEvent {
        point,
        client_point: point.to_f64(),
        button: 0,
        mods: crate::ipc::ModifierState::default(),
        placement_seq: 0,
    }
}

#[test]
fn input_listeners_finish_their_jobs_before_paint() {
    for (id, name, outer) in [
        ("hit", "click", true),
        ("c", "click", false),
        ("t", "compositionstart", false),
        ("t", "compositionupdate", false),
        ("t", "compositionend", false),
        ("", "visibilitychange", true),
    ] {
        let mut state = page();
        if matches!(id, "t" | "c") {
            let target = entity(&state, id);
            focus::set_focus(&mut state.pipeline, target);
        }
        if name == "compositionend" {
            ime::handle_ime(&mut state, ImeKind::Preedit("x".into()));
        }
        let target = if id.is_empty() {
            "document".to_owned()
        } else {
            format!("document.getElementById('{id}')")
        };
        listen(&mut state.pipeline, &target, name);
        BEFORE_PAINT.set(Some(String::new()));
        match (id, name) {
            ("hit", _) => super::event_handlers::handle_click(&mut state, &click()),
            ("c", _) => user_key(&mut state, " "),
            (_, "visibilitychange") => {
                assert!(super::message_dispatch::handle_message(
                    BrowserToContent::VisibilityChanged { visible: false },
                    &mut state
                ));
            }
            (_, "compositionend") => ime::handle_ime(&mut state, ImeKind::Commit("x".into())),
            _ => ime::handle_ime(&mut state, ImeKind::Preedit("x".into())),
        }
        assert_eq!(
            BEFORE_PAINT.take().unwrap(),
            if outer { "EPM" } else { "EP" },
            "{id} {name}"
        );
        state.pipeline.run_queued_tasks();
        assert_eq!(log(&state.pipeline), "EPM", "{name}");
    }
}

#[test]
fn a_frame_thread_click_delivers_the_post() {
    let mut state = page();
    listen(&mut state.pipeline, "document", "click");
    iframe::dispatch_click_in_pipeline(&mut state.pipeline, &click());
    verify(&mut state.pipeline, "frame click", true);
}
