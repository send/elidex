//! Font database, text shaping, and measurement for elidex.
//!
//! Provides font discovery via [`fontdb`], OpenType text shaping via
//! [`rustybuzz`], and high-level text measurement combining both.

mod database;
mod measurement;
mod selection;
mod shaping;
pub use selection::{shape_runs, ShapeAxis, ShapedRun, ShapedTextWithFonts};
pub use unicode_segmentation::UnicodeSegmentation;
mod unicode;

pub use database::{to_fontdb_style, FontDatabase, FontMetrics};
pub use fontdb::Style as FontStyle;
pub use fontdb::ID as FontId;
pub use linebender_resource_handle::FontData;
pub use measurement::{measure_on_axis, measure_text, TextMeasureParams, TextMetrics};
pub use shaping::{
    shape_text, shape_text_vertical, shape_text_vertical_sideways, ShapedGlyph, ShapedText,
};
pub use unicode::{apply_text_transform, is_word_separator, transform_with_source};

/// Cross-platform fallback font families used by tests that need a system font.
#[cfg(test)]
pub const TEST_FONT_FAMILIES: &[&str] = &[
    "Arial",
    "Helvetica",
    "Liberation Sans",
    "DejaVu Sans",
    "Noto Sans",
    "Hiragino Sans",
];
