//! CSS Values 4 §8.3 and CSS Backgrounds 3 §2.6.

use crate::{CalcExpr, CssValue, ParseError};
use cssparser::Parser;

use super::strict::parse_length_or_percentage;

#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
    Center,
    Numeric,
}

/// A CSS position, ordered horizontally then vertically. An explicit edge
/// and its offset stay together for declared-value serialization.
pub fn parse_position(input: &mut Parser<'_, '_>) -> Result<Vec<CssValue>, ParseError> {
    parse(input, false)
}

/// Only background-position also permits one of the two offsets to be omitted.
pub fn parse_bg_position(input: &mut Parser<'_, '_>) -> Result<CssValue, ParseError> {
    parse(input, true).map(CssValue::SpaceList)
}

fn parse(input: &mut Parser<'_, '_>, background: bool) -> Result<Vec<CssValue>, ParseError> {
    use Axis::Center;
    // The whole edge pair must match. In particular, "right 10px" is a
    // horizontal keyword followed by a vertical length.
    if let Ok(pair) = input.try_parse(|i| {
        let (a, first, first_offset) = edge(i)?;
        let (b, second, second_offset) = edge(i)?;
        if !background && first_offset != second_offset {
            return Err(());
        }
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

fn ordered(
    a: Axis,
    first: CssValue,
    b: Axis,
    second: CssValue,
) -> Result<Vec<CssValue>, ParseError> {
    use Axis::{Center, Horizontal, Numeric, Vertical};
    let pair = match (a, b) {
        (Horizontal | Center | Numeric, Vertical | Center | Numeric) => vec![first, second],
        (Vertical, Horizontal | Center) | (Center, Horizontal) => vec![second, first],
        _ => return Err(ParseError::simple("invalid position axes")),
    };
    Ok(pair)
}

fn edge(input: &mut Parser<'_, '_>) -> Result<(Axis, CssValue, bool), ()> {
    let (axis, key) = keyword(input)?;
    if !matches!(axis, Axis::Center) {
        if let Ok(offset) = input.try_parse(parse_length_or_percentage) {
            return Ok((axis, CssValue::SpaceList(vec![key, offset]), true));
        }
    }
    Ok((axis, key, false))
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
pub fn position_offset(value: &CssValue) -> std::borrow::Cow<'_, CssValue> {
    use std::borrow::Cow;
    if let CssValue::Keyword(key) = value {
        return Cow::Owned(CssValue::Percentage(match key.as_str() {
            "left" | "top" => 0.,
            "center" => 50.,
            "right" | "bottom" => 100.,
            _ => return Cow::Borrowed(value),
        }));
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_components_are_specific_to_backgrounds() {
        for (css, general, background) in [
            ("bottom 2px right 1em", true, true),
            ("top left", true, true),
            ("center left", true, true),
            ("right 2px", true, true),
            ("top 2px", false, false),
            ("bottom 2px right", false, true),
            ("left 10% center", false, true),
            ("center 10% bottom", false, false),
        ] {
            let mut input = cssparser::ParserInput::new(css);
            let mut parser = Parser::new(&mut input);
            let start = parser.state();
            assert_eq!(
                parse_position(&mut parser).is_ok() && parser.is_exhausted(),
                general,
                "{css}"
            );
            parser.reset(&start);
            assert_eq!(
                parse_bg_position(&mut parser).is_ok() && parser.is_exhausted(),
                background,
                "{css}"
            );
        }
    }
}
