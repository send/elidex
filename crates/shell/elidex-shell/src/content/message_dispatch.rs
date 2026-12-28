//! Content thread `BrowserToContent` message dispatch.
//!
//! Carved from `content/event_loop.rs` at the message-dispatch cohesion seam
//! (touch-time 1000-line split, Codex PR#469 R15): the big `handle_message`
//! `BrowserToContent` dispatcher + its `handle_message_public` re-dispatch wrapper,
//! the chrome Back/Forward traversal (`chrome_traverse` / `ChromeTraversal`), and the
//! two input-guard helpers that ONLY serve the dispatcher (`input_placement_stale` /
//! `apply_device_facts`). The sibling `content/event_loop.rs` keeps the
//! event-loop-turn machinery (`run_event_loop` / `pump_turn`). Behavior-neutral move
//! (no logic change).

use elidex_api_sw::SwClientUpdate;
use elidex_script_session::HostDriver;

use crate::ipc::{BrowserToContent, ContentToBrowser};

use super::unload_prompt::{UnloadReason, UnloadScope};
use super::{dispatch_storage_event, event_handlers, ime, navigation, scroll, ContentState};

/// Whether a coordinate-bearing input event mapped against `placement_seq` is stale:
/// the browser hit-mapped its coordinates against a viewport the build/runtime has
/// since **superseded** (its seq is below the high-water mark `applied_viewport_seq`).
/// This happens when a resize lands during a blocking load, input is sent against that
/// resize's placement, then a newer resize (or the build) advances the mark past it —
/// the `SetViewport` staleness guard drops the intermediate resize, so its coordinates
/// no longer match any applied layout. Such input is dropped rather than hit-tested
/// against the current layout (which would target the wrong element). The input half
/// of the `ViewportCell` seq reconciliation (plan-memo §10), completing the
/// `SetViewport` viewport-staleness guard above; see `BrowserToContent::MouseMove`.
fn input_placement_stale(placement_seq: u64, state: &ContentState) -> bool {
    placement_seq < state.applied_viewport_seq
}

/// Apply the device facts carried by a delivery, guarded by the `facts_seq`
/// high-water mark — the facts analog of the `SetViewport` `seq` guard. A new
/// window geometry goes to the engine at once. Returns `true` iff the facts were
/// **fresh and changed dppx or `prefers-color-scheme`**, so the caller must
/// re-evaluate media queries and repaint; `false` for a stale delivery, an
/// unchanged one and a change of the geometry alone.
///
/// Two guards, mirroring `SetViewport`'s pair:
/// - **Staleness** (`facts_seq ≤ applied_facts_seq`): an older change already
///   folded into the facts the build read from the cell. Re-applying would flash the
///   document backward (and fire a spurious MQL `change`) before a later queued fact
///   restores the latest. The value-guard cannot catch this — an older fact that
///   *differs* from the freshly-seeded bridge passes it.
/// - **Value-guard**: a construction-seeded tab's resume-time fan-out repeats facts it
///   was born with; only a real change of dppx or color-scheme needs a re-eval.
///
/// The high-water mark advances on **any** fresh generation (even a value-unchanged one)
/// so a later equal-`facts_seq` delivery is correctly judged stale (the `SetViewport`
/// seq-bookkeeping discipline). Shared by the `SetDeviceFacts` arm (facts-only frame) and
/// the `SetViewport` arm (which carries the settled facts so a frame changing both size
/// and facts applies them atomically — one re-eval, no intermediate; C3 R2).
fn apply_device_facts(
    state: &mut ContentState,
    color_scheme: elidex_css::media::ColorScheme,
    dppx: f64,
    facts_seq: u64,
    geometry: elidex_script_session::WindowGeometry,
) -> bool {
    if facts_seq <= state.applied_facts_seq {
        return false;
    }
    state.applied_facts_seq = facts_seq;
    // Before any event this delivery fires, so that its listeners read it.
    if geometry != state.pipeline.device_facts.geometry {
        state.pipeline.device_facts.geometry = geometry;
        state.pipeline.runtime.set_window_geometry(geometry);
    }
    // Value-guard against the shell-owned facts SoT (B20 — the getterless VM can no
    // longer answer). On a real change, fold the new values into `state.pipeline.device_facts`
    // so the caller's `set_media_environment` push reads them; that VM push +
    // MQL re-eval happen in the arms, not here.
    if dppx != state.pipeline.device_facts.dppx
        || color_scheme != state.pipeline.device_facts.color_scheme
    {
        state.pipeline.device_facts.dppx = dppx;
        state.pipeline.device_facts.color_scheme = color_scheme;
        true
    } else {
        false
    }
}

