//! Inline run collection and emission.

use elidex_ecs::{EcsDom, Entity, InlineFlow, PseudoElementMarker, TextContent};
use elidex_layout_block::positioned::ColumnPart;
use elidex_plugin::transform_math::Perspective;
use elidex_plugin::{
    ComputedStyle, CssColor, Direction, Display, FontStyle as PluginFontStyle, LayoutBox,
    TextAlign, TextDecorationLine, TextDecorationStyle, TextOrientation, TextTransform, Visibility,
    WritingMode,
};
use elidex_text::FontDatabase;

use crate::display_list::{DisplayItem, DisplayList};

use super::inline_flow::{emit_inline_flow, fragment_matches_page};
use super::text::shape_segment;
use super::{
    bidi_visual_order, collapse_segments, compute_text_align_offset, find_nearest_layout_box,
    place_glyphs_vertical, PaintContext, DECORATION_THICKNESS_DIVISOR,
    LINE_THROUGH_POSITION_FACTOR, OVERLINE_POSITION_FACTOR, UNDERLINE_POSITION_FACTOR,
};
use elidex_text::ShapeAxis;

/// A segment of text with its own style properties.
///
/// `font_family` is an owned `Vec<String>` rather than a reference because
/// segments outlive the `ComputedStyle` borrows they are created from
/// (collected into a `Vec` and consumed after the DOM walk). Switching to
/// `&[String]` would require a lifetime parameter that propagates through
/// `collapse_segments`, `bidi_visual_order`, and the display-list builder,
/// so the allocation is accepted here.
pub(crate) struct StyledTextSegment {
    pub(crate) owner: Option<Entity>,
    pub(crate) text: String,
    pub(crate) color: CssColor,
    pub(crate) font_family: Vec<String>,
    pub(crate) font_size: f32,
    pub(crate) font_weight: u16,
    pub(crate) font_style: PluginFontStyle,
    pub(crate) text_transform: TextTransform,
    pub(crate) text_decoration_line: TextDecorationLine,
    pub(crate) text_decoration_style: TextDecorationStyle,
    pub(crate) text_decoration_color: Option<CssColor>,
    pub(crate) letter_spacing: f32,
    pub(crate) word_spacing: f32,
}

impl StyledTextSegment {
    /// Create a segment from text content and a computed style.
    pub(super) fn from_style(owner: Entity, text: String, style: &ComputedStyle) -> Self {
        Self {
            owner: Some(owner),
            text,
            color: style.color,
            font_family: style.font_family.clone(),
            font_size: style.font_size,
            font_weight: style.font_weight,
            font_style: style.font_style,
            text_transform: style.text_transform,
            text_decoration_line: style.text_decoration_line,
            text_decoration_style: style.text_decoration_style,
            text_decoration_color: style.text_decoration_color,
            letter_spacing: style.letter_spacing.unwrap_or(0.0),
            word_spacing: style.word_spacing.unwrap_or(0.0),
        }
    }
}

/// Grouped parameters for [`emit_styled_segments`], reducing argument count.
pub(crate) struct InlineRunContext<'a> {
    dom: &'a EcsDom,
    parent: Entity,
    pub(crate) segments: &'a [StyledTextSegment],
    pub(crate) collapsed: &'a [(String, usize)],
    pub(crate) lb: &'a LayoutBox,
    pub(crate) parent_style: &'a ComputedStyle,
}

/// Maximum recursion depth for inline text collection.
const MAX_INLINE_DEPTH: u32 = 100;

/// Collect styled text segments from an inline run and render them.
///
/// An inline run is a sequence of non-block children (text nodes and
/// inline elements). Each text segment preserves its element's style
/// (color, font, etc.), allowing `<span style="color:red">` to render
/// in the correct color.
pub(crate) fn emit_inline_run(
    ctx: &mut PaintContext,
    parent: Entity,
    run: &[Entity],
    depth: usize,
    child_perspective: &Perspective,
    in_transform: bool,
) {
    if emit_persisted_run(ctx, parent, run, depth, child_perspective, in_transform) {
        return;
    }
    emit_legacy_run(ctx, parent, run);
}

