//! Shared CSS value resolution helpers.
//!
//! Pure functions for resolving relative CSS values (em, rem, vw, vh, calc)
//! to absolute pixel values. Used by CSS property handlers during style
//! resolution.

pub mod strict;
pub use strict::{parse_flex_basis, parse_flex_factor};

use crate::{
    CalcExpr, CssColor, CssValue, Dimension, LengthUnit, ParseError, ResolveContext,
    TransformFunction,
};

/// Resolve relative length units (em, rem, vw, etc.) inside a `TransformFunction`.
///
/// Translate arguments may contain `CssValue::Length` with relative units that
/// must be resolved to px during style resolution. Other functions (rotate, scale,
/// skew, matrix) use angles or numbers and need no resolution.
#[must_use]
pub fn resolve_transform_func(func: &TransformFunction, ctx: &ResolveContext) -> TransformFunction {
    match func {
        TransformFunction::Translate(x, y) => {
            TransformFunction::Translate(resolve_css_length(x, ctx), resolve_css_length(y, ctx))
        }
        TransformFunction::TranslateX(x) => {
            TransformFunction::TranslateX(resolve_css_length(x, ctx))
        }
        TransformFunction::TranslateY(y) => {
            TransformFunction::TranslateY(resolve_css_length(y, ctx))
        }
        TransformFunction::TranslateZ(z) => {
            TransformFunction::TranslateZ(resolve_css_length(z, ctx))
        }
        TransformFunction::Translate3d(x, y, z) => TransformFunction::Translate3d(
            resolve_css_length(x, ctx),
            resolve_css_length(y, ctx),
            resolve_css_length(z, ctx),
        ),
        // All other functions use angles, numbers, or raw matrices — no resolution needed.
        other => other.clone(),
    }
}

/// Resolve a `CssValue::Length` with relative units to px.
/// Percentages and already-px values pass through unchanged.
fn resolve_css_length(val: &CssValue, ctx: &ResolveContext) -> CssValue {
    match val {
        CssValue::Length(v, unit) => {
            CssValue::Length(resolve_length(*v, *unit, ctx), LengthUnit::Px)
        }
        // Percentages stay as-is (resolved against element's box at render time).
        other => other.clone(),
    }
}

/// Resolve a CSS length value to pixels.
///
/// Non-finite results (NaN/Infinity from overflow) are clamped to `0.0`.
#[must_use]
pub fn resolve_length(value: f32, unit: LengthUnit, ctx: &ResolveContext) -> f32 {
    finite_length(resolve_length_wide(value, unit, ctx))
}

fn resolve_length_wide(value: f32, unit: LengthUnit, ctx: &ResolveContext) -> f64 {
    match unit {
        LengthUnit::Em => f64::from(value) * f64::from(ctx.em_base),
        LengthUnit::Rem => f64::from(value) * f64::from(ctx.root_font_size),
        LengthUnit::Vw | LengthUnit::Lvw => percentage_wide(ctx.viewport.width, value),
        LengthUnit::Vh | LengthUnit::Lvh => percentage_wide(ctx.viewport.height, value),
        LengthUnit::Vmin | LengthUnit::Lvmin => {
            percentage_wide(ctx.viewport.width.min(ctx.viewport.height), value)
        }
        LengthUnit::Vmax | LengthUnit::Lvmax => {
            percentage_wide(ctx.viewport.width.max(ctx.viewport.height), value)
        }
        _ => f64::from(value) * unit.physical_px_ratio().unwrap_or(1.0),
    }
}

#[allow(clippy::cast_possible_truncation)] // Narrow only the final used value.
fn finite_length(value: f64) -> f32 {
    let result = value as f32;
    if result.is_finite() {
        result
    } else {
        0.0
    }
}

/// Resolve a [`CssValue`] to a [`Dimension`].
#[must_use]
pub fn resolve_dimension(value: &CssValue, ctx: &ResolveContext) -> Dimension {
    match value {
        CssValue::Length(v, unit) => Dimension::Length(resolve_length(*v, *unit, ctx)),
        CssValue::Percentage(p) => Dimension::Percentage(*p),
        CssValue::Number(n) if *n == 0.0 => Dimension::Length(0.0),
        CssValue::Calc(expr) => Dimension::Length(resolve_calc_expr(expr, 0.0, ctx)),
        _ => Dimension::Auto,
    }
}

