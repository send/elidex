//! The opportunities of a frame on another thread. Both loops run on the thread of the test.

use std::rc::Rc;

use super::*;
use crate::content::frame_clock::frame_wanted;
use crate::content::iframe::{FrameThread, IframeToBrowser, AFTER_READ, FRAME_ANSWER_LIMIT};
use crate::ipc::{channel_pair, LocalChannel};
use crate::DocumentGeneration;

/// A page and the thread of its frame. The test stands between the two and passes every
/// message on.
struct Elsewhere {
    page: Page,
    thread: FrameThread,
    to_page: Rc<LocalChannel<IframeToBrowser, BrowserToIframe>>,
    to_frame: LocalChannel<BrowserToIframe, IframeToBrowser>,
    /// How many messages the thread has not read. It reads one in each turn.
    unread: usize,
}

impl Elsewhere {
    /// Both are settled and want nothing. The page took an opportunity just now, and the
    /// frame has no admission for it yet.
    fn new() -> Self {
        let mut page = Page::with_frame();
        let element = iframe_entity(&page.state);
        let mut entry = page
            .state
            .iframes
            .remove(element, &mut page.state.pipeline.dom)
            .unwrap();
        let generation = entry.document_generation();
        let (parent, to_page) = channel_pair();
        let (to_frame, child) = channel_pair();
        let handle = IframeHandle::OutOfProcess(OutOfProcessIframe {
            generation,
            needs_animation_frame: true,
            frame_requested: None,
            admitted: false,
            sent_viewport: elidex_plugin::Size::new(200.0, 100.0),
            channel: parent,
            thread: None,
        });
        let IframeHandle::InProcess(frame) = std::mem::replace(&mut entry.handle, handle) else {
            panic!("a frame of this thread");
        };
        let state = &mut page.state;
        state
            .iframes
            .insert(element, entry, true, &mut state.pipeline);
        let Ok(BrowserToIframe::Activate { routes, .. }) = to_page.try_recv() else {
            panic!("the frame is registered");
        };
        let origin = page.page().runtime.origin();
        let mut both = Self {
            page,
            thread: FrameThread::new(frame.pipeline, child, routes, origin),
            to_page: Rc::new(to_page),
            to_frame,
            unread: 0,
        };
        for _ in 0..3 {
            both.step(FRAME_INTERVAL);
        }
        both.page.opportunity();
        assert_eq!(both.frame_turn(), ["picture"]);
        assert!(!frame_wanted(&both.page.state));
        both
    }

    fn frame(&mut self) -> &mut PipelineResult {
        &mut self.thread.pipeline
    }

    /// Turns of the frame until it has read everything: what it sent of requests and
    /// pictures.
    fn frame_turn(&mut self) -> Vec<&'static str> {
        for _ in 0..std::mem::take(&mut self.unread).max(1) {
            assert!(self.thread.turn(Duration::ZERO).is_continue());
        }
        let mut sent = Vec::new();
        while let Ok(message) = self.to_frame.try_recv() {
            match &message {
                IframeToBrowser::RequestFrame(_) => sent.push("request"),
                IframeToBrowser::Picture(_) => sent.push("picture"),
                IframeToBrowser::WantsAnimationFrame(_) | IframeToBrowser::DocumentLoaded(_) => {}
            }
            self.to_page.send(message).unwrap();
        }
        sent
    }

    /// A turn of the page: its answers to the frame.
    fn page_turn(&mut self) -> Vec<&'static str> {
        self.page.turn();
        let mut answers = Vec::new();
        while let Ok(message) = self.to_page.try_recv() {
            if let BrowserToIframe::FrameAdmission { admitted, .. } = &message {
                answers.push(if *admitted { "admitted" } else { "refused" });
            }
            self.send_to_frame(message);
        }
        answers
    }

    fn send_to_frame(&mut self, message: BrowserToIframe) {
        self.unread += 1;
        self.to_frame.send(message).unwrap();
    }

    fn answer(&mut self, generation: DocumentGeneration, admitted: bool) {
        self.send_to_frame(BrowserToIframe::FrameAdmission {
            generation,
            admitted,
        });
    }

    fn advance(&self, by: Duration) {
        self.page.clock.advance(by);
    }

    /// Move the clock and run the page, then the frame.
    fn step(&mut self, by: Duration) {
        self.advance(by);
        self.page_turn();
        self.frame_turn();
    }

    /// Queue a timer of the frame that is due now.
    fn timer(&mut self, script: &str) {
        let timer = format!("setTimeout(() => {{ {script} }}, 0)");
        eval(self.frame(), &timer);
    }

    /// Give the frame's `x` a class with an animation, which starts now. The page took an
    /// opportunity just now, and the frame has no admission for it, but its request is out.
    fn animate(&mut self, class: &str) {
        eval(self.frame(), &format!("x.className = '{class}'"));
        assert_eq!(self.frame_turn(), ["request"]);
        assert_eq!(self.page_turn(), ["admitted"]);
        self.page.opportunity();
        assert_eq!(self.frame_turn(), ["picture", "request"]);
    }

    /// Let the frame, whose request is out, have its admission for the last opportunity. Its
    /// next request has to wait for the next opportunity.
    fn use_admission(&mut self) {
        assert_eq!(self.page_turn(), ["admitted"]);
        self.frame_turn();
    }
}