/// Anonymous items only have a persisted representation. Other inline
/// contexts can also reconstruct the run when layout did not store one.
pub(super) fn emit_persisted_run(
    ctx: &mut PaintContext,
    parent: Entity,
    run: &[Entity],
    depth: usize,
    child_perspective: &Perspective,
    in_transform: bool,
) -> bool {
    // Converged path: if layout persisted an `InlineFlow` on this run's start
    // entity (`run[0]`, the same key both passes derive), consume its collapsed +
    // positioned members instead of re-collecting/re-collapsing/re-measuring the
    // DOM. The generation check reads each fragment's OWN `generation`; off the
    // paged path (`expected_generation == None`) it is a no-op and presence alone
    // gates, because layout explicitly clears the flow when a run becomes
    // non-persistable. On the paged path we consume iff SOME fragment matches this
    // page (`emit_inline_flow` then paints only the matching fragment(s)). Read the
    // gate as a bool so the `InlineFlow` borrow drops before `emit_inline_flow`
    // takes `&mut ctx` (it re-gets the flow internally).
    if let Some(&first) = run.first() {
        let expected = ctx.expected_generation;
        let consume = ctx.dom.world().get::<&InlineFlow>(first).is_ok_and(|flow| {
            flow.fragments
                .iter()
                .any(|frag| fragment_matches_page(frag, expected))
        });
        if consume {
            // The horizontal/vertical dispatch needs only the parent's `writing_mode`
            // + `text_orientation` + `direction` (Copy enums) — read those WITHOUT
            // cloning the parent `ComputedStyle`. Render must interpret the persisted
            // coordinates with the SAME writing mode layout used to project them — i.e.
            // the IFC parent's — so the dispatch reads the parent's, not each member's.
            // `direction` is the same situation: bidi visual reorder (UAX #9 L2) uses the
            // IFC parent's paragraph embedding level, not the run-start child's (a
            // `dir`-override first child would give the wrong base level). A styleless
            // parent → horizontal / LTR default, mirroring layout's `get_style`
            // `unwrap_or_default` tolerance (it persisted under the same default), so the
            // flow still paints.
            let (writing_mode, text_orientation, direction) =
                ctx.dom.world().get::<&ComputedStyle>(parent).map_or(
                    (
                        WritingMode::HorizontalTb,
                        TextOrientation::Mixed,
                        Direction::Ltr,
                    ),
                    |s| (s.writing_mode, s.text_orientation, s.direction),
                );
            emit_inline_flow(
                ctx,
                parent,
                run,
                writing_mode,
                text_orientation,
                direction,
                depth,
                child_perspective,
                in_transform,
            );
            return true;
        }
    }

    false
}

fn emit_legacy_run(ctx: &mut PaintContext, parent: Entity, run: &[Entity]) {
    #[cfg(test)]
    LEGACY_CALLS.set(LEGACY_CALLS.get() + 1);
    // Legacy path: needs the full parent style for collect/collapse/measure.
    let parent_style = match ctx.dom.world().get::<&ComputedStyle>(parent) {
        Ok(s) => s.clone(),
        Err(_) => return,
    };
    let Some(lb) = find_nearest_layout_box(ctx.dom, parent) else {
        return;
    };

    let mut content = LegacyContent::default();
    collect_styled_inline_text(ctx.dom, parent, run, &parent_style, 0, true, &mut content);
    let segments = content.segments;
    let collapsed = collapse_segments(&segments, parent_style.white_space);
    if collapsed.is_empty() && content.boxes.is_empty() {
        return;
    }

    if !ctx.columns.effects.is_empty() {
        // This text is painted at the box it is in, so it goes with that box.
        let part = match run.first() {
            Some(&first) if !ctx.columns.effects.in_open_box() => ColumnPart::Line(first, None),
            _ => ColumnPart::Node(parent),
        };
        if ctx.open_effects(part).is_none() {
            return;
        }
    }

    let run_ctx = InlineRunContext {
        dom: ctx.dom,
        parent,
        segments: &segments,
        collapsed: &collapsed,
        lb: &lb,
        parent_style: &parent_style,
    };
    let mut boxes = LegacyBoxes {
        pending: content.boxes.into_iter().peekable(),
        backgrounds: super::paint::InlineBackgrounds::default(),
    };
    emit_styled_segments(&run_ctx, ctx, &mut boxes);
}