/// Resolve a [`CssValue`] to a pixel value (for padding/border-width).
///
/// # Percentage handling
///
/// Percentage values (e.g. `padding: 10%`) resolve to `0.0` here because
/// they refer to the containing block width (CSS 2.1 §8.4), which is only
/// known at layout time. Correct percentage resolution requires changing
/// `EdgeSizes` from `f32` to `Dimension` so the layout engine can resolve
/// them against the actual containing block.
#[must_use]
pub fn resolve_to_px(value: &CssValue, ctx: &ResolveContext) -> f32 {
    match value {
        CssValue::Length(v, unit) => resolve_length(*v, *unit, ctx),
        CssValue::Calc(expr) => resolve_calc_expr(expr, 0.0, ctx),
        CssValue::Number(n) if *n == 0.0 => 0.0,
        _ => 0.0,
    }
}

/// Resolve a percentage without overflowing or underflowing a finite intermediate.
#[must_use]
#[allow(clippy::cast_possible_truncation)] // Only the final used length is stored as f32.
pub fn percentage_of(base: f32, percent: f32) -> f32 {
    percentage_wide(base, percent) as f32
}

fn percentage_wide(base: f32, percent: f32) -> f64 {
    f64::from(base) * f64::from(percent) / 100.0
}

/// Resolve a `calc()` expression tree to a pixel value.
///
/// Uses a typed resolver that distinguishes `Length` (dimensional) from
/// `Scalar` (unitless number). `percentage_base` is the reference value
/// for percentage terms (e.g. containing block width).
#[must_use]
pub fn resolve_calc_expr(expr: &CalcExpr, percentage_base: f32, ctx: &ResolveContext) -> f32 {
    let result = match resolve_calc_typed(expr, ctx, Some(percentage_base)) {
        CalcResolved::Length(px, _) => px.unwrap_or_default(),
        CalcResolved::Scalar(_) => 0.0,
    };
    finite_length(result)
}

/// CSS Values 4 §§9.1, 10.12: apply the property range to the final scalar.
#[must_use]
pub fn resolve_flex_factor(value: &CssValue, ctx: &ResolveContext) -> Option<f32> {
    let n = match value {
        CssValue::Number(n) => f64::from(*n),
        CssValue::Calc(expr) => match resolve_calc_typed(expr, ctx, None) {
            CalcResolved::Scalar(n) => n,
            CalcResolved::Length(..) => return None,
        },
        _ => return None,
    };
    Some(finite_length(n).max(0.0))
}

/// Resolve an exact CSS integer or a finite number to an `i32`.
///
/// Non-finite values (NaN/Infinity) return `default`.
#[must_use]
pub fn resolve_i32(value: &CssValue, default: i32) -> i32 {
    match value {
        CssValue::Integer(n) => *n,
        #[allow(clippy::cast_possible_truncation)]
        CssValue::Number(n) if n.is_finite() => *n as i32,
        _ => default,
    }
}

/// Convenience macro for resolving a CSS keyword value into a typed enum field.
///
/// Equivalent to:
/// ```ignore
/// if let Some(v) = resolve_keyword_to_enum(value, Type::from_keyword) {
///     field = v;
/// }
/// ```
#[macro_export]
macro_rules! resolve_keyword {
    ($value:expr, $field:expr, $type:ty) => {
        if let Some(v) = $crate::css_resolve::resolve_keyword_to_enum($value, <$type>::from_keyword)
        {
            $field = v;
        }
    };
}

/// Resolve a `CssValue::Keyword` to an enum variant via a `from_keyword` function.
///
/// Returns `None` if the value is not a `Keyword` or the keyword is unrecognized.
#[must_use]
pub fn resolve_keyword_to_enum<T>(
    value: &CssValue,
    from_keyword: fn(&str) -> Option<T>,
) -> Option<T> {
    match value {
        CssValue::Keyword(ref k) => from_keyword(k),
        _ => None,
    }
}

