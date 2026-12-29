//! App inline mode: key events with nothing focused (HTML §6.6.4).

use elidex_plugin::KeyboardEventInit;

use super::test_support::{app_at, attr_value, base};
use super::App;

fn press(app: &mut App, event_type: &str) {
    let init = KeyboardEventInit {
        key: "a".to_string(),
        code: "KeyA".to_string(),
        ..KeyboardEventInit::default()
    };
    app.handle_keyboard(event_type, init);
}

#[test]
fn keys_reach_listeners_at_the_body() {
    let mut app = app_at("<body></body>", base());
    let pipeline = &mut app.interactive.as_mut().unwrap().pipeline;
    let result = pipeline.eval_script(
        "let log = []; \
         for (const at of [document, window]) for (const t of ['keydown', 'keyup']) \
           at.addEventListener(t, e => { \
             log.push(t + (e.target === document.body ? '@body' : '')); \
             document.body.setAttribute('data-log', log.join(',')); });",
    );
    assert!(result.outcome.is_ok(), "{:?}", result.error);
    press(&mut app, "keydown");
    press(&mut app, "keyup");
    assert_eq!(
        attr_value(&app, "body", "data-log").as_deref(),
        Some("keydown@body,keydown@body,keyup@body,keyup@body")
    );
}

#[test]
fn a_key_that_nothing_hears_renders_nothing() {
    let mut app = app_at("<body></body>", base());
    let passes = |app: &App| app.interactive.as_ref().unwrap().pipeline.render_passes;
    let before = passes(&app);
    press(&mut app, "keydown");
    assert_eq!(passes(&app), before);
}
