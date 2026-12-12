//! Tests for the HTML §4.10.5.4 stepUp/stepDown algorithm and the
//! floating-point parsers it uses (split from `input_tests.rs` to keep
//! both test files under the 1000-line convention).

use super::*;
use crate::FormControlKind;

// -- apply_step tests (D-2 hoist target) -----------------------

fn make_state(kind: FormControlKind, value: &str, step: Option<&str>) -> FormControlState {
    make_state_mm(kind, value, step, None, None)
}

/// `make_state` with `min`/`max` content attributes (HTML §4.10.5.3.7).
/// The `value` here is the IDL value (dirty), so `default_value` (the
/// `value` content attribute / step base fallback) stays empty unless a
/// test sets it explicitly via `set_value_initial`.
fn make_state_mm(
    kind: FormControlKind,
    value: &str,
    step: Option<&str>,
    min: Option<&str>,
    max: Option<&str>,
) -> FormControlState {
    let mut s = FormControlState {
        kind,
        ..Default::default()
    };
    s.set_value(value.to_string());
    s.step = step.map(String::from);
    s.min = min.map(String::from);
    s.max = max.map(String::from);
    s
}

#[test]
fn apply_step_number_default_step_one() {
    let mut s = make_state(FormControlKind::Number, "5", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "6");
}

#[test]
fn apply_step_range_descending() {
    let mut s = make_state(FormControlKind::Range, "10", Some("2"));
    assert!(apply_step(&mut s, 3.0, -1.0).is_ok());
    assert_eq!(s.value(), "4");
}

#[test]
fn apply_step_unsupported_kind_returns_not_supported() {
    let mut s = make_state(FormControlKind::TextInput, "abc", None);
    assert_eq!(apply_step(&mut s, 1.0, 1.0), Err(StepError::NotSupported));
    // Value untouched.
    assert_eq!(s.value(), "abc");
}

#[test]
fn apply_step_invalid_step_falls_back_to_one() {
    let mut s = make_state(FormControlKind::Number, "0", Some("not-a-number"));
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "1");
}

#[test]
fn apply_step_empty_value_treated_as_zero() {
    let mut s = make_state(FormControlKind::Number, "", Some("2"));
    assert!(apply_step(&mut s, 5.0, 1.0).is_ok());
    assert_eq!(s.value(), "10");
}

#[test]
fn apply_step_fractional_step() {
    let mut s = make_state(FormControlKind::Number, "1", Some("0.5"));
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    // f64 1.5 prints as "1.5" via to_string.
    assert_eq!(s.value(), "1.5");
}

// -- §4.10.5.4 step 1/2: applicability + allowed value step ----

#[test]
fn apply_step_any_returns_no_allowed_value_step() {
    // step="any" (ASCII case-insensitive) → no allowed value step
    // → InvalidStateError (HTML §4.10.5.4 step 2).
    for raw in ["any", "ANY", "Any"] {
        let mut s = make_state(FormControlKind::Number, "5", Some(raw));
        assert_eq!(
            apply_step(&mut s, 1.0, 1.0),
            Err(StepError::NoAllowedValueStep),
            "step={raw:?}"
        );
        // Value untouched on error.
        assert_eq!(s.value(), "5");
    }
}

#[test]
fn apply_step_any_on_range_returns_no_allowed_value_step() {
    let mut s = make_state(FormControlKind::Range, "5", Some("any"));
    assert_eq!(
        apply_step(&mut s, 1.0, 1.0),
        Err(StepError::NoAllowedValueStep)
    );
}

#[test]
fn apply_step_zero_and_negative_step_fall_back_to_default() {
    // step ≤ 0 falls back to the default step (1), NOT "any"
    // (HTML §4.10.5.3.8 rule 4).
    for raw in ["0", "-1", "-2.5"] {
        let mut s = make_state(FormControlKind::Number, "5", Some(raw));
        assert!(apply_step(&mut s, 1.0, 1.0).is_ok(), "step={raw:?}");
        assert_eq!(s.value(), "6", "step={raw:?}");
    }
}

// -- §4.10.5.4 step 7: round-to-step-base snapping -------------

