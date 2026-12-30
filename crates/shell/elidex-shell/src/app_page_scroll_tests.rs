//! App mode: a fragment, history and a reload commit the scroll offset as in a tab.

use elidex_script_session::NavigationType;

use super::test_support::{app_at, base, current_index, cursor_over_content, serve_page};
use super::App;
use crate::chrome::ChromeAction;
use crate::content::page_scroll_tests::{offset, PAGE, SCROLLS_TO_30};
use crate::PipelineResult;

fn pipeline(app: &mut App) -> &mut PipelineResult {
    &mut app.interactive.as_mut().unwrap().pipeline
}

/// Run `script` with the document bound, which `test_support::eval` does not do.
fn eval(app: &mut App, script: &str) {
    let result = pipeline(app).eval_script(script);
    assert!(result.outcome.is_ok(), "{script}: {:?}", result.error);
}

/// [`PAGE`], scrolled to 50px by script.
fn scrolled() -> App {
    let mut app = app_at(PAGE, base());
    eval(&mut app, "scrollTo(0, 50)");
    crate::re_render(pipeline(&mut app));
    app
}

/// That the `popstate` listener wins is a defect (`#11-popstate-scroll-overrides-restored-offset`).
#[test]
fn a_fragment_and_history_are_clamped_and_a_listener_wins() {
    for (script, expected) in [
        ("", 50.),
        ("document.getElementById('x').style.height = '788px'", 20.),
        (
            "addEventListener('popstate', () => scrollTo(0, 30), { once: true })",
            30.,
        ),
    ] {
        let mut app = scrolled();
        app.navigate(&base().join("#end").unwrap(), NavigationType::Push);
        assert_eq!(offset(pipeline(&mut app)), 100., "the fragment");
        eval(&mut app, script);
        app.handle_chrome_action(ChromeAction::Back);
        assert_eq!(current_index(&app), 0);
        assert_eq!(offset(pipeline(&mut app)), expected, "{script}");
    }
}

#[test]
fn a_reload_restores_the_offset_unless_the_new_page_scrolls() {
    for (html, expected) in [(PAGE, 50.), (SCROLLS_TO_30, 30.)] {
        let mut app = scrolled();
        serve_page(&mut app, &base(), html);
        app.handle_chrome_action(ChromeAction::Reload);
        assert!(!pipeline(&mut app).is_error_document());
        assert_eq!(offset(pipeline(&mut app)), expected, "{html}");
    }
}

#[test]
fn a_click_in_a_scrolled_page_hits_what_is_painted() {
    let mut app = app_at(
        "<body style='margin:0'><div id=a style='height:50px'></div>\
         <div id=b style='height:2000px'></div>",
        base(),
    );
    eval(
        &mut app,
        "globalThis.hit = ''; document.addEventListener('click', e => { hit = e.target.id });
         scrollTo(0, 50)",
    );
    crate::re_render(pipeline(&mut app));
    cursor_over_content(&mut app, 20., 20.);
    app.handle_click(winit::event::MouseButton::Left);
    eval(&mut app, "if (hit !== 'b') throw Error(hit)");
}
