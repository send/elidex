//! Serialization helpers for CSS grid computed values.

use elidex_plugin::{
    CssValue, GridLine, GridTemplateAreas, GridTrackList, LengthUnit, TrackBreadth, TrackSection,
    TrackSize,
};

/// Serialize a `GridTrackList` back to `CssValue`.
pub(crate) fn track_list_to_css(list: &GridTrackList) -> CssValue {
    match list {
        GridTrackList::Explicit(section) => section_to_css(section),
        GridTrackList::Subgrid { line_names } => {
            let mut items = vec![CssValue::Keyword("subgrid".to_string())];
            for names in line_names {
                items.push(CssValue::List(
                    names.iter().map(|s| CssValue::Keyword(s.clone())).collect(),
                ));
            }
            CssValue::List(items)
        }
        GridTrackList::AutoRepeat(repeat) => {
            let mut items = section_values(&repeat.before);
            items.push(CssValue::GridAutoRepeat {
                mode: repeat.mode,
                pattern: section_values(&repeat.pattern),
            });
            items.extend(section_values(&repeat.after));
            CssValue::SpaceList(items)
        }
    }
}

fn section_to_css(section: &TrackSection) -> CssValue {
    let mut items = section_values(section);
    match items.len() {
        0 => CssValue::Keyword("none".into()),
        1 => items.pop().expect("one track"),
        _ => CssValue::SpaceList(items),
    }
}

fn section_values(section: &TrackSection) -> Vec<CssValue> {
    let mut items = Vec::new();
    for index in 0..=section.tracks.len() {
        if let Some(names) = section
            .line_names
            .get(index)
            .filter(|names| !names.is_empty())
        {
            items.push(CssValue::GridLineNames(names.clone()));
        }
        if let Some(track) = section.tracks.get(index) {
            items.push(track_size_to_css(track));
        }
    }
    items
}

/// Serialize a single `TrackSize` to `CssValue`.
fn track_size_to_css(ts: &TrackSize) -> CssValue {
    match ts {
        TrackSize::Length(px) => CssValue::Length(*px, LengthUnit::Px),
        TrackSize::Fr(f) => CssValue::Length(*f, LengthUnit::Fr),
        TrackSize::Percentage(p) => CssValue::Percentage(*p),
        TrackSize::Calc(v) => CssValue::ComputedLength(elidex_plugin::Dimension::Calc(v.clone())),
        TrackSize::Auto => CssValue::Auto,
        TrackSize::MinMax(min, max) => {
            CssValue::GridMinMax(Box::new([breadth_to_css(min), breadth_to_css(max)]))
        }
        TrackSize::FitContent(cap) => CssValue::GridFitContent(Box::new(cap.to_css_value())),
    }
}

/// Serialize a `TrackBreadth` to `CssValue`.
fn breadth_to_css(b: &TrackBreadth) -> CssValue {
    match b {
        TrackBreadth::Length(px) => CssValue::Length(*px, LengthUnit::Px),
        TrackBreadth::Fr(f) => CssValue::Length(*f, LengthUnit::Fr),
        TrackBreadth::Percentage(p) => CssValue::Percentage(*p),
        TrackBreadth::Calc(v) => {
            CssValue::ComputedLength(elidex_plugin::Dimension::Calc(v.clone()))
        }
        TrackBreadth::Auto => CssValue::Auto,
        TrackBreadth::MinContent => CssValue::Keyword("min-content".to_string()),
        TrackBreadth::MaxContent => CssValue::Keyword("max-content".to_string()),
        TrackBreadth::FitContent(px) => CssValue::List(vec![
            CssValue::Keyword("fit-content".to_string()),
            CssValue::Length(*px, LengthUnit::Px),
        ]),
    }
}

/// Serialize `GridTemplateAreas` to `CssValue`.
pub(crate) fn areas_to_css(areas: &GridTemplateAreas) -> CssValue {
    if areas.is_none() {
        return CssValue::Keyword("none".to_string());
    }
    CssValue::List(
        areas
            .areas
            .iter()
            .map(|row| CssValue::List(row.iter().map(|s| CssValue::Keyword(s.clone())).collect()))
            .collect(),
    )
}

/// Serialize a `Vec<TrackSize>` to `CssValue` for grid-auto-columns/rows.
pub(crate) fn auto_track_list_to_css(tracks: &[TrackSize]) -> CssValue {
    if tracks.len() == 1 {
        return track_size_to_css(&tracks[0]);
    }
    CssValue::SpaceList(tracks.iter().map(track_size_to_css).collect())
}

/// Serialize a `GridLine` to `CssValue`.
pub(crate) fn grid_line_to_css(gl: &GridLine) -> CssValue {
    match gl {
        GridLine::Auto => CssValue::Auto,
        #[allow(clippy::cast_precision_loss)]
        GridLine::Line(n) => CssValue::Number(*n as f32),
        #[allow(clippy::cast_precision_loss)]
        GridLine::Span(n) => CssValue::List(vec![
            CssValue::Keyword("span".to_string()),
            CssValue::Number(*n as f32),
        ]),
        GridLine::Named(ident) => CssValue::Keyword(ident.clone()),
        #[allow(clippy::cast_precision_loss)]
        GridLine::NamedWithIndex(ident, n) => CssValue::List(vec![
            CssValue::Keyword(ident.clone()),
            CssValue::Number(*n as f32),
        ]),
        #[allow(clippy::cast_precision_loss)]
        GridLine::SpanNamed(ident, n) => CssValue::List(vec![
            CssValue::Keyword("span-named".to_string()),
            CssValue::Number(*n as f32),
            CssValue::Keyword(ident.clone()),
        ]),
    }
}