#[derive(Default)]
struct LegacyContent {
    segments: Vec<StyledTextSegment>,
    boxes: Vec<(usize, Entity)>,
}

struct LegacyBoxes {
    pending: std::iter::Peekable<std::vec::IntoIter<(usize, Entity)>>,
    backgrounds: super::paint::InlineBackgrounds,
}

impl LegacyBoxes {
    fn through(
        &mut self,
        index: usize,
        run: &InlineRunContext<'_>,
        ctx: &mut PaintContext,
        groups: &mut InlineGroups,
    ) {
        while let Some((_, element)) = self.pending.next_if(|(at, _)| *at <= index) {
            if ctx.canvas_source == Some(element) {
                continue;
            }
            let Some(boxes) = run.dom.inline_border_boxes(element) else {
                continue;
            };
            if ctx
                .expected_generation
                .is_some_and(|g| g != boxes.layout_generation)
            {
                continue;
            }
            groups
                .path_to(run.dom, run.parent, Some(element))
                .switch(|item| ctx.opacity_boundary(item));
            let Ok(style) = run.dom.world().get::<&ComputedStyle>(element) else {
                continue;
            };
            for line in 0..boxes.lines().len() {
                self.backgrounds.paint(
                    run.dom,
                    element,
                    line,
                    &style,
                    run.parent_style.writing_mode,
                    ctx.expected_generation,
                    &mut ctx.output,
                    ctx.dl,
                );
            }
        }
    }
}

/// Recursively collect styled text segments from inline entities.
///
/// Text nodes produce segments inheriting their closest element ancestor's style.
/// Inline elements (with `ComputedStyle` but no `LayoutBox`) use their own style
/// for their children's text. `display: none` elements are skipped.
fn collect_styled_inline_text(
    dom: &EcsDom,
    owner: Entity,
    entities: &[Entity],
    parent_style: &ComputedStyle,
    depth: u32,
    layers_reach: bool,
    content: &mut LegacyContent,
) {
    if depth >= MAX_INLINE_DEPTH {
        return;
    }

    for &entity in entities {
        if let Ok(style) = dom.world().get::<&ComputedStyle>(entity) {
            // A static inline stacking context is composited as part of the run.
            // Its descendants have no separate layer walk, so keep their text here.
            if style.display == Display::None
                || (layers_reach && style.position != elidex_plugin::Position::Static)
            {
                continue;
            }
            // visibility: hidden — skip text but recurse children
            // (children can override visibility).
            let visible = style.visibility == Visibility::Visible;

            if super::paint::InlineBackgrounds::eligible(&style) {
                content.boxes.push((content.segments.len(), entity));
            }
            // Pseudo-element: emit its resolved generated text with its own style
            // (skip child recursion). `content` — including counter() / counters()
            // — has already been resolved into the pseudo's `TextContent` by the
            // pre-layout generated-content pass (the single resolver), so render
            // just reads it.
            if dom.world().get::<&PseudoElementMarker>(entity).is_ok() {
                if visible {
                    if let Ok(tc) = dom.world().get::<&TextContent>(entity) {
                        if !tc.0.is_empty() {
                            content.segments.push(StyledTextSegment::from_style(
                                entity,
                                tc.0.to_scalar().into_owned(),
                                &style,
                            ));
                        }
                    }
                }
                continue;
            }
            // Inline element: use this element's style for its children.
            let children = elidex_layout_block::helpers::box_children(dom, entity);
            let descend = layers_reach
                && elidex_layout_block::paint_order::layers_descend_through(dom, entity, &style);
            collect_styled_inline_text(dom, entity, &children, &style, depth + 1, descend, content);
            continue;
        }

        if let Ok(tc) = dom.world().get::<&TextContent>(entity) {
            if !tc.0.is_empty() {
                elidex_layout_block::inline::with_text_style(
                    dom,
                    entity,
                    owner,
                    parent_style,
                    |source, style| {
                        if style.visibility == Visibility::Visible {
                            content.segments.push(StyledTextSegment::from_style(
                                source,
                                tc.0.to_scalar().into_owned(),
                                style,
                            ));
                        }
                    },
                );
            }
        }
    }
}

