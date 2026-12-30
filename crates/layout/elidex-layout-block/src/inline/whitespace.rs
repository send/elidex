//! White space collapsing (CSS Text 3 §4.1.1 Phase I).

use elidex_plugin::WhiteSpace;
use elidex_text::is_word_separator;

use super::InlineItem;

/// Apply CSS Text 3 §4.1.1 Phase I white-space collapsing/transformation to the
/// ordered text runs of an inline formatting context, parameterized by each
/// run's `white-space`.
///
/// Per CSS Text 3 §4.1.1 (`#white-space-phase-1`) + §4.1.3 (`#line-break-transform`),
/// for collapsible values (`normal`/`nowrap`/`pre-line`): tabs become spaces
/// (step 3); for `normal`/`nowrap` a segment break (`\n`) is collapsible and is
/// transformed to a space (§4.1.3, word-separator-language baseline), while for
/// `pre-line` it is preserved as a forced break with surrounding collapsible
/// spaces removed (step 1); a collapsible space immediately following another
/// collapsible space — even across inline (run) boundaries within the same IFC —
/// collapses to zero advance width (step 4), i.e. each run of collapsible spaces
/// becomes a single space. For preserve values (`pre`/`pre-wrap`) the text is left
/// intact (segment breaks stay as forced breaks).
///
/// Line-edge trimming (§4.1.2 Phase II) and the "white space that collapses away
/// generates no box" rule are applied at line-packing time, not here — see
/// [`super::pack::LinePacker`], which carries the citation for the rule it
/// implements. Naming a section here would restate it at a site that does not
/// decide it, which is how both of this line's previous citations went wrong.
pub(super) fn collapse_inline_whitespace(items: &mut [InlineItem], track_source: bool) {
    // Cross-run collapse state: true when the previously emitted character (in any
    // earlier run of this IFC) was a collapsible space, so a following collapsible
    // space collapses to zero advance width (§4.1.1 step 4). Initialized to `true`
    // so leading collapsible white space at the start of the inline formatting
    // context collapses away rather than becoming a leading space that shifts
    // content (CSS Text 3 §4.1.2; matches `elidex-render`'s `collapse_segments`).
    let mut prev_collapsible_space = true;
    // Index of the most recent text run, so a preserved segment break at the start
    // of a later run can remove a collapsible space left at the end of it (§4.1.1
    // step 1, across the run boundary).
    let mut prev_text_idx: Option<usize> = None;
    for i in 0..items.len() {
        // Move the run's text out (no clone) to collapse it, then write it back.
        let (text, white_space) = match &mut items[i] {
            InlineItem::Text(run) => (std::mem::take(&mut run.text), run.white_space),
            // Atomic inline boxes are rendered content: a collapsible space that
            // follows one is a fresh separator, not collapsed away.
            InlineItem::Atomic { .. } => {
                prev_collapsible_space = false;
                prev_text_idx = None;
                continue;
            }
            // Out-of-flow placeholders (absolutely positioned, CSS 2.1 §9.3.1/§9.6)
            // are removed from the normal flow and do not participate in the inline
            // text flow, so they neither emit nor reset collapse state.
            InlineItem::Placeholder(_) => continue,
        };
        let mut positions = track_source.then(Vec::new);
        let (collapsed, trim_prev_trailing_space) = collapse_run_text(
            &text,
            white_space,
            &mut prev_collapsible_space,
            &mut positions,
        );
        if trim_prev_trailing_space {
            if let Some(j) = prev_text_idx {
                if let InlineItem::Text(prev) = &mut items[j] {
                    if prev.text.ends_with(' ') {
                        prev.text.pop();
                        if let Some(map) = &mut prev.source_positions {
                            map.pop();
                        }
                    }
                }
            }
        }
        let collapsed_is_empty = collapsed.is_empty();
        if let InlineItem::Text(run) = &mut items[i] {
            run.text = collapsed;
            run.source_positions = positions;
        }
        // Keep `prev_text_idx` pointing at the last run that actually emitted text. A
        // run that collapsed to empty holds no trailing space, so the cross-run
        // trim (§4.1.1 step 1) must target the earlier run that emitted the pending
        // space, not this empty one.
        if !collapsed_is_empty {
            prev_text_idx = Some(i);
        }
    }
}

