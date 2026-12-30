//! When an update is a rendering opportunity, and what one opportunity runs. No test waits:
//! each steps the loop and sets the frame clock. Timers read the wall clock, so a timer that
//! is due at a set time is made there, with delay 0.

use std::time::{Duration, Instant};

use elidex_plugin::{ComputedStyle, Point};
use elidex_script_session::{HostDriver, WindowGeometry};

use super::event_loop::{idle_wait_timeout, pump_turn_within};
use super::frame_clock::{self, test_clock::TestClock};
use super::iframe::{BrowserToIframe, IframeHandle, OutOfProcessIframe};
use super::test_support::{
    base, build_test_content_state_with_url, drain_browser, eval, forget_sends, iframe_entity,
    serve_page, take_sends, take_updates, url, Browser,
};
use super::{ContentState, DEFAULT_POLL_INTERVAL, FRAME_INTERVAL};
use crate::ipc::{BrowserToContent, ContentToBrowser, ModifierState, MouseClickEvent};
use crate::PipelineResult;

mod elsewhere;

/// `tick` sends an event at every sample of its animation.
const STYLE: &str = "<style>
    body { margin: 0 } div { width: 50px; height: 20px }
    iframe { display: block; border: 0; width: 200px; height: 100px }
    @keyframes k { to { opacity: 0 } }
    .tick { animation: k 3ms linear infinite }
    .run { animation: k 10s linear }
    .paused { animation: k 10s linear paused }
    .fade { opacity: 0; transition: opacity 1s linear 200ms }
    .wide { width: 80px }
    </style>";

/// `trace` and the element `x`, in each document of a test.
const SETUP: &str = "globalThis.trace = []; globalThis.x = document.getElementById('x');";

const MS: Duration = Duration::from_millis(1);

struct Page {
    state: ContentState,
    browser: Browser,
    clock: TestClock,
}

impl Page {
    /// A settled page with the element `x`, whose last opportunity is now.
    fn new(body: &str) -> Self {
        let html = format!("{STYLE}<body><div id=x></div>{body}");
        Self::settled(&html)
    }

    /// The same with a frame in its thread, whose document has an `x` too. The page has its
    /// own below the frame.
    fn with_frame() -> Self {
        let mut page = Self::settled(&format!(
            "{STYLE}<body><iframe id=f name=f srcdoc='{STYLE}<body><div id=x></div>'></iframe>
             <div id=x></div>"
        ));
        eval(page.document(true), SETUP);
        page
    }

    fn settled(html: &str) -> Self {
        let (state, browser) = build_test_content_state_with_url(html, base());
        let mut page = Self {
            state,
            browser,
            clock: TestClock::start(),
        };
        for _ in 0..4 {
            page.step(FRAME_INTERVAL);
        }
        eval(&mut page.state.pipeline, SETUP);
        page.state.pipeline.update_due = true;
        page.step(FRAME_INTERVAL);
        page.forget();
        page
    }

    fn turn(&mut self) {
        assert!(pump_turn_within(&mut self.state, Duration::ZERO).is_continue());
    }

    /// Move the clock and run a turn.
    fn step(&mut self, by: Duration) {
        self.clock.advance(by);
        self.turn();
    }

    /// A turn that takes an opportunity.
    fn opportunity(&mut self) {
        self.state.pipeline.update_due = true;
        self.step(FRAME_INTERVAL);
        assert!(self.taken_now());
    }

    /// Whether the last opportunity has the time that the clock shows.
    fn taken_now(&self) -> bool {
        self.last() == Some(frame_clock::now())
    }

    fn last(&self) -> Option<Instant> {
        self.state.frame_clock.last_opportunity
    }

    fn wait(&mut self) -> Duration {
        idle_wait_timeout(&mut self.state, Instant::now())
    }

    /// Forget the messages and the updates so far.
    fn forget(&mut self) {
        forget_sends(&mut self.state);
        take_updates(&mut self.state);
        drain_browser(&self.browser);
    }

    fn document(&mut self, in_frame: bool) -> &mut PipelineResult {
        if !in_frame {
            return &mut self.state.pipeline;
        }
        let entity = iframe_entity(&self.state);
        match &mut self.state.iframes.get_mut(entity).unwrap().handle {
            IframeHandle::InProcess(frame) => &mut frame.pipeline,
            IframeHandle::OutOfProcess(_) => panic!("a frame of this thread"),
        }
    }

    fn page(&mut self) -> &mut PipelineResult {
        self.document(false)
    }

    /// Give `x` the class `tick`, and let `script` run at each event of its animation from
    /// the next opportunity on.
    fn tick(&mut self, in_frame: bool, script: &str) {
        eval(self.document(in_frame), "x.className = 'tick'");
        self.opportunity();
        self.opportunity();
        let listen = format!("x.addEventListener('animationiteration', () => {{ {script} }})");
        eval(self.document(in_frame), &listen);
        self.forget();
    }