/// Emit styled text segments as display items.
///
/// Each segment is independently shaped and rendered. For horizontal writing
/// modes, segments are placed left-to-right; for vertical modes, top-to-bottom.
/// Text-align is applied to the total run width (horizontal) or height (vertical).
// Vertical path already extracted; horizontal path is a single linear pass.
fn emit_styled_segments(
    ctx: &InlineRunContext<'_>,
    paint: &mut PaintContext,
    boxes: &mut LegacyBoxes,
) {
    let font_db = paint.output.font_db;
    let InlineRunContext {
        dom,
        parent,
        segments,
        collapsed,
        lb,
        parent_style,
    } = *ctx;

    let is_vertical = !parent_style.writing_mode.is_horizontal();

    if is_vertical {
        emit_styled_segments_vertical(ctx, paint, boxes);
        return;
    }

    let align_result = compute_text_align_offset(
        parent_style.text_align,
        parent_style.direction,
        lb.content.size.width,
        collapsed,
        segments,
        font_db,
    );

    // Reorder segments for visual display (bidi algorithm).
    let visual_order = bidi_visual_order(collapsed, parent_style.direction);

    // Emit display items (single shaping pass per segment).
    let mut cursor_x = lb.content.origin.x + align_result.offset;

    let mut groups = InlineGroups::default();
    let logical = visual_order.iter().copied().eq(0..collapsed.len());
    for &vi in &visual_order {
        let Some((ref text, idx)) = collapsed.get(vi) else {
            continue;
        };
        let Some(seg) = segments.get(*idx) else {
            continue;
        };
        if logical {
            boxes.through(*idx, ctx, paint, &mut groups);
        }
        groups
            .path_to(dom, parent, seg.owner)
            .switch(|item| paint.opacity_boundary(item));
        // The whole horizontal run shares one line at the parent content-box top
        // (this legacy path does not line-break — see `emit_inline_flow` for the
        // converged, per-line-positioned path).
        emit_text_segment(
            text,
            seg,
            &mut cursor_x,
            lb.content.origin.y,
            align_result.justify_extra_word_spacing,
            // Legacy `collect_styled_inline_text` already drops hidden text, so every
            // collected segment is visible.
            true,
            font_db,
            paint.dl,
        );
    }
    if logical {
        boxes.through(usize::MAX, ctx, paint, &mut groups);
    }
    groups.close(|item| paint.opacity_boundary(item));
}

/// Shape one collapsed text segment and emit its glyphs + text-decoration at the
/// current inline cursor, on the line whose top edge is `line_top_y`.
///
/// Shared by the legacy single-line `emit_styled_segments` and the converged
/// `emit_inline_flow` (per-line positioned). The baseline is `line_top_y + ascent`
/// (CSS 2 §10.8.1 leading is not yet modelled — preserved from the legacy path).
/// `cursor_x` is advanced past the segment so the caller can place the next one;
/// the converged path sets it explicitly per run instead.
///
/// `visible` gates *painting* only — a `visibility: hidden` run still shapes and
/// **advances `cursor_x`** (CSS 2.1 §11.2: a hidden box still affects layout /
/// reserves space) but emits no glyphs or decorations. This matters on the
/// converged bidi-reorder path, where runs share one accumulating cursor: a hidden
/// run between visible ones must reserve its width so the next run is not painted
/// over it. The legacy path filters hidden text upstream and always passes `true`.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_text_segment(
    text: &str,
    seg: &StyledTextSegment,
    cursor_x: &mut f32,
    line_top_y: f32,
    justify_extra_word_spacing: f32,
    visible: bool,
    font_db: &FontDatabase,
    dl: &mut DisplayList,
) {
    let Some(shaped) = shape_segment(
        text,
        seg,
        font_db,
        ShapeAxis::Horizontal,
        justify_extra_word_spacing,
    ) else {
        return;
    };
    let text_color = seg.color;
    let ascent = shaped.metrics.ascent;
    let descent = shaped.metrics.descent;
    let baseline_y = line_top_y + ascent;

    let seg_start_x = *cursor_x;
    *cursor_x += shaped.total_advance;
    if !visible {
        return;
    }
    let seg_width = shaped.total_advance;
    super::glyph::emit_horizontal(
        &shaped,
        elidex_plugin::Point::new(seg_start_x, baseline_y),
        seg.font_size,
        text_color,
        font_db,
        dl,
    );

    // Text decoration.
    let decoration_thickness = (seg.font_size / DECORATION_THICKNESS_DIVISOR).max(1.0);
    let decoration_color = seg.text_decoration_color.unwrap_or(seg.color);
    if seg.text_decoration_line.underline {
        let y = baseline_y - descent * UNDERLINE_POSITION_FACTOR;
        emit_decoration_line(
            dl,
            seg_start_x,
            y,
            seg_width,
            decoration_thickness,
            decoration_color,
            seg.text_decoration_style,
        );
    }
    if seg.text_decoration_line.overline {
        let y = baseline_y - ascent * OVERLINE_POSITION_FACTOR;
        emit_decoration_line(
            dl,
            seg_start_x,
            y,
            seg_width,
            decoration_thickness,
            decoration_color,
            seg.text_decoration_style,
        );
    }
    if seg.text_decoration_line.line_through {
        let y = baseline_y - ascent * LINE_THROUGH_POSITION_FACTOR;
        emit_decoration_line(
            dl,
            seg_start_x,
            y,
            seg_width,
            decoration_thickness,
            decoration_color,
            seg.text_decoration_style,
        );
    }
}

