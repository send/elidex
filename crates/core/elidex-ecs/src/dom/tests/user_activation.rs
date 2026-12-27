//! The last activation timestamp and the sticky activation of a Window (HTML §6.4.1,
//! §6.4.2).

use std::time::{Duration, Instant};

use super::*;
use crate::TRANSIENT_ACTIVATION_DURATION;

const TICK: Duration = Duration::from_nanos(1);

fn window() -> (EcsDom, Entity, Instant) {
    let mut dom = EcsDom::new();
    let window = dom.create_window_root();
    // Away from the clock's origin, so that a test can go back in time.
    (dom, window, Instant::now() + TRANSIENT_ACTIVATION_DURATION)
}

#[test]
fn a_window_never_activated_has_no_transient_activation() {
    let (dom, window, now) = window();
    assert!(!dom.has_transient_activation(window, now));
}

#[test]
fn transient_activation_lasts_from_the_timestamp_until_the_duration_ends() {
    let (mut dom, window, last) = window();
    dom.notify_user_activation(window, last);
    for (now, expected) in [
        (last.checked_sub(TICK).unwrap(), false),
        (last, true),
        (
            (last + TRANSIENT_ACTIVATION_DURATION)
                .checked_sub(TICK)
                .unwrap(),
            true,
        ),
        (last + TRANSIENT_ACTIVATION_DURATION, false),
    ] {
        assert_eq!(
            dom.has_transient_activation(window, now),
            expected,
            "{now:?} after {last:?}"
        );
    }
}

#[test]
fn a_consumed_activation_ends_until_the_next_notification() {
    let (mut dom, window, now) = window();
    dom.consume_user_activation(window);
    assert!(!dom.has_transient_activation(window, now));
    dom.notify_user_activation(window, now);
    dom.consume_user_activation(window);
    assert!(!dom.has_transient_activation(window, now));
    dom.notify_user_activation(window, now + TICK);
    assert!(dom.has_transient_activation(window, now + TICK));
}

#[test]
fn sticky_activation_stays_after_the_duration_and_a_consumption() {
    let (mut dom, window, now) = window();
    let other = dom.create_window_root();
    assert!(!dom.has_sticky_activation(window));
    dom.consume_user_activation(window);
    assert!(!dom.has_sticky_activation(window));

    dom.notify_user_activation(window, now);
    assert!(dom.has_sticky_activation(window));
    assert!(!dom.has_sticky_activation(other));

    let after = now + TRANSIENT_ACTIVATION_DURATION;
    assert!(!dom.has_transient_activation(window, after));
    assert!(dom.has_sticky_activation(window));
    dom.consume_user_activation(window);
    assert!(!dom.has_transient_activation(window, now));
    assert!(dom.has_sticky_activation(window));
}

#[test]
fn a_notification_and_a_consumption_reach_one_window() {
    let (mut dom, first, now) = window();
    let second = dom.create_window_root();
    dom.notify_user_activation(first, now);
    assert!(dom.has_transient_activation(first, now));
    assert!(!dom.has_transient_activation(second, now));
    dom.notify_user_activation(second, now);
    dom.consume_user_activation(first);
    assert!(!dom.has_transient_activation(first, now));
    assert!(dom.has_transient_activation(second, now));
}