/// Wrap an `AsRef<str>` value in `CssValue::Keyword`.
#[must_use]
pub fn keyword_from<T: AsRef<str>>(val: &T) -> CssValue {
    CssValue::Keyword(val.as_ref().to_string())
}

/// Map a CSS unit string to a [`LengthUnit`].
#[must_use]
pub fn parse_length_unit(unit: &str) -> LengthUnit {
    match unit.to_ascii_lowercase().as_str() {
        "em" => LengthUnit::Em,
        "rem" => LengthUnit::Rem,
        "vw" => LengthUnit::Vw,
        "vh" => LengthUnit::Vh,
        "vmin" => LengthUnit::Vmin,
        "vmax" => LengthUnit::Vmax,
        _ => LengthUnit::Px, // px and unknown units
    }
}

// ---------------------------------------------------------------------------
// CSS parse helpers shared by handler crates
// ---------------------------------------------------------------------------

/// Parse a length or percentage value from a CSS token stream.
///
/// Accepts:
/// - A bare `0` number → `Length(0.0, Px)`
/// - A `<percentage>` → `Percentage`
/// - A `<dimension>` → `Length` with the appropriate unit
///
/// # Errors
///
/// Returns [`ParseError`] if none of the above forms is found.
pub fn parse_length_or_percentage(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    let token = input
        .next()
        .map_err(|_| ParseError::simple("expected length or percentage"))?;
    match *token {
        cssparser::Token::Dimension {
            value, ref unit, ..
        } => {
            let unit = parse_length_unit(unit);
            Ok(CssValue::Length(value, unit))
        }
        cssparser::Token::Percentage { unit_value, .. } => {
            Ok(CssValue::Percentage(unit_value * 100.0))
        }
        cssparser::Token::Number { value: 0.0, .. } => Ok(CssValue::Length(0.0, LengthUnit::Px)),
        _ => Err(ParseError::simple("expected length or percentage")),
    }
}

/// Parse a non-negative length or percentage value.
///
/// Delegates to [`parse_length_or_percentage`] and then rejects negative
/// lengths and negative percentages.
///
/// # Errors
///
/// Returns [`ParseError`] if the value is negative or not a length/percentage.
pub fn parse_non_negative_length_or_percentage(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    let value = parse_length_or_percentage(input)?;
    match &value {
        CssValue::Length(v, _) if *v < 0.0 => {
            Err(ParseError::simple("negative values not allowed"))
        }
        CssValue::Percentage(p) if *p < 0.0 => {
            Err(ParseError::simple("negative values not allowed"))
        }
        _ => Ok(value),
    }
}

/// Parse a non-negative length value (no percentages).
///
/// Accepts a `<dimension>` or a bare `0`. Rejects negative values and
/// percentages.
///
/// # Errors
///
/// Returns [`ParseError`] if the input is not a valid non-negative length.
pub fn parse_non_negative_length(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    let token = input
        .next()
        .map_err(|_| ParseError::simple("expected length value"))?;
    match *token {
        cssparser::Token::Dimension {
            value, ref unit, ..
        } => {
            if value < 0.0 {
                return Err(ParseError {
                    property: String::new(),
                    input: format!("{value}{unit}"),
                    message: "negative length not allowed".into(),
                });
            }
            let unit = parse_length_unit(unit);
            Ok(CssValue::Length(value, unit))
        }
        cssparser::Token::Number { value: 0.0, .. } => Ok(CssValue::Length(0.0, LengthUnit::Px)),
        _ => Err(ParseError::simple("expected length value")),
    }
}

/// Parse a length, percentage, or `auto` keyword.
///
/// # Errors
///
/// Returns [`ParseError`] if none of the accepted forms is found.
pub fn parse_length_percentage_auto(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    // Try `auto` keyword first.
    if input.try_parse(|i| i.expect_ident_matching("auto")).is_ok() {
        return Ok(CssValue::Auto);
    }
    parse_length_or_percentage(input)
}

/// Parse a length, percentage, `auto`, or `none` (for max-width/max-height).
///
/// `none` maps to `Auto` (unconstrained).
///
/// # Errors
///
/// Returns [`ParseError`] if none of the accepted forms is found.
pub fn parse_length_percentage_auto_or_none(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    if input.try_parse(|i| i.expect_ident_matching("auto")).is_ok() {
        return Ok(CssValue::Auto);
    }
    if input.try_parse(|i| i.expect_ident_matching("none")).is_ok() {
        return Ok(CssValue::Auto); // `none` maps to Auto (unconstrained)
    }
    parse_length_or_percentage(input)
}