/// Emit styled text segments vertically (top-to-bottom).
///
/// Vertical writing mode: glyphs advance downward, each segment is shaped
/// with `shape_text_vertical` and placed using `y_advance`.
/// `BiDi` visual reordering is applied, and text-align offsets the cursor along
/// the block axis (vertical).
fn emit_styled_segments_vertical(
    ctx: &InlineRunContext<'_>,
    paint: &mut PaintContext,
    boxes: &mut LegacyBoxes,
) {
    let font_db = paint.output.font_db;
    let InlineRunContext {
        dom,
        parent,
        segments,
        collapsed,
        lb,
        parent_style,
    } = *ctx;

    let text_orientation =
        vertical_text_orientation(parent_style.writing_mode, parent_style.text_orientation);
    // A2: Compute vertical text-align offset (container height vs total advance).
    let align_offset = compute_vertical_text_align_offset(
        parent_style.text_align,
        parent_style.direction,
        lb.content.size.height,
        text_orientation,
        collapsed,
        segments,
        font_db,
    );

    // A1: Apply BiDi visual reordering (same as horizontal path).
    // Note: BiDi reorder on vertical text reorders top-to-bottom runs.
    // CSS Writing Modes Level 4 §3.1 (Introduction to Vertical Writing) says
    // text in vertical modes reads top-to-bottom (inline direction = TTB);
    // current behaviour is correct for LTR vertical text.
    let visual_order = bidi_visual_order(collapsed, parent_style.direction);

    // Vertical: cursor_y advances downward, center_x is the column center.
    let center_x = lb.content.center().x;
    let mut cursor_y = lb.content.origin.y + align_offset;

    let mut groups = InlineGroups::default();
    let logical = visual_order.iter().copied().eq(0..collapsed.len());
    for &vi in &visual_order {
        let Some((ref text, idx)) = collapsed.get(vi) else {
            continue;
        };
        let Some(seg) = segments.get(*idx) else {
            continue;
        };
        if logical {
            boxes.through(*idx, ctx, paint, &mut groups);
        }
        groups
            .path_to(dom, parent, seg.owner)
            .switch(|item| paint.opacity_boundary(item));
        emit_vertical_text_segment(
            text,
            seg,
            text_orientation,
            center_x,
            &mut cursor_y,
            // Legacy collection already drops hidden text — every segment is visible.
            true,
            font_db,
            paint.dl,
        );
    }
    if logical {
        boxes.through(usize::MAX, ctx, paint, &mut groups);
    }
    groups.close(|item| paint.opacity_boundary(item));
}

