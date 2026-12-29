//! Display list builder: converts a laid-out DOM into paint commands.
//!
//! Walks the DOM tree in pre-order (painter's order) and emits
//! [`DisplayItem`]s for background rectangles and text content.
//!
//! Text processing follows CSS `white-space: normal` rules: newlines
//! and tabs are replaced with spaces, and runs of spaces are collapsed
//! to a single space. Whitespace-only text is discarded.

mod backgrounds;
use backgrounds::Output;
mod bidi;
mod canvas;
mod clips;
mod columns;
mod form;
mod glyph;
mod inline;
mod inline_flow;
mod paged;
mod paint;
mod text;
pub(crate) mod transform;
mod walk;
mod whitespace;

#[cfg(test)]
mod tests;

use elidex_ecs::EcsDom;
use elidex_plugin::{ComputedStyle, Display, Vector};
use elidex_style::counter::CounterState;
use elidex_text::FontDatabase;

use crate::display_list::DisplayList;

/// CSS Display 3 §2.5 and CSS Color 4 §3.3: only a generated box
/// can composite its contents as an opacity group.
fn group_alpha(style: &ComputedStyle) -> Option<f32> {
    (style.opacity < 1.0 && !matches!(style.display, Display::None | Display::Contents))
        .then_some(style.opacity)
}

// Re-export sub-module items used across sibling modules.
use crate::display_list::DisplayItem;
pub use backgrounds::{BackgroundSite, BackgroundUse, BackgroundUses};
pub(super) use bidi::bidi_visual_order;
pub use form::{text_field_caret, text_field_position_at, FieldCaret};
pub(super) use glyph::{families_as_refs, place_glyphs_vertical};
pub(super) use inline::{emit_inline_run, StyledTextSegment};
pub use paged::{build_paged_display_lists, build_paged_display_lists_interleaved};
pub(super) use paint::{
    emit_background, emit_borders, emit_list_marker_with_counter, find_nearest_layout_box,
};
pub(super) use text::{compute_text_align_offset, resolve_text_align};
pub(super) use walk::{walk, PaintContext};
pub(super) use whitespace::collapse_segments;

// ---------------------------------------------------------------------------
// Named constants for list marker layout (R4)
// ---------------------------------------------------------------------------

/// List marker size as a fraction of `font_size`.
pub(super) const MARKER_SIZE_FACTOR: f32 = 0.35;

/// Horizontal offset of the list marker from the content box left edge,
/// as a fraction of `font_size`.
pub(super) const MARKER_X_OFFSET_FACTOR: f32 = 0.75;

/// Vertical center of the marker relative to the font ascent.
pub(super) const MARKER_Y_CENTER_FACTOR: f32 = 0.5;

/// Gap between a decimal marker's trailing edge and the content box,
/// as a fraction of `font_size`.
pub(super) const DECIMAL_MARKER_GAP_FACTOR: f32 = 0.3;

// ---------------------------------------------------------------------------
// Named constants for text metrics (R5)
// ---------------------------------------------------------------------------

/// Underline position as a fraction of the descent below the baseline.
///
/// CSS Text Decoration Level 3 section 2.2 leaves the exact position UA-defined when
/// font metrics are unavailable. We place the underline at 50% of the descent.
pub(super) const UNDERLINE_POSITION_FACTOR: f32 = 0.5;

/// Line-through position as a fraction of the ascent above the baseline.
///
/// CSS Text Decoration Level 3 section 2.2 leaves the exact position UA-defined.
/// We place the line-through at 40% of the ascent (roughly the vertical center of
/// lowercase glyphs).
pub(super) const LINE_THROUGH_POSITION_FACTOR: f32 = 0.4;

/// Minimum text decoration thickness divisor: `font_size / DECORATION_THICKNESS_DIVISOR`.
pub(super) const DECORATION_THICKNESS_DIVISOR: f32 = 16.0;

/// Overline position as a fraction of the ascent above the baseline.
///
/// CSS Text Decoration Level 3 section 2.2 leaves the exact position UA-defined.
/// We place the overline at 100% of the ascent (top of the em square).
pub(super) const OVERLINE_POSITION_FACTOR: f32 = 1.0;

