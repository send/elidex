//! Cross-origin iframe thread event loop.

use std::convert::Infallible;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, TryRecvError};
use elidex_plugin::{SecurityOrigin, Size};
use elidex_script_session::{HostDriver, WindowRoutes};

use super::types::{BrowserToIframe, FrameAnswer, IframeToBrowser};

use crate::content::user_activation::key_activates;
use crate::content::{frame_clock, DEFAULT_POLL_INTERVAL, FRAME_INTERVAL};
use crate::document_activation::UrlLoadTarget;
use crate::ipc::LocalChannel;
use crate::pipeline::error_document::{error_document, LoadFailure, NavigableFacts};

/// Build a `MouseEventInit` from a `MouseClickEvent`, preserving modifier keys.
///
/// Shared between parent `handle_click` and iframe event routing to avoid
/// divergence in modifier key handling (B3 fix).
pub(in crate::content) fn mouse_event_init_from_click(
    click: &crate::ipc::MouseClickEvent,
) -> elidex_plugin::MouseEventInit {
    elidex_plugin::MouseEventInit {
        client_x: click.client_point.x,
        client_y: click.client_point.y,
        button: i16::from(click.button),
        alt_key: click.mods.alt,
        ctrl_key: click.mods.ctrl,
        meta_key: click.mods.meta,
        shift_key: click.mods.shift,
        ..Default::default()
    }
}

/// Select event types for a mouse click based on button number.
///
/// DOM spec: click fires only for the primary button (button 0);
/// auxclick fires for non-primary buttons (UI Events §3.5).
pub(in crate::content) fn click_event_types(button: u8) -> &'static [&'static str] {
    if button == 0 {
        &["mousedown", "mouseup", "click"]
    } else {
        &["mousedown", "mouseup", "auxclick"]
    }
}

/// How long a visible frame waits for the answer to its request before it paints without one:
/// the longest that a visible parent with nothing to do takes. It finds the request within
/// the poll interval, and its next opportunity is at most a frame interval later.
pub(in crate::content) const FRAME_ANSWER_LIMIT: Duration =
    DEFAULT_POLL_INTERVAL.saturating_add(FRAME_INTERVAL);

/// A cross-origin iframe in its own thread, which owns the full `PipelineResult` (DOM, JS,
/// styles, layout).
pub(in crate::content) struct FrameThread {
    pub(in crate::content) pipeline: crate::PipelineResult,
    channel: LocalChannel<IframeToBrowser, BrowserToIframe>,
    routes: WindowRoutes,
    /// The origin of the parent's document. It is a fact of the frame, not of the document
    /// in it, so it stays here while `pipeline` is replaced. A parent that navigates ends
    /// the thread.
    parent_origin: SecurityOrigin,
    /// When the document was painted last.
    last_frame: Instant,
    /// When the request that has no answer yet went out.
    asked: Option<Instant>,
    /// What the parent holds of this thread (`OutOfProcessIframe::needs_animation_frame`).
    told_wish: bool,
    /// Open while the parent waits for the user and reads nothing.
    parent_waits: Option<Receiver<Infallible>>,
}

impl FrameThread {
    pub(in crate::content) fn new(
        pipeline: crate::PipelineResult,
        channel: LocalChannel<IframeToBrowser, BrowserToIframe>,
        routes: WindowRoutes,
        parent_origin: SecurityOrigin,
    ) -> Self {
        Self {
            pipeline,
            channel,
            routes,
            parent_origin,
            last_frame: frame_clock::now(),
            asked: None,
            told_wish: true,
            parent_waits: None,
        }
    }

    /// Run the event loop until the parent ends the frame.
    pub(super) fn run(mut self) {
        while self.turn(FRAME_INTERVAL).is_continue() {}
        self.pipeline.destroy();
    }