/// Handle a single message. Returns `false` if it ended the document: a `Shutdown`, or a
/// `Close` that the user did not refuse.
///
/// Also exposed as `handle_message_public` for re-dispatch from navigation.rs.
#[allow(clippy::too_many_lines)]
pub(super) fn handle_message_public(msg: BrowserToContent, state: &mut ContentState) -> bool {
    handle_message(msg, state)
}

#[allow(clippy::too_many_lines)]
pub(super) fn handle_message(msg: BrowserToContent, state: &mut ContentState) -> bool {
    match msg {
        BrowserToContent::Close | BrowserToContent::Shutdown => {
            // HTML §7.3.1.6 *definitely close a top-level traversable*: check over the
            // documents (step 2), then unload the frames and the document (step 3). The
            // held frame threads go on before the unload, which waits for their end.
            let reason = match msg {
                BrowserToContent::Close => UnloadReason::Close,
                _ => UnloadReason::ForcedEnd,
            };
            if !state.may_unload(UnloadScope::WithFrames, reason) {
                return true;
            }
            let queued = state
                .pipeline
                .unload_with_frames(|page| super::iframe::unload_frames(&mut state.iframes, page));
            super::event_loop::send_queued_for_others(state, queued);
            // No turn follows that would write `localStorage` to disk.
            state.web_storage.flush_dirty();
            return false;
        }

        BrowserToContent::Navigate(url) => {
            if !crate::app::navigation::nav_scheme_allowed(&url) {
                return true;
            }
            navigation::handle_navigate(state, &url, navigation::HistoryCursorOp::Push, None);
        }

        BrowserToContent::MouseClick(ref click) => {
            if input_placement_stale(click.placement_seq, state) {
                return true;
            }
            event_handlers::handle_click(state, click);
        }

        BrowserToContent::MouseRelease { button: _ } => {
            event_handlers::handle_mouse_release(state);
        }

        BrowserToContent::MouseMove {
            point,
            placement_seq,
            ..
        } => {
            if input_placement_stale(placement_seq, state) {
                return true;
            }
            event_handlers::handle_mouse_move(state, point);
        }

        BrowserToContent::CursorLeft => {
            event_handlers::handle_cursor_left(state);
        }

        BrowserToContent::KeyDown {
            ref key,
            ref code,
            repeat,
            mods,
        } => {
            event_handlers::handle_key(state, "keydown", key, code, repeat, mods);
        }

        BrowserToContent::KeyUp {
            ref key,
            ref code,
            repeat,
            mods,
        } => {
            event_handlers::handle_key(state, "keyup", key, code, repeat, mods);
        }

        BrowserToContent::SetViewport {
            width,
            height,
            seq,
            color_scheme,
            dppx,
            facts_seq,
            geometry,
        } => {
            // Reconcile this FIFO delivery with the build's cell-read (the `ViewportCell`
            // high-water mark), then with CSSOM View. Size and device facts are applied
            // from this **one** message, each by its own staleness guard, then a **single**
            // re-eval reflects both — so a DPI move that alters the logical size *and* the
            // facts never produces an inconsistent new-size + old-facts intermediate MQL
            // fire (C3 R2; the producer puts the facts here, not in a separate
            // `SetDeviceFacts`, precisely when both change in a frame).
            //
            // (i) Size staleness: drop any size whose `seq` is `≤` the seq the current
            // document built at (or last applied) — an intermediate resize already folded
            // into the size the build read; re-applying would flash backward. **Unlike
            // facts, this returns** (the whole delivery's size half is moot), but the
            // facts half rides its own `facts_seq` and the producer only co-delivers facts
            // with a *fresh* size, so a stale-seq `SetViewport` carries no fresh facts.
            if seq <= state.applied_viewport_seq {
                return true;
            }
            // (ii) Advance the size high-water mark on a *fresh* seq **unconditionally** —
            // even when the size is unchanged below — so a later equal-seq delivery is
            // correctly judged stale. Seq bookkeeping and resize-event firing (CSSOM View
            // §13.1) are orthogonal; collapsing them would leave the mark behind on a
            // seq-newer/value-same delivery.
            state.applied_viewport_seq = seq;

            // (iii) Apply the carried device facts (the `facts_seq` staleness + value
            // guards live in the shared helper). Returns whether dppx or the scheme changed —
            // the single re-eval below must run if **either** the size or the facts did.
            let facts_changed = apply_device_facts(state, color_scheme, dppx, facts_seq, geometry);

            // (iv) Size value-guard — per CSSOM View §13.1 "run the resize steps"
            // (#document-run-the-resize-steps) step 1, a `resize` event fires only when the
            // width/height changed **since the last run**. The producer gates
            // `broadcast_viewport` on a real size change, but this guard remains
            // load-bearing for the build-vs-broadcast staleness race: a just-spawned tab
            // born at exactly the broadcast size (its build read the same cell value) still
            // receives the fan-out and must not fire a spurious `resize` / double-paint.
            let size_changed = width > 0.0
                && width.is_finite()
                && height > 0.0
                && height.is_finite()
                && (width != state.pipeline.viewport.width
                    || height != state.pipeline.viewport.height);

            // Same size, and no fact that a media query reads changed → no re-eval, no repaint.
            if !size_changed && !facts_changed {
                return true;
            }

            if size_changed {
                state.pipeline.viewport = elidex_plugin::Size::new(width, height);
            }

            // Push the new size + the facts `apply_device_facts` already folded into
            // `state.pipeline.device_facts` to the engine (B20 model inversion — the shell owns
            // the facts SoT, the VM evaluates). Setter form: survives unbind, called
            // OUTSIDE any bracket. `matchMedia().matches` DERIVES live from this stored
            // environment on every get, so right after this push a `resize` listener
            // reads the post-change `matches` with no cache to refresh (C3 R2 atomicity
            // is preserved by pushing size + facts in one call before any event fires).
            state.pipeline.runtime.set_media_environment(
                f64::from(state.pipeline.viewport.width),
                f64::from(state.pipeline.viewport.height),
                state.pipeline.device_facts.dppx,
                state.pipeline.device_facts.color_scheme,
                state.pipeline.device_facts.reduced_motion,
            );

            // HTML "update the rendering" (§8.1.7.3 Processing model): step 8 "run the
            // resize steps" runs **before** step 10 "evaluate media queries and report
            // changes". Fire `resize` first (iff the size changed) — its listener reads
            // the current (already-pushed) `matchMedia` — then report the MQL `change`
            // flips (CSSOM View §4.2) in one batch bracket.
            if size_changed {
                // `resize` fires on Window (CSSOM-View §13.1) — target the VM's
                // dedicated Window entity, NOT the Document: `window.addEventListener
                // ('resize', …)` records its listener against the Window entity
                // (window.rs), so a document-targeted dispatch misses it. Falls back
                // to the document entity pre-bind (window_entity == None).
                let window_target = state
                    .pipeline
                    .runtime
                    .window_entity()
                    .unwrap_or(state.pipeline.document);
                let mut resize_event =
                    elidex_script_session::DispatchEvent::new_composed("resize", window_target);
                resize_event.bubbles = false;
                resize_event.cancelable = false;
                state.pipeline.dispatch_event(&mut resize_event);
            }

            state.pipeline.deliver_media_query_changes();

            state.re_render();
            state.send_picture();
        }

        BrowserToContent::SetDeviceFacts {
            color_scheme,
            dppx,
            facts_seq,
            geometry,
        } => {
            // Per-window device facts for a **facts-only** frame (the producer sends
            // `SetViewport` instead, carrying the facts atomically, when the size also
            // changes — so this never co-occurs with a size change). Activates
            // `window.devicePixelRatio` + `prefers-color-scheme` and re-evaluates
            // `@media (resolution | prefers-color-scheme)`. The `facts_seq` staleness +
            // value guards live in the shared `apply_device_facts`; a change of dppx or the
            // scheme needs one re-eval + repaint (no `resize` — the size is unchanged).
            if apply_device_facts(state, color_scheme, dppx, facts_seq, geometry) {
                // Push the settled facts (viewport unchanged — carry the current size)
                // to the engine, then report MQL `change` flips (CSSOM View §4.2) in one
                // batch bracket. No `resize` — the size did not change. `matchMedia`
                // derives live from the pushed environment (B20).
                state.pipeline.runtime.set_media_environment(
                    f64::from(state.pipeline.viewport.width),
                    f64::from(state.pipeline.viewport.height),
                    state.pipeline.device_facts.dppx,
                    state.pipeline.device_facts.color_scheme,
                    state.pipeline.device_facts.reduced_motion,
                );
                state.pipeline.deliver_media_query_changes();
                state.re_render();
                state.send_picture();
            }
        }

        BrowserToContent::VisibilityChanged { visible } => {
            // HTML "update the visibility state", steps 1 and 7: after the
            // document's visibility state changes, fire a bubbling visibilitychange at it.
            let mut event = elidex_script_session::DispatchEvent::new(
                "visibilitychange",
                state.pipeline.document,
            );
            event.bubbles = true;
            event.cancelable = false;
            state.system_visible = visible;
            let changed = state
                .pipeline
                .dom
                .set_document_visibility(state.pipeline.document, visible);
            for (&entity, child) in state.iframes.iter_mut() {
                if !child.is_current(&state.pipeline.dom, entity) {
                    continue;
                }
                match &mut child.handle {
                    super::iframe::IframeHandle::InProcess(ip) => {
                        ip.pipeline
                            .dom
                            .set_document_visibility(ip.pipeline.document, visible);
                    }
                    super::iframe::IframeHandle::OutOfProcess(child) => {
                        let _ =
                            child
                                .channel
                                .send(super::iframe::BrowserToIframe::VisibilityChanged {
                                    generation: child.generation,
                                    visible,
                                });
                    }
                }
            }
            if changed {
                state.pipeline.dispatch_event(&mut event);
            }
            state.re_render();
            state.send_picture();
        }

        BrowserToContent::GoBack => {
            chrome_traverse(state, ChromeTraversal::Back);
        }

        BrowserToContent::GoForward => {
            chrome_traverse(state, ChromeTraversal::Forward);
        }

        BrowserToContent::Reload => {
            // The active entry's URL (HTML §7.4.3 *reload*): an error document has
            // no URL of its own.
            if let Some(url) = state.nav_controller.current_url().cloned() {
                // Reload never moves the cursor → Keep.
                navigation::handle_navigate(state, &url, navigation::HistoryCursorOp::Keep, None);
            }
        }

        BrowserToContent::MouseWheel {
            delta,
            point,
            placement_seq,
        } => {
            if input_placement_stale(placement_seq, state) {
                return true;
            }
            scroll::handle_wheel(state, delta, point);
        }

        BrowserToContent::Ime { kind } => {
            ime::handle_ime(state, kind);
        }

        BrowserToContent::StorageEvent {
            target,
            key,
            old_value,
            new_value,
            url,
        } => {
            if state.iframes.inbox.is_for(&state.pipeline, &target) {
                dispatch_storage_event(state, key, old_value, new_value, url);
            }
        }

        BrowserToContent::IdbVersionChange {
            target,
            request_id,
            db_name,
            old_version,
            new_version,
        } => {
            if state.iframes.inbox.is_for(&state.pipeline, &target) {
                state
                    .pipeline
                    .deliver_idb_versionchange(&db_name, old_version, new_version);
            }
            // Also from a document of another origin: it has no connection to the database.
            let _ = state.channel.send(ContentToBrowser::IdbConnectionsClosed {
                request_id,
                db_name,
            });
        }

        // Settle SW client promises / fire client events via ONE self-bracketed
        // deliver (§6.2 — `handle_message` is NOT inside an open bracket).
        BrowserToContent::SwRegistered(data) => {
            state
                .pipeline
                .deliver_sw_client_update(SwClientUpdate::Registered {
                    scope: data.scope,
                    success: data.success,
                    error: data.error,
                    worker: data.worker,
                    update_via_cache: data.update_via_cache,
                });
        }
        BrowserToContent::SwUnregistered { scope, success } => {
            state
                .pipeline
                .deliver_sw_client_update(SwClientUpdate::Unregistered { scope, success });
        }
        BrowserToContent::SwStateChanged {
            scope,
            state: sw_state,
        } => {
            state
                .pipeline
                .deliver_sw_client_update(SwClientUpdate::StateChanged {
                    scope,
                    state: sw_state,
                });
        }
        BrowserToContent::SwControllerSet { scope } => {
            state
                .pipeline
                .deliver_sw_client_update(SwClientUpdate::ControllerSet { scope: Some(scope) });
        }

        BrowserToContent::IdbUpgradeReady { .. }
        | BrowserToContent::IdbBlocked { .. }
        | BrowserToContent::StorageEstimateResult { .. }
        | BrowserToContent::StoragePersistResult { .. }
        | BrowserToContent::StoragePersistedResult { .. }
        | BrowserToContent::ManifestParsed(_)
        | BrowserToContent::SwFetchResponse { .. } => {}
    }
    true
}

/// Direction of a chrome Back/Forward-button traversal.
#[derive(Clone, Copy)]
enum ChromeTraversal {
    Back,
    Forward,
}

/// Apply a chrome Back/Forward-button traversal through the SAME peek-then-commit
/// path as a JS `history.back()`/`forward()` (`navigation::handle_navigate` with
/// `Commit`), so a same-document toolbar traversal restores state + scroll and
/// fires popstate IN PLACE (no rebuild) exactly like the JS API — One-issue-one-way,
/// retiring the old eager `go_back`/`go_forward` + always-rebuild path (which also
/// non-atomically moved the cursor before the load).
fn chrome_traverse(state: &mut ContentState, direction: ChromeTraversal) {
    let peeked = match direction {
        ChromeTraversal::Back => state.nav_controller.peek_back(),
        ChromeTraversal::Forward => state.nav_controller.peek_forward(),
    };
    let Some((target_index, url)) = peeked.map(|(i, u)| (i, u.clone())) else {
        return;
    };
    navigation::handle_navigate(
        state,
        &url,
        navigation::HistoryCursorOp::Commit(target_index),
        None,
    );
}