/// Collapse a single run's text per its `white-space`, threading the cross-run
/// `prev_collapsible_space` state. See [`collapse_inline_whitespace`].
///
/// Returns the collapsed text and a flag requesting that the caller remove a
/// collapsible space left at the end of the *previous* run: true when this run
/// emits a preserved segment break before any content while a collapsible space
/// was pending from the previous run (§4.1.1 step 1, across the run boundary).
fn collapse_run_text(
    text: &str,
    white_space: WhiteSpace,
    prev_collapsible_space: &mut bool,
    positions: &mut Option<Vec<crate::source_progress::SourcePosition>>,
) -> (String, bool) {
    let preserve = matches!(white_space, WhiteSpace::Pre | WhiteSpace::PreWrap);
    let mut previous_trim = false;
    let entry_space = *prev_collapsible_space;
    let mut output = String::with_capacity(text.len());
    let mut chars = text.char_indices().peekable();
    while let Some((byte, mut c)) = chars.next() {
        if c == '\r' {
            chars.next_if(|(_, next)| *next == '\n');
            c = '\n';
        }
        if preserve {
            *prev_collapsible_space = false;
        } else if c == '\n' && white_space == WhiteSpace::PreLine {
            if output.ends_with(' ') {
                output.pop();
                if let Some(map) = positions {
                    map.pop();
                }
            } else if output.is_empty() && entry_space {
                previous_trim = true;
            }
            *prev_collapsible_space = true;
        } else if is_collapsible_space(c) || c == '\n' {
            if *prev_collapsible_space {
                continue;
            }
            *prev_collapsible_space = true;
            c = ' ';
        } else {
            *prev_collapsible_space = false;
        }
        output.push(c);
        if let Some(map) = positions {
            map.push(crate::source_progress::SourcePosition::byte(byte));
        }
    }
    (output, previous_trim)
}

/// Whether lines can wrap at the soft wrap opportunities in text (CSS Text 3 §3).
pub(in crate::inline) fn allows_soft_wraps(white_space: WhiteSpace) -> bool {
    !matches!(white_space, WhiteSpace::NoWrap | WhiteSpace::Pre)
}

/// CSS Text 3 collapsible space characters: space and tab. CR/CRLF are normalized
/// to the segment break `\n` upstream in [`collapse_run_text`], so they are not
/// treated here; the segment break itself is handled separately because its
/// transformation depends on `white-space` (§4.1.3).
pub(in crate::inline) fn is_collapsible_space(c: char) -> bool {
    matches!(c, ' ' | '\t')
}

/// What of `text` still counts where a line ends after it (CSS Text 3 §4.1.2 steps 3 and 4):
/// all of it under `pre`, else what is before the spaces, tabs and other space separators (§4.1:
/// general category Zs, U+00A0 excepted) at its end, which are removed or hang.
pub(in crate::inline) fn kept_at_line_end(text: &str, white_space: WhiteSpace) -> &str {
    if white_space == WhiteSpace::Pre {
        return text;
    }
    text.trim_end_matches(|c| c == '\t' || (is_word_separator(c) && c != '\u{a0}'))
}

/// Whether text collapses away under `white_space` where no other content is on its line, so
/// that it makes no line box (CSS Text 3 §4.1; CSS 2 §9.4.2).
#[must_use]
pub fn collapses_away(text: &str, white_space: WhiteSpace) -> bool {
    match white_space {
        WhiteSpace::Normal | WhiteSpace::NoWrap => text
            .chars()
            .all(|c| is_collapsible_space(c) || matches!(c, '\n' | '\r')),
        WhiteSpace::PreLine => text.chars().all(is_collapsible_space),
        WhiteSpace::Pre | WhiteSpace::PreWrap => text.is_empty(),
    }
}
