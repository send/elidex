//! Content thread event loop.
//!
//! Extracted from `content/mod.rs` to keep file sizes manageable. The
//! `BrowserToContent` message dispatch lives in the sibling `message_dispatch.rs`.

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use crossbeam_channel::{Select, TryRecvError};

use elidex_script_session::HostDriver;

use crate::ipc::{BrowserToContent, ContentToBrowser};
use crate::pipeline::QueuedForOthers;

use super::message_dispatch::handle_message;
use super::{iframe, ContentState, DEFAULT_POLL_INTERVAL, FRAME_INTERVAL};

// Borrow only active receivers. An old document can still be in the registry
// after its element was removed and reinserted, until the next rescan.
fn image_work(
    state: &ContentState,
) -> impl Iterator<Item = &elidex_navigation::BackgroundRequests> {
    let page = state.pipeline.backgrounds.as_deref().filter(|b| b.busy());
    page.into_iter()
        .chain(state.iframes.iter().filter_map(|(&entity, entry)| {
            let iframe::IframeHandle::InProcess(ip) = &entry.handle else {
                return None;
            };
            let requests = ip.pipeline.backgrounds.as_deref()?;
            (requests.busy() && entry.is_current(&state.pipeline.dom, entity)).then_some(requests)
        }))
}

pub(super) fn run_event_loop(state: &mut ContentState) {
    let mut last_frame = Instant::now();
    // One `pump_turn` per event-loop turn; `Break` stops the loop (the document has
    // ended / channel disconnect). Extracted so a test can drive turns one at a time and
    // observe the Phase-1-enqueue / Phase-2-apply task boundary across turns
    // (`pump_turn_applies_enqueued_traversal_on_a_later_turn`).
    while pump_turn(state, &mut last_frame).is_continue() {}
    // The loop also ends when the browser's end of the channel closes. The
    // document then ends without events, by HTML §7.3.1.6 *Navigable destruction*:
    // the user agent may destroy a top-level traversable at any time.
    if !state.pipeline.is_destroyed() {
        state.iframes.destroy_all();
        state.pipeline.destroy();
    }
}

/// Wait-duration only (NOT an ordering gate): fold a pending deferred
/// traversal into the timeout as `0` — like a due timer — so an idle turn
/// with a queued traversal returns immediately and step 3 applies it without
/// a poll-interval delay (plan §4.1 Liveness). Same category as the existing
/// animation/timer timeout inputs. An in-process child's earliest timer deadline folds
/// in, so step 5 ticks it without a poll-interval delay. A frame element's `load` event
/// that is still to fire folds in as `0`. Timer deadlines only shorten the wait: the poll
/// interval is an upper bound because periodic work (caret blink) runs on poll turns.
///
/// While the page is visible, a reason for an update that the last turn left, of the page
/// or of a frame in its thread, ends the wait at the next frame, as an animation frame
/// does. Not at once: a layout observer that always changes its document would run without
/// a pause. What a resize observer changed would not be left at all if its update laid out
/// again, as HTML §8.1.7.3 "update the rendering" step 16.2 does
/// (`#11-resize-observer-no-loop-back`).
pub(super) fn idle_wait_timeout(
    state: &mut ContentState,
    last_frame: Instant,
    now: Instant,
) -> Duration {
    if state.traversal_queue.is_empty() && !state.iframes.has_finished_documents() {
        // Parent and in-process child timers share one earliest deadline.
        let timer_timeout = [
            state.pipeline.runtime.next_timer_deadline(),
            iframe::next_iframe_timer_deadline(state),
            image_work(state).filter_map(|b| b.deadline(now)).min(),
        ]
        .into_iter()
        .flatten()
        .min()
        .map(|d| d.saturating_duration_since(now));
        if state.system_visible
            && (state.pipeline.needs_animation_frame()
                || iframe::any_iframe_needs_animation_frame(state)
                || state.pipeline.needs_update()
                || iframe::any_iframe_needs_update(state))
        {
            let next_frame = last_frame + FRAME_INTERVAL;
            let frame_remaining = next_frame
                .saturating_duration_since(now)
                .max(Duration::from_millis(1));
            timer_timeout.map_or(frame_remaining, |t| frame_remaining.min(t))
        } else {
            // Deadlines only shorten the wait: the poll interval is an upper bound.
            timer_timeout.map_or(DEFAULT_POLL_INTERVAL, |t| t.min(DEFAULT_POLL_INTERVAL))
        }
    } else {
        Duration::ZERO
    }
}

fn wait_sources(state: &ContentState) -> (Select<'_>, usize) {
    let mut select = Select::new();
    let browser = state.channel.register(&mut select);
    for requests in image_work(state) {
        requests.register(&mut select);
    }
    (select, browser)
}

// A wake consumes nothing. Hold exactly one message, even when the deadline
// is already due. A spurious wake never restarts the timeout.
fn wait_for_browser(
    state: &ContentState,
    deadline: Instant,
) -> ControlFlow<(), Option<BrowserToContent>> {
    loop {
        match state.channel.try_recv() {
            Ok(message) => return ControlFlow::Continue(Some(message)),
            Err(TryRecvError::Disconnected) => return ControlFlow::Break(()),
            Err(TryRecvError::Empty) if Instant::now() >= deadline => {
                return ControlFlow::Continue(None)
            }
            Err(TryRecvError::Empty) => {}
        }
        let (mut select, browser) = wait_sources(state);
        if select
            .ready_deadline(deadline)
            .is_ok_and(|index| index != browser)
        {
            // A simultaneous close still wins. Only run_turn consumes image notices.
            return match state.channel.try_recv() {
                Ok(message) => ControlFlow::Continue(Some(message)),
                Err(TryRecvError::Disconnected) => ControlFlow::Break(()),
                Err(TryRecvError::Empty) => ControlFlow::Continue(None),
            };
        }
    }
}

