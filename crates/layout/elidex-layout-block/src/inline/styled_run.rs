//! `StyledRun` — a segment of text with its originating element's style, and the
//! [`InlineItem`] enum that carries it through an inline formatting context.

use std::ops::Range;

use elidex_ecs::Entity;
use elidex_plugin::{ComputedStyle, TextTransform, WhiteSpace};
use elidex_text::{
    find_break_opportunities, to_fontdb_style, BreakOpportunity, FontStyle, TextMeasureParams,
    UnicodeSegmentation,
};

use super::line_start::Level;

/// An item in an inline formatting context — either text or an atomic inline box.
pub(crate) enum InlineItem {
    /// A text run with per-element style.
    Text(StyledRun),
    /// An atomic inline-level box (e.g. `inline-block`, replaced element).
    /// The entity has already been laid out; its dimensions are used as-is.
    Atomic {
        entity: Entity,
        /// Inline-axis size (width for horizontal).
        inline_size: f32,
        /// Block-axis size (height for horizontal).
        block_size: f32,
        /// Which render-run-group this atomic's `AtomicBox` member persists under
        /// (see [`StyledRun::group_key`]). `None` = not recorded.
        /// Ignored when `positioned` (a positioned atomic is never a flow member).
        group_key: Option<Entity>,
        /// `true` for a `position:relative`/`sticky` atomic. Such an atomic advances
        /// the IFC line cursor (in-flow, CSS 2 §9.4.3) but is painted in render's
        /// Layer 6 from its own `LayoutBox`, so it is NOT recorded as an
        /// [`InlineFlowRun::AtomicBox`] flow member (that would double-paint —
        /// `emit_inline_flow` walks every member in Layer 5 AND Layer 6 walks the
        /// positioned box). Instead `LinePacker` records its on-line position in a
        /// separate per-pass bucket and layout repositions its `LayoutBox`
        /// preserving the applied relative offset (slice 3p-b-2).
        ///
        /// [`InlineFlowRun::AtomicBox`]: elidex_ecs::InlineFlowRun
        positioned: bool,
        /// As in [`StyledRun::before`].
        before: Level,
    },
    /// Absolutely positioned element placeholder (zero-width, zero-height).
    /// Used to record static position for CSS 2.1 §10.3.7 / §10.6.4.
    Placeholder(Entity),
}

impl InlineItem {
    /// Whether the item makes the line box it is on exist (CSS 2 §9.4.2): an atomic box, text
    /// that does not collapse away (a forced break included), or an empty inline box that
    /// `collect_inline_items` found an edge on.
    pub(super) fn makes_line(&self) -> bool {
        match self {
            Self::Text(run) => {
                run.empty_box.is_some() || !super::collapses_away(&run.text, run.white_space)
            }
            Self::Atomic { .. } => true,
            Self::Placeholder(_) => false,
        }
    }

    /// Whether layout can start a line before the item where it does not fit.
    pub(super) fn can_start_line(&self) -> bool {
        match self {
            Self::Text(run) => {
                !super::collapses_away(&run.text, run.white_space)
                    && super::allows_soft_wraps(run.before.1)
            }
            Self::Atomic { before, .. } => super::allows_soft_wraps(before.1),
            Self::Placeholder(_) => false,
        }
    }

    /// Whether the item stays on the line of the one before it.
    pub(super) fn joins_line(&self) -> bool {
        matches!(self, Self::Text(StyledRun { before, .. }) | Self::Atomic { before, .. }
            if !super::allows_soft_wraps(before.1))
    }

    pub(super) fn source(&self) -> (Entity, usize) {
        match self {
            Self::Text(run) => (run.source_item, run.source_len),
            Self::Atomic { entity, .. } | Self::Placeholder(entity) => (*entity, 0),
        }
    }
}

