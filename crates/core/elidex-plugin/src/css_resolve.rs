//! Shared CSS value resolution helpers.
//!
//! Parse property values and resolve relative lengths to absolute pixels.

pub mod grid;
pub mod line_width;
pub mod position;
pub mod strict;
pub use strict::{parse_flex_basis, parse_flex_factor};

use crate::{
    CalcExpr, CssColor, CssValue, Dimension, Gap, LengthUnit, ParseError, ResolveContext,
    TransformFunction,
};

/// Resolve relative length units (em, rem, vw, etc.) inside a `TransformFunction`.
///
/// Translate and perspective arguments may contain `CssValue::Length` with relative units that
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
        TransformFunction::PerspectiveFunc(depth @ (CssValue::Length(..) | CssValue::Calc(_))) => {
            TransformFunction::PerspectiveFunc(CssValue::Length(
                resolve_to_px(depth, ctx).max(0.),
                LengthUnit::Px,
            ))
        }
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
    if let Some(basis) = unit.viewport_basis(
        f64::from(ctx.viewport.width),
        f64::from(ctx.viewport.height),
    ) {
        return basis * f64::from(value) / 100.;
    }
    match unit {
        LengthUnit::Em => f64::from(value) * f64::from(ctx.em_base),
        LengthUnit::Rem => f64::from(value) * f64::from(ctx.root_font_size),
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
    dimension_with_range(value, ctx, LengthRange::All)
}

/// CSS Values 4 §10.12: range checking waits for percentage substitution.
#[must_use]
pub fn resolve_non_negative_dimension(value: &CssValue, ctx: &ResolveContext) -> Dimension {
    dimension_with_range(value, ctx, LengthRange::NonNegative)
}

/// Compute a dimension using the receiving property's permitted range.
#[must_use]
pub fn dimension_with_range(
    value: &CssValue,
    ctx: &ResolveContext,
    range: LengthRange,
) -> Dimension {
    let terms = match value {
        CssValue::Length(v, unit) => ComputedLengthPercentage {
            px: Some(resolve_length_wide(*v, *unit, ctx)),
            percent: None,
            range,
        },
        CssValue::Percentage(p) => ComputedLengthPercentage {
            px: None,
            percent: Some(f64::from(*p)),
            range,
        },
        CssValue::Number(n) if *n == 0. => return Dimension::ZERO,
        CssValue::Calc(expr) => {
            let result = resolve_calc_typed(expr, ctx, None);
            if matches!(result, CalcResolved::Pending(_)) {
                return Dimension::Calc(MixedLength(std::sync::Arc::new(MixedValue::Deferred(
                    result, range,
                ))));
            }
            return ComputedLengthPercentage::linear(&result, range)
                .map_or(Dimension::ZERO, Dimension::from_computed);
        }
        CssValue::ComputedLength(value) => return value.clone(),
        _ => return Dimension::Auto,
    };
    Dimension::from_computed(terms)
}

impl Gap {
    /// Preserve the keyword until layout (CSS Gaps 1 §2.1).
    #[must_use]
    pub fn resolve(value: &CssValue, ctx: &ResolveContext) -> Self {
        if matches!(value, CssValue::Keyword(k) if k == "normal") {
            Self::Normal
        } else {
            Self::Value(resolve_spacing_dimension(value, ctx))
        }
    }

    /// Computed value for CSSOM and animation endpoints.
    #[must_use]
    pub fn to_css_value(&self) -> CssValue {
        match self {
            Self::Normal => CssValue::Keyword("normal".into()),
            Self::Value(value) => value.to_css_value(),
        }
    }
}

/// Resolve sizes whose grammar excludes auto (padding and gaps).
#[must_use]
pub fn resolve_spacing_dimension(value: &CssValue, ctx: &ResolveContext) -> Dimension {
    match resolve_non_negative_dimension(value, ctx) {
        Dimension::Auto => Dimension::ZERO,
        size => size,
    }
}

/// Resolve length math only when it needs no percentage basis.
#[must_use]
pub fn absolute_calc(expr: &CalcExpr, ctx: &ResolveContext) -> Option<f32> {
    match calc_length_percentage(expr, ctx) {
        (px, None) => px,
        _ => None,
    }
}

/// Compute a flex basis while retaining standalone percentages.
#[must_use]
pub fn resolve_flex_basis(value: &CssValue, ctx: &ResolveContext) -> crate::FlexBasis {
    use crate::FlexBasis;
    match value {
        CssValue::Keyword(k) if k == "content" => FlexBasis::Content,
        _ => FlexBasis::from(resolve_non_negative_dimension(value, ctx)),
    }
}