#[test]
fn apply_step_unaligned_snaps_up() {
    // value=5 step=10 base=0: 5 is not on the grid {0,10,20,…};
    // stepUp snaps to the nearest aligned value above (10), not 15.
    let mut s = make_state_mm(FormControlKind::Number, "5", Some("10"), Some("0"), None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "10");
}

#[test]
fn apply_step_unaligned_snaps_down() {
    // Same grid; stepDown snaps to the nearest aligned value below (0).
    let mut s = make_state_mm(FormControlKind::Number, "5", Some("10"), Some("0"), None);
    assert!(apply_step(&mut s, 1.0, -1.0).is_ok());
    assert_eq!(s.value(), "0");
}

// -- HTML §4.10.5.3.8 step base used by §4.10.5.4 step 7 --

#[test]
fn apply_step_step_base_from_min_attr() {
    // base = min attr (3); grid {3,13,23,…}; value=3 aligned →
    // stepUp adds one step → 13.
    let mut s = make_state_mm(FormControlKind::Number, "3", Some("10"), Some("3"), None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "13");
}

#[test]
fn apply_step_step_base_from_value_content_attr() {
    // No min attr → base = value content attribute (default_value=2);
    // grid {2,12,22,…}; value=2 aligned → stepUp → 12.  If the base
    // were 0 the value would snap instead, so 12 proves the source.
    let mut s = make_state(FormControlKind::Number, "", Some("10"));
    s.set_value_initial("2".to_string());
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "12");
}

// -- §4.10.5.4 steps 8/9: min/max clamping ---------------------

#[test]
fn apply_step_clamps_up_to_minimum() {
    // base=min=5, grid {5,15,25,…}; value=15 stepDown by 2 → -5,
    // below min → clamp up to the smallest aligned value ≥ 5 (= 5).
    let mut s = make_state_mm(
        FormControlKind::Number,
        "15",
        Some("10"),
        Some("5"),
        Some("100"),
    );
    assert!(apply_step(&mut s, 2.0, -1.0).is_ok());
    assert_eq!(s.value(), "5");
}

#[test]
fn apply_step_clamps_down_to_maximum() {
    // base=0, grid {0,10,20,…}; value=20 stepUp by 10 → 120, above max
    // → clamp down to the largest aligned value ≤ 95 (= 90).  90 is
    // still above the starting value (20), so step 10 does not nullify.
    let mut s = make_state_mm(
        FormControlKind::Number,
        "20",
        Some("10"),
        Some("0"),
        Some("95"),
    );
    assert!(apply_step(&mut s, 10.0, 1.0).is_ok());
    assert_eq!(s.value(), "90");
}

// -- §4.10.5.4 steps 3 and 10: early returns -------------------

#[test]
fn apply_step_min_greater_than_max_is_noop() {
    // Step 3: min > max → return, value unchanged.
    let mut s = make_state_mm(
        FormControlKind::Number,
        "5",
        Some("1"),
        Some("10"),
        Some("0"),
    );
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "5");
}

#[test]
fn apply_step_no_aligned_value_in_range_is_noop() {
    // The minimum 1 is the step base, so 1 lies in [1, 9] and step 4
    // does not return. Step 7 moves 3 up to 11, step 9 clamps to 1,
    // and step 10 rejects that decrease, leaving 3 unchanged.
    let mut s = make_state_mm(
        FormControlKind::Number,
        "3",
        Some("10"),
        Some("1"),
        Some("9"),
    );
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "3");
}

#[test]
fn apply_step_reverse_overshoot_is_noop() {
    // Spec example: <input type=number value=1 max=0>.stepUp() does
    // not change the value (step 10 — value would drop below the
    // starting point).
    let mut s = make_state_mm(FormControlKind::Number, "1", None, None, Some("0"));
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "1");
}

// -- range type defaults (HTML §4.10.5.1.13) -------------------

#[test]
fn apply_step_range_default_max_clamps_to_100() {
    // Range has a default maximum of 100; value=100 stepUp clamps
    // back down to 100 (no min/max attrs present).
    let mut s = make_state(FormControlKind::Range, "100", Some("10"));
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "100");
}

