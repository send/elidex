//! The prompt of `beforeunload` (HTML §7.4.2.4 *steps to fire beforeunload* step 6). The
//! cells are those of `docs/plans/2026-12-beforeunload-prompt.md` §10.

use std::time::Instant;

use elidex_plugin::{parse_sandboxing_directive, Point};
use elidex_script_session::HostDriver;

use super::error_document_tests::click;
use super::test_support::{base, build_test_content_state_with_url, eval};
use super::{event_loop, ContentState};
use crate::ipc::BrowserToContent;

const CANCEL: &str = "window.addEventListener('beforeunload', e => e.preventDefault());";

/// Whether the document of a page wants a prompt. The page has run `script` and is in a
/// sandbox with `directive`, if there is one, and `prepare` did the rest.
fn wants_prompt(
    script: &str,
    directive: Option<&str>,
    prepare: impl FnOnce(&mut ContentState),
) -> bool {
    let (mut state, _browser) =
        build_test_content_state_with_url("<div id=t style='height:20px'></div>", base());
    eval(&mut state.pipeline, script);
    if let Some(directive) = directive {
        let flags = parse_sandboxing_directive(directive);
        state.pipeline.runtime.set_sandbox_flags(flags);
    }
    prepare(&mut state);
    state.pipeline.fire_beforeunload()
}

fn touch(state: &mut ContentState) {
    click(state, "t");
}

/// C7: what the listeners do, on a page that the user touched.
#[test]
fn a_canceled_event_or_a_return_value_wants_a_prompt() {
    for (script, expected) in [
        (CANCEL, true),
        (
            "window.addEventListener('beforeunload', e => { e.returnValue = 'x'; });",
            true,
        ),
        ("window.onbeforeunload = () => 'x';", true),
        ("window.addEventListener('beforeunload', () => {});", false),
        (
            "window.addEventListener('beforeunload', e => { e.returnValue = ''; });",
            false,
        ),
    ] {
        assert_eq!(wants_prompt(script, None, touch), expected, "{script}");
    }
}

/// C7, the other conditions: the user activated the Window at some time, and the sandbox
/// allows modals.
#[test]
fn a_prompt_needs_an_activation_and_a_sandbox_that_allows_modals() {
    assert!(!wants_prompt(CANCEL, None, |_| {}));
    let sandbox = "allow-scripts allow-same-origin";
    assert!(!wants_prompt(CANCEL, Some(sandbox), touch));
    let modals = "allow-scripts allow-same-origin allow-modals";
    assert!(wants_prompt(CANCEL, Some(modals), touch));
}

/// The transient activation is consumed, and the sticky one stays.
#[test]
fn a_consumed_activation_still_allows_the_prompt() {
    assert!(wants_prompt(CANCEL, None, |state| {
        touch(state);
        state.consume_user_activation();
        assert!(!state.pipeline.has_transient_activation());
    }));
}

#[test]
fn a_destroyed_document_wants_no_prompt() {
    assert!(!wants_prompt(CANCEL, None, |state| {
        touch(state);
        state.pipeline.destroy();
    }));
}

/// C18b: a close is taken before the messages that the reentrancy guard buffered, and
/// before those that came earlier in the channel.
#[test]
fn a_close_goes_before_the_messages_that_wait() {
    let (mut state, browser) = build_test_content_state_with_url("", base());
    state
        .deferred_reentrant_messages
        .push(BrowserToContent::CursorLeft);
    let pointer = BrowserToContent::MouseMove {
        point: Point::new(1., 1.),
        client_point: Point::new(1., 1.),
        placement_seq: 0,
    };
    for message in [pointer, BrowserToContent::Close] {
        browser.send(message).unwrap();
    }

    assert!(event_loop::pump_turn(&mut state, &mut Instant::now()).is_break());

    assert!(state.pipeline.is_destroyed());
    assert_eq!(state.deferred_reentrant_messages.len(), 2);
}