impl From<Dimension> for crate::FlexBasis {
    fn from(value: Dimension) -> Self {
        use crate::FlexBasis;
        match value {
            Dimension::Length(px) => FlexBasis::Length(px),
            Dimension::Percentage(p) => FlexBasis::Percentage(p),
            Dimension::Calc(v) => FlexBasis::Calc(v),
            Dimension::Auto => FlexBasis::Auto,
        }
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
        _ => 0.0,
    };
    calc_result(result)
}

/// CSS Values 4 §§10.7.2, 10.12: keep IEEE arithmetic inside the
/// expression and censor NaN and infinities only at the outer boundary.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn calc_result(value: f64) -> f32 {
    if value.is_nan() {
        0.
    } else {
        let narrowed = value.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32;
        if narrowed == 0. {
            0.
        } else {
            narrowed
        }
    }
}

/// CSS Values 4 §§9.1, 10.12: apply the property range to the final scalar.
#[must_use]
pub fn resolve_flex_factor(value: &CssValue, ctx: &ResolveContext) -> Option<f32> {
    let n = match value {
        CssValue::Number(n) => f64::from(*n),
        CssValue::Calc(expr) => match resolve_calc_typed(expr, ctx, None) {
            CalcResolved::Scalar(n) => n,
            _ => return None,
        },
        _ => return None,
    };
    Some(calc_result(n).max(0.0))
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
    strict::parse_literal_length_or_percentage(input)
        .map_err(|()| ParseError::simple("expected length or percentage"))
}

/// Parse a non-negative length or percentage value.
///
/// Reject negative literals and leave calculations for computed-value resolution.
///
/// # Errors
///
/// Returns [`ParseError`] if the value is negative or not a length/percentage.
pub fn parse_non_negative_length_or_percentage(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    strict::parse_non_negative_length_or_percentage(input)
        .map_err(|()| ParseError::simple("expected non-negative length or percentage"))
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
    match parse_length_or_percentage(input)? {
        val @ CssValue::Length(v, _) if v >= 0. => Ok(val),
        _ => Err(ParseError::simple("expected non-negative length")),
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
    parse_non_negative_length_or_percentage(input)
}

/// Convert a [`Dimension`] to a [`CssValue`].
#[must_use]
pub fn dimension_to_css_value(d: Dimension) -> CssValue {
    d.into_css_value()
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

/// Property range for a computed length-percentage (CSS Values 4 §10.12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthRange {
    /// Negative used values are allowed, as for margins.
    All,
    /// Clamp the sum, never its individual terms, as for widths.
    NonNegative,
}

/// A simplified calculation before substitution of a percentage basis.
///
/// CSS Values 4 §§10.11–10.13: even a cancelled percentage term still
/// depends on the basis. The receiving property supplies the range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComputedLengthPercentage {
    px: Option<f64>,
    percent: Option<f64>,
    range: LengthRange,
}

impl ComputedLengthPercentage {
    /// Simplify a dimensional expression, retaining binary64 coefficients.
    /// A unitless scalar has no length-percentage representation.
    #[must_use]
    pub fn from_calc(expr: &CalcExpr, ctx: &ResolveContext, range: LengthRange) -> Option<Self> {
        Self::linear(&resolve_calc_typed(expr, ctx, None), range)
    }

    fn linear(result: &CalcResolved, range: LengthRange) -> Option<Self> {
        let CalcResolved::Length(mut px, mut percent) = *result else {
            return None;
        };
        // CSS Values 4 §10.7.2: censor NaN only at the outer boundary.
        if px.is_some_and(f64::is_nan) || percent.is_some_and(f64::is_nan) {
            px = px.map(|_| 0.);
            percent = percent.map(|_| 0.);
        }
        Some(Self { px, percent, range })
    }

    /// CSS pixels, absent for a pure percentage.
    #[must_use]
    pub fn pixels(self) -> Option<f64> {
        self.px
    }

    /// Percentage points. A present zero is distinct from an absent term.
    #[must_use]
    pub fn percentage(self) -> Option<f64> {
        self.percent
    }

    /// Range to apply after combining the two terms.
    #[must_use]
    pub fn range(self) -> LengthRange {
        self.range
    }
}

