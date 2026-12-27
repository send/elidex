//! CSS Grid 2 §8.3. Keep the declared integer until placement is resolved.
use super::is_forbidden_grid_ident;
use crate::{CssValue, GridLine};
use cssparser::Parser;

fn name(input: &mut Parser<'_, '_>) -> Result<CssValue, ()> {
    let ident = input.expect_ident().map_err(|_| ())?;
    if is_forbidden_grid_ident(ident) {
        return Err(());
    }
    Ok(CssValue::Keyword(ident.to_string()))
}

/// Parse one grid line, leaving any shorthand separator for the caller.
#[allow(clippy::result_unit_err)]
pub fn parse_grid_line_value(input: &mut Parser<'_, '_>) -> Result<CssValue, ()> {
    if input.try_parse(|p| p.expect_ident_matching("auto")).is_ok() {
        return Ok(CssValue::Auto);
    }
    let leading_span = input.try_parse(|p| p.expect_ident_matching("span")).is_ok();
    let integer = |p: &mut Parser<'_, '_>| {
        let n = p.expect_integer().map_err(|_| ())?;
        if n == 0 {
            return Err(());
        }
        Ok(n)
    };
    let first = input.try_parse(integer).ok();
    let ident = input.try_parse(name).ok();
    let count = first
        .or_else(|| input.try_parse(integer).ok())
        .map(CssValue::Integer);
    // CSS Grid 2 §8.3 and CSS Values 4 §2.2: span can precede or follow
    // the entire integer/name group, never split it.
    if leading_span || input.try_parse(|p| p.expect_ident_matching("span")).is_ok() {
        if (count.is_none() && ident.is_none())
            || matches!(count,Some(CssValue::Integer(n)) if n < 0)
        {
            return Err(());
        }
        let mut items = vec![
            CssValue::Keyword("span".into()),
            count.unwrap_or(CssValue::Integer(1)),
        ];
        items.extend(ident);
        return Ok(CssValue::SpaceList(items));
    }
    match (count, ident) {
        (Some(n), Some(id)) if first.is_some() => Ok(CssValue::SpaceList(vec![n, id])),
        (Some(n), Some(id)) => Ok(CssValue::SpaceList(vec![id, n])),
        (Some(value), None) | (None, Some(value)) => Ok(value),
        (None, None) => Err(()),
    }
}

/// Resolve a placement using elidex's existing line and span limit.
#[must_use]
pub fn resolve_grid_line(value: &CssValue) -> GridLine {
    const LIMIT: i32 = 10_000;
    use CssValue::{Integer, Keyword, SpaceList};
    match value {
        Integer(n) if *n != 0 => GridLine::Line((*n).clamp(-LIMIT, LIMIT)),
        Keyword(id) if id != "none" && id != "auto" => GridLine::Named(id.clone()),
        SpaceList(items) => match items.as_slice() {
            [Keyword(key), Integer(n)] if key == "span" && *n > 0 => {
                GridLine::Span((*n).min(LIMIT).unsigned_abs())
            }
            [Keyword(key), Integer(n), Keyword(id)] if key == "span" && *n > 0 => {
                GridLine::SpanNamed(id.clone(), (*n).min(LIMIT).unsigned_abs())
            }
            [Integer(n), Keyword(id)] | [Keyword(id), Integer(n)] if *n != 0 && id != "span" => {
                GridLine::NamedWithIndex(id.clone(), (*n).clamp(-LIMIT, LIMIT))
            }
            _ => GridLine::Auto,
        },
        _ => GridLine::Auto,
    }
}