/// Convert a [`Dimension`] to a [`CssValue`].
#[must_use]
pub fn dimension_to_css_value(d: Dimension) -> CssValue {
    match d {
        Dimension::Length(px) => CssValue::Length(px, LengthUnit::Px),
        Dimension::Percentage(p) => CssValue::Percentage(p),
        Dimension::Auto => CssValue::Auto,
    }
}

/// Resolve a color value, with `currentcolor` mapping to the element's `color`.
#[must_use]
pub fn resolve_color(value: &CssValue, current_color: CssColor) -> CssColor {
    match value {
        CssValue::Color(c) => *c,
        CssValue::Keyword(k) if k.eq_ignore_ascii_case("currentcolor") => current_color,
        _ => current_color,
    }
}

// --- Internal helpers ---

/// Preserve the two coefficients of a length-percentage until its basis is known.
/// CSS Values 4 §§10.11, 10.13: absent terms differ from zero terms.
/// Returns (CSS pixels, percentage points).
#[must_use]
pub fn calc_length_percentage(expr: &CalcExpr, ctx: &ResolveContext) -> (Option<f32>, Option<f32>) {
    match resolve_calc_typed(expr, ctx, None) {
        CalcResolved::Length(px, percent) => (px.map(finite_length), percent.map(finite_length)),
        CalcResolved::Scalar(_) => (None, None),
    }
}

enum CalcResolved {
    Length(Option<f64>, Option<f64>),
    Scalar(f64),
}

fn resolve_calc_typed(expr: &CalcExpr, ctx: &ResolveContext, basis: Option<f32>) -> CalcResolved {
    fn combine(a: Option<f64>, b: Option<f64>, op: fn(f64, f64) -> f64) -> Option<f64> {
        (a.is_some() || b.is_some()).then(|| op(a.unwrap_or_default(), b.unwrap_or_default()))
    }
    match expr {
        CalcExpr::Length(v, unit) => {
            CalcResolved::Length(Some(resolve_length_wide(*v, *unit, ctx)), None)
        }
        CalcExpr::Percentage(p) => match basis {
            // CSS Values 4 §10.10.1: substitute a known percentage at its leaf
            // so cancellation happens before subsequent arithmetic.
            Some(base) => CalcResolved::Length(Some(percentage_wide(base, *p)), None),
            None => CalcResolved::Length(None, Some(f64::from(*p))),
        },
        CalcExpr::Number(n) => CalcResolved::Scalar(f64::from(*n)),
        CalcExpr::Add(a, b) | CalcExpr::Sub(a, b) => {
            let is_sub = matches!(expr, CalcExpr::Sub(..));
            let left = resolve_calc_typed(a, ctx, basis);
            let right = resolve_calc_typed(b, ctx, basis);
            let op: fn(f64, f64) -> f64 = if is_sub { |a, b| a - b } else { |a, b| a + b };
            match (left, right) {
                (CalcResolved::Length(l1, p1), CalcResolved::Length(l2, p2)) => {
                    CalcResolved::Length(combine(l1, l2, op), combine(p1, p2, op))
                }
                (CalcResolved::Scalar(s1), CalcResolved::Scalar(s2)) => {
                    CalcResolved::Scalar(op(s1, s2))
                }
                _ => CalcResolved::Length(Some(0.), None),
            }
        }
        CalcExpr::Mul(a, b) => {
            let left = resolve_calc_typed(a, ctx, basis);
            let right = resolve_calc_typed(b, ctx, basis);
            match (left, right) {
                (CalcResolved::Length(px, percent), CalcResolved::Scalar(s))
                | (CalcResolved::Scalar(s), CalcResolved::Length(px, percent)) => {
                    CalcResolved::Length(px.map(|v| v * s), percent.map(|v| v * s))
                }
                (CalcResolved::Scalar(s1), CalcResolved::Scalar(s2)) => {
                    CalcResolved::Scalar(s1 * s2)
                }
                _ => CalcResolved::Length(Some(0.), None),
            }
        }
        CalcExpr::Div(a, b) => {
            let left = resolve_calc_typed(a, ctx, basis);
            let right = resolve_calc_typed(b, ctx, basis);
            match (left, right) {
                (CalcResolved::Length(px, percent), CalcResolved::Scalar(s)) => {
                    if s == 0.0 {
                        CalcResolved::Length(Some(0.), None)
                    } else {
                        CalcResolved::Length(px.map(|v| v / s), percent.map(|v| v / s))
                    }
                }
                (CalcResolved::Scalar(s1), CalcResolved::Scalar(s2)) => {
                    if s2 == 0.0 {
                        CalcResolved::Scalar(0.0)
                    } else {
                        CalcResolved::Scalar(s1 / s2)
                    }
                }
                _ => CalcResolved::Length(Some(0.), None),
            }
        }
    }
}