#[test]
fn apply_step_range_default_min_clamps_to_0() {
    // Range has a default minimum of 0; value=0 stepDown clamps to 0.
    let mut s = make_state(FormControlKind::Range, "0", Some("10"));
    assert!(apply_step(&mut s, 1.0, -1.0).is_ok());
    assert_eq!(s.value(), "0");
}

#[test]
fn apply_step_number_has_no_default_min_max() {
    // Unlike range, number has no default min/max, so a large stepUp
    // is not clamped.
    let mut s = make_state(FormControlKind::Number, "0", Some("10"));
    assert!(apply_step(&mut s, 50.0, 1.0).is_ok());
    assert_eq!(s.value(), "500");
}

#[test]
fn apply_step_large_magnitude_unaligned_still_snaps() {
    // With base zero and step one, the half-step offset is off-grid.
    // HTML §4.10.5.4 step 7 moves the value up to 500000001.
    let mut s = make_state(FormControlKind::Number, "500000000.5", Some("1"));
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "500000001");
}

#[test]
fn apply_step_very_large_magnitude_unaligned_still_snaps() {
    // The half-step offset survives binary64 conversion at this magnitude.
    // The computed tolerance is below 0.25 here, so the case exercises
    // snapping without reaching the cap.
    let mut s = make_state(FormControlKind::Number, "100000000000000.5", Some("1"));
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "100000000000001");
}

#[test]
fn apply_step_aligned_value_with_min_and_small_step_cancellation() {
    // The decimal offset 4.1 − 4 equals one step of 0.1. Binary64 puts
    // the ratio just below one. Check that stepping advances to about
    // 4.2 despite the rounding error (#11-input-number-decimal-precision).
    let mut s = make_state_mm(FormControlKind::Number, "4.1", Some("0.1"), Some("4"), None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    let got: f64 = s.value().parse().unwrap();
    assert!((got - 4.2).abs() < 1e-9, "expected ~4.2, got {}", s.value());
}

#[test]
fn apply_step_aligned_value_with_large_base_small_step() {
    // The decimal offset is one step. The binary64 ratio is just above
    // one. This checks the resulting value, not which step 7 branch ran.
    let mut s = make_state_mm(
        FormControlKind::Number,
        "16.001",
        Some("0.001"),
        Some("16"),
        None,
    );
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    let got: f64 = s.value().parse().unwrap();
    assert!(
        (got - 16.002).abs() < 1e-9,
        "expected ~16.002, got {}",
        s.value()
    );
}

#[test]
fn apply_step_invalid_value_string_treated_as_empty() {
    // The number-state value is sanitized to a valid floating-point
    // number or empty (HTML §4.10.5.1.12); a non-valid stored value
    // (e.g. "1e", which the permissive attribute parser would read as 1)
    // must be the error/empty case → 0, so stepUp yields 1, not 2.
    // (Codex PR#344 round 4.)
    let mut s = make_state(FormControlKind::Number, "1e", Some("1"));
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "1");
}

#[test]
fn apply_step_clamps_to_on_grid_max_under_float_noise() {
    // Step 9 targets the aligned maximum 0.3. The computed ratio is
    // just below one, so flooring it directly would give 0.2. Check the
    // result within the assertion's tolerance (#11-input-number-decimal-precision).
    let mut s = make_state_mm(
        FormControlKind::Number,
        "0.2",
        Some("0.1"),
        Some("0.2"),
        Some("0.3"),
    );
    assert!(apply_step(&mut s, 5.0, 1.0).is_ok());
    let got: f64 = s.value().parse().unwrap();
    assert!((got - 0.3).abs() < 1e-9, "expected ~0.3, got {}", s.value());
}

#[test]
fn apply_step_non_finite_result_is_noop() {
    // f64 overflow guard: a pathologically large step with no maximum
    // makes step×n overflow to infinity; the value must NOT become
    // "inf" — the step is a no-op instead.
    let mut s = make_state(FormControlKind::Number, "0", Some("1e308"));
    assert!(apply_step(&mut s, 10.0, 1.0).is_ok());
    assert_eq!(s.value(), "0");
}

