//! How long one turn takes when nothing, the page, a frame or the scroll position has
//! changed. A measurement: run it by name in the release profile. The rows are those of
//! `docs/plans/2026-12-frame-display-lists-pr3-document-updates.md` §8.
//!
//! `TURN_ROW` selects the rows that begin with its value, and `TURN_COUNT` sets the number
//! of turns. The instructions of one turn are the difference of two counts.

use std::time::{Duration, Instant};

use elidex_plugin::{Point, Vector};

use super::super::{pump_turn_within, ContentState};
use crate::content::iframe::IframeHandle;
use crate::content::message_dispatch::handle_message;
use crate::content::test_support::{base, build_test_content_state_with_url, eval, iframe_entity};
use crate::ipc::{BrowserToContent, ModifierState, MouseClickEvent};

const STYLE: &str = "<style>body { margin: 0 } iframe { display: block; border: 0 }
    .b { margin: 1px; padding: 2px; border: 1px solid black; background: silver }</style>";

fn blocks(count: usize) -> String {
    "<div class=b>x</div>".repeat(count)
}

struct Page {
    state: ContentState,
    last_frame: Instant,
    // Keeps the channel open.
    browser: crate::content::test_support::Browser,
}

impl Page {
    fn new(body: &str) -> Self {
        let html = format!("{STYLE}<body>{body}");
        let (state, browser) = build_test_content_state_with_url(&html, base());
        let mut page = Self {
            state,
            last_frame: Instant::now(),
            browser,
        };
        for _ in 0..5 {
            page.turn();
        }
        page
    }

    fn turn(&mut self) {
        let turn = pump_turn_within(&mut self.state, &mut self.last_frame, Duration::ZERO);
        assert!(turn.is_continue());
        while self.browser.try_recv().is_ok() {}
    }

    fn send(&mut self, message: BrowserToContent) {
        assert!(handle_message(message, &mut self.state));
    }

    fn in_frame(&mut self, script: &str) {
        let entity = iframe_entity(&self.state);
        let entry = self.state.iframes.get_mut(entity).unwrap();
        let IframeHandle::InProcess(frame) = &mut entry.handle else {
            panic!("a frame of this thread");
        };
        eval(&mut frame.pipeline, script);
    }
}

fn row(
    name: &str,
    count: usize,
    page: impl FnOnce() -> Page,
    mut act: impl FnMut(&mut Page, usize),
) {
    let wanted = std::env::var("TURN_ROW").unwrap_or_default();
    if !name.starts_with(&wanted) {
        return;
    }
    let count = std::env::var("TURN_COUNT").map_or(count, |n| n.parse().unwrap());
    let mut page = page();
    let start = Instant::now();
    for n in 0..count {
        act(&mut page, n);
        page.turn();
    }
    let turns = u32::try_from(count).unwrap();
    let time = start.elapsed().as_secs_f64() * 1e6 / f64::from(turns);
    eprintln!("{name}: {time:.2} us a turn, {count} turns");
}

/// A timer that changes the text of `t` in every turn: it is set again each time, and one
/// turn of these pages takes longer than the 4 ms that nested timers wait.
const TICKING: &str = "let n = 0;
    (function tick() {
        document.getElementById('t').textContent = n++;
        setTimeout(tick, 0);
    })();";

fn click(y: f32) -> BrowserToContent {
    let point = Point::new(5., y);
    BrowserToContent::MouseClick(MouseClickEvent {
        point,
        client_point: point.to_f64(),
        button: 0,
        mods: ModifierState::default(),
        placement_seq: 0,
    })
}

#[test]
#[ignore = "a measurement"]
fn turn_timing() {
    let with_frame = || {
        let frame = format!("{STYLE}<body><p id=t>x</p>{}", blocks(2_000));
        Page::new(&format!(
            "<iframe srcdoc='{frame}'></iframe><p id=t>x</p>{}",
            blocks(2_000)
        ))
    };
    let observed = |targets: usize| {
        let mut page = Page::new(&blocks(2_000));
        eval(
            &mut page.state.pipeline,
            &format!(
                "const watched = [...document.querySelectorAll('.b')].slice(0, {targets});
                 const size = new ResizeObserver(() => {{}});
                 const sight = new IntersectionObserver(() => {{}});
                 for (const b of watched) {{ size.observe(b); sight.observe(b); }}"
            ),
        );
        for _ in 0..5 {
            page.turn();
        }
        page
    };

    let ticking_frame = || {
        let mut page = with_frame();
        page.in_frame(TICKING);
        page
    };
    let ticking_page = || {
        let mut page = with_frame();
        eval(&mut page.state.pipeline, TICKING);
        page
    };
    row("timer-in-frame", 40, ticking_frame, |_, _| {});
    row("timer-in-page", 40, ticking_page, |_, _| {});
    row("click-in-page", 40, with_frame, |page, _| {
        page.send(click(200.));
    });
    row("click-in-frame", 40, with_frame, |page, _| {
        page.send(click(50.));
    });
    row("idle-0-targets", 20_000, || observed(0), |_, _| {});
    row("idle-1000-targets", 2_000, || observed(1_000), |_, _| {});
    let hundred = || Page::new(&"<iframe></iframe>".repeat(100));
    row("idle-100-frames", 1_000, hundred, |_, _| {});
    for targets in [0, 1_000] {
        let name = format!("wheel-{targets}-targets");
        row(
            &name,
            200,
            || observed(targets),
            |page, n| {
                let delta = if n % 2 == 0 { 50. } else { -50. };
                page.send(BrowserToContent::MouseWheel {
                    delta: Vector::new(0., delta),
                    point: Point::new(5., 5.),
                    placement_seq: 0,
                });
            },
        );
    }
}
