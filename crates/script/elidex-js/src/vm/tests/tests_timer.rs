//! Timer tests (WHATWG HTML §8.7).
//!
//! `setTimeout`/`setInterval` schedule callbacks on the VM's timer heap;
//! `clearTimeout`/`clearInterval` cancel them.  Driving is deterministic
//! in tests via [`VmInner::drain_timers(now)`] — we pass explicit
//! `Instant` values so "advance time" doesn't depend on wall-clock.

use std::time::{Duration, Instant};

use super::helpers::stamped_deadline;
use super::Vm;
use crate::vm::value::JsValue;

fn installed_vm() -> Vm {
    Vm::new()
}

/// The last instant strictly before `deadline`: draining at it must not fire
/// the timer stamped with `deadline`.
fn just_before(deadline: Instant) -> Instant {
    deadline
        .checked_sub(Duration::from_nanos(1))
        .expect("a stamp of now + delay is later than Instant's origin")
}

/// The stamp carries the delay the engine applied: with `t0` read before the
/// registering `eval` and `t1` after it, the engine's own `now` lies in
/// `[t0, t1]`, so `d = now + delay` lies in `[t0 + delay, t1 + delay]`.  Both
/// bounds hold however slow the machine is, and a missing or wrong delay
/// (e.g. a coercion that yields 0) falls outside them.
fn assert_stamp_delay(t0: Instant, d: Instant, t1: Instant, delay: Duration) {
    assert!(
        t0 + delay <= d && d <= t1 + delay,
        "stamp is not registration + {delay:?}"
    );
}

// ─── Basic scheduling ────────────────────────────────────────────────────

#[test]
fn one_shot_self_clear_releases_id_after_checkpoint() {
    let mut vm = installed_vm();
    vm.eval("const id = setTimeout(() => clearTimeout(id), 0);")
        .unwrap();
    let deadline = stamped_deadline(&vm);
    assert_eq!(vm.inner.drain_timers(deadline), vec![Ok(())]);
    assert!(vm.inner.cancelled_timers.is_empty());
    assert!(vm.inner.active_timer_ids.is_empty());
}

#[test]
fn set_timeout_returns_numeric_id() {
    let mut vm = installed_vm();
    let r = vm.eval("setTimeout(() => {}, 100);").unwrap();
    assert!(matches!(r, JsValue::Number(_)));
}

#[test]
fn set_timeout_unique_ids_per_call() {
    let mut vm = installed_vm();
    let a = vm.eval("setTimeout(() => {}, 100);").unwrap();
    let b = vm.eval("setTimeout(() => {}, 100);").unwrap();
    match (a, b) {
        (JsValue::Number(x), JsValue::Number(y)) => assert_ne!(x, y),
        _ => panic!("non-number ids"),
    }
}

// ─── Drain fires expired callbacks ────────────────────────────────────────

#[test]
fn drain_fires_expired_set_timeout() {
    let mut vm = installed_vm();
    let t0 = Instant::now();
    vm.eval("globalThis.x = 0; setTimeout(() => { globalThis.x = 42; }, 10);")
        .unwrap();
    let t1 = Instant::now();
    let d = stamped_deadline(&vm);
    assert_stamp_delay(t0, d, t1, Duration::from_millis(10));
    // Before the deadline — nothing fires.
    vm.inner.drain_timers(just_before(d));
    assert_eq!(vm.get_global("x"), Some(JsValue::Number(0.0)));
    // At the deadline (`entry.deadline <= now`) — the 10 ms timer fires.
    vm.inner.drain_timers(d);
    assert_eq!(vm.get_global("x"), Some(JsValue::Number(42.0)));
}

#[test]
fn drain_passes_extra_args_to_callback() {
    let mut vm = installed_vm();
    vm.eval(
        "globalThis.out = 0; \
         setTimeout((a, b) => { globalThis.out = a + b; }, 0, 3, 4);",
    )
    .unwrap();
    vm.inner
        .drain_timers(Instant::now() + Duration::from_millis(1));
    assert_eq!(vm.get_global("out"), Some(JsValue::Number(7.0)));
}

#[test]
fn set_timeout_string_delay_is_coerced_via_to_number() {
    // WHATWG §8.7 step 2: `timeout` is converted via ToNumber.  Browsers
    // accept `setTimeout(fn, '10')` as 10 ms — the delay argument takes
    // the same coercion path as any other numeric-typed API.
    let mut vm = installed_vm();
    let t0 = Instant::now();
    vm.eval("globalThis.fired = 0; setTimeout(() => { globalThis.fired = 1; }, '10');")
        .unwrap();
    let t1 = Instant::now();
    // d = registration + 10 ms.
    let d = stamped_deadline(&vm);
    assert_stamp_delay(t0, d, t1, Duration::from_millis(10));
    // Just before the deadline: nothing fires.
    vm.inner.drain_timers(just_before(d));
    assert_eq!(vm.get_global("fired"), Some(JsValue::Number(0.0)));
    // At the 10 ms deadline: coercion succeeded.
    vm.inner.drain_timers(d);
    assert_eq!(vm.get_global("fired"), Some(JsValue::Number(1.0)));
}