// -- convert-number-to-string boundary (steps 11-12) -----------

#[test]
fn apply_step_fractional_round_trips_cleanly() {
    // Guard against f64 noise leaking into the value string: 0.3 on a
    // 0.1 grid steps up to 0.4 and serializes as "0.4", not
    // "0.4000000000000001".
    let mut s = make_state(FormControlKind::Number, "0.3", Some("0.1"));
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "0.4");
}

// -- parse_floating_point: HTML float parsing rules ------------

#[test]
fn parse_floating_point_rejects_non_numeric_specials() {
    // Rust's f64::from_str accepts these; the HTML parse rules reject
    // them (the core observable gap behind step="any" mis-handling).
    for raw in ["inf", "-inf", "infinity", "nan", "NaN", "", "   ", "abc"] {
        assert_eq!(parse_floating_point(raw), None, "input={raw:?}");
    }
}

#[test]
fn parse_floating_point_accepts_spec_forms() {
    assert_eq!(parse_floating_point("5"), Some(5.0));
    assert_eq!(parse_floating_point("+3"), Some(3.0));
    assert_eq!(parse_floating_point("-2.5"), Some(-2.5));
    assert_eq!(parse_floating_point(".5"), Some(0.5));
    assert_eq!(parse_floating_point("1."), Some(1.0));
    assert_eq!(parse_floating_point("1e3"), Some(1000.0));
    // Leading whitespace skipped; trailing content ignored.
    assert_eq!(parse_floating_point("  5  "), Some(5.0));
    assert_eq!(parse_floating_point("12abc"), Some(12.0));
    // Dangling exponent: the "e" is not consumed.
    assert_eq!(parse_floating_point("1e"), Some(1.0));
}

#[test]
fn parse_floating_point_rejects_finite_overflow() {
    // A value that rounds to ±2^1024 is an error per the parse rules.
    assert_eq!(parse_floating_point("1e400"), None);
}

#[test]
fn parse_valid_floating_point_strict_production() {
    // Accepts the "valid floating-point number" production.
    assert_eq!(parse_valid_floating_point("5"), Some(5.0));
    assert_eq!(parse_valid_floating_point("-2.5"), Some(-2.5));
    assert_eq!(parse_valid_floating_point(".5"), Some(0.5));
    assert_eq!(parse_valid_floating_point("1.5e3"), Some(1500.0));
    assert_eq!(parse_valid_floating_point("1e-3"), Some(0.001));
    // Rejects everything the permissive parser would over-accept — these
    // are exactly the strings number value sanitization clears to "".
    for raw in [
        "1e", "1.", "+5", " 5", "5 ", "12abc", ".", "", "inf", "nan", "1e400",
    ] {
        assert_eq!(parse_valid_floating_point(raw), None, "input={raw:?}");
    }
}

// -- date/time stepUp/stepDown (HTML §4.10.5.1.7–.11) -----------------
//
// These date/time cases compare the serialized strings directly.
// They do not establish exact round trips for arbitrary magnitudes
// (#11-input-number-decimal-precision).

#[test]
fn apply_step_date_up_one_day() {
    let mut s = make_state(FormControlKind::Date, "2025-01-15", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "2025-01-16");
}

#[test]
fn apply_step_date_down_one_day() {
    let mut s = make_state(FormControlKind::Date, "2025-01-15", None);
    assert!(apply_step(&mut s, 1.0, -1.0).is_ok());
    assert_eq!(s.value(), "2025-01-14");
}

#[test]
fn apply_step_date_crosses_month_end() {
    let mut s = make_state(FormControlKind::Date, "2025-01-31", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "2025-02-01");
}

#[test]
fn apply_step_date_step_is_in_days() {
    // step="7" is seven days (scale 86,400,000), not seven ms.  `min`
    // anchors the step grid at the value so the aligned step lands
    // cleanly seven days later (were the scale wrong, +7 ms would
    // serialize back to the same date).
    let mut s = make_state_mm(
        FormControlKind::Date,
        "2025-01-15",
        Some("7"),
        Some("2025-01-15"),
        None,
    );
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "2025-01-22");
}

