//! Numeric bounds for CSS animation and transition timing inputs, in seconds.

// CSS Values 4 §5.1 permits a finite supported range. These limits are VM-defined.
pub(crate) const MIN_DURATION: f32 = 1.0 / 1_048_576.0;
pub(crate) const MAX_TIME: f32 = 2_147_483_648.0;

pub(crate) fn duration(seconds: f32) -> f32 {
    if seconds > 0.0 {
        seconds.clamp(MIN_DURATION, MAX_TIME)
    } else {
        0.0
    }
}

pub(crate) fn delay(seconds: f32) -> f32 {
    if seconds.is_nan() {
        0.0
    } else {
        seconds.clamp(-MAX_TIME, MAX_TIME)
    }
}

/// Compare the original clock operands on a rounded tie at a finite boundary.
pub(crate) fn reached_end(local: f64, delay: f32, active: f64, end: f64) -> bool {
    if active != end || !end.is_finite() {
        return active >= end;
    }
    // FastTwoSum recovers the sign of the discarded residual.
    let delay = f64::from(delay);
    if local.abs() >= delay.abs() {
        local - end >= delay
    } else {
        local >= end + delay
    }
}