#[test]
fn set_timeout_non_finite_delay_clamps_to_zero() {
    // `undefined` → NaN under ToNumber → clamp to 0; equivalent to
    // `setTimeout(fn, 0)` in browsers.
    let mut vm = installed_vm();
    vm.eval("globalThis.fired = 0; setTimeout(() => { globalThis.fired = 1; });")
        .unwrap();
    vm.inner.drain_timers(Instant::now());
    assert_eq!(vm.get_global("fired"), Some(JsValue::Number(1.0)));
}

#[test]
fn drain_skips_non_expired() {
    let mut vm = installed_vm();
    let t0 = Instant::now();
    vm.eval("globalThis.fired = 0; setTimeout(() => { globalThis.fired = 1; }, 1000);")
        .unwrap();
    let t1 = Instant::now();
    // d = registration + 1000 ms.
    let d = stamped_deadline(&vm);
    assert_stamp_delay(t0, d, t1, Duration::from_millis(1000));
    vm.inner.drain_timers(just_before(d));
    assert_eq!(vm.get_global("fired"), Some(JsValue::Number(0.0)));
}

// ─── clearTimeout ────────────────────────────────────────────────────────

#[test]
fn clear_timeout_prevents_fire() {
    let mut vm = installed_vm();
    vm.eval(
        "globalThis.fired = 0; \
         var id = setTimeout(() => { globalThis.fired = 1; }, 10); \
         clearTimeout(id);",
    )
    .unwrap();
    vm.inner
        .drain_timers(Instant::now() + Duration::from_millis(100));
    assert_eq!(vm.get_global("fired"), Some(JsValue::Number(0.0)));
}

#[test]
fn clear_timeout_unknown_id_is_noop() {
    let mut vm = installed_vm();
    // Should not throw; silently ignores unknown ids (spec).
    vm.eval("clearTimeout(99999);").unwrap();
}

#[test]
fn clear_timeout_string_handle_is_coerced_via_to_number() {
    // WHATWG handle is WebIDL `long`, so `clearTimeout('1')` must ToNumber
    // the string and cancel the matching numeric id (Copilot PR #71 #13).
    let mut vm = installed_vm();
    vm.eval(
        "globalThis.fired = 0; \
         var id = setTimeout(() => { globalThis.fired = 1; }, 10); \
         clearTimeout(String(id));",
    )
    .unwrap();
    vm.inner
        .drain_timers(Instant::now() + Duration::from_millis(100));
    assert_eq!(vm.get_global("fired"), Some(JsValue::Number(0.0)));
}

#[test]
fn clear_timeout_symbol_handle_throws_type_error() {
    // ToNumber(Symbol) throws TypeError per ECMA-262 §7.1.4; the WebIDL
    // long coercion surfaces that same exception to the caller.
    let mut vm = installed_vm();
    let result = vm.eval("clearTimeout(Symbol());");
    assert!(result.is_err(), "clearTimeout(Symbol()) should throw");
}

#[test]
fn clear_timeout_unknown_id_does_not_accumulate_in_cancelled_set() {
    // Regression guard for Copilot PR #71 #6: `clearTimeout(<bogus>)`
    // used to insert every id into `cancelled_timers` unconditionally,
    // which a malicious script could exploit as a memory-DoS vector
    // (insert 2^32 distinct ids for ~16 GiB of HashSet).  We now only
    // record cancellations for ids that are currently pending, so a
    // burst of clearTimeout calls against unknown ids must leave the
    // set untouched.
    let mut vm = installed_vm();
    vm.eval(
        "for (var i = 1000; i < 1050; i++) { clearTimeout(i); } \
         for (var j = 2000; j < 2050; j++) { clearInterval(j); }",
    )
    .unwrap();
    assert!(
        vm.inner.cancelled_timers.is_empty(),
        "cancelled_timers must not grow for unknown ids (got {} entries)",
        vm.inner.cancelled_timers.len()
    );
}

// ─── setInterval ─────────────────────────────────────────────────────────

