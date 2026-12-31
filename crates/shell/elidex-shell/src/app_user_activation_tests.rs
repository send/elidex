//! App inline mode: user activation (HTML §6.4).

use elidex_plugin::KeyboardEventInit;

use super::test_support::{app_at, base, cursor_over_content};
use super::App;

/// W18c 2.
#[test]
fn a_click_and_a_key_activate_but_not_a_history_shortcut() {
    fn is_active_after(input: impl FnOnce(&mut App)) -> bool {
        let html = "<!DOCTYPE html><body><div style=\"height:200px\"></div></body>";
        let mut app = app_at(html, base());
        let is_active = |app: &App| {
            app.interactive
                .as_ref()
                .unwrap()
                .pipeline
                .has_transient_activation()
        };
        assert!(!is_active(&app));
        input(&mut app);
        is_active(&app)
    }

    assert!(is_active_after(|app| {
        cursor_over_content(app, 50.0, 50.0);
        app.handle_click(winit::event::MouseButton::Left);
    }));
    let init = |key: &str| KeyboardEventInit {
        key: key.to_string(),
        ..KeyboardEventInit::default()
    };
    let back = KeyboardEventInit {
        alt_key: true,
        ..init("ArrowLeft")
    };
    assert!(!is_active_after(|app| app.handle_keyboard("keydown", back)));
    let new_tab = KeyboardEventInit {
        ctrl_key: cfg!(not(target_os = "macos")),
        meta_key: cfg!(target_os = "macos"),
        ..init("t")
    };
    assert!(is_active_after(
        |app| app.handle_keyboard("keydown", new_tab)
    ));
}

#[test]
fn mouse_down_runs_the_promise_and_message_before_mouse_up() {
    let mut app = app_at(
        r"<body><div style='height:200px'></div><script>
            const note = s => document.body.setAttribute('order',
                (document.body.getAttribute('order') || '') + s);
            window.addEventListener('message', () => note('M'));
            document.addEventListener('mousedown', () => {
                window.postMessage(1, '*');
                Promise.resolve().then(() => note('P'));
            });
            document.addEventListener('mouseup', () => note('U'));
        </script>",
        base(),
    );
    cursor_over_content(&mut app, 50., 50.);
    app.handle_click(winit::event::MouseButton::Left);
    let p = &app.interactive.as_ref().unwrap().pipeline;
    assert_eq!(
        crate::content::test_support::probe_body_attr(p, "order").as_deref(),
        Some("PMU")
    );
}
