//! `AbortSignal` static factories — `abort(reason?)` /
//! `timeout(ms)` / `any(signals)` (DOM §3.2 Interface AbortSignal: the
//! static `abort(reason)` / `timeout(milliseconds)` / `any(signals)`
//! method steps).
//!
//! Split out of [`super::abort`] to keep that module under the
//! project's 1000-line convention.  The functions live as own
//! methods on the `AbortSignal` constructor function object (not on
//! `AbortSignal.prototype`), installed by
//! [`VmInner::register_abort_signal_global`](crate::vm::VmInner::register_abort_signal_global).
//!
//! The core signal state machine ([`super::abort::abort_signal`])
//! remains in `abort.rs`; these factories compose fresh signal
//! allocation / timer scheduling with the engine-independent
//! "create a dependent abort signal" algorithm in
//! [`elidex_dom_api::abort`].

#![cfg(feature = "engine")]

use elidex_dom_api::abort::{create_dependent_abort_signal, AbortSignalGraph};

use super::super::value::{JsValue, NativeContext, ObjectKind, VmError};

use super::super::webidl_sequence::{webidl_sequence_to_vec, SeqMessages};
use super::abort::materialise_abort_reason;

/// `AbortSignal.abort(reason?)` — returns an already-aborted signal
/// (DOM §3.2 "The static abort(reason) method steps").  Observably
/// equivalent to:
///
/// ```js
/// const c = new AbortController();
/// c.abort(reason);
/// c.signal;
/// ```
///
/// …but without allocating the controller.  The steps only *set* the
/// new signal's abort reason (step 2) and return it — no abort steps run
/// (a fresh signal has no listeners or algorithms).
pub(super) fn native_abort_signal_static_abort(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let signal_id = ctx.vm.create_abort_signal();
    // Static abort(reason) method steps step 2.
    let reason =
        materialise_abort_reason(ctx.vm, args.first().copied().unwrap_or(JsValue::Undefined));
    ctx.vm.set_abort_reason(signal_id, reason);
    Ok(JsValue::Object(signal_id))
}

/// `AbortSignal.timeout(ms)` — returns a signal that aborts with a
/// `DOMException("TimeoutError")` reason after `ms` milliseconds
/// (DOM §3.2 "The static timeout(milliseconds) method steps").  The timer is managed via
/// [`VmInner::pending_timeout_signals`](super::super::VmInner);
/// on fire, the VM synthesises an internal abort *without*
/// invoking any JS callback.
pub(super) fn native_abort_signal_static_timeout(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let ms_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let ms = ctx.to_number(ms_arg)?;
    // Share the setTimeout clamp so `AbortSignal.timeout(Number.MAX_VALUE)`
    // cannot overflow `Instant::now() + delay` and panic the VM.
    let delay = super::super::natives_timer::clamp_delay_to_duration(ms);

    let signal_id = ctx.vm.create_abort_signal();
    // Reserve a timer id + push a heap entry.  The callback slot is
    // a placeholder (we skip the JS dispatch when
    // `pending_timeout_signals` has the entry); passing the signal
    // itself as a stand-in avoids a fresh native-function alloc,
    // and the drain guard never reads it.
    let timer_id = ctx.vm.next_timer_id;
    ctx.vm.next_timer_id = ctx.vm.next_timer_id.wrapping_add(1);
    ctx.vm.active_timer_ids.insert(timer_id);
    ctx.vm.pending_timeout_signals.insert(timer_id, signal_id);
    ctx.vm
        .timer_queue
        .push(super::super::natives_timer::TimerEntry {
            id: timer_id,
            deadline: std::time::Instant::now() + delay,
            callback: signal_id,
            repeat: None,
            args: Vec::new(),
        });
    Ok(JsValue::Object(signal_id))
}

/// `AbortSignal.any(signals)` — DOM §3.2 "The static any(signals) method
/// steps are to return the result of creating a dependent abort signal from
/// signals using AbortSignal and the current realm."
///
/// The algorithm itself is [`create_dependent_abort_signal`] in
/// [`elidex_dom_api::abort`]; this native keeps what is engine-bound: the
/// argument read, the brand checks and the allocation of the result.  The
/// result records the **non-dependent** sources of its inputs (a dependent
/// input contributes its own source signals), so no dependent signal has
/// dependent signals of its own and a source's abort reaches every
/// transitive dependent in one step.
///
/// Web IDL §3.2.21.1 converts each signal before the next step.
pub(super) fn native_abort_signal_static_any(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let iterable = args.first().copied().unwrap_or(JsValue::Undefined);
    let msgs = SeqMessages {
        not_iterable: "AbortSignal.any: expected an iterable of AbortSignals",
        iter_not_object: "AbortSignal.any: iterator must return an object",
        cap_exceeded: "AbortSignal.any: too many signals",
    };
    let inputs =
        webidl_sequence_to_vec(
            ctx,
            iterable,
            usize::MAX,
            &msgs,
            |ctx, _, value| match value {
                JsValue::Object(id)
                    if matches!(ctx.vm.get_object(id).kind, ObjectKind::AbortSignal) =>
                {
                    Ok(id)
                }
                _ => Err(VmError::type_error(
                    "AbortSignal.any: iterable element is not an AbortSignal",
                )),
            },
        )?;

    // The iterator may have been the last owner of a yielded signal.
    let mut frame = ctx.vm.push_stack_scope();
    frame
        .stack
        .extend(inputs.iter().copied().map(JsValue::Object));
    let result = frame.create_abort_signal();
    create_dependent_abort_signal(&mut *frame, result, &inputs);
    Ok(JsValue::Object(result))
}
