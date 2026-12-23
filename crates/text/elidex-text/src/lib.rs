//! Text shaping, measurement, line breaking, and bidi analysis for elidex.
//!
//! This is a facade crate that re-exports from [`elidex_shaping`],
//! [`elidex_linebreak`], and [`elidex_bidi`].

pub use elidex_bidi::{
    analyze_bidi, analyze_bidi_simple, first_strong_direction, reorder_by_levels, reorder_line,
    text_has_rtl, BidiOverride, BidiRun, ParagraphLevel,
};
pub use elidex_linebreak::{find_break_opportunities, trim_mandatory_break, BreakOpportunity};
pub use elidex_shaping::{
    apply_text_transform, is_word_separator, measure_on_axis, measure_text, shape_runs, shape_text,
    shape_text_vertical, shape_text_vertical_sideways, to_fontdb_style, transform_with_source,
    FontData, FontDatabase, FontId, FontMetrics, FontStyle, ShapeAxis, ShapedGlyph, ShapedRun,
    ShapedText, ShapedTextWithFonts, TextMeasureParams, TextMetrics, UnicodeSegmentation,
};
