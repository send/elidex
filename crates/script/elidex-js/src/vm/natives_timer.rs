//! Timer globals (WHATWG HTML §8.7).
//!
//! `setTimeout(callback, delay, ...args)` / `setInterval(...)` schedule a
//! callback on the VM's timer min-heap.  `clearTimeout` / `clearInterval`
//! cancel a pending entry by id.  With the `engine` feature (and in this
//! crate's tests), the host drives execution on each event-loop tick
//! through the drain methods of the `impl VmInner` block below, which compile only
//! in those configurations.  Without either, nothing drains the heap:
//! callbacks are scheduled and never fire.

use std::time::{Duration, Instant};

use super::value::{JsValue, NativeContext, ObjectId, VmError};
use super::VmInner;

// ---------------------------------------------------------------------------
// TimerEntry — min-heap payload
// ---------------------------------------------------------------------------

/// A pending timer entry.  Stored in `VmInner::timer_queue` as a min-heap
/// keyed by deadline — the earliest fires first.
pub(crate) struct TimerEntry {
    #[cfg(any(test, feature = "engine"))]
    pub id: u32,
    pub order: u64,
    pub deadline: Instant,
    pub operation: TimerOperation,
}

pub(crate) enum TimerOperation {
    Callback {
        function: ObjectId,
        /// Positional args captured at scheduling time (HTML §8.7 timer initialization steps, step 10.7).
        args: Vec<JsValue>,
        /// Intervals re-arm at the previous deadline plus this duration.
        #[cfg(any(test, feature = "engine"))]
        repeat: Option<Duration>,
    },
    /// The registration owns the signal so clearTimeout can release
    /// it immediately even while the cancelled entry stays in the heap.
    #[cfg(feature = "engine")]
    AbortSignal,
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    Xhr(super::host::xhr::Route, elidex_api_xhr::Timer),
}

// BinaryHeap is a max-heap; we want earliest deadline first, so flip the
// ordering of `deadline` when comparing.  `order` is the tiebreaker for FIFO
// behaviour on identical deadlines.
impl Ord for TimerEntry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Reverse the deadline comparison so smaller deadline = "greater" heap.
        other
            .deadline
            .cmp(&self.deadline)
            .then_with(|| other.order.cmp(&self.order))
    }
}
impl PartialOrd for TimerEntry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for TimerEntry {
    fn eq(&self, other: &Self) -> bool {
        self.deadline == other.deadline && self.order == other.order
    }
}
impl Eq for TimerEntry {}

// ---------------------------------------------------------------------------
// Scheduling primitives
// ---------------------------------------------------------------------------

/// Floor on `setInterval` repeat delay (WHATWG §8.7 step 11 approximation —
/// the spec bumps to 4 ms once nesting level exceeds 5, which elidex does
/// not track yet).  This is a conservative clamp that also prevents the
/// `setInterval(fn, 0)` infinite-loop-in-drain failure mode, because
/// re-armed deadlines would otherwise stay at `<= now` forever.  Full
/// nesting-level semantics are tracked under phase 4 primitive-wrapper
/// polish (spec-alignment PR).
#[cfg(any(test, feature = "engine"))]
const MIN_INTERVAL_REPEAT_MS: u64 = 4;

/// Upper bound on timer delays — `Instant::now() + delay` must not
/// overflow on any platform.  macOS / Linux both back `Instant` with
/// a bounded representation (typically `CLOCK_MONOTONIC` nanoseconds
/// from boot), so an astronomical `delay` will panic in the `Add`
/// impl.  100 years is larger than any realistic timer horizon yet
/// remains safely representable when added to a fresh `Instant`.
const MAX_DELAY_MICROS: u64 = 100 * 365 * 24 * 60 * 60 * 1_000_000;

/// Clamp a JS-side `ms` value (already `ToNumber`-coerced) to a
/// [`Duration`] safe to add to `Instant::now()`.  Non-finite,
/// negative, and zero inputs all map to `Duration::ZERO` (fires
/// immediately, matching WHATWG §8.7 step 2).  Very large inputs
/// saturate at [`MAX_DELAY_MICROS`] so hostile scripts cannot panic
/// the VM by passing `Number.MAX_VALUE` through `setTimeout` or
/// `AbortSignal.timeout`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub(super) fn clamp_delay_to_duration(ms: f64) -> Duration {
    if ms.is_finite() && ms > 0.0 {
        let micros_f = (ms * 1000.0).min(MAX_DELAY_MICROS as f64);
        Duration::from_micros(micros_f as u64)
    } else {
        Duration::ZERO
    }
}

