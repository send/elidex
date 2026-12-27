//! Parsing helpers for CSS grid property values.

use elidex_plugin::css_resolve::grid::is_forbidden_grid_ident;
pub(crate) use elidex_plugin::css_resolve::grid::parse_auto_track_list;
use elidex_plugin::{validate_area_rectangles, CssValue, ParseError};

/// Parse a grid-template-columns / grid-template-rows value.
///
/// `none` produces `Keyword("none")`, otherwise a space-separated list of track sizes.
pub(crate) fn parse_track_list(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    if input.try_parse(|i| i.expect_ident_matching("none")).is_ok() {
        return Ok(CssValue::Keyword("none".to_string()));
    }

    // CSS Grid Level 2 §2: `subgrid [<line-name-list>]?`
    if input
        .try_parse(|i| i.expect_ident_matching("subgrid"))
        .is_ok()
    {
        let mut line_names_list = vec![CssValue::Keyword("subgrid".to_string())];
        while let Ok(names) = input.try_parse(parse_line_name_bracket) {
            line_names_list.push(CssValue::List(
                names.into_iter().map(CssValue::Keyword).collect(),
            ));
        }
        return Ok(CssValue::List(line_names_list));
    }

    let value = elidex_plugin::css_resolve::grid::parse_template_tracks(input)?;
    match value {
        CssValue::SpaceList(mut items) if items.len() == 1 => Ok(items.pop().expect("one track")),
        other => Ok(other),
    }
}

/// Parse `grid-auto-flow`: `row`, `column`, `row dense`, `column dense`.
pub(crate) fn parse_auto_flow(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    let ident = input
        .expect_ident()
        .map(|s| s.to_ascii_lowercase())
        .map_err(|_| ParseError {
            property: "grid-auto-flow".into(),
            input: String::new(),
            message: "expected 'row' or 'column'".into(),
        })?;

    match ident.as_str() {
        "row" | "column" => {
            // Check for optional "dense"
            if input
                .try_parse(|i| i.expect_ident_matching("dense"))
                .is_ok()
            {
                Ok(CssValue::Keyword(format!("{ident} dense")))
            } else {
                Ok(CssValue::Keyword(ident))
            }
        }
        _ => Err(ParseError {
            property: "grid-auto-flow".into(),
            input: ident,
            message: "expected 'row' or 'column'".into(),
        }),
    }
}

/// Parse `grid-template-areas`: `none` or a sequence of string tokens.
pub(crate) fn parse_template_areas(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    // Try "none"
    if input.try_parse(|i| i.expect_ident_matching("none")).is_ok() {
        return Ok(CssValue::Keyword("none".to_string()));
    }

    let mut rows: Vec<Vec<String>> = Vec::new();
    while let Ok(s) = input.try_parse(|i| i.expect_string().map(std::string::ToString::to_string)) {
        let cells: Vec<String> = s
            .split_whitespace()
            .map(|t| {
                if t.chars().all(|c| c == '.') {
                    ".".to_string()
                } else {
                    t.to_string()
                }
            })
            .collect();
        if cells.is_empty() {
            return Err(ParseError {
                property: "grid-template-areas".into(),
                input: s,
                message: "empty row string".into(),
            });
        }
        rows.push(cells);
    }

    if rows.is_empty() {
        return Err(ParseError {
            property: "grid-template-areas".into(),
            input: String::new(),
            message: "expected at least one area string".into(),
        });
    }

    // Validate: all rows same length
    let cols = rows[0].len();
    if rows.iter().any(|r| r.len() != cols) {
        return Err(ParseError {
            property: "grid-template-areas".into(),
            input: String::new(),
            message: "all rows must have the same number of columns".into(),
        });
    }

    // Validate: named areas form rectangles
    if !validate_area_rectangles(&rows) {
        return Err(ParseError {
            property: "grid-template-areas".into(),
            input: String::new(),
            message: "named areas must form rectangles".into(),
        });
    }

    // Encode as List of List of Keyword
    Ok(CssValue::List(
        rows.iter()
            .map(|row| CssValue::List(row.iter().map(|s| CssValue::Keyword(s.clone())).collect()))
            .collect(),
    ))
}

pub(crate) fn parse_grid_line(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    elidex_plugin::css_resolve::grid::parse_grid_line_value(input)
        .map_err(|()| ParseError::simple("expected grid line value"))
}

/// Parse a bracketed line name list: `[name1 name2]`.
///
/// CSS Grid §7.2: `<line-names> = '[' <custom-ident>* ']'`
fn parse_line_name_bracket(input: &mut cssparser::Parser<'_, '_>) -> Result<Vec<String>, ()> {
    input.expect_square_bracket_block().map_err(|_| ())?;
    input
        .parse_nested_block(|args| {
            let mut names = Vec::new();
            while let Ok(ident) = args.try_parse(|i| i.expect_ident().map(ToString::to_string)) {
                if !is_forbidden_grid_ident(&ident) {
                    names.push(ident);
                }
            }
            Ok(names)
        })
        .map_err(|_: cssparser::ParseError<'_, ()>| ())
}