/// CSS Writing Modes Level 4 §5.1: `sideways-rl`/`sideways-lr` force all glyphs
/// sideways; otherwise the `text-orientation` property (mixed/upright/sideways)
/// selects the shaping strategy. Shared by the legacy single-column path and the
/// converged `emit_inline_flow` vertical branch.
pub(super) fn vertical_text_orientation(
    writing_mode: WritingMode,
    text_orientation: TextOrientation,
) -> TextOrientation {
    if matches!(
        writing_mode,
        WritingMode::SidewaysRl | WritingMode::SidewaysLr
    ) {
        TextOrientation::Sideways
    } else {
        text_orientation
    }
}

/// Shape and emit one collapsed text segment vertically (downward), advancing
/// `cursor_y` past it. Shared by the legacy single-column
/// `emit_styled_segments_vertical` and the converged per-line vertical branch of
/// [`emit_inline_flow`] (mirrors the horizontal [`emit_text_segment`]).
/// `center_x` is the glyph-column center; `text_orientation` selects the shaping
/// strategy (CSS Writing Modes Level 4 §5.1).
///
/// `visible` gates painting only — a hidden run still advances `cursor_y` (CSS 2.1
/// §11.2 reserved space) but emits no glyphs/decorations; see [`emit_text_segment`].
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_vertical_text_segment(
    text: &str,
    seg: &StyledTextSegment,
    text_orientation: TextOrientation,
    center_x: f32,
    cursor_y: &mut f32,
    visible: bool,
    font_db: &FontDatabase,
    dl: &mut DisplayList,
) {
    let Some(shaped) = shape_segment(
        text,
        seg,
        font_db,
        ShapeAxis::vertical(text_orientation),
        0.0,
    ) else {
        return;
    };
    let text_color = seg.color;
    let seg_start_y = *cursor_y;
    *cursor_y += shaped.total_advance;
    if !visible {
        return;
    }
    let mut pen = 0.0;
    for run in shaped.runs {
        let mut glyphs = place_glyphs_vertical(&run.glyphs, center_x, &mut pen);
        for glyph in &mut glyphs {
            glyph.position.y += seg_start_y;
        }
        if let Some(font) = font_db.font_data(run.font_id) {
            dl.push(DisplayItem::Text {
                glyphs,
                font,
                font_size: seg.font_size,
                color: text_color,
            });
        }
    }

    // CSS Writing Modes Level 4 §7.1: vertical text-decoration runs vertically
    // alongside the glyph column. Placement here is writing-mode-agnostic —
    // underline on the +x side of the column center, overline on the −x side,
    // line-through through the center — NOT yet the spec's vertical-rl/lr-dependent
    // under/over sides (deferred with the other vertical-rl physical-correctness
    // work; same family as the InlineFlow no-block-reversal limitation).
    let seg_height = *cursor_y - seg_start_y;
    if seg_height > 0.0 {
        let ascent = seg.font_size;
        let decoration_thickness = ascent / DECORATION_THICKNESS_DIVISOR;
        let decoration_color = seg.text_decoration_color.unwrap_or(seg.color);
        // Underline: +x side of the column center (writing-mode-agnostic, see above).
        if seg.text_decoration_line.underline {
            let x = center_x + ascent * UNDERLINE_POSITION_FACTOR;
            emit_vertical_decoration_line(
                dl,
                x,
                seg_start_y,
                seg_height,
                decoration_thickness,
                decoration_color,
                seg.text_decoration_style,
            );
        }
        if seg.text_decoration_line.overline {
            let x = center_x - ascent * OVERLINE_POSITION_FACTOR;
            emit_vertical_decoration_line(
                dl,
                x,
                seg_start_y,
                seg_height,
                decoration_thickness,
                decoration_color,
                seg.text_decoration_style,
            );
        }
        if seg.text_decoration_line.line_through {
            let x = center_x;
            emit_vertical_decoration_line(
                dl,
                x,
                seg_start_y,
                seg_height,
                decoration_thickness,
                decoration_color,
                seg.text_decoration_style,
            );
        }
    }
}