#[test]
fn set_interval_re_arms_after_each_fire() {
    let mut vm = installed_vm();
    let t0 = Instant::now();
    vm.eval(
        "globalThis.count = 0; \
         setInterval(() => { globalThis.count += 1; }, 10);",
    )
    .unwrap();
    let t1 = Instant::now();
    // Base = the engine's stamp `d` (first fire).  `drain_timers` re-arms at
    // the fired entry's `deadline + repeat` (not from `now`), so fires land at
    // exactly d, d+10, d+20, ... independent of when drain is called.
    let d = stamped_deadline(&vm);
    assert_stamp_delay(t0, d, t1, Duration::from_millis(10));
    // d + 25 ms covers d, d+10, d+20 — exactly 3 fires.
    vm.inner.drain_timers(d + Duration::from_millis(25));
    assert_eq!(vm.get_global("count"), Some(JsValue::Number(3.0)));
    // d + 65 ms additionally covers d+30, d+40, d+50, d+60 — 4 more.
    vm.inner.drain_timers(d + Duration::from_millis(65));
    assert_eq!(vm.get_global("count"), Some(JsValue::Number(7.0)));
}

#[test]
fn set_interval_zero_delay_does_not_infinite_loop() {
    // Regression guard for Copilot PR #71 #10: `setInterval(fn, 0)` used
    // to re-arm with `deadline + 0ms`, so the heap head stayed `<= now`
    // forever and `drain_timers` spun indefinitely.  We now clamp the
    // interval period to MIN_INTERVAL_REPEAT_MS (4 ms), so a single
    // `drain_timers` call fires a bounded number of times for any finite
    // `now` window.
    let mut vm = installed_vm();
    let t0 = Instant::now();
    vm.eval(
        "globalThis.count = 0; \
         setInterval(() => { globalThis.count += 1; }, 0);",
    )
    .unwrap();
    let t1 = Instant::now();
    // Base = the engine's stamp `d` (delay 0 => registration instant), so the
    // window d..d+20 ms is fixed.  With a 4 ms floor the interval fires at
    // d, d+4, ..., d+20 (exactly 6 times, pinning the floor); without the clamp
    // drain_timers never returns (the test would time out).
    let d = stamped_deadline(&vm);
    // The first deadline is the requested delay (0), not the 4 ms repeat floor.
    assert_stamp_delay(t0, d, t1, Duration::ZERO);
    vm.inner.drain_timers(d + Duration::from_millis(20));
    let fired = match vm.get_global("count") {
        Some(JsValue::Number(n)) => n,
        other => panic!("expected numeric count, got {other:?}"),
    };
    assert_eq!(fired, 6.0, "expected d, d+4, ..., d+20, got {fired}");
}

#[test]
fn clear_interval_stops_repetition() {
    let mut vm = installed_vm();
    vm.eval(
        "globalThis.count = 0; \
         globalThis.id = setInterval(() => { \
             globalThis.count += 1; \
             if (globalThis.count >= 2) clearInterval(globalThis.id); \
         }, 10);",
    )
    .unwrap();
    vm.inner
        .drain_timers(Instant::now() + Duration::from_millis(100));
    assert_eq!(vm.get_global("count"), Some(JsValue::Number(2.0)));
}

// ─── Drain flushes microtasks after timers ────────────────────────────────

#[test]
fn drain_timers_flushes_microtasks_after() {
    // HTML §8.1.7.3 (perform a microtask checkpoint): microtasks run after each macrotask.  A
    // timer callback that schedules a microtask should see it drain
    // during the same drain_timers call.
    let mut vm = installed_vm();
    vm.eval(
        "globalThis.log = ''; \
         setTimeout(() => { \
             globalThis.log += 'T'; \
             queueMicrotask(() => { globalThis.log += 'M'; }); \
         }, 0);",
    )
    .unwrap();
    vm.inner
        .drain_timers(Instant::now() + Duration::from_millis(1));
    match vm.get_global("log") {
        Some(JsValue::String(id)) => assert_eq!(vm.get_string(id), "TM"),
        other => panic!("expected log string, got {other:?}"),
    }
}

// ─── Non-callable handler throws ──────────────────────────────────────────

#[test]
fn set_timeout_non_callable_throws_typeerror() {
    let mut vm = installed_vm();
    assert!(vm.eval("setTimeout(42, 10);").is_err());
}

// ─── Negative / non-finite delay clamps to 0 ──────────────────────────────

#[test]
fn set_timeout_negative_delay_clamps_to_zero() {
    let mut vm = installed_vm();
    vm.eval(
        "globalThis.fired = 0; \
         setTimeout(() => { globalThis.fired = 1; }, -100);",
    )
    .unwrap();
    // 0 ms deadline: fires on the very next drain.
    vm.inner
        .drain_timers(Instant::now() + Duration::from_millis(1));
    assert_eq!(vm.get_global("fired"), Some(JsValue::Number(1.0)));
}