    /// One turn, which waits at most `max_wait` for a message.
    ///
    /// The parent decides when this document has a rendering opportunity: animations are
    /// sampled only with its admission. A change that script made waits for one too,
    /// because a transition starts at the time of the last sample. The thread paints without
    /// an admission, and so without a new sample, when there is nothing to wait for.
    pub(in crate::content) fn turn(&mut self, max_wait: Duration) -> ControlFlow<()> {
        let wait = message_wait(&self.pipeline).min(max_wait);
        let answer = match self.channel.recv_timeout(wait) {
            Ok(message) => self.handle_message(message)?,
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return ControlFlow::Break(()),
        };

        super::turn::run_frame_turn(&mut self.pipeline);

        let now = frame_clock::now();
        if answer == Some(true) {
            // The paint follows in any case.
            let _ = self.pipeline.advance_animation_frame(now);
            self.render_and_send(now);
        } else if now.saturating_duration_since(self.last_frame) >= FRAME_INTERVAL
            && (answer == Some(false) || !self.waits_for_admission(now))
        {
            self.render_and_send(now);
        }

        // After the render, whose style pass can start an animation.
        let wanted = self.pipeline.needs_animation_frame() || self.pipeline.needs_update();
        if self.pipeline.is_visible() && self.asked.is_none() && wanted {
            let request = IframeToBrowser::RequestFrame(self.pipeline.generation);
            self.asked = self.channel.send(request).is_ok().then(frame_clock::now);
        }
        self.tell_wish();
        report_document_load(&mut self.pipeline, &self.channel);
        ControlFlow::Continue(())
    }

    /// Whether a change waits for the answer of the parent.
    fn waits_for_admission(&self, now: Instant) -> bool {
        self.pipeline.is_visible()
            && self.pipeline.needs_update()
            && self
                .asked
                .is_none_or(|asked| now.saturating_duration_since(asked) < FRAME_ANSWER_LIMIT)
    }

    /// Handle a message. Returns the parent's answer to the request of this document, if it
    /// is one. `Break`: the thread ends.
    fn handle_message(&mut self, message: BrowserToIframe) -> ControlFlow<(), Option<bool>> {
        let pipeline = &mut self.pipeline;
        match message {
            BrowserToIframe::BeforeUnload(answer) => answer_before_unload(pipeline, answer),
            BrowserToIframe::Unload => {
                // What a frame's document queues for others has no reader.
                let _ = pipeline.unload();
                return ControlFlow::Break(());
            }
            BrowserToIframe::ParentWaits(end) => self.parent_waits = Some(end),
            BrowserToIframe::Shutdown => return ControlFlow::Break(()),
            BrowserToIframe::Activate { .. } => {}
            BrowserToIframe::VisibilityChanged {
                generation,
                visible,
            } => {
                if generation == pipeline.generation {
                    pipeline.set_visible(visible);
                    pipeline.report_viewport();
                }
            }
            BrowserToIframe::FrameAdmission {
                generation,
                admitted,
            } => {
                if generation == pipeline.generation {
                    self.asked = None;
                    return ControlFlow::Continue(Some(admitted));
                }
            }
            BrowserToIframe::MouseClick(click) => dispatch_click_in_pipeline(pipeline, &click),
            BrowserToIframe::KeyEvent {
                event_type,
                key,
                code,
                repeat,
                mods,
            } => {
                dispatch_key_in_pipeline(pipeline, &event_type, &key, &code, repeat, mods);
            }
            BrowserToIframe::SetViewport(size) => {
                pipeline.set_viewport(size);
                pipeline.report_viewport();
            }
            BrowserToIframe::ConsumeUserActivation => pipeline.consume_user_activation(),
            #[cfg(test)]
            BrowserToIframe::TestTransientActivation(answer) => {
                let _ = answer.send(pipeline.has_transient_activation());
            }
            #[cfg(test)]
            BrowserToIframe::TestWindowMessage { data, origin } => {
                pipeline.runtime.queue_window_message(
                    &data,
                    &origin,
                    elidex_script_session::TargetOrigin::Any,
                );
            }
            BrowserToIframe::Navigate { url, activation } => {
                let replaced = handle_navigate(
                    pipeline,
                    &url,
                    activation,
                    &self.channel,
                    &self.routes,
                    &self.parent_origin,
                    crate::document_activation::prepare_url_for_activation,
                );
                if replaced {
                    self.asked = None;
                }
            }
        }
        ControlFlow::Continue(None)
    }

