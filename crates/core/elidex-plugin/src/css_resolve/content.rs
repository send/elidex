//! CSS Align 3 §§4–7. The built-in and registered parsers share this grammar.
use crate::{AlignContent, AlignmentSafety, CssValue, JustifyContent, ParseError};

/// Parse one content alignment. Leave any subsequent value to the caller.
pub fn parse_content_alignment(
    name: &str,
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    let ident = |p: &mut cssparser::Parser<'_, '_>| {
        p.expect_ident()
            .map(|v| v.to_ascii_lowercase())
            .map_err(|_| ParseError::simple("expected content alignment"))
    };
    let first = ident(input)?;
    let justify = name == "justify-content";
    if !justify && name != "align-content" {
        return Err(ParseError::simple("unknown content alignment property"));
    }
    if !justify && matches!(first.as_str(), "first" | "last" | "baseline") {
        return parse_baseline(&first, input);
    }
    if matches!(first.as_str(), "safe" | "unsafe") {
        let position = ident(input)?;
        let valid =
            is_position(&position) || (justify && matches!(position.as_str(), "left" | "right"));
        if !valid {
            return Err(ParseError::simple("expected a content position"));
        }
        return Ok(CssValue::ItemAlignment {
            safety: if first == "safe" {
                AlignmentSafety::Safe
            } else {
                AlignmentSafety::Unsafe
            },
            position,
        });
    }
    if (justify && JustifyContent::from_keyword(&first).is_some())
        || (!justify && AlignContent::from_keyword(&first).is_some() && !first.contains(' '))
    {
        Ok(CssValue::Keyword(first))
    } else {
        Err(ParseError::simple("invalid content alignment"))
    }
}

/// CSS Align 3 §§5.2, 6.3, 7.3 put the align property first.
pub fn place_members(name: &str) -> Option<[&'static str; 2]> {
    match name {
        "place-content" => Some(["align-content", "justify-content"]),
        "place-items" => Some(["align-items", "justify-items"]),
        "place-self" => Some(["align-self", "justify-self"]),
        _ => None,
    }
}

/// CSS Align 3 §5.2 supplies start for an omitted baseline counterpart.
pub fn place_default<'a>(name: &str, first: &'a str) -> &'a str {
    if name == "place-content" && matches!(first, "baseline" | "last baseline") {
        "start"
    } else {
        first
    }
}

/// Parse both axes atomically, checking omitted values against the second grammar.
pub fn parse_place(
    name: &str,
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Vec<crate::PropertyDeclaration>, ParseError> {
    let [align, justify] =
        place_members(name).ok_or_else(|| ParseError::simple("unknown placement shorthand"))?;
    let parse = if name == "place-content" {
        parse_content_alignment
    } else {
        super::parse_item_alignment
    };
    let start = input.state();
    let first = parse(align, input)?;
    let second = if input.is_exhausted() {
        let keyword = first.as_keyword().unwrap_or_default();
        let default = place_default(name, keyword);
        if default == keyword {
            input.reset(&start);
            parse(justify, input)?
        } else {
            CssValue::Keyword(default.into())
        }
    } else {
        parse(justify, input)?
    };
    if !input.is_exhausted() {
        return Err(ParseError::simple("unexpected placement component"));
    }
    Ok(vec![
        crate::PropertyDeclaration::new(align, first),
        crate::PropertyDeclaration::new(justify, second),
    ])
}

/// CSS Align 3 §4.2: [first | last]? && baseline accepts either order.
/// CSSOM §6.7.2 serializes first baseline as baseline.
pub(super) fn parse_baseline(
    first: &str,
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    let last = if first == "baseline" {
        if input.try_parse(|i| i.expect_ident_matching("last")).is_ok() {
            true
        } else {
            let _ = input.try_parse(|i| i.expect_ident_matching("first"));
            false
        }
    } else {
        input
            .expect_ident_matching("baseline")
            .map_err(|_| ParseError::simple("expected baseline"))?;
        first == "last"
    };
    Ok(CssValue::Keyword(
        if last { "last baseline" } else { "baseline" }.into(),
    ))
}

pub(super) fn is_position(value: &str) -> bool {
    matches!(
        value,
        "start" | "end" | "flow-start" | "flow-end" | "flex-start" | "flex-end" | "center"
    )
}
