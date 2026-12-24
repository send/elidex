//! CSS Align 3 §§4–5. The built-in and registered parsers share this grammar.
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
    // CSS Align 3 §4.2: [first | last]? && baseline accepts either order.
    if !justify && first == "baseline" {
        if input.try_parse(|i| i.expect_ident_matching("last")).is_ok() {
            return Ok(CssValue::Keyword("last baseline".into()));
        }
        let _ = input.try_parse(|i| i.expect_ident_matching("first"));
        return Ok(CssValue::Keyword(first));
    }
    if !justify && matches!(first.as_str(), "first" | "last") {
        input
            .expect_ident_matching("baseline")
            .map_err(|_| ParseError::simple("expected baseline"))?;
        // CSS Align 3 §4.2 and CSSOM §6.7.2 serialize first baseline as baseline.
        return Ok(CssValue::Keyword(
            if first == "first" {
                "baseline"
            } else {
                "last baseline"
            }
            .into(),
        ));
    }
    if matches!(first.as_str(), "safe" | "unsafe") {
        let position = ident(input)?;
        let valid = matches!(
            position.as_str(),
            "start" | "end" | "flow-start" | "flow-end" | "flex-start" | "flex-end" | "center"
        ) || (justify && matches!(position.as_str(), "left" | "right"));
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