/// Compute the vertical text-align offset within a content box.
///
/// Analogous to [`compute_text_align_offset`] but for vertical writing modes:
/// measures total vertical advance of all segments and offsets within
/// `container_height`. `start`/`end` are resolved via `direction`.
fn compute_vertical_text_align_offset(
    align: TextAlign,
    direction: Direction,
    container_height: f32,
    orientation: TextOrientation,
    collapsed: &[(String, usize)],
    segments: &[StyledTextSegment],
    font_db: &FontDatabase,
) -> f32 {
    // Resolve start/end using the same direction logic as horizontal.
    // In vertical modes, Left maps to top-aligned, Right to bottom-aligned.
    let resolved = align.resolve_direction(direction);
    match resolved {
        TextAlign::Left | TextAlign::Start => 0.0,
        _ => {
            let total_height: f32 = collapsed
                .iter()
                .filter_map(|(text, idx)| {
                    segments.get(*idx).map(|seg| {
                        shape_segment(text, seg, font_db, ShapeAxis::vertical(orientation), 0.0)
                            .map_or(0.0, |s| s.total_advance)
                    })
                })
                .sum();
            if !total_height.is_finite() {
                return 0.0;
            }
            let free = (container_height - total_height).max(0.0);
            match resolved {
                TextAlign::Center => free / 2.0,
                _ => free,
            }
        }
    }
}

/// Emit a text decoration line using the given style.
///
/// - `Solid`: single `SolidRect`
/// - `Double`: two thin `SolidRect`s separated by `thickness`
/// - `Dotted`: repeating square dots
/// - `Dashed`: repeating dashes (3:1 ratio)
/// - `Wavy`: falls back to solid (Vello path drawing needed for true wave)
fn emit_decoration_line(
    dl: &mut DisplayList,
    x: f32,
    y: f32,
    width: f32,
    thickness: f32,
    color: CssColor,
    style: TextDecorationStyle,
) {
    // Guard: skip entirely if any coordinate is non-finite or size is non-positive.
    if !x.is_finite()
        || !y.is_finite()
        || !width.is_finite()
        || !thickness.is_finite()
        || width <= 0.0
        || thickness <= 0.0
    {
        return;
    }
    match style {
        TextDecorationStyle::Solid | TextDecorationStyle::Wavy => {
            dl.push(DisplayItem::SolidRect {
                rect: elidex_plugin::Rect::new(x, y, width, thickness),
                color,
            });
        }
        TextDecorationStyle::Double => {
            let thin = (thickness * 0.5).max(1.0);
            dl.push(DisplayItem::SolidRect {
                rect: elidex_plugin::Rect::new(x, y, width, thin),
                color,
            });
            dl.push(DisplayItem::SolidRect {
                rect: elidex_plugin::Rect::new(x, y + thickness, width, thin),
                color,
            });
        }
        TextDecorationStyle::Dotted => {
            emit_repeating_decoration(dl, x, y, width, thickness, thickness, color);
        }
        TextDecorationStyle::Dashed => {
            emit_repeating_decoration(dl, x, y, width, thickness * 3.0, thickness, color);
        }
    }
}

/// Emit a vertical text-decoration line (CSS Writing Modes Level 4 §7.1).
///
/// Like [`emit_decoration_line`] but oriented vertically: the line runs along
/// the y-axis with `height` extent and `thickness` in the x-axis.
fn emit_vertical_decoration_line(
    dl: &mut DisplayList,
    x: f32,
    y: f32,
    height: f32,
    thickness: f32,
    color: CssColor,
    style: TextDecorationStyle,
) {
    if !x.is_finite()
        || !y.is_finite()
        || !height.is_finite()
        || !thickness.is_finite()
        || height <= 0.0
        || thickness <= 0.0
    {
        return;
    }
    match style {
        TextDecorationStyle::Solid | TextDecorationStyle::Wavy => {
            dl.push(DisplayItem::SolidRect {
                rect: elidex_plugin::Rect::new(x, y, thickness, height),
                color,
            });
        }
        TextDecorationStyle::Double => {
            let thin = (thickness * 0.5).max(1.0);
            dl.push(DisplayItem::SolidRect {
                rect: elidex_plugin::Rect::new(x, y, thin, height),
                color,
            });
            dl.push(DisplayItem::SolidRect {
                rect: elidex_plugin::Rect::new(x + thickness, y, thin, height),
                color,
            });
        }
        TextDecorationStyle::Dotted => {
            emit_vertical_repeating_decoration(dl, x, y, height, thickness, thickness, color);
        }
        TextDecorationStyle::Dashed => {
            emit_vertical_repeating_decoration(dl, x, y, height, thickness * 3.0, thickness, color);
        }
    }
}