/// Without a backlog, take exactly one message in arrival order. Otherwise
/// let a close preempt deferred work, bounding the scan to this turn.
fn intake(
    state: &mut ContentState,
    last_frame: Instant,
    max_wait: Duration,
) -> ControlFlow<(), Option<BrowserToContent>> {
    if let Some(message) = state.looked_ahead.take() {
        return ControlFlow::Continue(Some(message));
    }
    let queue = &mut state.deferred_reentrant_messages;
    if queue.is_empty() {
        let now = Instant::now();
        let timeout = idle_wait_timeout(state, last_frame, now).min(max_wait);
        return wait_for_browser(state, now + timeout);
    }
    if queue.front().is_some_and(BrowserToContent::is_close) {
        return ControlFlow::Continue(queue.pop_front());
    }
    for _ in 0..state.channel.len() {
        match state.channel.try_recv() {
            Ok(close) if close.is_close() => return ControlFlow::Continue(Some(close)),
            Ok(other) => queue.push_back(other),
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => return ControlFlow::Break(()),
        }
    }
    ControlFlow::Continue(queue.pop_front())
}

/// Only adjacent address-bar requests for a new document can supersede
/// one another. A traversal may have changed the URL since intake (HTML
/// §7.4.2.2 navigate, step 16). Even a notification can run script.
fn latest_navigation(state: &mut ContentState, mut held: BrowserToContent) -> BrowserToContent {
    let current = state.pipeline.url.as_ref();
    let rebuilds = |message: &BrowserToContent| {
        let BrowserToContent::Navigate(url) = message else {
            return false;
        };
        !crate::app::navigation::BLOCKED_NAV_SCHEMES.contains(&url.scheme())
            && elidex_navigation::document_scheme(url)
                != elidex_navigation::DocumentScheme::NoDocument
            && current.is_none_or(|base| {
                elidex_navigation::classify_navigation(base, url)
                    != elidex_navigation::NavClass::SameDocument
            })
    };
    if !rebuilds(&held) {
        return held;
    }
    let queue = &mut state.deferred_reentrant_messages;
    let bound = queue.len() + state.channel.len();
    for _ in 0..bound {
        let deferred = !queue.is_empty();
        let Some(next) = queue.pop_front().or_else(|| state.channel.try_recv().ok()) else {
            break;
        };
        if !rebuilds(&next) {
            if deferred {
                queue.push_front(next);
            } else {
                state.looked_ahead = Some(next);
            }
            break;
        }
        held = next;
    }
    held
}

/// Process ONE event-loop turn as the message-held skeleton (plan
/// `docs/plans/2026-07-session-history-slice-A-pump-turn-drain-unification.md` §4):
/// (1) intake ONE message and HOLD it (buffer-first, else one bounded wait);
/// (2) if it is a `Close` or a `Shutdown`, tear down before any Phase-2 work (:49); (3) apply the
/// deferred traversal + settle its `popstate`-staged SAME-document sync intent
/// (`drain_synchronous_updates`, NOT a cross-document nav — that defers to step 6)
/// (:416 / :73); (4) dispatch the held message; (5) frame tick; (6) the R9 bottom
/// full drain (the sole cross-document-nav drain). One ordered intake, no separate
/// replay channel. Returns
/// [`ControlFlow::Break`] to stop the loop (the document has ended / channel disconnect),
/// [`ControlFlow::Continue`] otherwise.
pub(super) fn pump_turn(state: &mut ContentState, last_frame: &mut Instant) -> ControlFlow<()> {
    // `idle_wait_timeout` never exceeds the poll interval, so this caps nothing.
    pump_turn_within(state, last_frame, DEFAULT_POLL_INTERVAL)
}