#[test]
fn apply_step_date_clamps_up_to_min() {
    let mut s = make_state_mm(
        FormControlKind::Date,
        "2025-01-15",
        None,
        Some("2025-01-20"),
        None,
    );
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "2025-01-20");
}

#[test]
fn apply_step_date_any_step_is_no_allowed_value_step() {
    let mut s = make_state(FormControlKind::Date, "2025-01-15", Some("any"));
    assert_eq!(
        apply_step(&mut s, 1.0, 1.0),
        Err(StepError::NoAllowedValueStep)
    );
}

#[test]
fn apply_step_month_year_boundary() {
    // Month is a month-count space (scale 1), no day component.
    let mut s = make_state(FormControlKind::Month, "2025-12", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "2026-01");
}

#[test]
fn apply_step_month_end_has_no_day_component() {
    // Stepping a month never produces a day overflow (unlike Date):
    // 2025-01 + 1 month is just 2025-02, no "2025-02-31" pathology.
    let mut s = make_state(FormControlKind::Month, "2025-01", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "2025-02");
}

#[test]
fn apply_step_week_up_one_week() {
    let mut s = make_state(FormControlKind::Week, "2025-W01", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "2025-W02");
}

#[test]
fn apply_step_week_crosses_week_year_boundary() {
    // 2020 has 53 weeks; W53 + 1 week is 2021-W01 (week-year ≠ cal-year).
    let mut s = make_state(FormControlKind::Week, "2020-W53", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "2021-W01");
}

#[test]
fn apply_step_week_empty_uses_default_step_base() {
    // Empty value → 0 ms, which is off the week grid (anchored at the
    // −259,200,000 ms default step base); stepUp snaps to the next
    // grid Monday = 1970-W02.
    let mut s = make_state(FormControlKind::Week, "", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "1970-W02");
}

#[test]
fn apply_step_time_default_step_is_one_minute() {
    let mut s = make_state(FormControlKind::Time, "12:30", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "12:31");
}

#[test]
fn apply_step_time_step_in_seconds() {
    // step="900" is 900 seconds (15 minutes).
    let mut s = make_state(FormControlKind::Time, "12:30", Some("900"));
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "12:45");
}

#[test]
fn apply_step_time_over_precision_value_is_error_path() {
    // Codex #349 R1: an over-precision fractional second (more than three
    // digits) is not a valid time string, so the value path treats it as the
    // error/empty case (step 5 → 0) rather than mutating the stored value.
    // stepUp() therefore steps from 0 → one default minute ("00:01"), not
    // from a truncated parse of "12:30:45.123" (which would give "12:31").
    let mut s = make_state(FormControlKind::Time, "12:30:45.1234", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "00:01");
}

#[test]
fn apply_step_datetime_local_default_step_is_one_minute() {
    let mut s = make_state(FormControlKind::DatetimeLocal, "2025-01-15T12:30", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "2025-01-15T12:31");
}

#[test]
fn apply_step_date_huge_step_is_noop() {
    // Codex R5: a huge but finite step drives the stepped value outside the
    // i64 millisecond range; the serializer rejects it (no representable
    // date), so the step is a no-op rather than fabricating a saturated
    // date — and never panics.
    let mut s = make_state(FormControlKind::Date, "2025-01-15", Some("1e20"));
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "2025-01-15");
}

#[test]
fn apply_step_date_below_year_one_is_noop() {
    // Stepping below 0001-01-01 has no valid date string (year > 0
    // required), so the step leaves the value unchanged rather than
    // writing a non-conforming "0000-12-31".
    let mut s = make_state(FormControlKind::Date, "0001-01-01", None);
    assert!(apply_step(&mut s, 1.0, -1.0).is_ok());
    assert_eq!(s.value(), "0001-01-01");
}

#[test]
fn apply_step_datetime_local_crosses_midnight() {
    let mut s = make_state(FormControlKind::DatetimeLocal, "2025-01-15T23:59", None);
    assert!(apply_step(&mut s, 1.0, 1.0).is_ok());
    assert_eq!(s.value(), "2025-01-16T00:00");
}