/// The allocation is shared by inherited values. Only a two-term sum
/// needs storage outside the inline length and percentage variants.
#[derive(Clone, Debug, PartialEq)]
pub struct MixedLength(std::sync::Arc<MixedValue>);
#[derive(Clone, Debug, PartialEq)]
enum MixedValue {
    Linear(ComputedLengthPercentage),
    Deferred(CalcResolved, LengthRange),
}

impl crate::FlexBasis {
    /// Numeric flex bases need the inner main-axis reference.
    #[must_use]
    pub fn used_value(&self, basis: Option<f32>) -> Option<f32> {
        match self {
            Self::Auto | Self::Content => None,
            Self::Length(px) => Dimension::Length(*px).used_value(basis),
            Self::Percentage(p) => Dimension::Percentage(*p).used_value(basis),
            Self::Calc(value) => value.used_value(basis),
        }
    }

    /// Whether the preferred main size supplies the basis.
    #[must_use]
    pub fn is_auto(&self) -> bool {
        matches!(self, Self::Auto)
    }

    /// Whether the intrinsic content supplies the basis.
    #[must_use]
    pub fn is_content(&self) -> bool {
        matches!(self, Self::Content)
    }

    /// Preserve both numeric terms through explicit inheritance.
    #[must_use]
    pub fn to_css_value(&self) -> CssValue {
        match self {
            Self::Auto => CssValue::Keyword("auto".into()),
            Self::Content => CssValue::Keyword("content".into()),
            Self::Length(px) => Dimension::Length(*px).to_css_value(),
            Self::Percentage(p) => Dimension::Percentage(*p).to_css_value(),
            Self::Calc(value) => CssValue::ComputedLength(Dimension::Calc(value.clone())),
        }
    }
}

impl MixedLength {
    /// Substitute a definite basis, then apply the property range.
    #[must_use]
    pub fn used_value(&self, basis: Option<f32>) -> Option<f32> {
        let basis = f64::from(basis?);
        let (n, range) = match &*self.0 {
            MixedValue::Linear(t) => (
                t.px.unwrap_or_default() + basis * t.percent.unwrap_or_default() / 100.,
                t.range,
            ),
            MixedValue::Deferred(expr, range) => (expr.used(basis), *range),
        };
        Some(calc_result(if range == LengthRange::NonNegative {
            n.max(0.)
        } else {
            n
        }))
    }

    /// Linear terms, absent if ordering still depends on a reference.
    #[must_use]
    pub fn terms(&self) -> Option<ComputedLengthPercentage> {
        match &*self.0 {
            MixedValue::Linear(t) => Some(*t),
            MixedValue::Deferred(..) => None,
        }
    }
}

/// CSSOM §6.7.2: round only the public projection, including signed zero.
fn css_decimal(value: f64) -> String {
    let decimal = format!("{value:.6}");
    match decimal.trim_end_matches('0').trim_end_matches('.') {
        "-0" => "0".into(),
        n => n.into(),
    }
}

impl Dimension {
    /// CSS Values 4 §§10.11–12. Do not discard a present 0% or clamp
    /// individual terms of a sum whose basis is still unknown.
    #[must_use]
    pub fn from_computed(value: ComputedLengthPercentage) -> Self {
        let single = |n: f64| {
            if n == 0. || n.is_nan() {
                return 0.;
            }
            let lower = if value.range == LengthRange::All {
                f64::from(f32::MIN)
            } else {
                0.
            };
            n.clamp(lower, f64::from(f32::MAX))
        };
        match (value.px, value.percent) {
            (Some(_), Some(_)) => {
                Self::Calc(MixedLength(std::sync::Arc::new(MixedValue::Linear(value))))
            }
            (Some(px), None) => Self::Length(single(px)),
            (None, Some(p)) => Self::Percentage(single(p)),
            (None, None) => Self::ZERO,
        }
    }

    /// CSS Values 4 §10.14: interpolate each coefficient of the computed
    /// sum. The property range constrains the result after substitution.
    #[must_use]
    pub fn interpolate(&self, other: &Self, t: f64, range: LengthRange) -> Option<Self> {
        let components = |d: &Self| match d {
            Self::Auto => None,
            Self::Length(px) => Some((Some(*px), None)),
            Self::Percentage(p) => Some((None, Some(*p))),
            Self::Calc(v) => v.terms().map(|t| (t.px, t.percent)),
        };
        let (ax, ap) = components(self)?;
        let (bx, bp) = components(other)?;
        let sample = |a: Option<f64>, b: Option<f64>| {
            a.or(b)
                .map(|_| crate::weighted_sum(a.unwrap_or_default(), b.unwrap_or_default(), t))
        };
        Some(Self::from_computed(ComputedLengthPercentage {
            px: sample(ax, bx),
            percent: sample(ap, bp),
            range,
        }))
    }