/// Emit a vertical repeating decoration pattern (dots or dashes).
fn emit_vertical_repeating_decoration(
    dl: &mut DisplayList,
    x: f32,
    y: f32,
    height: f32,
    mark_height: f32,
    thickness: f32,
    color: CssColor,
) {
    let step = mark_height + thickness;
    if step <= 0.0 || !step.is_finite() || !x.is_finite() || !y.is_finite() {
        return;
    }
    let mut cy = y;
    let end = y + height;
    let mut count = 0usize;
    while cy < end && count < MAX_DECORATION_MARKS {
        let h = mark_height.min(end - cy);
        dl.push(DisplayItem::SolidRect {
            rect: elidex_plugin::Rect::new(x, cy, thickness, h),
            color,
        });
        cy += step;
        count += 1;
    }
}

/// Emit a repeating decoration pattern (dots or dashes).
///
/// Each mark has `mark_width` inline extent and `thickness` block extent,
/// separated by gaps equal to `thickness`.
/// Maximum number of marks in a repeating decoration (dotted/dashed) to prevent
/// memory exhaustion on extreme inputs.
const MAX_DECORATION_MARKS: usize = 10_000;

fn emit_repeating_decoration(
    dl: &mut DisplayList,
    x: f32,
    y: f32,
    width: f32,
    mark_width: f32,
    thickness: f32,
    color: CssColor,
) {
    // Note: -0.0 inputs are safe here — `step <= 0.0` catches -0.0 + -0.0,
    // and the MAX_DECORATION_MARKS cap prevents runaway loops in all cases.
    let step = mark_width + thickness;
    if step <= 0.0 || !step.is_finite() || !x.is_finite() || !y.is_finite() {
        return;
    }
    let mut cx = x;
    let end = x + width;
    let mut count = 0usize;
    while cx < end && count < MAX_DECORATION_MARKS {
        let w = mark_width.min(end - cx);
        dl.push(DisplayItem::SolidRect {
            rect: elidex_plugin::Rect::new(cx, y, w, thickness),
            color,
        });
        cx += step;
        count += 1;
    }
}

/// The IFC box is already grouped by walk. Runs below it can share an
/// inline ancestor even after visual reordering (CSS Color 4 §3.3).
#[derive(Default)]
pub(super) struct InlineGroups {
    open: Vec<Entity>,
    pub(super) path: Vec<(Entity, f32)>,
}

impl InlineGroups {
    pub(super) fn path_to(
        &mut self,
        dom: &EcsDom,
        parent: Entity,
        mut owner: Option<Entity>,
    ) -> &mut Self {
        self.path.clear();
        for _ in 0..elidex_ecs::MAX_ANCESTOR_DEPTH {
            let Some(entity) = owner else { break };
            if entity == parent {
                break;
            }
            if let Ok(style) = dom.world().get::<&ComputedStyle>(entity) {
                if let Some(alpha) = super::group_alpha(&style) {
                    self.path.push((entity, alpha));
                }
            }
            owner = dom.parent_of_reached_child(entity);
        }
        self
    }

    pub(super) fn switch(&mut self, mut emit: impl FnMut(DisplayItem)) {
        if self.path.is_empty() && self.open.is_empty() {
            return;
        }
        let common = self
            .open
            .iter()
            .zip(self.path.iter().rev())
            .take_while(|(a, (b, _))| **a == *b)
            .count();
        for _ in self.open.drain(common..) {
            emit(DisplayItem::PopOpacity);
        }
        for &(entity, alpha) in self.path.iter().rev().skip(common) {
            emit(DisplayItem::PushOpacity { alpha });
            self.open.push(entity);
        }
    }

    pub(super) fn close(&mut self, mut emit: impl FnMut(DisplayItem)) {
        for _ in self.open.drain(..) {
            emit(DisplayItem::PopOpacity);
        }
    }
}

#[cfg(test)]
thread_local! {
    pub(super) static LEGACY_CALLS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
}