    /// Queue a timer that is due now.
    fn timer(&mut self, in_frame: bool, script: &str) {
        let timer = format!("setTimeout(() => {{ {script} }}, 0)");
        eval(self.document(in_frame), &timer);
    }

    fn send(&self, message: BrowserToContent) {
        self.browser.send(message).unwrap();
    }

    /// Click the `x` at the top of the page, which is the one of the frame if there is one.
    fn click(&self) {
        self.send(BrowserToContent::MouseClick(MouseClickEvent {
            point: Point::new(5.0, 5.0),
            client_point: Point::new(5.0, 5.0),
            button: 0,
            mods: ModifierState::default(),
            placement_seq: 0,
        }));
    }

    fn resize(&self, width: f32, seq: u64) {
        self.send(BrowserToContent::SetViewport {
            width,
            height: 600.0,
            seq,
            color_scheme: elidex_css::media::ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 0,
            geometry: WindowGeometry::default(),
        });
    }

    fn messages(&self) -> Vec<ContentToBrowser> {
        std::iter::from_fn(|| self.browser.try_recv().ok()).collect()
    }
}

fn trace(p: &mut PipelineResult) -> String {
    p.runtime.eval_string("trace.join()")
}

fn opacity(p: &PipelineResult) -> f32 {
    let x = p.dom.find_by_id(p.document, "x").unwrap();
    p.dom.world().get::<&ComputedStyle>(x).unwrap().opacity
}

#[track_caller]
fn assert_opacity(p: &PipelineResult, wanted: f32, what: &str) {
    let got = opacity(p);
    assert!((got - wanted).abs() < 0.001, "{what}: {got}, not {wanted}");
}

fn timeline(p: &PipelineResult) -> f64 {
    p.dom
        .world()
        .get::<&elidex_css_anim::timeline::DocumentTimeline>(p.document)
        .unwrap()
        .current_time()
        .unwrap()
}

#[test]
fn a_due_timer_runs_before_the_opportunity() {
    let mut page = Page::new("");
    eval(
        page.page(),
        "x.addEventListener('animationstart', () => trace.push('start')); x.className = 'run'",
    );
    page.opportunity();
    assert_eq!(trace(page.page()), "");
    page.timer(false, "trace.push('timer')");

    page.step(FRAME_INTERVAL);

    assert_eq!(trace(page.page()), "timer,start");
}

#[test]
fn events_run_only_at_an_opportunity() {
    let mut page = Page::new("");
    page.tick(false, "trace.push('event')");
    let time = timeline(page.page());
    for at in [5, 10, 15] {
        page.step(5 * MS);
        assert_eq!(trace(page.page()), "", "{at} ms");
        assert_eq!(timeline(page.page()), time, "{at} ms");
    }

    page.step(MS);

    assert_eq!(trace(page.page()), "event");
    assert!((timeline(page.page()) - time - 0.016).abs() < 1e-9);
}

#[test]
fn paints_do_not_hold_the_opportunity_back() {
    let mut page = Page::new("");
    let last = page.last();
    for width in [51, 52, 53] {
        page.timer(
            false,
            &format!("x.setAttribute('style', 'width:{width}px')"),
        );
        page.step(5 * MS);
        assert_eq!(page.last(), last);
    }
    assert_eq!(take_updates(&mut page.state).0, 3);

    page.timer(false, "x.setAttribute('style', 'width:54px')");
    page.step(MS);

    assert!(page.taken_now());
}

#[test]
fn an_update_between_opportunities_keeps_the_time() {
    let mut page = Page::new("<p id=y>y</p>");
    page.tick(false, "trace.push('event')");
    eval(
        page.page(),
        "x.className = 'run';
         x.addEventListener('click', () => {
             document.getElementById('y').setAttribute('style', 'color:red') })",
    );
    page.opportunity();
    page.step(1000 * MS);
    let before = opacity(page.page());
    assert!(before < 1.0, "the animation runs");
    eval(page.page(), "trace.length = 0");
    page.forget();

    page.click();
    page.step(5 * MS);

    assert_eq!(take_updates(&mut page.state).0, 1);
    assert_eq!(take_sends(&mut page.state), 1);
    assert_eq!(opacity(page.page()), before);
    assert_eq!(trace(page.page()), "");
    assert!(!page.taken_now());
}