    /// Resolve the physical reference supplied by the formatting context.
    /// An absent basis cannot resolve even 0%, whereas a definite zero can.
    #[must_use]
    pub fn used_value(&self, basis: Option<f32>) -> Option<f32> {
        match self {
            Self::Auto => None,
            Self::Length(px) => Some(calc_result(*px)),
            Self::Percentage(p) => Some(calc_result(f64::from(basis?) * *p / 100.)),
            Self::Calc(value) => value.used_value(basis),
        }
    }

    /// Whether the property selects automatic sizing.
    #[must_use]
    pub fn is_auto(&self) -> bool {
        matches!(self, Self::Auto)
    }

    /// Whether a containing-block reference is needed.
    #[must_use]
    pub fn depends_on_percentage(&self) -> bool {
        matches!(self, Self::Percentage(_) | Self::Calc(_))
    }

    /// CSSOM serialization of a computed numeric value without a used box.
    #[must_use]
    pub fn css_text(&self) -> String {
        match self {
            Self::Auto => "auto".into(),
            Self::Length(px) => format!("{px}px"),
            Self::Percentage(p) => format!("{p}%"),
            Self::Calc(v) => match &*v.0 {
                MixedValue::Linear(t) => {
                    CalcResolved::Length(t.pixels(), t.percentage()).root_text()
                }
                MixedValue::Deferred(expr, _) => expr.root_text(),
            },
        }
    }

    /// CSS Values 4 §10.11: mixed table-internal sizes behave as auto.
    #[must_use]
    pub fn is_mixed(&self) -> bool {
        match self {
            Self::Calc(v) => match &*v.0 {
                MixedValue::Linear(t) => t.pixels().is_some_and(|n| n != 0.),
                MixedValue::Deferred(expr, _) => expr.has_nonzero_length(),
            },
            _ => false,
        }
    }

    /// Computed value for inheritance, animation and CSSOM.
    #[must_use]
    pub fn to_css_value(&self) -> CssValue {
        self.clone().into_css_value()
    }

    fn into_css_value(self) -> CssValue {
        match self {
            Self::Length(px) if f64::from(calc_result(px)) == px => {
                CssValue::Length(calc_result(px), LengthUnit::Px)
            }
            Self::Percentage(p) if f64::from(calc_result(p)) == p => {
                CssValue::Percentage(calc_result(p))
            }
            Self::Length(_) | Self::Percentage(_) | Self::Calc(_) => CssValue::ComputedLength(self),
            Self::Auto => CssValue::Auto,
        }
    }
}

/// Preserve the two coefficients of a length-percentage until its basis is known.
/// CSS Values 4 §§10.11, 10.13: absent terms differ from zero terms.
/// Returns (CSS pixels, percentage points), or (None, None) for nonlinear math.
#[must_use]
pub fn calc_length_percentage(expr: &CalcExpr, ctx: &ResolveContext) -> (Option<f32>, Option<f32>) {
    ComputedLengthPercentage::from_calc(expr, ctx, LengthRange::All).map_or((None, None), |value| {
        (
            value.pixels().map(calc_result),
            value.percentage().map(calc_result),
        )
    })
}

mod content;
pub use content::{parse_content_alignment, parse_place, place_default, place_members};
mod math;
use math::{resolve_calc_typed, CalcResolved};

