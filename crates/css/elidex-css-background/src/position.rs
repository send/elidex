//! CSS Backgrounds 3 §2.6: one- and two-component background positions.

use elidex_plugin::{CssValue, ParseError};

enum Axis {
    Horizontal,
    Vertical,
    Center,
    Numeric,
}

pub(crate) fn parse_bg_position(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    use Axis::{Center, Horizontal, Numeric, Vertical};
    let (a, first) = component(input)?;
    let (b, second) = input
        .try_parse(component)
        .unwrap_or_else(|_| (Center, CssValue::Keyword("center".into())));
    let pair = match (a, b) {
        (Horizontal | Center | Numeric, Vertical | Center | Numeric) => vec![first, second],
        (Vertical, Horizontal | Center) | (Center, Horizontal) => vec![second, first],
        _ => return Err(ParseError::simple("invalid background position axes")),
    };
    Ok(CssValue::SpaceList(pair))
}

fn component(input: &mut cssparser::Parser<'_, '_>) -> Result<(Axis, CssValue), ParseError> {
    if let Ok(ident) = input.try_parse(cssparser::Parser::expect_ident_cloned) {
        let keyword = ident.to_ascii_lowercase();
        let axis = match keyword.as_str() {
            "left" | "right" => Axis::Horizontal,
            "top" | "bottom" => Axis::Vertical,
            "center" => Axis::Center,
            _ => return Err(ParseError::simple("invalid background position keyword")),
        };
        return Ok((axis, CssValue::Keyword(keyword)));
    }
    elidex_plugin::css_resolve::strict::parse_length_or_percentage(input)
        .map(|value| (Axis::Numeric, value))
        .map_err(|()| ParseError::simple("expected length or percentage"))
}