/// Build a display list from a laid-out DOM tree.
///
/// Each element with a [`LayoutBox`](elidex_plugin::LayoutBox) component is visited in pre-order.
/// Background colors produce [`SolidRect`](crate::DisplayItem::SolidRect) entries; text
/// nodes produce [`Text`](crate::DisplayItem::Text) entries via re-shaping.
///
/// Children of each element are processed in "inline runs": consecutive
/// non-block children (text nodes and inline elements) have their text
/// collected, whitespace-collapsed, and rendered as a single text item.
/// This avoids position overlap when multiple text nodes share the same
/// block ancestor.
///
/// # Prerequisites
///
/// `elidex_layout::layout_tree()` must have been called first so that
/// every visible element has a [`LayoutBox`](elidex_plugin::LayoutBox) component.
#[must_use]
pub fn build_display_list(dom: &EcsDom, font_db: &FontDatabase) -> DisplayList {
    build_display_list_with_caret(dom, font_db, true)
}

/// Build a display list with explicit caret visibility control.
///
/// Like [`build_display_list`], but allows the caller to control whether
/// the text input caret is rendered. Used by the content thread to
/// implement caret blink (toggling visibility every 500ms).
#[must_use]
pub fn build_display_list_with_caret(
    dom: &EcsDom,
    font_db: &FontDatabase,
    caret_visible: bool,
) -> DisplayList {
    build_display_list_with_scroll(dom, font_db, caret_visible, Vector::<f32>::ZERO)
}

/// Build a display list with viewport scroll offset.
///
/// Wraps the content in `PushScrollOffset`/`PopScrollOffset` when the scroll
/// offset is non-zero. `position: fixed` elements are excluded from the scroll
/// translation (they remain viewport-attached).
#[must_use]
pub fn build_display_list_with_scroll(
    dom: &EcsDom,
    font_db: &FontDatabase,
    caret_visible: bool,
    scroll_offset: Vector,
) -> DisplayList {
    walk_output(
        dom,
        Output {
            sites: None,
            font_db,
            caret_visible,
        },
        scroll_offset,
    )
}

/// Build the screen list and select its background URLs in the same walk.
/// Both outputs describe the same layout publication and scroll position.
#[must_use]
pub fn build_screen_list(
    dom: &EcsDom,
    font_db: &FontDatabase,
    caret_visible: bool,
    scroll_offset: Vector,
) -> (DisplayList, BackgroundUses) {
    let stops = elidex_layout_block::limit::Stops::now();
    let mut uses = BackgroundUses::default();
    let generation = dom.published_screen_generation();
    let list = walk_output(
        dom,
        Output {
            font_db,
            caret_visible,
            sites: generation.map(|_| &mut uses),
        },
        scroll_offset,
    );
    // Missing sites cannot be interpreted as removed backgrounds.
    uses.generation = generation;
    uses.incomplete = stops.interrupted();
    uses.short_of_space = stops.short_of_space();
    if !uses.incomplete {
        uses.checked = Vec::new();
    }
    (list, uses)
}

fn walk_output(dom: &EcsDom, mut output: Output, scroll_offset: Vector) -> DisplayList {
    let mut dl = DisplayList::default();
    let has_scroll = scroll_offset.x.abs() > f32::EPSILON || scroll_offset.y.abs() > f32::EPSILON;

    // Compositing 1 §8.3: the propagated canvas background and the
    // document are one group, even if the body supplied the background.
    let screen_root = dom
        .document_root()
        .and_then(|doc| dom.first_element_child(doc));
    let root_alpha = screen_root
        .and_then(|root| dom.world().get::<&elidex_plugin::ComputedStyle>(root).ok())
        .and_then(|style| group_alpha(&style));
    if let Some(alpha) = root_alpha {
        dl.push(DisplayItem::PushOpacity { alpha });
    }
    let canvas_source = canvas::paint(
        dom,
        has_scroll.then_some(scroll_offset),
        &mut dl,
        &mut output,
    );
    if has_scroll {
        dl.push(DisplayItem::PushScrollOffset { scroll_offset });
    }

    let mut ctx = PaintContext {
        dom,
        output,
        dl: &mut dl,
        scroll_offset,
        counter_state: CounterState::new(),
        paged: false,
        canvas_source,
        screen_root,
        expected_generation: None,
        continuation_entities: None,
        columns: columns::PaintColumns::default(),
        open: Vec::new(),
        clipped_groups: Vec::new(),
    };
    if let Some(document) = dom.document_root() {
        walk(
            &mut ctx,
            document,
            0,
            &elidex_plugin::transform_math::Perspective::default(),
            false,
            None,
        );
    }

    if has_scroll {
        dl.push(DisplayItem::PopScrollOffset);
    }

    if root_alpha.is_some() {
        dl.push(DisplayItem::PopOpacity);
    }
    dl
}
