//! CSS Multi-column Layout 1 §4.4 and CSS Values 4 §6.

use super::{calc_result, resolve_calc_typed, resolve_length_wide, CalcResolved};
use crate::{ComputedStyle, CssValue, LengthUnit, ResolveContext};

/// Initial column rule width before snapping.
pub const MEDIUM: CssValue = CssValue::Length(3., LengthUnit::Px);

/// Parse one column-rule width component, leaving style and color to the caller.
#[allow(clippy::result_unit_err)]
pub fn parse(input: &mut cssparser::Parser<'_, '_>) -> Result<CssValue, ()> {
    if let Ok(ident) = input.try_parse(cssparser::Parser::expect_ident_cloned) {
        return match ident.to_ascii_lowercase().as_str() {
            "thin" => Ok(CssValue::Length(1., LengthUnit::Px)),
            "medium" => Ok(MEDIUM),
            "thick" => Ok(CssValue::Length(5., LengthUnit::Px)),
            _ => Err(()),
        };
    }
    super::strict::parse_non_negative_length(input)
}

/// Snap a specified width once, before narrowing to the computed style field.
/// CSS Values 4 §6: nonzero widths occupy at least one whole device pixel.
#[must_use]
pub fn compute(value: &CssValue, ctx: &ResolveContext) -> f32 {
    let px = match value {
        CssValue::Length(n, unit) => resolve_length_wide(*n, *unit, ctx),
        CssValue::Calc(expr) => match resolve_calc_typed(expr, ctx, None) {
            CalcResolved::Length(Some(px), _) => px,
            _ => 0.,
        },
        _ => 0.,
    }
    .max(0.);
    let scale = ctx.resolution_dppx;
    if px == 0. || !scale.is_finite() || scale <= 0. {
        return calc_result(px);
    }
    let device = px * scale;
    if device.is_infinite() {
        return calc_result(px);
    }
    // Inputs pass through f32 and limited serialization precision.
    let nearest = device.round();
    let tolerance = nearest / f64::from(1_u32 << 21);
    let whole = if (device - nearest).abs() <= tolerance {
        nearest
    } else {
        device.floor()
    };
    calc_result(whole.max(1.) / scale)
}

impl ResolveContext {
    /// CSS Cascade 5 §7.2: inherit on a root uses computed initial values.
    #[must_use]
    pub fn initial_style(&self) -> ComputedStyle {
        ComputedStyle {
            column_rule_width: compute(&MEDIUM, self),
            ..ComputedStyle::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_width_integer_boundary_includes_exact_tolerance() {
        let ctx = ResolveContext::default();
        let tolerance = 4. / 2_097_152.;
        for (width, expected) in [(4. - tolerance, 4.), (4. - 2. * tolerance, 3.), (4.99, 4.)] {
            assert_eq!(
                compute(&CssValue::Length(width, LengthUnit::Px), &ctx),
                expected
            );
        }
    }

    #[test]
    fn invalid_density_preserves_unsnapped_width() {
        for resolution_dppx in [0., -1., f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let ctx = ResolveContext {
                resolution_dppx,
                ..ResolveContext::default()
            };
            assert_eq!(compute(&CssValue::Length(0.25, LengthUnit::Px), &ctx), 0.25);
        }
    }
}
