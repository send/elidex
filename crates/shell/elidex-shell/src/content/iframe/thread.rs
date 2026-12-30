//! Cross-origin iframe thread event loop.

use std::convert::Infallible;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, TryRecvError};
use elidex_plugin::{SecurityOrigin, Size};
use elidex_script_session::HostDriver;

use super::types::{BrowserToIframe, FrameAnswer, IframeToBrowser};

use crate::content::user_activation::key_activates;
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

/// Event loop for a cross-origin iframe running in its own thread.
///
/// Processes `BrowserToIframe` messages and sends `IframeToBrowser` responses.
/// The thread owns the full `PipelineResult` (DOM, JS, styles, layout).
///
/// `parent_origin` is the origin of the parent's document. It is a fact of the
/// frame, not of the document in it, so it stays here while `pipeline` is replaced.
/// A parent that navigates ends the thread.
pub(super) fn iframe_thread_main(
    mut pipeline: crate::PipelineResult,
    channel: &LocalChannel<IframeToBrowser, BrowserToIframe>,
    mut system_visible: bool,
    routes: &elidex_script_session::WindowRoutes,
    parent_origin: &SecurityOrigin,
) {
    let mut last_frame = Instant::now();
    let mut awaiting_frame = false;
    // What the parent holds of a new thread (`OutOfProcessIframe::needs_animation_frame`).
    let mut told_wish = true;
    let frame_interval = Duration::from_millis(16);
    // Open while the parent waits for the user and reads nothing.
    let mut parent_waits = None;

    loop {
        match channel.recv_timeout(message_wait(&pipeline).min(frame_interval)) {
            Ok(msg) => match msg {
                BrowserToIframe::BeforeUnload(answer) => {
                    answer_before_unload(&mut pipeline, answer);
                }
                BrowserToIframe::Unload => {
                    // What a frame's document queues for others has no reader.
                    let _ = pipeline.unload();
                    break;
                }
                BrowserToIframe::ParentWaits(end) => parent_waits = Some(end),
                BrowserToIframe::Shutdown => break,
                BrowserToIframe::Activate { .. } => {}
                BrowserToIframe::VisibilityChanged {
                    generation,
                    visible,
                } => {
                    if generation == pipeline.generation {
                        system_visible = visible;
                        pipeline.set_visible(visible);
                        pipeline.report_viewport();
                    }
                }
                BrowserToIframe::FrameAdmission {
                    generation,
                    admitted,
                } => {
                    if generation == pipeline.generation {
                        awaiting_frame = false;
                        if admitted {
                            pipeline.advance_animation_frame(Instant::now());
                        }
                    }
                }
                BrowserToIframe::MouseClick(click) => {
                    dispatch_click_in_pipeline(&mut pipeline, &click);
                }
                BrowserToIframe::KeyEvent {
                    event_type,
                    key,
                    code,
                    repeat,
                    mods,
                } => {
                    dispatch_key_in_pipeline(&mut pipeline, &event_type, &key, &code, repeat, mods);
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
                        &mut pipeline,
                        &url,
                        activation,
                        channel,
                        routes,
                        parent_origin,
                        crate::document_activation::prepare_url_for_activation,
                    );
                    if replaced {
                        awaiting_frame = false;
                        system_visible = activation.visible;
                    }
                }
            },
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        }

        // Frame tick: one turn of the document. Whether it needs a render is not
        // asked: the block below renders at every frame interval.
        let now = Instant::now();
        super::turn::run_frame_turn(&mut pipeline);

        // Re-render and send updated display list.
        if now.duration_since(last_frame) >= frame_interval {
            last_frame = now;
            if system_visible && !awaiting_frame && pipeline.needs_animation_frame() {
                awaiting_frame = request_frame(&pipeline, channel);
            }
            render_and_send(&mut pipeline, channel, &mut parent_waits);
        }

        // After the render, whose style pass can start an animation.
        tell_wish(&pipeline, channel, &mut told_wish);
    }
    pipeline.destroy();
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

/// Ask the parent for an animation frame. Returns whether an answer can come.
fn request_frame(
    pipeline: &crate::PipelineResult,
    channel: &LocalChannel<IframeToBrowser, BrowserToIframe>,
) -> bool {
    let request = IframeToBrowser::RequestFrame(pipeline.generation);
    channel.send(request).is_ok()
}

/// Render what the tasks changed and send the parent the display list, unless the parent
/// waits for the user. That wait has no limit, and unread lists would pile up. The first
/// frame after it sends the current one.
fn render_and_send(
    pipeline: &mut crate::PipelineResult,
    channel: &LocalChannel<IframeToBrowser, BrowserToIframe>,
    parent_waits: &mut Option<Receiver<Infallible>>,
) {
    pipeline.update_frame();
    parent_waits.take_if(|end| end.try_recv() != Err(TryRecvError::Empty));
    if parent_waits.is_none() {
        send_list(pipeline, channel);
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

/// Tell the parent whether the document needs an animation frame, if that is not what
/// it was told last.
fn tell_wish(
    pipeline: &crate::PipelineResult,
    channel: &LocalChannel<IframeToBrowser, BrowserToIframe>,
    told: &mut bool,
) {
    let wish = pipeline.needs_animation_frame();
    if wish != *told {
        *told = wish;
        let _ = channel.send(IframeToBrowser::WantsAnimationFrame(wish));
    }
}

/// How long the loop waits for a message: until the next timer is due.
fn message_wait(pipeline: &crate::PipelineResult) -> Duration {
    pipeline
        .runtime
        .next_timer_deadline()
        .map_or(Duration::from_millis(100), |deadline| {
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
    let query = elidex_layout::HitTestQuery {
        point: click.point,
        scroll: elidex_plugin::Vector::<f32>::ZERO,
    };
    let Some(hit) = pipeline.hit_test(&query) else {
        return;
    };
    pipeline.notify_user_activation();
    let mouse_init = mouse_event_init_from_click(click);
    for &event_type in click_event_types(click.button) {
        let mut event = elidex_script_session::DispatchEvent::new_composed(event_type, hit.entity);
        if event_type == "auxclick" {
            event.cancelable = false;
        }
        if event_type == "click" {
            elidex_form::click_dirties_checkedness(&mut pipeline.dom, hit.entity);
        }
        event.payload = elidex_plugin::EventPayload::Mouse(mouse_init.clone());
        let prevented = pipeline.dispatch_event(&mut event);
        if event_type == "mousedown"
            && crate::content::caret::follows_mousedown(pipeline, hit.entity, prevented)
        {
            crate::content::caret::place_on_mousedown(pipeline, &hit, click);
            // The frame owns its own `EcsDom`, so it moves its focus itself, in the
            // order of the parent's `handle_click` (a non-focusable target blurs the
            // current focus inside `set_focus`).
            crate::content::focus::set_focus(pipeline, hit.entity);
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
    routes: &elidex_script_session::WindowRoutes,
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
                pipeline.font_db.clone(),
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
    let _ = channel.send(IframeToBrowser::DocumentLoaded(pipeline.generation));
    true
}
