//! Integer iteration boundaries for CSS Animations 2 §5.1 event comparison.
use num_bigint::BigInt;
use num_traits::{Float, ToPrimitive};

use super::AnimationInstance;

// A 29-bit integer times a binary32 duration fits exactly in binary64.
const SMALL_LIMIT: u32 = 1 << 29;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum IterationIndex {
    Small(u32),
    Large(BigInt),
}

impl IterationIndex {
    pub(super) fn at(anim: &AnimationInstance, active_time: f64) -> Self {
        debug_assert!(
            (crate::time::MIN_DURATION..=crate::time::MAX_TIME).contains(&anim.duration())
        );
        debug_assert!(anim.delay().abs() <= crate::time::MAX_TIME);
        let duration = f64::from(anim.duration());
        let candidate = (active_time / duration).floor();
        if candidate < f64::from(SMALL_LIMIT) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let index = candidate as u32;
            // Test against the original clock operands when subtraction rounded
            // onto (or division rounded across) an integer boundary.
            return Self::Small(
                if !anim.reached_active_end(active_time, candidate * duration) {
                    index - 1
                } else if anim.reached_active_end(active_time, (candidate + 1.0) * duration) {
                    index + 1
                } else {
                    index
                },
            );
        }

        // Binary clock inputs are dyadic rationals. Align them to integer units
        // before subtracting and dividing so even subnormal durations retain
        // every iteration bit. Only unusually large iteration counts allocate.
        let local = anim.elapsed.integer_decode();
        let delay = f64::from(anim.delay()).integer_decode();
        let duration = duration.integer_decode();
        let unit = [local, delay, duration]
            .into_iter()
            .filter(|(mantissa, _, _)| *mantissa != 0)
            .map(|(_, exponent, _)| exponent)
            .min()
            .expect("positive active duration");
        let index = (in_units(local, unit) - in_units(delay, unit)) / in_units(duration, unit);
        if let Some(small) = index.to_u32().filter(|&n| n <= SMALL_LIMIT) {
            Self::Small(small)
        } else {
            Self::Large(index)
        }
    }

    /// Convert the exact boundary to payload and local scheduling time separately.
    pub(crate) fn boundary(&self, duration: f32, delay: f32, next: bool) -> (f64, f64) {
        let delay = f64::from(delay);
        let duration = f64::from(duration);
        match self {
            Self::Small(n) => {
                let n = f64::from(*n) + f64::from(u8::from(next));
                (n * duration, n.mul_add(duration, delay))
            }
            Self::Large(n) => {
                let duration = duration.integer_decode();
                let delay = delay.integer_decode();
                let unit = if delay.0 == 0 {
                    duration.1
                } else {
                    duration.1.min(delay.1)
                };
                let elapsed = (n + u8::from(next)) * in_units(duration, unit);
                let local = &elapsed + in_units(delay, unit);
                (seconds(&elapsed, unit), scheduled_seconds(&local, unit))
            }
        }
    }
}

fn in_units((mantissa, exponent, sign): (u64, i16, i8), unit: i16) -> BigInt {
    if mantissa == 0 {
        return BigInt::from(0);
    }
    (BigInt::from(mantissa) * sign) << u32::try_from(exponent - unit).expect("common unit")
}

fn seconds(value: &BigInt, unit: i16) -> f64 {
    // Scale before conversion when the integer alone would overflow binary64.
    let shift = value.bits().saturating_sub(1023);
    let mantissa = (value >> shift).to_f64().expect("at most 1023 bits");
    mantissa * 2.0_f64.powi(i32::from(unit) + i32::try_from(shift).expect("binary clock width"))
}

/// Round the signed scheduling boundary once, after the delay was added in integer units.
fn scheduled_seconds(value: &BigInt, unit: i16) -> f64 {
    let magnitude = value.magnitude();
    let shift = magnitude.bits().saturating_sub(53);
    let mut significand = (magnitude >> shift).to_u64().expect("at most 53 bits");
    if shift > 0 && magnitude.bit(shift - 1) {
        let above_half = magnitude
            .trailing_zeros()
            .is_some_and(|zeros| zeros < shift - 1);
        if above_half || significand % 2 == 1 {
            significand += 1;
        }
    }
    // The only possible carry is exactly 2^53, also representable in binary64.
    #[allow(clippy::cast_precision_loss)]
    let rounded = significand as f64
        * 2.0_f64.powi(i32::from(unit) + i32::try_from(shift).expect("binary clock width"));
    if value.sign() == num_bigint::Sign::Minus {
        -rounded
    } else {
        rounded
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        style::{AnimStyle, IterationCount},
        SingleAnimationSpec,
    };

    fn reverse_boundary(local: f64, duration: f32, delay: f32) -> f64 {
        let mut style = AnimStyle::default();
        style.animation_name.push("test".into());
        let spec = SingleAnimationSpec {
            duration,
            delay,
            iteration_count: IterationCount::Infinite,
            ..style.animation_spec(0)
        };
        let mut anim = AnimationInstance::new(&spec, 0.0);
        anim.elapsed = local;
        let index = IterationIndex::at(&anim, local - f64::from(delay));
        index.boundary(duration, delay, true).1
    }

    #[test]
    fn reverse_boundary_rounds_the_positive_delay_above_halfway() {
        assert_eq!(
            reverse_boundary(626_540.118_104_424, 0.00054164958, 2.3827069e-26),
            626_540.118_467_860_3
        );
    }

    #[test]
    fn reverse_boundary_preserves_a_small_delay_at_a_larger_index() {
        assert_eq!(
            reverse_boundary(863_598.362_758_403, 0.00018637409, 2.3331782e-22),
            863_598.362_828_051_1
        );
    }
}
