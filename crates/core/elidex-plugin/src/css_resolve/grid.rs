//! Track sizing and placement shared by Grid longhands and shorthands.
mod line;
pub use line::{parse_grid_line_value, resolve_grid_line};
mod list;
pub use list::{
    is_forbidden_grid_ident, parse_line_names, parse_template_tracks, push_names,
    resolve_track_list,
};

use super::{resolve_length, resolve_non_negative_dimension, strict::parse_scalar_box_length};
use crate::{CssValue, LengthUnit, ParseError, ResolveContext, TrackBreadth, TrackSize};

/// Parse a keyword (`auto`/`min-content`/`max-content`) or a dimension/percentage/zero token
/// into a `CssValue`. Shared by track-size and track-breadth parsing.
fn parse_track_value_token(input: &mut cssparser::Parser<'_, '_>) -> Result<CssValue, ()> {
    // Try keywords: auto, min-content, max-content
    if let Ok(ident) = input.try_parse(|i| i.expect_ident().map(ToString::to_string)) {
        return match ident.to_ascii_lowercase().as_str() {
            "auto" => Ok(CssValue::Auto),
            "min-content" => Ok(CssValue::Keyword("min-content".to_string())),
            "max-content" => Ok(CssValue::Keyword("max-content".to_string())),
            _ => Err(()),
        };
    }

    if let Ok(v) = input.try_parse(|i| match i.next() {
        Ok(cssparser::Token::Dimension { value, unit, .. })
            if unit.eq_ignore_ascii_case("fr") && *value >= 0. =>
        {
            Ok(*value)
        }
        _ => Err(()),
    }) {
        return Ok(CssValue::Length(v, LengthUnit::Fr));
    }
    parse_scalar_box_length(input)
}

/// CSS Grid 2 §7.2. Parse one track, leaving separators to the enclosing grammar.
#[allow(clippy::result_unit_err)] // cssparser convention for backtracking
pub fn parse_track_size(input: &mut cssparser::Parser<'_, '_>) -> Result<CssValue, ()> {
    if let Ok(v) = input.try_parse(parse_track_value_token) {
        return Ok(v);
    }
    let fit = input
        .try_parse(|p| p.expect_function_matching("fit-content"))
        .is_ok();
    if !fit {
        input.expect_function_matching("minmax").map_err(|_| ())?;
    }
    input
        .parse_nested_block(|args| {
            if fit {
                let cap = parse_scalar_box_length(args)
                    .map_err(|()| args.new_custom_error::<_, ()>(()))?;
                return Ok(CssValue::GridFitContent(Box::new(cap)));
            }
            let min =
                parse_track_value_token(args).map_err(|()| args.new_custom_error::<_, ()>(()))?;
            if matches!(min, CssValue::Length(_, LengthUnit::Fr)) {
                return Err(args.new_custom_error(()));
            }
            args.expect_comma()?;
            let max =
                parse_track_value_token(args).map_err(|()| args.new_custom_error::<_, ()>(()))?;
            Ok(CssValue::GridMinMax(Box::new([min, max])))
        })
        .map_err(|_: cssparser::ParseError<'_, ()>| ())
}

/// CSS Grid 2 §7.6. The grid shorthand may follow this list with a slash.
pub fn parse_auto_track_list(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    let first = input
        .try_parse(parse_track_size)
        .map_err(|()| ParseError::simple("expected track size"))?;
    let mut items = vec![first];
    while items.len() < 10_000 {
        let Ok(v) = input.try_parse(parse_track_size) else {
            break;
        };
        items.push(v);
    }
    if items.len() == 1 {
        Ok(items.pop().expect("one track"))
    } else {
        Ok(CssValue::SpaceList(items))
    }
}

/// Resolve the implicit track pattern without flattening a function.
#[must_use]
pub fn resolve_auto_track_list(value: &CssValue, ctx: &ResolveContext) -> Vec<TrackSize> {
    match value {
        CssValue::SpaceList(items) => items.iter().map(|v| resolve_track_size(v, ctx)).collect(),
        _ => vec![resolve_track_size(value, ctx)],
    }
}

/// Resolve a single `CssValue` to a `TrackSize`.
#[must_use]
pub fn resolve_track_size(value: &CssValue, ctx: &ResolveContext) -> TrackSize {
    match value {
        CssValue::Length(v, LengthUnit::Fr) => TrackSize::Fr(*v),
        CssValue::Calc(_) | CssValue::ComputedLength(_) => {
            match resolve_non_negative_dimension(value, ctx) {
                crate::Dimension::Length(px) => TrackSize::Length(super::finite_length(px)),
                crate::Dimension::Percentage(p) => TrackSize::Percentage(super::finite_length(p)),
                crate::Dimension::Calc(v) => TrackSize::Calc(v),
                crate::Dimension::Auto => TrackSize::Auto,
            }
        }
        CssValue::Length(v, unit) => TrackSize::Length(resolve_length(*v, *unit, ctx)),
        CssValue::Percentage(v) => TrackSize::Percentage(*v),
        CssValue::Keyword(k) if k == "min-content" => TrackSize::MinMax(
            Box::new(TrackBreadth::MinContent),
            Box::new(TrackBreadth::MinContent),
        ),
        CssValue::Keyword(k) if k == "max-content" => TrackSize::MinMax(
            Box::new(TrackBreadth::MaxContent),
            Box::new(TrackBreadth::MaxContent),
        ),
        CssValue::GridMinMax(pair) => TrackSize::MinMax(
            Box::new(resolve_track_breadth(&pair[0], ctx)),
            Box::new(resolve_track_breadth(&pair[1], ctx)),
        ),
        CssValue::GridFitContent(cap) => {
            TrackSize::FitContent(resolve_non_negative_dimension(cap, ctx))
        }
        _ => TrackSize::Auto,
    }
}

/// Resolve a single `CssValue` to a `TrackBreadth`.
fn resolve_track_breadth(value: &CssValue, ctx: &ResolveContext) -> TrackBreadth {
    match value {
        CssValue::Length(v, LengthUnit::Fr) => TrackBreadth::Fr(*v),
        CssValue::Calc(_) | CssValue::ComputedLength(_) => {
            match resolve_non_negative_dimension(value, ctx) {
                crate::Dimension::Length(px) => TrackBreadth::Length(super::finite_length(px)),
                crate::Dimension::Percentage(p) => {
                    TrackBreadth::Percentage(super::finite_length(p))
                }
                crate::Dimension::Calc(v) => TrackBreadth::Calc(v),
                crate::Dimension::Auto => TrackBreadth::Auto,
            }
        }
        CssValue::Length(v, unit) => TrackBreadth::Length(resolve_length(*v, *unit, ctx)),
        CssValue::Percentage(v) => TrackBreadth::Percentage(*v),
        CssValue::Keyword(k) if k == "min-content" => TrackBreadth::MinContent,
        CssValue::Keyword(k) if k == "max-content" => TrackBreadth::MaxContent,
        _ => TrackBreadth::Auto,
    }
}