/// The width of `x` in the last picture.
fn width(p: &PipelineResult) -> f32 {
    let x = p.dom.find_by_id(p.document, "x").unwrap();
    let geometry = p.dom.screen_geometry().unwrap();
    geometry.principal_fragment(x).unwrap().content.size.width
}

#[test]
fn an_owed_change_asks_for_an_admission() {
    let mut both = Elsewhere::new();
    both.timer("x.className = 'wide'");
    both.advance(FRAME_INTERVAL);
    assert_eq!(both.frame_turn(), ["request"]);
    both.advance(FRAME_INTERVAL);
    assert!(both.frame_turn().is_empty());
    assert_eq!(width(both.frame()), 50.0);

    assert_eq!(both.page_turn(), ["admitted"]);

    assert_eq!(both.frame_turn(), ["picture"]);
    assert_eq!(width(both.frame()), 80.0);
}

#[test]
fn a_transition_in_a_frame_elsewhere_after_an_idle_pause_runs_its_full_length() {
    let mut both = Elsewhere::new();
    eval(
        both.frame(),
        "x.addEventListener('transitionend', () => trace.push('end'))",
    );
    both.advance(Duration::from_secs(10));
    both.timer("x.setAttribute('style', 'opacity: 0; transition: opacity 1s linear')");
    both.frame_turn();

    both.step(Duration::ZERO);

    assert_opacity(both.frame(), 1.0, "the admitted picture");
    both.step(500 * MS);
    assert_opacity(both.frame(), 0.5, "500 ms");
    assert_eq!(trace(both.frame()), "");
    // One more than the length, so that no rounding is left.
    both.step(501 * MS);
    assert_opacity(both.frame(), 0.0, "1001 ms");
    assert_eq!(trace(both.frame()), "end");
}

#[test]
fn a_frame_paints_on_its_own_when_no_answer_comes() {
    let mut both = Elsewhere::new();
    let time = timeline(both.frame());
    both.timer("x.className = 'wide'");
    assert_eq!(both.frame_turn(), ["request"]);
    let mut waited = Duration::ZERO;
    while waited + FRAME_INTERVAL < FRAME_ANSWER_LIMIT {
        waited += FRAME_INTERVAL;
        both.advance(FRAME_INTERVAL);
        assert!(both.frame_turn().is_empty(), "{waited:?}");
    }

    // From the limit on it paints at its own interval, also what changes then.
    for expected in [80.0, 90.0] {
        both.advance(FRAME_INTERVAL);
        assert_eq!(both.frame_turn(), ["picture"]);
        assert_eq!(width(both.frame()), expected);
        eval(both.frame(), "x.setAttribute('style', 'width: 90px')");
    }
    assert_eq!(timeline(both.frame()), time);
}

#[test]
fn a_running_animation_in_a_frame_elsewhere_gets_every_opportunity() {
    let mut both = Elsewhere::new();
    eval(
        both.page.page(),
        "x.addEventListener('click', () => x.setAttribute('style', 'color: red'))",
    );
    both.animate("tick");
    // An admission between opportunities does not move the clock.
    let last = both.page.last();
    both.advance(5 * MS);
    assert_eq!(both.page_turn(), ["admitted"]);
    assert_eq!(both.page.last(), last);
    assert_eq!(both.frame_turn(), ["picture", "request"]);

    for _ in 0..10 {
        both.advance(11 * MS);
        assert_eq!(both.page_turn(), ["admitted"]);
        assert!(both.page.taken_now());
        let time = timeline(both.frame());
        assert_eq!(both.frame_turn(), ["picture", "request"]);
        assert!(timeline(both.frame()) > time);

        // Input to the page, whose `x` is below the frame.
        both.page
            .send(BrowserToContent::MouseClick(MouseClickEvent {
                point: Point::new(5.0, 105.0),
                client_point: Point::new(5.0, 105.0),
                button: 0,
                mods: ModifierState::default(),
                placement_seq: 0,
            }));
        both.advance(5 * MS);
        assert!(both.page_turn().is_empty());
        assert!(!both.page.taken_now());
    }
}