/// Parse the Grid/Flex item alignment grammar (CSS Align 3 §§6–8).
pub fn parse_item_alignment(
    name: &str,
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    let first = input
        .expect_ident_cloned()
        .map_err(|_| ParseError::simple("expected alignment"))?
        .to_ascii_lowercase();
    let (modifier, keyword) = if matches!(first.as_str(), "safe" | "unsafe") {
        let keyword =
            crate::parse_css_keyword(input, &["start", "end", "flex-start", "flex-end", "center"])?;
        (Some(first), keyword)
    } else {
        (None, CssValue::Keyword(first))
    };
    let supported = match name {
        "align-self" => keyword
            .as_keyword()
            .and_then(crate::AlignSelf::from_keyword)
            .is_some(),
        "align-items" => keyword
            .as_keyword()
            .and_then(crate::AlignItems::from_keyword)
            .is_some(),
        "justify-self" => keyword
            .as_keyword()
            .and_then(crate::JustifySelf::from_keyword)
            .is_some(),
        "justify-items" => keyword
            .as_keyword()
            .and_then(crate::JustifyItems::from_keyword)
            .is_some(),
        _ => false,
    };
    if !supported {
        return Err(ParseError::simple("invalid item alignment"));
    }
    Ok(if let Some(m) = modifier {
        CssValue::ItemAlignment {
            safety: if m == "safe" {
                crate::AlignmentSafety::Safe
            } else {
                crate::AlignmentSafety::Unsafe
            },
            position: keyword
                .as_keyword()
                .expect("validated alignment keyword")
                .to_owned(),
        }
    } else {
        keyword
    })
}

/// Preserve omitted safety separately from explicit unsafe for computed serialization.
pub fn resolve_item_alignment<T>(
    value: &CssValue,
    parse: fn(&str) -> Option<T>,
) -> Option<(T, Option<crate::AlignmentSafety>)> {
    match value {
        CssValue::ItemAlignment { safety, position } => Some((parse(position)?, Some(*safety))),
        _ => Some((parse(value.as_keyword()?)?, None)),
    }
}