/// A segment of text within an inline formatting context, preserving the
/// originating element's style for measurement.
pub struct StyledRun {
    /// Entity this text belongs to (element or pseudo-element).
    pub entity: Entity,
    /// The element whose box is around the text: `entity`, or the nearest element around it
    /// that has a box if `entity` has `display: contents` (CSS Display 3 §2.5). It is the
    /// block container of the run if no inline box is around.
    pub(super) box_element: Entity,
    /// Source identity may differ from the element that owns the paint run.
    pub(super) source_item: Entity,
    pub(super) source_len: usize,
    /// For fragmented runs, one original position per output scalar.
    pub(super) source_positions: Option<Vec<crate::source_progress::SourcePosition>>,
    /// The text content.
    pub text: String,
    /// Font families for measurement.
    pub families: Vec<String>,
    /// Font size in px.
    pub font_size: f32,
    /// Font weight (100–900).
    pub font_weight: u16,
    /// Font style (Normal/Italic/Oblique).
    pub font_style: FontStyle,
    /// Letter spacing in px.
    pub letter_spacing: f32,
    /// Word spacing in px.
    pub word_spacing: f32,
    /// Resolved line height in px.
    pub line_height: f32,
    /// CSS `white-space` (drives §4.1.1 collapsing / segment-break handling).
    pub white_space: WhiteSpace,
    /// CSS `text-transform` (CSS Text 3 §2.1). Applied to `text` *after* §4.1.1
    /// collapse and *before* measuring/packing (§2.1.2 order of operations), so
    /// the persisted positions are for the final transformed glyphs and render
    /// paints `text` verbatim (no re-transform).
    pub text_transform: TextTransform,
    /// Which render-run-group this run's `InlineFlow` text member persists under:
    /// the run-start entity render reads `InlineFlow` off (its `run[0]`) for the
    /// `emit_inline_run` that paints this group — the IFC parent's first eligible
    /// child (top-level) or a `position:relative`/`sticky` inline's first eligible
    /// child (its Layer-6 sub-flow). `None` = not recorded into any flow (e.g. a
    /// positioned subtree with a direct block child → anonymous-block-in-inline,
    /// left to render's legacy path; CSS 2 §9.2.1.1).
    pub group_key: Option<Entity>,
    /// Set for an inline box with a non-zero margin, border or padding and nothing in it that
    /// makes a line: the block size its line has at least. The run then has no text; the text
    /// in the box, which collapses away, is in other runs.
    pub(super) empty_box: Option<f32>,
    /// Its `white-space` decides whether a line can start here ([`super::line_start`]).
    pub(super) before: Level,
}

impl StyledRun {
    /// Create a run from text content and a computed style.
    pub(super) fn from_style(
        entity: Entity,
        box_element: Entity,
        source_item: Entity,
        text: String,
        style: &ComputedStyle,
        group_key: Option<Entity>,
    ) -> Self {
        Self {
            entity,
            box_element,
            source_item,
            source_len: text.len(),
            source_positions: None,
            text,
            families: style.font_family.clone(),
            font_size: style.font_size,
            font_weight: style.font_weight,
            font_style: to_fontdb_style(style.font_style),
            letter_spacing: style.letter_spacing.unwrap_or(0.0),
            word_spacing: style.word_spacing.unwrap_or(0.0),
            line_height: style.line_height.resolve_px(style.font_size),
            white_space: style.white_space,
            text_transform: style.text_transform,
            group_key,
            empty_box: None,
            before: Level::NONE,
        }
    }

    /// The pieces of the text between the places where a line can break inside it (CSS Text 3
    /// §5), each with the break after it. They are what layout packs and what min-content
    /// measures. The end of the text is no break here: what follows the run decides about it.
    pub(super) fn pieces(&self) -> Vec<(Range<usize>, Option<BreakOpportunity>)> {
        let text = &self.text;
        let wraps = super::allows_soft_wraps(self.white_space);
        let mut clusters = text
            .grapheme_indices(true)
            .map(|(offset, _)| offset)
            .peekable();
        let mut pieces = Vec::new();
        let mut start = 0;
        for (end, kind) in find_break_opportunities(text) {
            if kind != BreakOpportunity::Mandatory && !wraps {
                continue;
            }
            while clusters.peek().is_some_and(|&offset| offset < end) {
                clusters.next();
            }
            if end != text.len() && clusters.peek() != Some(&end) {
                continue;
            }
            if end > start {
                pieces.push((start..end, Some(kind)));
            }
            start = end;
        }
        if start < text.len() {
            pieces.push((start..text.len(), None));
        }
        pieces
    }

    /// Build `TextMeasureParams` borrowing from the given families slice.
    pub(crate) fn measure_params<'a>(&self, families: &'a [&'a str]) -> TextMeasureParams<'a> {
        TextMeasureParams {
            families,
            font_size: self.font_size,
            weight: self.font_weight,
            style: self.font_style,
            letter_spacing: self.letter_spacing,
            word_spacing: self.word_spacing,
        }
    }

    /// Collect family name references for use with `measure_params`.
    pub(crate) fn family_refs(&self) -> Vec<&str> {
        self.families.iter().map(String::as_str).collect()
    }
}