#[test]
fn a_slow_parent_admits_once_per_turn() {
    let mut both = Elsewhere::new();
    both.animate("tick");
    for _ in 0..5 {
        // As a task of 50 ms in the turn does: the drain and the opportunity are after it.
        both.advance(50 * MS);
        assert_eq!(both.page_turn(), ["admitted"]);
        assert!(both.page.taken_now());
        assert_eq!(both.frame_turn(), ["picture", "request"]);
    }

    // The request came after the opportunity, which has its admission left.
    both.advance(5 * MS);
    assert_eq!(both.page_turn(), ["admitted"]);
    assert!(!both.page.taken_now());
    assert_eq!(both.frame_turn(), ["picture", "request"]);
    both.advance(5 * MS);
    assert!(both.page_turn().is_empty());
}

#[test]
fn a_window_drag_does_not_starve_a_frame_elsewhere() {
    let mut both = Elsewhere::new();
    both.animate("tick");
    for (seq, width) in (1..=20).zip(701_u16..) {
        both.advance(5 * MS);
        both.page.resize(f32::from(width), seq);
        assert_eq!(both.page_turn(), ["admitted"], "{width}");
        assert!(both.page.taken_now());
        assert_eq!(both.frame_turn(), ["picture", "request"]);
    }
}

#[test]
fn two_sizes_at_one_instant_admit_twice_and_sample_once() {
    let mut both = Elsewhere::new();
    both.animate("tick");
    // Past `animationstart`.
    both.advance(5 * MS);
    both.use_admission();
    eval(
        both.frame(),
        "x.addEventListener('animationiteration', () => trace.push('event'))",
    );
    both.advance(5 * MS);
    for (width, seq) in [(700.0, 1), (701.0, 2)] {
        both.page.resize(width, seq);
        assert_eq!(both.page_turn(), ["admitted"], "{width}");
        assert_eq!(both.frame_turn(), ["picture", "request"]);
        assert_eq!(trace(both.frame()), "event", "{width}");
    }
}

/// The frame has had its admission for the last opportunity and asks for another one, for a
/// change without an animation.
fn with_noted_request() -> Elsewhere {
    let mut both = Elsewhere::new();
    eval(both.frame(), "x.className = 'wide'");
    assert_eq!(both.frame_turn(), ["request"]);
    both.use_admission();
    eval(both.frame(), "x.setAttribute('style', 'width: 90px')");
    assert_eq!(both.frame_turn(), ["request"]);
    assert!(both.page_turn().is_empty());
    both
}

#[test]
fn a_request_noted_without_a_wish_is_still_answered() {
    let mut both = with_noted_request();
    both.to_page
        .send(IframeToBrowser::WantsAnimationFrame(false))
        .unwrap();
    assert!(both.page_turn().is_empty());
    assert_eq!(both.page.wait(), FRAME_INTERVAL);

    both.advance(FRAME_INTERVAL);

    assert_eq!(both.page_turn(), ["admitted"]);
    assert!(both.page.taken_now());
}

#[test]
fn a_request_in_a_hidden_tab_waits_and_is_answered_after_showing() {
    let mut both = Elsewhere::new();
    eval(both.frame(), "x.className = 'wide'");
    assert_eq!(both.frame_turn(), ["request"]);
    let last = both.page.last();
    both.page
        .send(BrowserToContent::VisibilityChanged { visible: false });
    for _ in 0..3 {
        both.advance(FRAME_INTERVAL);
        assert!(both.page_turn().is_empty());
        assert_eq!(both.page.wait(), DEFAULT_POLL_INTERVAL);
    }
    assert_eq!(both.page.last(), last);

    // The admission that is left is not for the time in which the tab was hidden.
    both.page
        .send(BrowserToContent::VisibilityChanged { visible: true });
    assert_eq!(both.page_turn(), ["admitted"]);

    assert!(both.page.taken_now());
    assert!(both.frame_turn().contains(&"picture"));
    assert_eq!(width(both.frame()), 80.0);
}