/// Parse the Grid/Flex item alignment grammar (CSS Align 3 §§6–8).
pub fn parse_item_alignment(
    name: &str,
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    let first = input
        .expect_ident_cloned()
        .map_err(|_| ParseError::simple("expected alignment"))?
        .to_ascii_lowercase();
    let safety = match first.as_str() {
        "safe" => Some(crate::AlignmentSafety::Safe),
        "unsafe" => Some(crate::AlignmentSafety::Unsafe),
        _ => None,
    };
    let position = if safety.is_some() {
        let ident = input
            .expect_ident()
            .map_err(|_| ParseError::simple("expected self position"))?
            .to_ascii_lowercase();
        if !content::is_position(&ident) && !matches!(ident.as_str(), "self-start" | "self-end") {
            return Err(ParseError::simple("invalid self position"));
        }
        ident
    } else if matches!(first.as_str(), "first" | "last" | "baseline")
        && matches!(
            name,
            "align-items" | "align-self" | "justify-items" | "justify-self"
        )
    {
        return content::parse_baseline(&first, input);
    } else {
        first
    };
    let supported = match name {
        "align-self" => crate::AlignSelf::from_keyword(&position).is_some(),
        "align-items" => crate::AlignItems::from_keyword(&position).is_some(),
        "justify-self" => crate::JustifySelf::from_keyword(&position).is_some(),
        "justify-items" => crate::JustifyItems::from_keyword(&position).is_some(),
        _ => false,
    };
    if !supported || position.contains(' ') {
        return Err(ParseError::simple("invalid item alignment"));
    }
    Ok(match safety {
        Some(safety) => CssValue::ItemAlignment { safety, position },
        None => CssValue::Keyword(position),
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
            resolution_dppx: 1.,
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
    fn comparison_freezes_units_but_resumes_with_each_basis() {
        use crate::Comparison::{Max, Min};
        let make = |last| {
            let expr = CalcExpr::Compare(
                Min,
                vec![
                    CalcExpr::Percentage(50.),
                    CalcExpr::Compare(
                        Max,
                        vec![
                            CalcExpr::Length(2., LengthUnit::Em),
                            CalcExpr::Length(last, LengthUnit::Px),
                        ],
                    ),
                ],
            );
            assert_eq!(expr.math_css(), format!("min(50%, max(2em, {last}px))"));
            assert_eq!(absolute_calc(&expr, &default_ctx()), None);
            let Dimension::Calc(v) =
                resolve_dimension(&CssValue::Calc(Box::new(expr)), &default_ctx())
            else {
                panic!("expected deferred comparison")
            };
            v
        };
        let value = make(40.);
        assert!(std::sync::Arc::ptr_eq(&value.0, &value.clone().0));
        assert_eq!(value, make(40.));
        assert_ne!(value, make(41.));
        assert_eq!(value.used_value(None), None);
        assert_eq!(value.used_value(Some(40.)), Some(20.));
        assert_eq!(value.used_value(Some(200.)), Some(40.));
        assert_eq!(make(1.).used_value(Some(200.)), Some(32.));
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
    fn computed_terms_retain_precision_range_and_cancelled_percentages() {
        let ctx = default_ctx();
        let px = |v| Box::new(CalcExpr::Length(v, LengthUnit::Px));
        let pct = || Box::new(CalcExpr::Percentage(100.));
        let wide = CalcExpr::Add(px(16_777_216.), px(1.));
        let zero = CalcExpr::Sub(pct(), pct());
        let expr = CalcExpr::Sub(Box::new(zero), Box::new(wide));
        let value =
            ComputedLengthPercentage::from_calc(&expr, &ctx, LengthRange::NonNegative).unwrap();
        assert_eq!(value.pixels(), Some(-16_777_217.));
        assert_eq!(value.percentage(), Some(0.));
        assert_eq!(value.range(), LengthRange::NonNegative);
        assert_eq!(
            calc_length_percentage(&expr, &ctx),
            (Some(-16_777_216.), Some(0.))
        );
        assert_eq!(absolute_calc(&expr, &ctx), None);
    }

    #[test]
    fn coefficient_projection_preserves_the_existing_output() {
        let ctx = default_ctx();
        let px = |v| CalcExpr::Length(v, LengthUnit::Px);
        let pct = |v| CalcExpr::Percentage(v);
        let div_zero = |a| CalcExpr::Div(Box::new(a), Box::new(CalcExpr::Number(0.)));
        let add = |a, b| CalcExpr::Add(Box::new(a), Box::new(b));
        for (expr, expected) in [
            (CalcExpr::Number(1.), (None, None)),
            (px(2.), (Some(2.), None)),
            (pct(0.), (None, Some(0.))),
            (add(px(-20.), pct(100.)), (Some(-20.), Some(100.))),
            (div_zero(px(1.)), (Some(f32::MAX), None)),
            (div_zero(pct(-1.)), (None, Some(f32::MIN))),
            (add(div_zero(px(0.)), pct(50.)), (Some(0.), Some(0.))),
            (add(px(3.), div_zero(pct(0.))), (Some(0.), Some(0.))),
        ] {
            assert_eq!(calc_length_percentage(&expr, &ctx), expected);
        }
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
        assert_eq!(resolve_calc_expr(&expr, 0.0, &ctx), f32::MAX);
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