pub fn computed_item_alignment(
    keyword: &impl AsRef<str>,
    safety: Option<crate::AlignmentSafety>,
) -> CssValue {
    match safety {
        Some(safety) => CssValue::ItemAlignment {
            safety,
            position: keyword.as_ref().to_owned(),
        },
        None => keyword_from(keyword),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_ctx() -> ResolveContext {
        ResolveContext {
            viewport: crate::Size::new(1920.0, 1080.0),
            em_base: 16.0,
            root_font_size: 16.0,
        }
    }

    #[test]
    fn resolve_length_units() {
        let cases: &[(f32, LengthUnit, ResolveContext, f32)] = &[
            (10.0, LengthUnit::Px, default_ctx(), 10.0),
            (
                2.0,
                LengthUnit::Em,
                ResolveContext {
                    em_base: 20.0,
                    ..default_ctx()
                },
                40.0,
            ),
            (
                2.0,
                LengthUnit::Rem,
                ResolveContext {
                    root_font_size: 18.0,
                    ..default_ctx()
                },
                36.0,
            ),
            (50.0, LengthUnit::Vw, default_ctx(), 960.0),
            (50.0, LengthUnit::Vh, default_ctx(), 540.0),
            (10.0, LengthUnit::Vmin, default_ctx(), 108.0),
            (10.0, LengthUnit::Vmax, default_ctx(), 192.0),
        ];
        for (val, unit, ctx, expected) in cases {
            let result = resolve_length(*val, *unit, ctx);
            assert_eq!(result, *expected, "{val} {unit:?}");
        }
    }

    #[test]
    fn resolve_length_non_finite() {
        let ctx = default_ctx();
        assert_eq!(resolve_length(f32::NAN, LengthUnit::Px, &ctx), 0.0);
        assert_eq!(resolve_length(f32::INFINITY, LengthUnit::Em, &ctx), 0.0);
    }

    #[test]
    fn resolve_dimension_variants() {
        let ctx = default_ctx();
        assert_eq!(
            resolve_dimension(&CssValue::Length(10.0, LengthUnit::Px), &ctx),
            Dimension::Length(10.0)
        );
        assert_eq!(
            resolve_dimension(&CssValue::Percentage(50.0), &ctx),
            Dimension::Percentage(50.0)
        );
        assert_eq!(resolve_dimension(&CssValue::Auto, &ctx), Dimension::Auto);
    }

    #[test]
    fn resolve_calc_addition() {
        let ctx = default_ctx();
        let expr = CalcExpr::Add(
            Box::new(CalcExpr::Length(10.0, LengthUnit::Px)),
            Box::new(CalcExpr::Length(20.0, LengthUnit::Px)),
        );
        assert_eq!(resolve_calc_expr(&expr, 0.0, &ctx), 30.0);
    }

    #[test]
    fn calc_keeps_percentage_when_pixel_coefficient_is_large() {
        let scale = Box::new(CalcExpr::Number(2.));
        let length = Box::new(CalcExpr::Length(1e20, LengthUnit::Px));
        let percent = Box::new(CalcExpr::Percentage(25.));
        let expr = CalcExpr::Div(Box::new(CalcExpr::Add(length, percent)), scale);
        assert_eq!(
            calc_length_percentage(&expr, &default_ctx()),
            (Some(5e19), Some(12.5))
        );
    }

    #[test]
    fn resolve_calc_div_by_zero() {
        let ctx = default_ctx();
        let expr = CalcExpr::Div(
            Box::new(CalcExpr::Length(100.0, LengthUnit::Px)),
            Box::new(CalcExpr::Number(0.0)),
        );
        assert_eq!(resolve_calc_expr(&expr, 0.0, &ctx), 0.0);
    }

    #[test]
    fn resolve_i32_values() {
        assert_eq!(resolve_i32(&CssValue::Number(42.0), 0), 42);
        assert_eq!(resolve_i32(&CssValue::Number(f32::NAN), 5), 5);
    }

    #[test]
    fn resolve_keyword_to_enum_known() {
        // Simulate a simple enum with from_keyword
        fn from_kw(s: &str) -> Option<u8> {
            match s {
                "a" => Some(1),
                "b" => Some(2),
                _ => None,
            }
        }
        assert_eq!(
            resolve_keyword_to_enum(&CssValue::Keyword("a".into()), from_kw),
            Some(1)
        );
        assert_eq!(
            resolve_keyword_to_enum(&CssValue::Keyword("b".into()), from_kw),
            Some(2)
        );
    }

    #[test]
    fn resolve_keyword_to_enum_unknown_returns_none() {
        fn from_kw(s: &str) -> Option<u8> {
            match s {
                "a" => Some(1),
                _ => None,
            }
        }
        // Unknown keyword returns None (declaration should be ignored per CSS spec)
        assert_eq!(
            resolve_keyword_to_enum(&CssValue::Keyword("zzz".into()), from_kw),
            None
        );
    }

    #[test]
    fn resolve_keyword_to_enum_non_keyword_returns_none() {
        #[allow(clippy::unnecessary_wraps)]
        fn from_kw(_s: &str) -> Option<u8> {
            Some(1)
        }
        assert_eq!(
            resolve_keyword_to_enum(&CssValue::Number(42.0), from_kw),
            None
        );
        assert_eq!(resolve_keyword_to_enum(&CssValue::Auto, from_kw), None);
    }
}