    /// Render the document as it is now and send the parent the display list, unless the
    /// parent waits for the user. That wait has no limit, and unread lists would pile up. The
    /// first frame after it sends the current one.
    fn render_and_send(&mut self, now: Instant) {
        self.last_frame = now;
        self.pipeline.update_frame();
        self.parent_waits
            .take_if(|end| end.try_recv() != Err(TryRecvError::Empty));
        if self.parent_waits.is_none() {
            send_list(&self.pipeline, &self.channel);
        }
    }

    /// Tell the parent whether the document needs an animation frame, if that is not what
    /// it was told last.
    fn tell_wish(&mut self) {
        let wish = self.pipeline.needs_animation_frame();
        if wish != self.told_wish {
            self.told_wish = wish;
            let _ = self
                .channel
                .send(IframeToBrowser::WantsAnimationFrame(wish));
        }
    }
}

/// Fire `beforeunload` and answer. A document that wants a prompt pauses its event loop
/// (HTML §7.4.2.4 *steps to fire beforeunload* step 6.4.1): this returns when the parent
/// drops the end that it got with the answer.
fn answer_before_unload(
    pipeline: &mut crate::PipelineResult,
    answer: crossbeam_channel::Sender<FrameAnswer>,
) {
    if pipeline.fire_beforeunload() {
        let (end, held) = crossbeam_channel::bounded(0);
        let _ = answer.send(FrameAnswer::WantsPrompt(end));
        // An answer that the parent never reads lives as long as its channel, and with it the
        // end that holds this thread.
        drop(answer);
        let _ = held.recv();
    } else {
        let _ = answer.send(FrameAnswer::Continue);
    }
}

/// Send the parent the document's display list.
fn send_list(
    pipeline: &crate::PipelineResult,
    channel: &LocalChannel<IframeToBrowser, BrowserToIframe>,
) {
    let _ = channel.send(IframeToBrowser::Picture(elidex_render::PictureUpdate {
        page: Some(pipeline.display_list.clone()),
        ..elidex_render::PictureUpdate::default()
    }));
}

/// How long the loop waits for a message: until the next timer is due.
fn message_wait(pipeline: &crate::PipelineResult) -> Duration {
    pipeline
        .runtime
        .next_timer_deadline()
        .map_or(DEFAULT_POLL_INTERVAL, |deadline| {
            deadline
                .saturating_duration_since(Instant::now())
                .max(Duration::from_millis(1))
        })
}

// ---------------------------------------------------------------------------
// Internal dispatch helpers
// ---------------------------------------------------------------------------

pub(in crate::content) fn dispatch_click_in_pipeline(
    pipeline: &mut crate::PipelineResult,
    click: &crate::ipc::MouseClickEvent,
) {
    let Some(hit) = pipeline.hit_test(click.point) else {
        return;
    };
    let target = hit.target.entity();
    pipeline.notify_user_activation();
    let mouse_init = mouse_event_init_from_click(click);
    for &event_type in click_event_types(click.button) {
        let mut event = elidex_script_session::DispatchEvent::new_composed(event_type, target);
        if event_type == "auxclick" {
            event.cancelable = false;
        }
        if event_type == "click" {
            elidex_form::click_dirties_checkedness(&mut pipeline.dom, target);
        }
        event.payload = elidex_plugin::EventPayload::Mouse(mouse_init.clone());
        let prevented = pipeline.dispatch_event(&mut event);
        if event_type == "mousedown"
            && crate::content::caret::follows_mousedown(pipeline, target, prevented)
        {
            crate::content::caret::place_on_mousedown(pipeline, &hit, click);
            // The frame owns its own `EcsDom`, so it moves its focus itself, in the
            // order of the parent's `handle_click` (a non-focusable target blurs the
            // current focus inside `set_focus`).
            crate::content::focus::set_focus(pipeline, target);
        }
    }
}

