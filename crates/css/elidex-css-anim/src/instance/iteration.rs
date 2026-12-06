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
                (seconds(&elapsed, unit), seconds(&local, unit))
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