/// [`pump_turn`] that waits at most `max_wait` for a message. A test that sends no
/// message passes zero, so that its turns do not each wait out the poll interval.
#[allow(clippy::too_many_lines)] // Event loop with iframe integration.
fn pump_turn_within(
    state: &mut ContentState,
    last_frame: &mut Instant,
    max_wait: Duration,
) -> ControlFlow<()> {
    {
        // === Step 0: entry invariant (DOCUMENTED, not a live guard) ===
        // Teardown safety is enforced at the SEAM BOUNDARY, not by the post-drain checks
        // below: every pipeline-mutating `DrainHost` seam fails closed on
        // a destroyed top document at entry, and `ContentState::send_picture` sends
        // nothing for one (see the `impl DrainHost for ContentState` doc
        // comment for the enumerated seams + the `handle_navigation` cause-not-victim
        // exception). Because `DrainCoordinator` touches the pipeline ONLY through those
        // seams, a `Shutdown` handled mid-drain (`drain_host::dispatch_or_buffer_reentrant`,
        // an SW-wait re-dispatch) cannot re-render / ship / rebuild from the torn-down
        // pipeline no matter where in a compound drain it fires — the completeness a
        // post-drain check cannot give (a check placed AFTER a compound drain always
        // leaves a "the next seam ran before the check" hole; Codex PR#469 R14).
        //
        // The pump's own `is_destroyed` checks (steps 3/4/6) are therefore NOT the
        // teardown-safety mechanism. They (a) promptly EXIT the loop once a mid-drain
        // teardown has destroyed the document, and (b) guard the DIRECT, non-coordinator pump work
        // — the step-4 held `handle_message` and the step-5 frame tick — which does not
        // pass through a seam. So a turn that returns `Continue` leaves the document alive,
        // and `pump_turn` is only ever re-entered with a live one. This ENTRY invariant is
        // ASSERTED, not live-checked: a runtime `if is_destroyed { Break }` here
        // would re-add the per-phase shutdown accretion the restructure removed, for a
        // by-construction-unreachable state. The `debug_assert` documents (and, in debug
        // builds, enforces) it without that cost.
        debug_assert!(
            !state.pipeline.is_destroyed(),
            "pump_turn entry invariant: teardown safety is seam-guarded (every \
             pipeline-mutating DrainHost seam fails closed at entry) and every \
             mid-drain teardown Breaks same-turn (steps 3/4/6), so Continue ⟹ document alive"
        );

        let msg = intake(state, *last_frame, max_wait)?;

        // === Step 2: teardown-priority (plan §4 :49) ===
        // A `Close` or `Shutdown` already in hand is handled BEFORE any Phase-2 work — no
        // `popstate` handler / cross-document load runs on a closing tab. Decided on
        // the ALREADY-HELD message, so no channel peek is needed. If the user refuses a
        // `Close`, the turn goes on without a message. elidex teardown-priority policy,
        // permitted by §8.1.7.3 step 2.1 (the event loop picks "one such task queue,
        // chosen in an implementation-defined manner").
        let msg = match msg {
            Some(close) if close.is_close() => {
                handle_message(close, state);
                if state.pipeline.is_destroyed() {
                    return ControlFlow::Break(());
                }
                None
            }
            other => other,
        };

        // === Step 3: Phase-2 apply + popstate SAME-document sync settle ===
        // Phase 2 (§7.4.6.1 *apply the history step*) applies ONLY the traversals a
        // PRIOR turn enqueued (I1: a genuine LATER task — Phase 2 does not itself
        // enqueue; only the drains do, all at/after this point). A same-document
        // traversal fires `popstate` SYNCHRONOUSLY here, whose handler may stage a
        // same-document `pushState`/`replaceState` (`pending_history`) AND/OR a
        // CROSS-document `location.*` (`pending_navigation`).
        //
        // The top drain is `drain_synchronous_updates` — Phase 1a (window-opens) +
        // Phase 1b (same-document `pending_history`), but NOT Phase 1c
        // (`handle_navigation`, the cross-document `pending_navigation` apply). This
        // settles the popstate-staged SAME-document `pushState` into the
        // NavigationController BEFORE step 4's held message (the :73 property — the
        // committed entry survives a held-Navigate rebuild), while a popstate-staged
        // CROSS-document navigation is NEVER drained at the top (step 3): it is drained
        // at step 4's input handler (in-task, AFTER the event dispatched) or the step-6
        // bottom `drain_synchronous_phase` (Phase 1c) — both AFTER the held input
        // dispatches. A blocking cross-document load rebuilds `state.pipeline`; running
        // it here (before step 4) would make a held `MouseClick`/`KeyDown` hit the WRONG
        // document. Per spec a `location.assign` completes in a LATER task, so an
        // already-pending input (older task) must process against the pre-navigation
        // document — hence the cross-document nav is never applied before the input.
        // `run_deferred_traversals` drains only the traversal queue (NOT the
        // history/nav FIFO), so this updates drain is what commits the popstate
        // same-document intent.
        // NOTE (multi-traversal popstate ordering — a known BOUNDED divergence): within a
        // Phase-2 snapshot holding MULTIPLE queued traversals, `run_deferred_traversals`
        // drains the WHOLE snapshot BEFORE `drain_synchronous_updates` settles a
        // popstate-staged `pushState` (the VM `pending_history` a mid-snapshot popstate
        // handler stages). So a 2nd queued traversal resolves against the PRE-`pushState`
        // entry list — e.g. `[/, /a, /b]` with `back(); back()` where the `/a` popstate does
        // `pushState('/x')`: the 2nd `back()` peeks the un-mutated list rather than the
        // post-`pushState` one. Per WHATWG HTML §7.4.6.1 *apply the history step* step 14.1.1,
        // a synchronous navigation staged between two traversals JUMPS THE QUEUE — it is added
        // to the session history entries BEFORE the next traversal applies — so spec-faithful
        // ordering would settle the `pushState` between the two `back()`s. This is the same
        // jump-the-queue class already PARTIAL-fenced for the cursor-MOVED straddle
        // (`traversal_queue/coordinator.rs` Resolution D), fenced to `#11-sync-navigation-steps-queue-tagging`:
        // that slot's tagged-queue machinery finalizes the sync-nav-steps per-task BETWEEN
        // traversals. Edge-dense (I1×I2×I3 intersecting) → that slot's `/elidex-plan-review` is
        // mandatory. Do NOT reorder these two drains to patch it — the per-task interleave is
        // the slot's job, not a local drain swap (Codex PR#469 R16).
        let _ = elidex_navigation::DrainCoordinator::run_deferred_traversals(state);
        let _ = elidex_navigation::DrainCoordinator::drain_synchronous_updates(state);
        // The step-3 drains can reach `handle_navigate`'s SW-wait (via a Phase-2 apply
        // or the top drain), where a re-dispatched `Shutdown` runs teardown and destroys
        // the document. Those drains' seams are now seam-guarded (fail closed at
        // entry — no post-teardown pipeline mutation), so this check is NOT the
        // teardown-safety mechanism: it is a prompt loop-exit, breaking before step 4's
        // DIRECT held-message dispatch touches the torn-down pipeline (Codex PR#469 R14).
        if state.pipeline.is_destroyed() {
            return ControlFlow::Break(());
        }

        // === Step 4: dispatch the HELD message (after Phase-2 + same-doc settle) ===
        // `msg` is no `Close` or `Shutdown` here (step 2 took it). It dispatches
        // AFTER the queued traversal applied (step 3) — so a direct `Navigate` can
        // never overtake a queued traversal (:416) — and after the popstate
        // same-document intent was settled — so a rebuild here cannot sever it (:73).
        // Because step 3 did NOT run Phase 1c, a popstate-staged CROSS-document
        // navigation is still pending here, so a held input hits the pre-nav document;
        // that nav applies below at step 6.
        let image_wake = msg.is_none() && image_work(state).next().is_some();
        if let Some(msg) = msg {
            let msg = latest_navigation(state, msg);
            // `handle_message` returns `false` on `Close` / `Shutdown` (already excluded) — the
            // `false`/`Break` path stays for the recv contract's completeness.
            if !handle_message(msg, state) {
                return ControlFlow::Break(());
            }
            // The step-4 held `handle_message` is DIRECT pump work (not a coordinator
            // seam), so it is guarded HERE, not at a seam: a fresh navigation's
            // (non-nested) SW-wait can see a re-dispatched `Shutdown` — `handle_navigate`
            // ran teardown, which destroyed the document, and returned without applying, but
            // its caller `handle_message` returned `true`. Break so the thread exits
            // without a frame tick on the torn-down pipeline (prompt loop-exit +
            // direct-work guard; Codex PR#469 R14).
            if state.pipeline.is_destroyed() {
                return ControlFlow::Break(());
            }
            state.pipeline.prune_unused_keyframes();
        }

        // === Step 5: frame tick (animations / timers / iframe / network / render) ===
        // Every JS phase that may STAGE a nav intent (drained by the step-6 bottom
        // drain): `run_turn` (tasks, timers, network events, worker messages) and
        // `WindowInbox::deliver`, plus the updates of the documents.
        let now = Instant::now();
        let mut render = crate::task_turn::TurnRender::default();
        // An image that arrived does not move the clock of the animations before its frame.
        let sample = !image_wake
            || (now >= *last_frame + FRAME_INTERVAL
                && (state.pipeline.needs_animation_frame()
                    || iframe::any_iframe_needs_animation_frame(state)));
        if sample {
            iframe::advance_document_animation_frames(state, now);
        }

        state.pipeline.run_turn(&mut render);

        let received_frame = state
            .iframes
            .drain_frames(&state.pipeline.dom, state.system_visible);
        state
            .iframes
            .inbox
            .deliver(&mut state.pipeline, &mut render);
        // After the delivery: what a frame posted in its initial scripts arrives
        // before its element's `load`.
        iframe::fire_finished_frame_loads(state, &mut render);

        let queued = state.pipeline.take_queued_for_others();
        send_queued_for_others(state, queued);

        // Persist any `localStorage` origins this turn's scripts dirtied to disk.
        // The VM-native Storage natives write through the shell-owned
        // `WebStorageManager` (installed at the pipeline construction seam); this
        // per-turn flush is the disk-persistence half (F14 / §4.3.3). Replaced the
        // pre-flip boa `flush_dirty_stores()` (which flushed the boa registry the VM
        // never writes to); the boa bridge was removed in D-26 PR7.
        state.web_storage.flush_dirty();

        // window.open — route the ordered tab-creation / named-navigation
        // queue (a user-visible chrome action, so we wake: a pure-async
        // window.open with no DOM change would otherwise stall under Wait).
        // Drained via the engine-agnostic session trait surface, not the boa
        // bridge — the S5-6 flip swaps the runtime type here too (memo §4.3.2 /
        // edge E4). Same ordered routing as the Phase-1a `route_window_opens` seam
        // (driven by `drain_synchronous_phase` on an input turn): a named-target
        // open from a pure-async turn (timer / postMessage) MUST drain here too,
        // not only `_blank`, or it would strand forever. A frame that a routed named
        // HIT navigated has a new document, which was never listed and so is updated below.
        let window_opens = state.pipeline.runtime.take_pending_window_opens();
        super::navigation::route_window_opens(state, window_opens);

        // NOTE: Phase 2 (§7.4.6.1 *apply the history step*) is applied at step 3 of
        // the turn, NOT here — so a traversal enqueued by THIS turn's input handler
        // (`handle_message` → `drain_synchronous_phase`) applies on the NEXT pump
        // turn, a genuine later task (plan §4.5 I1). See the step-3 apply.

        if state.pipeline.runtime.take_pending_focus() {
            state.notify_browser(ContentToBrowser::FocusWindow);
        }

        let pixels = matches!(render, crate::task_turn::TurnRender::Pixels(_));
        state.pipeline.update_due |= !pixels && render.needs_render(&state.pipeline);

        iframe::run_frame_turns(state);

        if state.update_caret_blink() {
            state.pipeline.update_due = true;
        }

        // The reasons above are in the flag of each document. `needs_update` also sees a new
        // version of the tree, a pending scroll and a dirty canvas.
        #[cfg(test)]
        tests::UPDATE_DUE.with(|sample| sample.set(Some(state.pipeline.update_due)));
        if pixels && !state.pipeline.needs_update() {
            // Only pixels of the page changed: its boxes and the animation clock stay.
            state.pipeline.rebuild_screen_list();
            state.pipeline.select_backgrounds();
        }
        // A timer can require paint on every turn while a frame waits for an
        // image. Without a sample it must not postpone the next animation tick.
        let updated = state.update_documents();
        if sample && (received_frame || updated) {
            *last_frame = now;
        }
        // Also without an update: a frame that ended is a change of the picture.
        state.send_picture();

        // === Step 6: R9 bottom drain (FULL Phase 1, incl. 1c cross-document nav) ===
        // Phase 1 (§7.4.2 last-wins navigation / §7.4.4 synchronous history
        // updates) — the R9 BOTTOM drain, the FULL `drain_synchronous_phase` (1a
        // window-opens + 1b same-document sync + 1c CROSS-document nav), run AFTER
        // every frame-tick JS phase above: `run_turn` (timers, fetch callbacks,
        // worker messages), `WindowInbox::deliver` (postMessage),
        // and any non-input step-4 held message handler (e.g. a
        // `resize`/`visibilitychange` listener). Any of those callbacks may call
        // `location.assign()` / `history.pushState()` / `history.back()`, staging
        // intents in the VM `pending_navigation` / `pending_history` buffers.
        //
        // The drain partition (top `drain_synchronous_updates` vs bottom
        // `drain_synchronous_phase`) is ASYMMETRIC, not just temporal:
        //   · top (step 3) = 1a + 1b only — same-document `pushState`/`replaceState`
        //     (the popstate intent the :73 property protects) + window-opens.
        //   · bottom (step 6) = 1a + 1b + 1c — runs Phase 1c (`handle_navigation`), the
        //     CROSS-document `pending_navigation` drain.
        // A popstate-staged cross-document `location.assign` is NEVER drained at the
        // top (step 3): it is drained at step 4's input handler (in-task Phase 1c, AFTER
        // the event dispatched) or here at step 6 — both AFTER the step-4 held input
        // dispatched, so the input hits the pre-navigation document (spec:
        // `location.assign` completes in a later task than an already-pending input) and
        // the cross-document nav applies as that later task. The single VM FIFO stays
        // the ordering SoT; the same-document
        // `pending_history` is drained by whichever of top/bottom first observes it
        // (take-consumed, no double-apply). Without this drain a nav staged by a
        // timer/fetch/worker callback sits UNPROCESSED until an unrelated later INPUT
        // turn drained it — the "navigation stuck" bug (Codex PR#469 R9). The
        // callback-staged nav applies in-task (a `location.*` / `pushState`), or a
        // `Back`/`Forward`/`Go` is ENQUEUED for a LATER turn's step-3
        // `run_deferred_traversals` — NOT applied this turn (`drain_synchronous_*`
        // only enqueues traversals, never applies them; the apply is Phase 2, at step
        // 3 of a later turn), preserving the §4.5 I1 task boundary.
        //
        // Window-open routing stays EXACTLY-ONCE across THREE drain points this turn,
        // each consuming via `take_pending_window_opens` (a take, not a peek), so an
        // open is routed by whichever point first observes it and never twice: (1) the
        // step-3 TOP `drain_synchronous_updates` Phase-1a seam (opens staged by the
        // Phase-2 popstate apply); (2) the frame-tick `route_window_opens` above (opens
        // staged by the held message, `run_turn` — timers, network and worker
        // callbacks — and the postMessage phase); (3) this bottom drain's Phase-1a seam
        // (`DrainHost::route_window_opens`), taking only the opens staged by the steps
        // that follow point 2. A temporal partition of one take-consumed queue, never the same intent
        // twice. The returned `DrainOutcome` is ignored: a pump turn has no `<a href>`
        // default to suppress, and the drain ships its own frames (`ship_if_needed` /
        // `handle_navigate`).
        let _ = elidex_navigation::DrainCoordinator::drain_synchronous_phase(state);

        // The step-6 bottom drain (`drain_synchronous_phase`) can reach
        // `handle_navigate`'s SW-wait via a callback-staged `location.*` nav, where a
        // re-dispatched `Shutdown` runs teardown, which destroys the document
        // (`dispatch_or_buffer_reentrant`). Its seams are seam-guarded (fail closed at
        // entry), so this is NOT the "check after EVERY phase" catch-all it once was: it
        // is a prompt loop-exit — break after a bottom-drain teardown so the next turn
        // does not re-enter on the torn-down pipeline (before its input wait blocks
        // the poll interval). Nothing direct runs after this drain THIS turn; step 5's
        // frame-tick work already ran on the live pipeline (gated by the step-4 check —
        // step 5 stages navs for this drain but cannot itself reach the SW-wait teardown)
        // (Codex PR#469 R14).
        if state.pipeline.is_destroyed() {
            return ControlFlow::Break(());
        }
    }

    ControlFlow::Continue(())
}

