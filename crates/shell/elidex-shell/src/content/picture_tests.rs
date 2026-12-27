//! What a frame thread tells the page beside its display list.

use std::time::{Duration, Instant};

use super::event_loop::{idle_wait_timeout, pump_turn};
use super::iframe::{BrowserToIframe, IframeHandle, IframeToBrowser, OutOfProcessIframe};
use super::test_support::{
    base, build_test_content_state_with_url, eval, iframe_entity, serve_page,
};
use super::{DEFAULT_POLL_INTERVAL, FRAME_INTERVAL};

/// How long the page waits for a message if nothing happens.
fn idle_wait(state: &mut super::ContentState) -> Duration {
    let now = Instant::now();
    idle_wait_timeout(state, now, now)
}

/// T3
#[test]
fn a_frame_thread_that_is_gone_asks_for_no_animation_frame() {
    let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
    let element = iframe_entity(&state);
    let mut entry = state.iframes.remove(element).unwrap();
    let (parent, child) = crate::ipc::channel_pair();
    entry.handle = IframeHandle::OutOfProcess(OutOfProcessIframe {
        generation: crate::DocumentActivation::new(true).generation,
        needs_animation_frame: true,
        channel: parent,
        thread: None,
    });
    state
        .iframes
        .insert(element, entry, true, &mut state.pipeline);
    state.re_render();
    state.iframes.drain_frames(&state.pipeline.dom, true);
    assert_eq!(idle_wait(&mut state), FRAME_INTERVAL);

    // What was sent before the end does not outlive it.
    child
        .send(IframeToBrowser::WantsAnimationFrame(true))
        .unwrap();
    drop(child);
    state.iframes.drain_frames(&state.pipeline.dom, true);
    assert_eq!(idle_wait(&mut state), DEFAULT_POLL_INTERVAL);
}

/// R17
#[test]
fn a_frame_thread_tells_each_change_of_its_wish_once() {
    const AT_LOAD: &str = "<style>@keyframes k { to { opacity: 0 } }
        div { animation: k 60ms linear }</style><div></div>";
    const LATER: &str = "<style>@keyframes k { to { opacity: 0 } }
        .on { animation: k 60ms linear }</style><div id=x></div>
        <script>window.addEventListener('message', () => {
            document.getElementById('x').className = 'on' })</script>";
    let url = url::Url::parse("https://child.example/page").unwrap();
    for (page, expected) in [(AT_LOAD, &[false][..]), (LATER, &[false, true, false][..])] {
        let (mut state, _browser) = build_test_content_state_with_url("<div></div>", base());
        serve_page(&mut state, &url, page);
        eval(
            &mut state.pipeline,
            "let f = document.createElement('iframe'); f.src = 'https://child.example/page';
             document.body.appendChild(f);",
        );
        state.re_render();
        let element = iframe_entity(&state);
        let IframeHandle::OutOfProcess(oop) = &mut state.iframes.get_mut(element).unwrap().handle
        else {
            panic!("expected a frame thread");
        };
        // The test stands between the thread and the page, and passes every message on.
        let (page_end, relay) = crate::ipc::channel_pair();
        let thread_end = std::mem::replace(&mut oop.channel, page_end);
        let thread = oop.thread.take().unwrap();
        assert_eq!(idle_wait(&mut state), FRAME_INTERVAL);

        let mut told = Vec::new();
        let mut lists_after = 0;
        let mut last_frame = Instant::now();
        let deadline = Instant::now() + Duration::from_secs(20);
        // Lists that follow the last change show that it is not told again.
        while lists_after < 5 {
            assert!(Instant::now() < deadline, "told {told:?}");
            if let Ok(message) = thread_end.recv_timeout(FRAME_INTERVAL) {
                match &message {
                    IframeToBrowser::WantsAnimationFrame(wish) => {
                        if told.is_empty() {
                            // Only the second page listens.
                            thread_end
                                .send(BrowserToIframe::TestWindowMessage {
                                    data: "1".to_owned(),
                                    origin: "https://example.com".to_owned(),
                                })
                                .unwrap();
                        }
                        told.push(*wish);
                        lists_after = 0;
                    }
                    IframeToBrowser::DisplayListReady { .. } if told.len() >= expected.len() => {
                        lists_after += 1;
                    }
                    _ => {}
                }
                relay.send(message).unwrap();
            }
            assert!(pump_turn(&mut state, &mut last_frame).is_continue());
            while let Ok(answer) = relay.try_recv() {
                thread_end.send(answer).unwrap();
            }
        }
        assert_eq!(told, expected);
        assert_eq!(idle_wait(&mut state), DEFAULT_POLL_INTERVAL);

        thread_end.send(BrowserToIframe::Shutdown).unwrap();
        thread.join().unwrap();
    }
}
