//! Navigations of a document that is not completely loaded take the place of the
//! current session-history entry (HTML §7.2.4 *Location-object navigate* step 3,
//! §4.10.22.3 *form submission algorithm* step 25).

use elidex_navigation::DrainCoordinator;

use super::form_input::handle_form_submit;
use super::test_support::{
    base, build_test_content_state_with_url, entity, eval, serve_page, test_web_storage, url,
};
use super::ContentState;

const FIRST: &str = "https://example.com/first";
const LAST: &str = "https://example.com/last";
const NEXT: &str = "https://example.com/next";

/// History `[FIRST, base(), LAST]` with the cursor on `base()`, whose document is
/// `html`. What its scripts requested while it loaded is still pending.
fn in_the_middle(html: &str) -> ContentState {
    let (mut state, _browser) = build_test_content_state_with_url(html, base());
    state.nav_controller.push(url(FIRST));
    state.nav_controller.push(base());
    state.nav_controller.push(url(LAST));
    state.nav_controller.commit_index(1);
    state
}

fn entries(state: &ContentState) -> Vec<&str> {
    (0..state.nav_controller.len())
        .map(|i| state.nav_controller.entry(i).unwrap().url.as_str())
        .collect()
}

/// A script, and the listeners and promise jobs that run up to the end of the
/// Window's `load`.
#[test]
fn a_navigation_while_loading_replaces_the_entry() {
    for script in [
        "GO",
        "document.addEventListener('DOMContentLoaded', () => { GO });",
        "window.addEventListener('load', () => { GO });",
        "window.addEventListener('load', () => { Promise.resolve().then(() => { GO }); });",
    ] {
        for go in [
            "location.href = '/next'",
            "location.assign('/next')",
            "location.assign('#x')",
        ] {
            let script = script.replace("GO", go);
            let mut state = in_the_middle(&format!("<script>{script}</script>"));
            serve_page(&mut state, &url(NEXT), "<p>next</p>");

            let _ = DrainCoordinator::drain_synchronous_phase(&mut state);

            let target = base().join(if go.contains('#') { "#x" } else { "/next" });
            let target = target.unwrap();
            assert_eq!(state.pipeline.url.as_ref(), Some(&target), "{script}");
            assert_eq!(entries(&state), [FIRST, target.as_str(), LAST], "{script}");
        }
    }
}

/// A `Location` component setter replaces the entry while the document loads, and
/// pushes one after that.
#[test]
fn a_location_component_setter_replaces_only_while_loading() {
    let with_fragment = base().join("#x").unwrap();
    let set = "location.hash = 'x'";

    let mut state = in_the_middle(&format!("<script>{set}</script>"));
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    assert_eq!(state.pipeline.url.as_ref(), Some(&with_fragment));
    assert_eq!(entries(&state), [FIRST, with_fragment.as_str(), LAST]);

    let mut state = in_the_middle("<p>doc</p>");
    eval(&mut state.pipeline, set);
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    assert_eq!(state.pipeline.url.as_ref(), Some(&with_fragment));
    assert_eq!(
        entries(&state),
        [FIRST, base().as_str(), with_fragment.as_str()]
    );
}

/// The document of a navigation starts as not completely loaded, whatever the
/// document before it was.
#[test]
fn each_document_loads_on_its_own() {
    let mut state = in_the_middle("<p>doc</p>");
    serve_page(
        &mut state,
        &url(NEXT),
        "<script>location.assign('#x')</script>",
    );

    eval(&mut state.pipeline, "location.assign('/next')");
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    let replaced = format!("{NEXT}#x");
    assert_eq!(entries(&state), [FIRST, base().as_str(), &replaced]);

    eval(&mut state.pipeline, "location.assign('#y')");
    let _ = DrainCoordinator::drain_synchronous_phase(&mut state);
    let pushed = format!("{NEXT}#y");
    assert_eq!(
        entries(&state),
        [FIRST, base().as_str(), &replaced, &pushed]
    );
}

/// A form submitted before and after the end of loading, with both methods.
#[test]
fn a_form_submission_while_loading_replaces_the_entry() {
    for (method, target) in [("get", "https://example.com/next?q=1"), ("post", NEXT)] {
        for loaded in [false, true] {
            let mut state = in_the_middle("<p>doc</p>");
            state.pipeline = crate::build_pipeline_interactive_shared(
                &format!(
                    "<form method={method} action=/next><input name=q value=1>\
                     <button id=b>go</button></form>"
                ),
                Some(base()),
                state.pipeline.font_db.clone(),
                crate::DocumentInput::for_test(&state.pipeline.network_handle),
                state.pipeline.registry.clone(),
                None,
                Some(test_web_storage()),
                state.pipeline.viewport,
                crate::ipc::DeviceFacts::default(),
                crate::DocumentActivation::new(true).after_publication(),
                None,
            );
            if loaded {
                state.pipeline.run_initial_scripts();
            }
            serve_page(&mut state, &url(target), "<p>next</p>");

            let button = entity(&state, "b");
            handle_form_submit(&mut state, button);

            let expected = if loaded {
                [FIRST, base().as_str(), target].map(String::from)
            } else {
                [FIRST, target, LAST].map(String::from)
            };
            assert_eq!(entries(&state), expected, "{method} {loaded}");
        }
    }
}