#[test]
fn a_transition_after_an_idle_pause_runs_its_full_length() {
    for in_frame in [false, true] {
        for by_click in [false, true] {
            let case = format!("in a frame: {in_frame}, by a click: {by_click}");
            let mut page = if in_frame {
                Page::with_frame()
            } else {
                Page::new("")
            };
            eval(
                page.document(in_frame),
                "x.addEventListener('transitionend', () => trace.push('end'));
                 x.addEventListener('click', () => { x.className = 'fade' })",
            );
            page.clock.advance(Duration::from_secs(10));
            if by_click {
                page.click();
            } else {
                page.timer(in_frame, "x.className = 'fade'");
            }
            page.turn();

            assert!(page.taken_now(), "{case}");
            assert_opacity(page.document(in_frame), 1.0, &case);
            page.step(200 * MS);
            assert_opacity(page.document(in_frame), 1.0, &format!("{case}, 200 ms"));
            page.step(500 * MS);
            assert_opacity(page.document(in_frame), 0.5, &format!("{case}, 700 ms"));
            assert_eq!(trace(page.document(in_frame)), "", "{case}");
            // One more than the length, so that no rounding is left.
            page.step(501 * MS);
            assert_opacity(page.document(in_frame), 0.0, &format!("{case}, 1201 ms"));
            assert_eq!(trace(page.document(in_frame)), "end", "{case}");
        }
    }
}

#[test]
fn a_paused_animation_resumes_after_an_idle_pause_without_a_jump() {
    let mut page = Page::new("");
    eval(page.page(), "x.className = 'run'");
    page.opportunity();
    page.step(1000 * MS);
    eval(page.page(), "x.className = 'paused'");
    page.opportunity();
    let stood = opacity(page.page());
    assert!(stood < 0.95 && stood > 0.8, "{stood}");

    page.clock.advance(Duration::from_secs(10));
    page.timer(false, "x.className = 'run'");
    page.turn();

    assert_opacity(page.page(), stood, "resumed");
    page.step(1000 * MS);
    assert_opacity(page.page(), stood - 0.1, "a second later");
}

#[test]
fn an_observer_that_always_changes_its_document_is_paced() {
    let mut page = Page::new("");
    eval(
        page.page(),
        "let width = 50;
         new ResizeObserver(() => x.setAttribute('style', `width:${++width}px`)).observe(x)",
    );
    for _ in 0..5 {
        let wait = page.wait();
        assert_eq!(wait, FRAME_INTERVAL);
        page.step(wait);
        assert_eq!(take_updates(&mut page.state).0, 1);
    }
    assert_eq!(page.page().runtime.eval_f64("width"), 55.0);
}

#[test]
fn a_page_that_wants_nothing_takes_no_opportunity() {
    let mut page = Page::with_frame();
    let last = page.last();
    for _ in 0..10 {
        assert_eq!(page.wait(), DEFAULT_POLL_INTERVAL);
        page.step(100 * MS);
        assert_eq!(page.last(), last);
    }
}

#[test]
fn a_hidden_tab_takes_no_opportunity() {
    let mut page = Page::new("");
    page.tick(false, "trace.push('event')");
    let last = page.last();
    page.send(BrowserToContent::VisibilityChanged { visible: false });
    page.step(FRAME_INTERVAL);
    page.resize(800.0, 1);
    for _ in 0..3 {
        page.step(FRAME_INTERVAL);
        assert_eq!(page.wait(), DEFAULT_POLL_INTERVAL);
    }
    assert_eq!(page.page().viewport.width, 800.0);
    assert_eq!(page.last(), last);
    assert_eq!(trace(page.page()), "");

    page.send(BrowserToContent::VisibilityChanged { visible: true });
    page.turn();

    assert!(page.taken_now());
    assert_eq!(trace(page.page()), "event");
}

#[test]
fn a_frame_that_is_shown_again_gets_its_new_size_before_its_events() {
    let mut page = Page::with_frame();
    page.tick(true, "trace.push('event')");
    eval(
        page.document(true),
        "window.addEventListener('resize', () => trace.push('resize'));
         const wide = matchMedia('(min-width: 250px)');
         wide.addEventListener('change', () => trace.push('change'))",
    );
    page.send(BrowserToContent::VisibilityChanged { visible: false });
    page.step(FRAME_INTERVAL);
    eval(
        page.page(),
        "document.getElementById('f').style.width = '300px'",
    );
    page.step(FRAME_INTERVAL);
    assert_eq!(page.document(true).viewport.width, 300.0);
    eval(page.document(true), "trace = []");

    page.send(BrowserToContent::VisibilityChanged { visible: true });
    page.turn();

    assert!(page.taken_now());
    assert_eq!(trace(page.document(true)), "resize,change,event");
}

