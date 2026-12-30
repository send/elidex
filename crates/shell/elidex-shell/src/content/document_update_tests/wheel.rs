//! What follows a scroll by the user.

use elidex_plugin::CssColor;

use super::super::test_support::{eval, take_updates, user_key};
use super::{has_rect, number, page, settle, turn, wheel};

/// Room for a scroll, above what the cell looks at.
const SPACER: &str = "<body style='margin:0'><div style='height:3000px'></div>";

/// W1: a lazy frame below the visible part; the wheel scrolls to it.
#[test]
fn a_wheel_loads_a_lazy_frame_without_an_update_of_the_page() {
    let (mut state, browser) = page(&format!(
        "{SPACER}<iframe id=f loading=lazy srcdoc='<p></p>'></iframe>"
    ));
    // Until it is near, the frame has its initial document.
    assert!(state.iframes.has_lazy_pending());
    wheel(&browser, 3000.0);
    turn(&mut state);

    assert!(!state.iframes.has_lazy_pending());
    assert_eq!(take_updates(&mut state).0, 0);
}

/// W2: an intersection observer of the page watches a target below the visible part.
#[test]
fn a_wheel_calls_an_intersection_observer_without_an_update_of_the_page() {
    let (mut state, browser) = page(&format!("{SPACER}<div id=t style='height:10px'></div>"));
    eval(
        &mut state.pipeline,
        "globalThis.n = 0;
         new IntersectionObserver(() => { n++ }).observe(document.getElementById('t'));",
    );
    settle(&mut state, &browser);
    assert_eq!(number(&mut state.pipeline, "n"), 1.0);
    wheel(&browser, 3000.0);
    turn(&mut state);

    assert_eq!(number(&mut state.pipeline, "n"), 2.0);
    assert_eq!(take_updates(&mut state).0, 0);
}

/// A key that scrolls has the same consequences as the wheel.
#[test]
fn a_scroll_by_a_key_loads_a_lazy_frame_and_calls_an_intersection_observer() {
    let (mut state, browser) = page(&format!(
        "{SPACER}<div id=t style='height:10px'></div>\
         <iframe id=f loading=lazy srcdoc='<p></p>'></iframe>"
    ));
    eval(
        &mut state.pipeline,
        "globalThis.n = 0;
         new IntersectionObserver(() => { n++ }).observe(document.getElementById('t'));",
    );
    settle(&mut state, &browser);
    assert_eq!(number(&mut state.pipeline, "n"), 1.0);
    assert!(state.iframes.has_lazy_pending());
    user_key(&mut state, "End");
    turn(&mut state);

    assert_eq!(number(&mut state.pipeline, "n"), 2.0);
    assert!(!state.iframes.has_lazy_pending());
    assert_eq!(take_updates(&mut state).0, 0);
}

/// W3: the page was changed and no turn ran; then the wheel leaves offset 0.
#[test]
fn a_wheel_over_a_changed_page_leaves_the_update_due() {
    let (mut state, browser) = page(&format!("<body><div id=d></div>{SPACER}"));
    eval(
        &mut state.pipeline,
        "document.getElementById('d').setAttribute('style', 'height:100px;background:red')",
    );
    wheel(&browser, 10.0);
    turn(&mut state);

    assert_eq!(take_updates(&mut state).0, 1);
    assert!(has_rect(&state.pipeline.display_list, CssColor::RED));
}

/// U9: a wheel scroll and a change of the page in one turn, then a turn with nothing to do.
#[test]
fn one_turn_of_a_wheel_and_a_change_delivers_the_observations_once() {
    let (mut state, browser) = page(&format!(
        "<body><div id=t style='height:10px'></div>{SPACER}"
    ));
    eval(
        &mut state.pipeline,
        "new IntersectionObserver(() => {}).observe(document.getElementById('t'))",
    );
    settle(&mut state, &browser);
    eval(
        &mut state.pipeline,
        "document.getElementById('t').setAttribute('class', 'a')",
    );
    wheel(&browser, 10.0);
    // A delivery takes one baseline, and these turns run no other script.
    let deliveries = || crate::task_turn::SNAPSHOTS.with(|n| n.replace(0));
    deliveries();
    turn(&mut state);
    assert_eq!(deliveries(), 1);
    turn(&mut state);
    assert_eq!(deliveries(), 0);
}