pub(in crate::content) fn dispatch_key_in_pipeline(
    pipeline: &mut crate::PipelineResult,
    event_type: &str,
    key: &str,
    code: &str,
    repeat: bool,
    mods: crate::ipc::ModifierState,
) {
    if key_activates(event_type, key, mods) {
        pipeline.notify_user_activation();
    }
    let init = elidex_plugin::KeyboardEventInit {
        key: key.to_string(),
        code: code.to_string(),
        repeat,
        alt_key: mods.alt,
        ctrl_key: mods.ctrl,
        meta_key: mods.meta,
        shift_key: mods.shift,
        ..Default::default()
    };
    pipeline.dispatch_key_event(event_type, init);
}

/// Handle Navigate in OOP iframe: rebuild pipeline, applying sandbox origin (B1 fix).
///
/// If the build fails, or the response refuses framing by a document of
/// `parent_origin`, the frame shows an [`error_document`] (HTML §7.4.5). Either
/// way the new document replaces the old one and has a new generation. If the
/// answer makes no document, the old one stays and nothing is reported. Returns whether
/// the document was replaced.
pub(in crate::content) fn handle_navigate<P: FnOnce() -> crate::PipelineResult>(
    pipeline: &mut crate::PipelineResult,
    url: &url::Url,
    activation: crate::DocumentActivation,
    channel: &LocalChannel<IframeToBrowser, BrowserToIframe>,
    routes: &WindowRoutes,
    parent_origin: &SecurityOrigin,
    prepare: impl FnOnce(
        &url::Url,
        Size,
        crate::DocumentActivation,
        UrlLoadTarget,
        Option<std::sync::Arc<elidex_storage_core::WebStorageManager>>,
    ) -> Result<Option<P>, elidex_navigation::LoadError>,
) -> bool {
    // Rebuild at the iframe's current box (tracked in `pipeline.viewport` via
    // SetViewport), not DEFAULT — consistent with the top-level navigation fix (C1).
    let viewport = pipeline.viewport;
    // Carry the frame's *persistent* security state from the old pipeline into
    // the re-build — these are properties of the browsing context / frame, not
    // of the retired document, so they survive the navigation:
    //   - sandbox flags: the `<iframe sandbox>` attribute governs the context
    //     (a sandboxed iframe without allow-same-origin stays opaque);
    //   - credentialless: a credentialless context keeps its opaque origin
    //     across navigations (F-c) — hardcoding `false` here regained a tuple
    //     origin on navigation;
    //   - depth: a property of the frame's position;
    //   - referrer: `document.referrer`, computed from the parent's referrer
    //     source when the frame was loaded and unchanged by a same-frame
    //     navigation. The referrer source of the new document's own requests is
    //     its URL: it is not a `srcdoc` document;
    //   - top-level creation URL: that of the old Document.
    // The origin itself is NOT precomputed here: it must derive from the
    // POST-redirect `loaded.url`, which only `prepare_url_with_handle` knows
    // after resolving the fetch (F-a). Passing [`crate::PreEvalFrameInputs`]
    // defers that derivation to the builder, which then installs the resulting
    // [`crate::PreEvalFrameState`] at the pre-eval chokepoint so the navigated
    // document's *initial* scripts already observe the final origin — where
    // previously this re-build precomputed the origin from the *requested* URL
    // (mis-attributing redirected loads) and installed after the scripts ran.
    let document_url = pipeline
        .runtime
        .current_url()
        .unwrap_or_else(elidex_ecs::about_blank_url);
    let top_level_creation_url =
        elidex_dom_api::top_level_creation_url(&pipeline.dom, pipeline.document, &document_url);
    let inputs = crate::PreEvalFrameInputs {
        sandbox_flags: pipeline.runtime.sandbox_flags(),
        credentialless: pipeline.credentialless,
        iframe_depth: pipeline.runtime.iframe_depth(),
        referrer: pipeline.referrer.clone(),
        top_level_creation_url: Some(top_level_creation_url),
        parent_origin: parent_origin.clone(),
    };
    // KNOWN-INCOMPLETE (slot #11-oop-iframe-navigate-completeness — a new carve;
    // ledger registration is a landing deliverable). This `Navigate` path has NO
    // production sender today (nothing sends `BrowserToIframe::Navigate` yet), so
    // both gaps below are latent, not live:
    //   (a) referrer: `inputs.referrer` carries the INITIAL parent referrer
    //       (`bridge.referrer()`) across the frame's OWN navigation. A real
    //       in-frame navigation should instead source the referrer from the
    //       frame's PREVIOUS document URL (per-navigation referrer chain,
    //       HTML §7.4.2 Navigation),
    //       not the embedder's original referrer.
    //   (b) cookies: `prepare_url_for_activation` spawns a fresh standalone broker
    //       with an EMPTY cookie jar (relocated verbatim, pre-existing) — a real
    //       navigation must hand off the frame's existing cookie jar / network
    //       handle instead of starting cookie-less.
    // Neither is fixed here: referrer-chain tracking + per-navigation cookie-jar
    // handoff are out of scope until a production Navigate sender exists.
    let activation = activation.after_publication();
    let target = UrlLoadTarget::Framed(Box::new(inputs.clone()));
    // The navigation goes on whatever the document answers.
    let _ = pipeline.fire_beforeunload();
    // The new document also keeps Web Storage in its own VM.
    let Some(outcome) = prepare(url, viewport, activation, target, None).transpose() else {
        return false;
    };
    // What a frame's document queues for others has no reader.
    let _ = pipeline.unload();
    let mut new_pipeline = match outcome {
        Ok(publish) => publish(),
        Err(e) => {
            eprintln!(
                "OOP iframe navigate to {} failed: {e}",
                elidex_net::display_url(url)
            );
            let (input, failure) =
                crate::DocumentInput::issue(pipeline.navigation_source(), LoadFailure::from(&e));
            let retry = failure
                .is_err()
                .then(|| pipeline.navigation_source().clone());
            let mut document = error_document(
                NavigableFacts {
                    sandbox_flags: inputs.sandbox_flags,
                    credentialless: inputs.credentialless,
                    iframe_depth: inputs.iframe_depth,
                    referrer: inputs.referrer,
                    top_level_creation_url: inputs.top_level_creation_url,
                },
                failure.unwrap_or(LoadFailure::NoResponse),
                url.host_str(),
                &pipeline.font_db,
                input,
                pipeline.registry.clone(),
                pipeline.cookie_jar.clone(),
                viewport,
                pipeline.device_facts,
                activation,
            );
            // The broker behind its handle, a sibling of the old document's.
            document.retry_source = retry;
            document.broker_keepalive = pipeline.broker_keepalive.take();
            document
        }
    };
    new_pipeline.transition_generation = pipeline.transition_generation.clone();
    *pipeline = new_pipeline;
    pipeline.runtime.install_window_routes(routes.clone());
    pipeline.run_initial_scripts();
    send_list(pipeline, channel);
    pipeline.parent_load = Some(pipeline.generation);
    true
}

pub(in crate::content) fn report_document_load(
    page: &mut crate::PipelineResult,
    channel: &LocalChannel<IframeToBrowser, BrowserToIframe>,
) {
    if let Some(generation) = page.take_parent_load() {
        let _ = channel.send(IframeToBrowser::DocumentLoaded(generation));
    }
}
