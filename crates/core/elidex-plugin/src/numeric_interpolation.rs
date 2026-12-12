/// CSS Values 4 §5.3.1 weighted interpolation, including extrapolation.
#[must_use]
pub fn weighted_sum(from: f64, to: f64, progress: f64) -> f64 {
    if progress == 0.0 || from == to {
        return from;
    }
    if progress == 1.0 {
        return to;
    }
    (1.0 - progress) * from + progress * to
}

#[cfg(test)]
mod tests {
    use super::weighted_sum;

    #[test]
    fn weighted_scalars_cover_endpoints_cancellation_and_extrapolation() {
        let small = 2.0_f64.powi(-54);
        let near_end = 1.0_f64.next_down();
        // The exact dyadic sum 3·2^-54 - 2^-107 rounds to 3·2^-54.
        for (from, to, progress, expected) in [
            (1.0, small, near_end, 3.0 * small),
            (small, 1.0, 0.0, small),
            (1.0, small, 1.0, small),
            (0.0, 1.0, 0.0_f64.next_up(), 0.0_f64.next_up()),
            (f64::MAX, f64::MAX, 2.0, f64::MAX),
            (-f64::MAX, f64::MAX, 0.5, 0.0),
            (1.0, 3.0, -0.5, 0.0),
            (3.0, 1.0, 1.5, 0.0),
        ] {
            assert_eq!(weighted_sum(from, to, progress), expected);
        }
    }
}
