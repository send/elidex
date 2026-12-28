//! Repaint scheduling for the shell's single egui viewport.

use std::time::{Duration, Instant};

use winit::event::WindowEvent;
use winit::event_loop::ControlFlow;

const SURFACE_RETRY_DELAY: Duration = Duration::from_millis(100);

/// egui-winit 0.34 also sets repaint on RedrawRequested. That frame is
/// already being serviced. Only its output can ask for another egui frame.
/// It sets repaint on a window move too, which changes nothing drawn.
pub(super) fn request_from_event(event: &WindowEvent, repaint: bool) -> bool {
    repaint
        && !matches!(
            event,
            WindowEvent::RedrawRequested | WindowEvent::Occluded(_) | WindowEvent::Moved(_)
        )
}

#[derive(Default)]
pub(super) struct Repaint {
    deadline: Option<Instant>,
    occluded: bool,
}

impl Repaint {
    pub(super) fn after_messages(&self, changed: bool, request: impl FnOnce()) {
        if changed && !self.occluded {
            request();
        }
    }

    /// Wake on exposure even when inline mode has no interactive chrome.
    pub(super) fn set_occluded(&mut self, hidden: bool) -> bool {
        self.occluded = hidden;
        self.deadline = None;
        !hidden
    }

    /// A redraw services the old deadline even if surface acquisition fails.
    pub(super) fn begin_frame(&mut self) -> bool {
        self.deadline = None;
        !self.occluded
    }

    pub(super) fn retry_timeout(&mut self, now: Instant) {
        self.deadline = now.checked_add(SURFACE_RETRY_DELAY);
    }

    /// Each pass replaces the root viewport's previous request. An earlier
    /// input or content wake may have serviced it before the timer fired.
    pub(super) fn after_frame(&mut self, output: &egui::FullOutput, now: Instant) {
        self.deadline = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|viewport| viewport.repaint_delay)
            .filter(|&delay| delay != Duration::MAX)
            .and_then(|delay| now.checked_add(delay));
    }

    pub(super) fn before_wait(&mut self, now: Instant, request: impl FnOnce()) -> ControlFlow {
        if let Some(deadline) = self.deadline {
            if deadline > now {
                return ControlFlow::WaitUntil(deadline);
            }
            self.deadline = None;
            request();
        }
        ControlFlow::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_window_stops_after_egui_settles() {
        let ctx = egui::Context::default();
        let mut repaint = Repaint::default();
        let now = Instant::now();
        for _ in 0..8 {
            let mut next = request_from_event(&WindowEvent::RedrawRequested, true);
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.label("Idle");
            });
            repaint.after_frame(&output, now);
            assert_eq!(repaint.before_wait(now, || next = true), ControlFlow::Wait);
            if !next {
                return;
            }
        }
        panic!("a static viewport kept requesting redraws");
    }

    #[test]
    fn input_repaint_is_independent_of_frame_deadline() {
        let event = WindowEvent::Focused(true);
        assert!(request_from_event(&event, true));
        assert!(!request_from_event(&event, false));
        assert!(!request_from_event(&WindowEvent::RedrawRequested, true));
        let moved = WindowEvent::Moved(winit::dpi::PhysicalPosition::new(1, 2));
        assert!(!request_from_event(&moved, true));
    }

    #[test]
    fn hidden_surface_cancels_retry_and_exposure_wakes_it() {
        let mut repaint = Repaint::default();
        let now = Instant::now();
        repaint.retry_timeout(now);
        assert!(
            matches!(repaint.before_wait(now, || panic!("immediate retry")),ControlFlow::WaitUntil(at) if at>now)
        );
        assert!(!repaint.set_occluded(true));
        assert!(!request_from_event(&WindowEvent::Occluded(true), true));
        assert!(!repaint.begin_frame());
        assert_eq!(
            repaint.before_wait(now + Duration::from_secs(1), || panic!("hidden retry")),
            ControlFlow::Wait
        );
        assert!(repaint.set_occluded(false));
        assert!(repaint.begin_frame());
        // A surface-only Occluded result has no next deadline, but must
        // not latch the hidden flag on platforms without winit Occluded.
        assert_eq!(
            repaint.before_wait(now, || panic!("surface retry")),
            ControlFlow::Wait
        );
        assert!(repaint.begin_frame());
    }

    #[test]
    fn root_deadline_wakes_once_and_a_new_frame_can_cancel_it() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        let mut repaint = Repaint::default();
        let now = Instant::now();
        let delay = Duration::from_millis(250);
        let mut requests = 0;
        for (after, expected) in [(Duration::ZERO, 1), (delay, 2)] {
            output
                .viewport_output
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .repaint_delay = after;
            repaint.after_frame(&output, now);
            if !after.is_zero() {
                assert_eq!(
                    repaint.before_wait(now, || panic!("early redraw")),
                    ControlFlow::WaitUntil(now + delay)
                );
            }
            assert_eq!(
                repaint.before_wait(now + after, || requests += 1),
                ControlFlow::Wait
            );
            assert_eq!(
                repaint.before_wait(now + after, || requests += 1),
                ControlFlow::Wait
            );
            assert_eq!(requests, expected);
        }
        repaint.after_frame(&output, now);
        output
            .viewport_output
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .repaint_delay = Duration::MAX;
        repaint.after_frame(&output, now);
        assert_eq!(
            repaint.before_wait(now + delay, || panic!("stale redraw")),
            ControlFlow::Wait
        );
    }

    #[test]
    fn exposure_presents_only_the_latest_pending_display_list() {
        use crate::app::{
            tab::TabManager,
            test_support::{app_at, base},
        };
        use crate::ipc::{channel_pair, BrowserToContent, ContentToBrowser};
        let mut app = app_at(
            "<div style='background:red;width:50px;height:50px'></div>",
            base(),
        );
        let latest = app.interactive.take().unwrap().pipeline.display_list;
        let expected = latest.len();
        assert!(expected > 0);
        let (browser, content) = channel_pair::<BrowserToContent, ContentToBrowser>();
        let mut tabs = TabManager::new();
        tabs.create_tab(
            browser,
            std::thread::spawn(|| {}),
            crate::chrome::ChromeState::new(None),
            String::new(),
            elidex_net::broker::NetworkHandle::disconnected().family(),
        );
        app.tab_manager = Some(tabs);
        let mut repaint = Repaint::default();
        assert!(!repaint.set_occluded(true));
        let mut presented = Vec::new();
        for frame in [std::sync::Arc::default(), latest] {
            content
                .send(ContentToBrowser::Picture(elidex_render::PictureUpdate {
                    page: Some(frame),
                    ..elidex_render::PictureUpdate::default()
                }))
                .unwrap();
            app.drain_content_messages();
            assert!(!repaint.begin_frame());
        }
        if repaint.set_occluded(false) && repaint.begin_frame() {
            presented.push(
                app.tab_manager
                    .as_ref()
                    .unwrap()
                    .active_tab()
                    .unwrap()
                    .picture
                    .page()
                    .len(),
            );
        }
        assert_eq!(
            repaint.before_wait(Instant::now(), || panic!("duplicate frame")),
            ControlFlow::Wait
        );
        assert_eq!(presented, [expected]);
        app.tab_manager.take().unwrap().shutdown_all();
    }
}