impl VmInner {
    pub(super) fn timer_order(&mut self) -> u64 {
        self.timer_order = self
            .timer_order
            .checked_add(1)
            .expect("timer sequence exhausted");
        self.timer_order
    }

    /// HTML §8.7 timer initialization steps, step 3. Cancelled heap
    /// entries still use their IDs as tombstones. A timeout signal
    /// remains registered through the last listener call.
    pub(super) fn reserve_timer_id(&mut self) -> Result<u32, VmError> {
        let first = self.next_timer_id.max(1);
        let mut id = first;
        loop {
            self.next_timer_id = id.wrapping_add(1).max(1);
            let reserved = self.cancelled_timers.contains(&id);
            #[cfg(feature = "engine")]
            let reserved = reserved || self.pending_timeout_signals.contains_key(&id);
            if !reserved && self.active_timer_ids.insert(id) {
                return Ok(id);
            }
            id = self.next_timer_id;
            if id == first {
                return Err(VmError::range_error("No timer IDs available"));
            }
        }
    }
}

/// Core scheduler: allocates an id, pushes a [`TimerEntry`] onto the heap.
/// `repeat` is `false` for `setTimeout` and `true` for `setInterval`; the entry
/// records it as `None` / `Some(interval)`. The parameter exists only with the
/// `engine` feature or in this crate's tests, where something drains the heap.
fn schedule_timer(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    #[cfg(any(test, feature = "engine"))] repeat: bool,
) -> Result<JsValue, VmError> {
    let callback = args.first().copied().unwrap_or(JsValue::Undefined);
    let JsValue::Object(func) = callback else {
        // WHATWG §8.7 step 1: non-function handler is stringified + eval'd.
        // We don't support string handlers (well-known XSS footgun and a
        // compiler-level re-entry point we haven't plumbed).  Throw so the
        // caller notices.
        return Err(VmError::type_error(
            "setTimeout/setInterval handler must be a function (string handlers not supported)",
        ));
    };
    if !ctx.get_object(func).kind.is_callable() {
        return Err(VmError::type_error(
            "setTimeout/setInterval handler is not callable",
        ));
    }

    // Delay: WHATWG §8.7 step 2 converts `timeout` via ToNumber before
    // clamping to >= 0 ms.  Browsers route `setTimeout(fn, '10')` through
    // the string→number coercion, so matching spec means running the
    // non-primitive argument through `ToNumber` (which also produces NaN
    // for symbols / rejects with a TypeError the same way every other
    // coercion does).  Non-finite / non-positive outputs clamp to 0;
    // astronomical values saturate at [`MAX_DELAY_MICROS`].
    let delay_arg = args.get(1).copied().unwrap_or(JsValue::Undefined);
    let delay_ms = ctx.to_number(delay_arg)?;
    let delay = clamp_delay_to_duration(delay_ms);

    let positional = if args.len() > 2 {
        args[2..].to_vec()
    } else {
        Vec::new()
    };

    // Intervals: floor the re-arm period at MIN_INTERVAL_REPEAT_MS so a
    // `setInterval(fn, 0)` cannot wedge `drain_timers` in an infinite
    // fire-re-arm loop (re-armed `deadline + 0ms` stays `<= now`).  The
    // initial `deadline` still respects the caller-requested delay so
    // the first firing is prompt; only the steady-state cadence is
    // clamped.  `setTimeout` (repeat=None) is unaffected.
    #[cfg(any(test, feature = "engine"))]
    let interval_repeat = if repeat {
        Some(delay.max(Duration::from_millis(MIN_INTERVAL_REPEAT_MS)))
    } else {
        None
    };
    let id = ctx.vm.reserve_timer_id()?;
    let order = ctx.vm.timer_order();
    ctx.vm.timer_queue.push(TimerEntry {
        order,
        #[cfg(any(test, feature = "engine"))]
        id,
        deadline: Instant::now() + delay,
        operation: TimerOperation::Callback {
            function: func,
            args: positional,
            #[cfg(any(test, feature = "engine"))]
            repeat: interval_repeat,
        },
    });
    Ok(JsValue::Number(f64::from(id)))
}

/// `setTimeout(callback, delay, ...args)` — WHATWG §8.7.
pub(super) fn native_set_timeout(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    schedule_timer(
        ctx,
        args,
        #[cfg(any(test, feature = "engine"))]
        false,
    )
}