#[test]
fn a_new_viewport_size_is_an_opportunity_at_once() {
    let mut page = Page::new("");
    page.tick(false, "trace.push('event')");
    eval(
        page.page(),
        "window.addEventListener('resize', () => trace.push('resize'))",
    );
    page.resize(800.0, 1);

    page.step(5 * MS);

    assert_eq!(trace(page.page()), "resize,event");
    assert!(page.taken_now());
    assert_eq!(take_sends(&mut page.state), 1);
    // The next one waits for the interval again.
    page.step(5 * MS);
    assert!(!page.taken_now());
}

#[test]
fn sampled_and_painted_are_told_apart() {
    // The build takes a sample, which can have the time of the next reading of the clock.
    let mut p = crate::build_pipeline_interactive("<div></div>", "");
    let clock = TestClock::start();
    clock.advance(MS);
    let now = frame_clock::now();
    assert_eq!(p.advance_animation_frame(now), Some(false));
    assert_eq!(p.advance_animation_frame(now), None);
}

#[test]
fn a_removed_frame_finishes_the_opportunity_in_progress() {
    let log = |item: &str| {
        format!("localStorage.setItem('log', (localStorage.getItem('log') || '') + '{item};')")
    };
    let mut page = Page::with_frame();
    eval(page.document(true), "x.className = 'tick'");
    page.tick(
        false,
        &format!(
            "const f = document.getElementById('f');
             if (f) {{ {}; f.parentNode.removeChild(f) }}",
            log("parent")
        ),
    );
    let listen = format!(
        "x.addEventListener('animationiteration', () => {})",
        log("frame")
    );
    eval(page.document(true), &listen);

    for _ in 0..4 {
        page.step(FRAME_INTERVAL);
        assert!(page.state.iframes.is_empty());
        eval(page.page(), "trace = [localStorage.getItem('log')]");
        assert_eq!(trace(page.page()), "parent;frame;");
    }
}

#[test]
fn a_frames_listener_message_reaches_the_parent_in_the_next_turn() {
    const RECEIVE: &str = "window.addEventListener('message', e => trace.push(e.data))";
    let mut page = Page::with_frame();
    eval(page.page(), RECEIVE);
    page.tick(
        true,
        "if (!trace.length) { trace.push('sent'); parent.postMessage('hello', '*') }",
    );
    page.step(FRAME_INTERVAL);
    assert_eq!(trace(page.document(true)), "sent");
    assert_eq!(trace(page.page()), "");

    assert_eq!(page.wait(), Duration::ZERO);
    page.turn();
    assert_eq!(trace(page.page()), "hello");
}

#[test]
fn a_named_frame_that_disappears_in_the_update_was_navigated_before() {
    const OPEN: &str = "const f = document.getElementById('f');
        if (f && !trace.length) {
            trace.push('opened');
            window.open('https://example.com/next', 'f');
            new ResizeObserver(() => { if (f.parentNode) f.parentNode.removeChild(f) }).observe(x);
        }";
    for by_animation in [false, true] {
        let mut page = Page::with_frame();
        let next = url("https://example.com/next");
        serve_page(&mut page.state, &next, "<p>next</p>");
        if by_animation {
            page.tick(false, OPEN);
        } else {
            page.timer(false, OPEN);
        }

        page.step(FRAME_INTERVAL);

        let page_document = &page.state.pipeline;
        assert!(page_document
            .dom
            .find_by_id(page_document.document, "f")
            .is_none());
        let requests = page_document.network_handle.drain_recorded_requests();
        assert_eq!(requests.len(), 1, "navigated; by animation: {by_animation}");
        assert!(!page
            .messages()
            .iter()
            .any(|message| matches!(message, ContentToBrowser::OpenNewTab(_))));
    }
}

#[test]
fn what_the_updates_script_queues_leaves_in_the_same_turn() {
    let mut page = Page::new("");
    page.tick(false, "localStorage.setItem('k', 'v'); window.focus()");

    page.step(FRAME_INTERVAL);

    let messages = page.messages();
    for (what, sent) in [
        (
            "storage",
            messages
                .iter()
                .any(|m| matches!(m, ContentToBrowser::StorageChanged { .. })),
        ),
        (
            "focus",
            messages
                .iter()
                .any(|m| matches!(m, ContentToBrowser::FocusWindow)),
        ),
    ] {
        assert!(sent, "{what}: {messages:?}");
    }
}

#[test]
fn a_focus_request_survives_the_replacement_of_its_document() {
    let mut page = Page::new("");
    serve_page(
        &mut page.state,
        &url("https://example.com/next"),
        "<p>next</p>",
    );
    eval(
        page.page(),
        "x.addEventListener('click', () => { window.focus(); location.assign('/next') })",
    );
    let generation = page.page().generation;

    page.click();
    page.turn();

    assert_ne!(
        page.page().generation,
        generation,
        "the document is replaced"
    );
    assert!(page
        .messages()
        .iter()
        .any(|message| matches!(message, ContentToBrowser::FocusWindow)));
}