#[test]
fn an_admitted_frame_runs_events_and_sends_that_picture() {
    let mut both = Elsewhere::new();
    eval(
        both.frame(),
        "x.addEventListener('animationstart', () => {
             trace.push('start'); x.setAttribute('style', 'width: 80px') })",
    );
    both.animate("run");
    let time = timeline(both.frame());
    both.timer("trace.push('timer')");
    // Less than an interval after the last picture of the frame.
    both.advance(5 * MS);
    assert_eq!(both.page_turn(), ["admitted"]);

    assert_eq!(both.frame_turn(), ["picture", "request"]);

    assert_eq!(trace(both.frame()), "timer,start");
    assert_eq!(width(both.frame()), 80.0);
    assert!((timeline(both.frame()) - time - 0.005).abs() < 1e-9);
    // 5 ms of 10 s.
    assert!((opacity(both.frame()) - 0.9995).abs() < 1e-5);
}

#[test]
fn the_drain_reads_what_the_channel_held() {
    let mut both = Elsewhere::new();
    let generation = both.frame().generation;
    eval(
        both.page.page(),
        "const f = document.getElementById('f'); f.parentNode.removeChild(f)",
    );
    let request = move || IframeToBrowser::RequestFrame(generation);
    both.to_page.send(request()).unwrap();
    let thread = Rc::clone(&both.to_page);
    let mut left = 100;
    AFTER_READ.set(Some(Box::new(move || {
        if left > 0 {
            left -= 1;
            thread.send(request()).unwrap();
        }
    })));

    let state = &mut both.page.state;
    state.iframes.drain_frames(&state.pipeline.dom, true);

    AFTER_READ.set(None);
    let answers: Vec<_> = std::iter::from_fn(|| both.to_page.try_recv().ok()).collect();
    assert!(
        matches!(
            answers[..],
            [BrowserToIframe::FrameAdmission {
                admitted: false,
                ..
            }]
        ),
        "{} answers",
        answers.len()
    );
}

#[test]
fn a_thread_that_is_gone_leaves_no_wish_and_no_request() {
    let mut both = with_noted_request();
    both.to_page
        .send(IframeToBrowser::WantsAnimationFrame(true))
        .unwrap();
    assert!(both.page_turn().is_empty());
    assert_eq!(both.page.wait(), FRAME_INTERVAL);
    let Elsewhere {
        mut page, to_page, ..
    } = both;

    drop(to_page);
    page.turn();

    assert!(!frame_wanted(&page.state));
    assert_eq!(page.wait(), DEFAULT_POLL_INTERVAL);
}

#[test]
fn a_refusal_and_an_answer_for_an_old_generation_differ() {
    let mut both = Elsewhere::new();
    both.animate("tick");
    // Past `animationstart`.
    both.advance(5 * MS);
    both.use_admission();
    eval(
        both.frame(),
        "x.addEventListener('animationiteration', () => trace.push('event'));
         x.setAttribute('style', 'width: 80px')",
    );
    let old = both.frame().generation;
    let time = timeline(both.frame());
    both.advance(FRAME_INTERVAL);
    assert!(both.frame_turn().is_empty());

    both.answer(old, false);

    assert_eq!(both.frame_turn(), ["picture", "request"]);
    assert_eq!(width(both.frame()), 80.0);
    assert_eq!(timeline(both.frame()), time);
    assert_eq!(trace(both.frame()), "");

    // The document of an address without a loader needs no network.
    both.send_to_frame(BrowserToIframe::Navigate {
        url: url("unknown:page"),
        activation: crate::DocumentActivation::new(true),
    });
    let mut sent = both.frame_turn();
    let new = both.frame().generation;
    assert_ne!(new, old);
    eval(
        both.frame(),
        "document.body.appendChild(document.createElement('p'))",
    );
    sent.extend(both.frame_turn());
    let requests = sent.iter().filter(|&&message| message == "request");
    assert_eq!(requests.count(), 1, "{sent:?}");

    both.answer(old, true);
    assert!(both.frame_turn().is_empty());
    both.answer(new, true);
    assert_eq!(both.frame_turn(), ["picture"]);
}

#[test]
fn a_frames_listener_message_reaches_the_parent_in_the_next_turn() {
    let mut both = Elsewhere::new();
    eval(
        both.page.page(),
        "window.addEventListener('message', e => trace.push(e.data))",
    );
    both.animate("tick");
    // Past `animationstart`.
    both.advance(5 * MS);
    both.use_admission();
    eval(
        both.frame(),
        "x.addEventListener('animationiteration', () => {
             if (!trace.length) { trace.push('sent'); parent.postMessage('hello', '*') } })",
    );
    both.advance(FRAME_INTERVAL);
    assert_eq!(both.page_turn(), ["admitted"]);
    both.frame_turn();
    assert_eq!(trace(both.frame()), "sent");
    assert_eq!(trace(both.page.page()), "");

    assert_eq!(both.page.wait(), Duration::ZERO);
    both.page_turn();

    assert_eq!(trace(both.page.page()), "hello");
}