/// Send the browser what the document queued for others: storage changes, `IndexedDB`
/// version changes and service-worker messages. Each turn does this, and so do the commit
/// of the next document and the close, with what [`crate::PipelineResult::unload`]
/// returned.
pub(super) fn send_queued_for_others(state: &ContentState, queued: QueuedForOthers) {
    for change in queued.storage_changes {
        let _ = state.channel.send(ContentToBrowser::StorageChanged {
            origin: change.origin,
            key: change.key,
            old_value: change.old_value,
            new_value: change.new_value,
            url: change.url,
        });
    }

    for req in queued.idb_versionchange_requests {
        let _ = state
            .channel
            .send(ContentToBrowser::IdbVersionChangeRequest {
                request_id: req.request_id,
                origin: req.origin,
                db_name: req.db_name,
                old_version: req.old_version,
                new_version: req.new_version,
            });
    }

    // Drain all four `ServiceWorkerContainer`/`ServiceWorkerRegistration`/
    // `ServiceWorker` client requests and route each onto its browser IPC.
    // The VM queues all four arms and settles their promises via
    // `deliver_sw_client_update`, so dropping any arm would HANG its
    // promise (§8). A page with no current_url cannot own SW requests.
    if let Some(current_url) = queued.url {
        for req in queued.sw_client_requests {
            match req {
                elidex_api_sw::SwClientRequest::Register {
                    script_url,
                    scope,
                    update_via_cache,
                } => {
                    // URLs are already resolved against the doc base
                    // (canonical) — parse verbatim, no join/default_scope.
                    let (Ok(script_url), Ok(scope)) =
                        (url::Url::parse(&script_url), url::Url::parse(&scope))
                    else {
                        continue;
                    };
                    let origin = current_url.origin().unicode_serialization();
                    let _ = state.channel.send(ContentToBrowser::SwRegister {
                        script_url,
                        scope,
                        origin,
                        page_url: current_url.clone(),
                        update_via_cache,
                    });
                }
                elidex_api_sw::SwClientRequest::Update { scope } => {
                    let Ok(scope) = url::Url::parse(&scope) else {
                        continue;
                    };
                    let _ = state.channel.send(ContentToBrowser::SwUpdate { scope });
                }
                elidex_api_sw::SwClientRequest::Unregister { scope } => {
                    let Ok(scope) = url::Url::parse(&scope) else {
                        continue;
                    };
                    let _ = state.channel.send(ContentToBrowser::SwUnregister { scope });
                }
                elidex_api_sw::SwClientRequest::PostMessage { scope, data } => {
                    let Ok(scope) = url::Url::parse(&scope) else {
                        continue;
                    };
                    let origin = current_url.origin().unicode_serialization();
                    let client_id = state.client_id.clone();
                    let _ = state.channel.send(ContentToBrowser::SwPostMessage {
                        scope,
                        data,
                        origin,
                        client_id,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
#[test]
fn due_browser_wait_takes_one_message_before_reporting_timeout_or_disconnect() {
    let (state, browser) = super::test_support::build_test_content_state("", "");
    let due = Instant::now();
    assert!(matches!(
        wait_for_browser(&state, due),
        ControlFlow::Continue(None)
    ));
    for visible in [true, false] {
        browser
            .send(BrowserToContent::VisibilityChanged { visible })
            .unwrap();
    }
    drop(browser);
    for expected in [true, false] {
        assert!(matches!(wait_for_browser(&state, due),
            ControlFlow::Continue(Some(BrowserToContent::VisibilityChanged { visible })) if visible == expected));
    }
    assert!(wait_for_browser(&state, due).is_break());
}

#[cfg(test)]
mod tests {
    mod backgrounds;
    mod child_positions;

    mod held_objects;

    mod turn_timing;

    mod typed;

    use elidex_script_session::HostDriver;

    use crate::build_pipeline_interactive;

    thread_local! {
        pub(super) static UPDATE_DUE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    }

    #[test]
    fn hidden_attribute_cascade_and_script_removal() {
        use super::super::test_support::{build_test_content_state, forget_sends, take_sends};
        use elidex_plugin::{ComputedStyle, Dimension, Display};
        let (mut state, _browser) = build_test_content_state(
            "<div id=a hidden></div><div id=b hidden=false></div><div id=c hidden=UNTIL-Found></div><embed hidden><noscript>fallback</noscript>",
            "div{height:23px}#b{display:block}noscript{display:block!important}",
        );
        forget_sends(&mut state);
        let dom = &state.pipeline.dom;
        let divs = ["a", "b", "c"].map(|id| dom.find_by_id(state.pipeline.document, id).unwrap());
        let geometry = dom.screen_geometry().unwrap();
        assert!(geometry.principal_fragment(divs[0]).is_none());
        for &e in &divs[1..] {
            assert_eq!(
                geometry.principal_fragment(e).unwrap().content.size.height,
                23.
            );
        }
        assert!(geometry
            .principal_fragment(dom.query_by_tag("noscript")[0])
            .is_none());
        {
            let embed = dom
                .world()
                .get::<&ComputedStyle>(dom.query_by_tag("embed")[0])
                .unwrap();
            assert_eq!(embed.display, Display::Inline);
            assert_eq!(embed.width, Dimension::ZERO);
            assert_eq!(embed.height, Dimension::ZERO);
        }
        let result = state
            .pipeline
            .eval_script("document.getElementById('a').removeAttribute('hidden')");
        assert!(result.error.is_none(), "{:?}", result.error);
        assert!(super::pump_turn(&mut state, &mut std::time::Instant::now()).is_continue());
        assert_eq!(take_sends(&mut state), 1);
        let geometry = state.pipeline.dom.screen_geometry().unwrap();
        let fragment = geometry.principal_fragment(divs[0]).unwrap();
        assert_eq!(fragment.content.size.height, 23.);
    }

    #[test]
    fn script_only_slot_assignment_redraws_the_current_frame() {
        use super::super::test_support::{build_test_content_state, forget_sends, take_sends};
        use elidex_plugin::CssColor;
        use elidex_render::DisplayItem;
        let (mut state, _browser) = build_test_content_state(
            "<section id='a'><b id='x' style='display:block;background:red;width:12px;height:12px'></b></section><section id='b'></section>",
            "",
        );
        let setup = state.pipeline.eval_script(r"
            function slots(host) {
                var r = host.attachShadow({mode:'open',slotAssignment:'manual'});
                var s = document.createElement('slot'); r.appendChild(s);
                var gap = document.createElement('div'); gap.style.height = '40px'; r.appendChild(gap);
                var t = document.createElement('slot'); r.appendChild(t);
                return [s,t];
            }
            window.x = document.getElementById('x');
            window.aSlots = slots(document.getElementById('a'));
            window.bSlots = slots(document.getElementById('b'));
            window.aSlots[0].assign(window.x);
        ");
        assert!(setup.error.is_none(), "{:?}", setup.error);
        state.page_changed();
        forget_sends(&mut state);
        let hosts = ["a", "b"].map(|id| {
            state
                .pipeline
                .dom
                .find_by_id(state.pipeline.document, id)
                .unwrap()
        });
        let versions = |state: &super::ContentState| {
            [hosts[0], hosts[1], state.pipeline.document]
                .map(|e| state.pipeline.dom.inclusive_descendants_version(e))
        };
        let red_top = |state: &super::ContentState| {
            state
                .pipeline
                .display_list
                .ungrouped_items()
                .find_map(|item| match item {
                    DisplayItem::SolidRect { rect, color } if *color == CssColor::RED => {
                        Some(rect.origin.y)
                    }
                    _ => None,
                })
        };
        let initial_y = red_top(&state).expect("the initial frame paints the assigned child");
        let mut frame = std::time::Instant::now();
        for (script, changed, expected_y) in [
            (
                "window.aSlots[1].assign(window.x)",
                [true, false, true],
                Some(initial_y + 40.),
            ),
            (
                "window.aSlots[1].assign(window.x)",
                [false, false, false],
                Some(initial_y + 40.),
            ),
            (
                "window.bSlots[0].assign(window.x)",
                [true, true, true],
                None,
            ),
        ] {
            let before = versions(&state);
            assert_eq!(Some(before[2]), state.pipeline.listed_version);
            let result = state.pipeline.eval_script(script);
            assert!(result.error.is_none(), "{:?}", result.error);
            let after = versions(&state);
            assert_eq!(
                std::array::from_fn::<_, 3, _>(|i| before[i] != after[i]),
                changed
            );
            assert!(state.pipeline.runtime.next_timer_deadline().is_none());
            assert!(!state.pipeline.has_running_animations());
            assert!(!state.pipeline.runtime.has_pending_scroll());
            assert!(!state.pipeline.has_dirty_canvas());
            UPDATE_DUE.with(|sample| sample.set(None));
            assert!(super::pump_turn(&mut state, &mut frame).is_continue());
            assert_eq!(UPDATE_DUE.with(std::cell::Cell::get), Some(false));
            assert_eq!(take_sends(&mut state), usize::from(changed[2]));
            assert_eq!(red_top(&state), expected_y);
            assert_eq!(state.pipeline.listed_version, Some(after[2]));
        }
    }

    #[test]
    fn retiring_physically_detached_root_schedules_idle_redraw() {
        use super::super::test_support::{build_test_content_state, forget_sends, take_sends};
        for bulk in [false, true] {
            let (mut state, _browser) =
                build_test_content_state("<section id='host'><b></b></section>", "");
            let document = state.pipeline.document;
            let dom = &mut state.pipeline.dom;
            let host = dom.find_by_id(document, "host").unwrap();
            let root = dom
                .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
                .unwrap();
            assert!(dom.remove_child(host, root));
            state.page_changed();
            forget_sends(&mut state);
            let dom = &mut state.pipeline.dom;
            let before = dom.inclusive_descendants_version(document);
            assert_eq!(state.pipeline.listed_version, Some(before));
            assert!(if bulk {
                dom.despawn_subtree(root)
            } else {
                dom.destroy_entity(root)
            });
            let after = dom.inclusive_descendants_version(document);
            assert!(after > before);
            let mut frame = std::time::Instant::now();
            UPDATE_DUE.with(|sample| sample.set(None));
            assert!(super::pump_turn(&mut state, &mut frame).is_continue());
            assert_eq!(UPDATE_DUE.with(std::cell::Cell::get), Some(false));
            assert_eq!(take_sends(&mut state), 1);
            assert_eq!(state.pipeline.listed_version, Some(after));
        }
    }

    /// Regression (S5-6b flip): a turn whose ONLY visible effect is a
    /// `window.scrollTo` moves NO DOM-tree version, so the version
    /// term of `PipelineResult::needs_update` would miss it and the scroll would
    /// stall. The scroll drains INSIDE `re_render` (`take_pending_scroll`), so the
    /// question also peeks `has_pending_scroll()`. Proves the peek fires
    /// while the DOM version is unchanged, and that peeking does NOT consume.
    #[test]
    fn scroll_only_turn_flags_render_without_dom_version_bump() {
        let mut pipeline = build_pipeline_interactive(
            "<body><div id='a'>hi</div><script>window.scrollTo(0, 100);</script></body>",
            "",
        );
        let doc = pipeline.document;
        // The scrollTo ran during build; its request is pending (undrained — the
        // build path never calls take_pending_scroll).
        let version_after_scroll = pipeline.dom.inclusive_descendants_version(doc);

        // The event-loop render-dirty peek picks it up...
        assert!(
            pipeline.runtime.has_pending_scroll(),
            "scrollTo must leave a pending scroll the render-dirty gate can see"
        );
        // ...and the peek is NON-consuming (unlike take_pending_scroll).
        assert!(
            pipeline.runtime.has_pending_scroll(),
            "has_pending_scroll must not consume the pending scroll"
        );
        // The version-delta signal alone would MISS this turn: the peek did not
        // move the DOM-tree version.
        assert_eq!(
            version_after_scroll,
            pipeline.dom.inclusive_descendants_version(doc),
            "a scroll-only turn bumps no DOM-tree version"
        );

        // The document needs an update for it.
        pipeline.listed_version = Some(pipeline.tree_version());
        assert!(pipeline.needs_update(), "scroll-only turn needs an update");

        // re_render's drain (take_pending_scroll) clears the signal.
        assert_eq!(pipeline.runtime.take_pending_scroll(), Some((0.0, 100.0)));
        assert!(!pipeline.runtime.has_pending_scroll());
    }

    /// Regression (S5-6b flip): a turn whose ONLY visible effect is a canvas draw
    /// inserts a `CanvasDirty` marker but bumps NO DOM-tree version, so the
    /// version term of `PipelineResult::needs_update` would miss it and the draw would
    /// stall until a later update. The pixels flush INSIDE `re_render`
    /// (`sync_dirty_canvases`), so the question also peeks `has_dirty_canvas()`. Proves the peek fires while the DOM
    /// version is unchanged.
    #[test]
    fn canvas_only_turn_flags_render_without_dom_version_bump() {
        let mut pipeline = build_pipeline_interactive("<body><canvas id='c'></canvas></body>", "");
        let doc = pipeline.document;
        let canvas = pipeline.dom.query_by_tag("canvas")[0];

        let version_before = pipeline.dom.inclusive_descendants_version(doc);
        assert!(
            !pipeline.has_dirty_canvas(),
            "no canvas is dirty before the draw"
        );

        // A draw marks the canvas dirty (HTML §4.12.5) without touching the DOM
        // tree — set the marker directly (the raster op path is exercised by the
        // canvas crate's own tests).
        elidex_api_canvas::mark_dirty(&mut pipeline.dom, canvas);

        assert_eq!(
            version_before,
            pipeline.dom.inclusive_descendants_version(doc),
            "marking a canvas dirty bumps no DOM-tree version"
        );

        // The document needs an update where the version alone would not say so.
        pipeline.listed_version = Some(pipeline.tree_version());
        assert!(pipeline.needs_update(), "canvas-only turn needs an update");
    }
}

#[cfg(test)]
#[test]
fn duplicate_visibility_input_fires_only_on_change() {
    let (mut state, browser) =
        super::test_support::build_test_content_state("<div id='log'></div>", "");
    let result = state.pipeline.eval_script("let log = document.getElementById('log'); document.addEventListener('visibilitychange', () => log.setAttribute('events', (log.getAttribute('events') || '') + document.visibilityState));");
    assert!(result.error.is_none(), "{:?}", result.error);
    let mut frame = Instant::now();
    for visible in [true, false, false, true] {
        browser
            .send(BrowserToContent::VisibilityChanged { visible })
            .unwrap();
        assert!(pump_turn(&mut state, &mut frame).is_continue());
    }
    let dom = &state.pipeline.dom;
    let log = dom.find_by_id(state.pipeline.document, "log").unwrap();
    assert_eq!(
        dom.get_attribute(log, "events"),
        Some("hiddenvisible".into())
    );
}

#[cfg(test)]
#[test]
fn hidden_document_does_not_drain_events() {
    use super::test_support::build_test_content_state;
    let (mut state, browser) = build_test_content_state(
        "<div id='x'></div>",
        "@keyframes a {from {opacity:0} to {opacity:1}} #x {animation:a 4s linear infinite}",
    );
    let res = state.pipeline.eval_script("document.getElementById('x').addEventListener('animationstart', () => document.getElementById('x').setAttribute('delivery', document.visibilityState));");
    assert!(res.error.is_none(), "{:?}", res.error);
    browser
        .send(BrowserToContent::VisibilityChanged { visible: false })
        .unwrap();
    let mut frame = Instant::now();
    assert!(pump_turn(&mut state, &mut frame).is_continue());
    let dom = &state.pipeline.dom;
    let x = dom.find_by_id(state.pipeline.document, "x").unwrap();
    assert_eq!(dom.get_attribute(x, "delivery"), None);
    browser
        .send(BrowserToContent::VisibilityChanged { visible: true })
        .unwrap();
    assert!(pump_turn(&mut state, &mut frame).is_continue());
    assert_eq!(
        state.pipeline.dom.get_attribute(x, "delivery"),
        Some("visible".into())
    );
}
