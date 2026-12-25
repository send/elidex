//! Resolution helpers for CSS grid properties.

pub(crate) use elidex_plugin::css_resolve::grid::{resolve_auto_track_list, resolve_track_list};
use elidex_plugin::{CssValue, GridLine, GridTemplateAreas};

/// Resolve a grid line value.
///
/// Non-finite values (NaN/Infinity) resolve to `Auto`.
/// Line numbers are clamped to [-10000, 10000].
pub(crate) fn resolve_grid_line(value: &CssValue) -> GridLine {
    match value {
        CssValue::Number(n) if n.is_finite() => {
            #[allow(clippy::cast_possible_truncation)]
            let i = (*n as i32).clamp(-10000, 10000);
            if i == 0 {
                GridLine::Auto
            } else {
                GridLine::Line(i)
            }
        }
        // Named ident: Keyword(ident)
        CssValue::Keyword(ident) if ident != "none" && ident != "auto" => {
            GridLine::Named(ident.clone())
        }
        CssValue::List(items) => {
            // span <integer>
            if items.first() == Some(&CssValue::Keyword("span".to_string())) {
                if let Some(CssValue::Number(n)) = items.get(1) {
                    if n.is_finite() && *n >= 1.0 {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let span = (*n as u32).min(10000);
                        return GridLine::Span(span);
                    }
                    return GridLine::Auto;
                }
            }
            // span-named: [Keyword("span-named"), Number(n), Keyword(ident)]
            if items.first() == Some(&CssValue::Keyword("span-named".to_string())) {
                if let (Some(CssValue::Number(n)), Some(CssValue::Keyword(ident))) =
                    (items.get(1), items.get(2))
                {
                    if n.is_finite() && *n >= 1.0 {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let span = (*n as u32).min(10000);
                        return GridLine::SpanNamed(ident.clone(), span);
                    }
                    return GridLine::Auto;
                }
            }
            // Named with index: [Number(n), Keyword(ident)] or [Keyword(ident), Number(n)]
            if items.len() == 2 {
                match (&items[0], &items[1]) {
                    (CssValue::Number(n), CssValue::Keyword(ident))
                    | (CssValue::Keyword(ident), CssValue::Number(n))
                        if n.is_finite() =>
                    {
                        #[allow(clippy::cast_possible_truncation)]
                        let idx = (*n as i32).clamp(-10000, 10000);
                        if idx != 0 {
                            return GridLine::NamedWithIndex(ident.clone(), idx);
                        }
                    }
                    _ => {}
                }
            }
            GridLine::Auto
        }
        _ => GridLine::Auto,
    }
}

/// Resolve a `CssValue` to `GridTemplateAreas`.
pub(crate) fn resolve_template_areas(value: &CssValue) -> GridTemplateAreas {
    match value {
        CssValue::Keyword(k) if k == "none" => GridTemplateAreas::default(),
        CssValue::List(rows) => {
            let areas: Vec<Vec<String>> = rows
                .iter()
                .filter_map(|row| match row {
                    CssValue::List(cells) => Some(
                        cells
                            .iter()
                            .filter_map(|c| c.as_keyword().map(String::from))
                            .collect(),
                    ),
                    _ => None,
                })
                .collect();
            GridTemplateAreas { areas }
        }
        _ => GridTemplateAreas::default(),
    }
}