/// `setInterval(callback, delay, ...args)` — WHATWG §8.7.
pub(super) fn native_set_interval(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    schedule_timer(
        ctx,
        args,
        #[cfg(any(test, feature = "engine"))]
        true,
    )
}

fn cancel_timer(ctx: &mut NativeContext<'_>, args: &[JsValue]) -> Result<JsValue, VmError> {
    // WHATWG `clearTimeout(handle)` declares `handle` as WebIDL `long`, so
    // the ECMAScript → IDL conversion runs `ToNumber` on the argument
    // before mapping to the u32 id.  So
    // `clearTimeout('1')` cancels timer 1, while still
    // propagating the TypeError from `clearTimeout(Symbol())`.  NaN /
    // non-finite / out-of-range values end up as ids we don't own and
    // fall through the `active_timer_ids` check below — no-op.
    let raw = args.first().copied().unwrap_or(JsValue::Undefined);
    let n = ctx.to_number(raw)?;
    if !n.is_finite() {
        return Ok(JsValue::Undefined);
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let id = n as u32;
    // Only record cancellations for ids we actually own.  Without this
    // guard, `clearTimeout(<bogus>)` (a spec no-op) would insert into
    // `cancelled_timers` unboundedly — a memory-DoS vector where an
    // attacker calls `clearTimeout(i)` for a huge range of unknown ids.
    // `active_timer_ids` is authoritative for both pending entries in the
    // heap and intervals that are currently firing (their id is preserved
    // on re-arm), which catches the self-cancelling interval case the
    // naive heap scan misses.
    if ctx.vm.active_timer_ids.remove(&id) {
        ctx.vm.cancelled_timers.insert(id);
        // Drop the `AbortSignal.timeout(ms)` back-ref **immediately**
        // instead of waiting for `drain_timers` to sweep the cancelled
        // entry.  Without this, a host that calls `clearTimeout(id)`
        // and never drives the event loop again would strand the
        // signal rooted via `pending_timeout_signals`.
        #[cfg(feature = "engine")]
        if !ctx.vm.pending_timeout_signals.is_empty() {
            ctx.vm.pending_timeout_signals.remove(&id);
        }
    }
    Ok(JsValue::Undefined)
}

/// `clearTimeout(id)` — WHATWG §8.7.
pub(super) fn native_clear_timeout(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    cancel_timer(ctx, args)
}

/// `clearInterval(id)` — WHATWG §8.7.
pub(super) fn native_clear_interval(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    cancel_timer(ctx, args)
}

// ---------------------------------------------------------------------------
// Drain — invoked by the event loop on each tick
// ---------------------------------------------------------------------------

// Readers: `drain_timers` is wired into `ScriptEngine::drain_timers` and the
// worker / service-worker threads under `engine`, and `tests_timer` reads it
// in tests (as does `tests_timer_checkpoint_gc`, which also calls
// `setInterval` / `queueMicrotask`); `next_timer_deadline` is read only under `engine`. The block is
// gated to those configurations; without either it has no reader. Interim
// (`#11-elidex-js-no-default-features-support`): when L3's brand-check PR-1b
// makes the timer surface engine-only, `tests_timer` and `tests_timer_checkpoint_gc` go engine-only
// with it and the `any(test, feature = "engine")` gates in this file collapse into that
// one surface gate.
#[cfg(any(test, feature = "engine"))]
impl VmInner {
    /// The earliest pending timer deadline, or `None` if no live timer is
    /// scheduled — the event-loop scheduler's next-wake hint (WHATWG HTML §8.7),
    /// exposed to the shell via `HostDriver::next_timer_deadline`.
    ///
    /// Scans the `timer_queue` heap for the minimum `deadline` among entries
    /// that are **not** lazily cancelled. `cancel_timer`
    /// (`clearTimeout`/`clearInterval`) removes the id from `active_timer_ids`
    /// and records it in `cancelled_timers`, but leaves the heap entry until
    /// [`Self::drain_timers`] physically pops it; a naive `timer_queue.peek()`
    /// would therefore return a cancelled head's deadline and wake the host
    /// scheduler spuriously early. Filtering out `cancelled_timers` (equivalently,
    /// the `active_timer_ids` authoritative live-set — for a heap entry exactly
    /// one of the two holds) yields the deadline of the next timer that will
    /// *actually* fire. Read-only (`&self`): uses `cancelled_timers.contains`,
    /// not `drain_timers`' `&mut` `.remove`.
    #[cfg(feature = "engine")]
    pub(crate) fn next_timer_deadline(&self) -> Option<Instant> {
        self.timer_queue
            .iter()
            .filter(|entry| {
                #[cfg(all(feature = "engine", feature = "compat-webapi"))]
                if self.xhr.cancelled.contains(&entry.order) {
                    return false;
                }
                !self.cancelled_timers.contains(&entry.id)
            })
            .map(|entry| entry.deadline)
            .min()
    }

    /// The post-fire checkpoint a single timer turn gets: the microtask
    /// checkpoint after a task (HTML §8.1.7.3; a user callback's own microtasks
    /// have run in [`Self::fire_current_timer`]) plus the same-window task +
    /// CE-reaction drains an `eval` runs internally. Called after **every** JS-executing fire in
    /// [`Self::drain_timers`] — a user `setTimeout`/`setInterval` callback AND
    /// an `AbortSignal.timeout` internal abort dispatch — so a later same-tick
    /// timer observes the work an earlier fire enqueued (boa parity: boa runs
    /// each ready timer through `eval`, which drains before the next). One
    /// definition for both fire paths so neither can silently skip it. Tasks +
    /// CE reactions are `engine`-only.
    fn drain_timer_fire_checkpoint(&mut self) {
        self.drain_microtasks();
        #[cfg(feature = "engine")]
        self.settle_tasks_and_reactions();
    }

    /// Fire every timer whose deadline is `<= now`.  Cancelled entries
    /// are skipped; interval entries are re-queued with `deadline + repeat`.
    ///
    /// Returns one `Result<(), String>` **per fired setTimeout/setInterval
    /// callback** (in fire order) so the `ScriptEngine::drain_timers` caller
    /// can surface a per-callback `EvalResult`; a single throwing callback is
    /// recorded as an `Err` and does NOT abort the drain.  The `Err` payload
    /// is [`Self::exception_text`] of the failure, read at fire time: a thrown
    /// object is not rooted by the returned `Vec`, so the later per-fire
    /// checkpoints (which may collect) could free it before a caller formats it.  `AbortSignal.timeout`
    /// internal fires are not user callbacks and are excluded from the vector
    /// (they have no `EvalResult`).  `Vec::len()` is the callback count for
    /// callers that only need a tally.
    ///
    /// After each fired timer it runs the per-fire checkpoint
    /// ([`Self::drain_timer_fire_checkpoint`]): each fire is its own task
    /// (HTML §8.7 timer initialization steps, step 12) and the event loop
    /// performs a microtask checkpoint after every task (HTML §8.1.7.3
    /// Processing model, step 2.8).
    ///
    /// Not re-entrant (the `current_timer` slot is single-occupancy): nothing
    /// the per-fire checkpoint runs calls back into `drain_timers`.
    pub(crate) fn drain_timers(&mut self, now: Instant) -> Vec<Result<(), String>> {
        let mut results: Vec<Result<(), String>> = Vec::new();
        loop {
            // A timer that fires is a task: a worker that closes discards it
            // (HTML §10.2.2 `dom-workerglobalscope-closing`).
            #[cfg(feature = "engine")]
            if self.worker_closing.is_set() {
                break;
            }
            // Peek before popping so that a future-dated head stays
            // scheduled; only entries whose deadline is `<= now` are
            // consumed this drain.
            let head_ready = self
                .timer_queue
                .peek()
                .is_some_and(|entry| entry.deadline <= now);
            if !head_ready {
                break;
            }
            let entry = self
                .timer_queue
                .pop()
                .expect("head_ready implies non-empty");
            if self.cancelled_timers.remove(&entry.id) {
                self.active_timer_ids.remove(&entry.id);
                continue;
            }
            let (callback, args, repeat) = match &entry.operation {
                #[cfg(all(feature = "engine", feature = "compat-webapi"))]
                TimerOperation::Xhr(route, timer) => {
                    if self.xhr.cancelled.remove(&entry.order) {
                        continue;
                    }
                    self.fire_xhr_timer(*route, *timer);
                    self.drain_timer_fire_checkpoint();
                    continue;
                }
                TimerOperation::Callback {
                    function,
                    args,
                    repeat,
                } => (*function, args.clone(), *repeat),
                #[cfg(feature = "engine")]
                TimerOperation::AbortSignal => {
                    self.active_timer_ids.remove(&entry.id);
                    self.fire_timeout_signal(entry.id);
                    continue;
                }
            };
            // Canonical statement of the `current_timer` lifetime.  Install
            // the popped entry as a GC root before invoking user code — the
            // callback can allocate arbitrarily and trigger a collection,
            // and without this slot `function` + `args` would
            // only be held in a Rust local (the heap copy was removed by
            // `pop`).  On this user-callback path the entry is held from
            // before the call, through the per-fire checkpoint (which runs
            // JS — microtasks / tasks / CE reactions — and may collect while
            // an interval's callback / args are reachable only through this
            // entry), until the re-arm / active-set decision below takes
            // it.
            let timer_id = entry.id;
            debug_assert!(
                self.current_timer.is_none(),
                "drain_timers is not re-entrant: current_timer already occupied"
            );
            self.current_timer = Some(entry);
            let fire_result = self.fire_current_timer(callback, &args).map_err(|e| {
                let text = self.exception_text(&e);
                self.write_to_console(&format!("timer callback {timer_id} threw: {text}"));
                text
            });
            results.push(fire_result);
            // Per-timer checkpoint: settle this callback's queued tasks before
            // the next ready timer runs (see [`Self::drain_timer_fire_checkpoint`]).
            self.drain_timer_fire_checkpoint();
            let entry = self.current_timer.take().expect("current_timer set above");
            // Interval re-arm.  Re-check cancellation here so that a
            // callback that cancels its own interval (the classic
            // `setInterval(() => { if (...) clearInterval(id); })`
            // pattern) does not get re-scheduled: `cancel_timer` may
            // have inserted the id into `cancelled_timers` while the
            // callback or its checkpoint was running, and we must honour that before
            // pushing the next tick back onto the heap.  Spec mapping (HTML
            // §8.7 timer initialization steps, 9.9–9.12): the post-callback
            // existence check and the step-9.11 re-arm; a cancellation from
            // the post-task checkpoint, which the spec honours at the next
            // task's step 9.2/9.3 (after the 9.11 re-arm), is folded into
            // this one re-check — same observable result, no further fire.  We keep the
            // monotonic `deadline + repeat` cadence so callbacks don't
            // drift with their own duration.
            if let Some(repeat) = repeat {
                if self.cancelled_timers.remove(&entry.id) {
                    self.active_timer_ids.remove(&entry.id);
                } else {
                    self.timer_queue.push(TimerEntry {
                        deadline: entry.deadline + repeat,
                        ..entry
                    });
                }
            } else {
                // A one-shot can clear itself during the callback or
                // checkpoint. There is no heap entry left to consume its mark.
                self.cancelled_timers.remove(&entry.id);
                self.active_timer_ids.remove(&entry.id);
            }
        }
        // Every JS-executing fire path (user callback + `AbortSignal.timeout`
        // abort) ran the per-fire checkpoint above, so the queues are already
        // settled — no separate once-at-end drain is needed.
        results
    }

    /// DOM §3.2 static timeout(milliseconds), step 3.1. Keep the
    /// registration rooted across exception allocation and listener dispatch.
    #[cfg(feature = "engine")]
    fn fire_timeout_signal(&mut self, id: u32) {
        let Some(&signal_id) = self.pending_timeout_signals.get(&id) else {
            debug_assert!(false, "missing timeout signal registration");
            return;
        };
        let reason =
            self.build_dom_exception(self.well_known.dom_exc_timeout_error, "signal timed out");
        let result = super::host::abort::internal_abort_signal(self, signal_id, reason);
        self.pending_timeout_signals.remove(&id);
        if let Err(e) = result {
            self.write_to_console(&format!("timeout signal abort {} threw: {e}", signal_id.0));
        }
        // Settle listener tasks before the next ready timer. Internal
        // operations contribute no user callback result.
        self.drain_timer_fire_checkpoint();
    }

    /// Invoke the callback of `self.current_timer` with the caller-stored
    /// args, through [`Self::invoke_callback`], so its microtasks have run when
    /// this returns; the callee's `this` is `globalThis`
    /// per HTML §8.7 timer initialization steps, steps 2 and 10.7. The caller clones the arguments
    /// so the original vector stays in the GC-rooted slot during JS.
    fn fire_current_timer(&mut self, callback: ObjectId, args: &[JsValue]) -> Result<(), VmError> {
        // Sanity: if the callback object was GC'd (shouldn't happen —
        // `current_timer` keeps it marked), bail quietly.
        let still_callable = {
            let slot = self
                .objects
                .get(callback.0 as usize)
                .and_then(Option::as_ref);
            slot.is_some_and(|o| o.kind.is_callable())
        };
        if !still_callable {
            return Ok(());
        }
        let this = JsValue::Object(self.global_object);
        self.invoke_callback(callback, this, args, |_, v| Ok(v))
            .map(|_| ())
    }
}
