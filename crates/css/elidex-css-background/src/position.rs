//! CSS Backgrounds 3 §2.6: background positions.

use cssparser::Parser;
use elidex_plugin::{
    css_resolve::strict::parse_length_or_percentage, CalcExpr, CssValue, ParseError,
};

#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
    Center,
    Numeric,
}

/// Keep each edge and its offset together for declared-value serialization.
pub(super) fn parse_bg_position(input: &mut Parser<'_, '_>) -> Result<CssValue, ParseError> {
    use Axis::Center;
    // The whole edge pair must match. In particular, "right 10px" is a
    // horizontal keyword followed by a vertical length.
    if let Ok(pair) = input.try_parse(|i| {
        let (a, first) = edge(i)?;
        let (b, second) = edge(i)?;
        ordered(a, first, b, second).map_err(|_| ())
    }) {
        return Ok(pair);
    }
    let (a, first) = component(input)?;
    let (b, second) = input
        .try_parse(component)
        .unwrap_or_else(|_| (Center, CssValue::Keyword("center".into())));
    ordered(a, first, b, second)
}

fn ordered(a: Axis, first: CssValue, b: Axis, second: CssValue) -> Result<CssValue, ParseError> {
    use Axis::{Center, Horizontal, Numeric, Vertical};
    let pair = match (a, b) {
        (Horizontal | Center | Numeric, Vertical | Center | Numeric) => vec![first, second],
        (Vertical, Horizontal | Center) | (Center, Horizontal) => vec![second, first],
        _ => return Err(ParseError::simple("invalid position axes")),
    };
    Ok(CssValue::SpaceList(pair))
}

fn edge(input: &mut Parser<'_, '_>) -> Result<(Axis, CssValue), ()> {
    let (axis, key) = keyword(input)?;
    if !matches!(axis, Axis::Center) {
        if let Ok(offset) = input.try_parse(parse_length_or_percentage) {
            return Ok((axis, CssValue::SpaceList(vec![key, offset])));
        }
    }
    Ok((axis, key))
}

fn keyword(input: &mut Parser<'_, '_>) -> Result<(Axis, CssValue), ()> {
    let key = input.expect_ident().map_err(|_| ())?.to_ascii_lowercase();
    let axis = match key.as_str() {
        "left" | "right" => Axis::Horizontal,
        "top" | "bottom" => Axis::Vertical,
        "center" => Axis::Center,
        _ => return Err(()),
    };
    Ok((axis, CssValue::Keyword(key)))
}

fn component(input: &mut Parser<'_, '_>) -> Result<(Axis, CssValue), ParseError> {
    if let Ok(value) = input.try_parse(keyword) {
        return Ok(value);
    }
    parse_length_or_percentage(input)
        .map(|value| (Axis::Numeric, value))
        .map_err(|()| ParseError::simple("expected a position component"))
}

/// Convert a specified axis to a start-relative value before resolving
/// lengths. Keep percentages symbolic until the positioning area is known.
#[must_use]
pub(super) fn position_offset(value: &CssValue) -> std::borrow::Cow<'_, CssValue> {
    use std::borrow::Cow;
    let CssValue::SpaceList(parts) = value else {
        return Cow::Borrowed(value);
    };
    let [key, offset] = parts.as_slice() else {
        return Cow::Borrowed(value);
    };
    if !matches!(key.as_keyword(), Some("right" | "bottom")) {
        return Cow::Borrowed(offset);
    }
    let term = match offset {
        CssValue::Length(v, unit) => Box::new(CalcExpr::Length(*v, *unit)),
        CssValue::Percentage(p) => Box::new(CalcExpr::Percentage(*p)),
        CssValue::Calc(expr) => expr.clone(),
        _ => return Cow::Borrowed(value),
    };
    Cow::Owned(CssValue::Calc(Box::new(CalcExpr::Sub(
        Box::new(CalcExpr::Percentage(100.)),
        term,
    ))))
}
