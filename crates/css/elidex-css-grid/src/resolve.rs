//! Resolution helpers for CSS grid properties.

pub(crate) use elidex_plugin::css_resolve::grid::{
    resolve_auto_track_list, resolve_grid_line, resolve_track_list,
};
use elidex_plugin::{CssValue, GridTemplateAreas};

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
