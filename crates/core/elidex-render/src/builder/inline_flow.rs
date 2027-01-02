//! The converged inline paint path: consuming a layout-produced [`InlineFlow`].
//!
//! Render no longer re-collects / re-collapses / re-measures the DOM for runs
//! layout already laid out — it walks the persisted lines + positioned members
//! and paints them at their absolute coordinates (honouring per-line line-breaking,
//! per-line `text-align`, and paint-time bidi reorder). The legacy single-line
//! collection path lives in the sibling [`super::inline`] module; the dispatcher
//! [`super::inline::emit_inline_runs`] routes between the two on `InlineFlow` presence.

use elidex_ecs::containing_box::perspective_for_child;
use elidex_ecs::{Entity, InlineFlow, InlineFlowLine, InlineFlowRun, InlineFragment};
use elidex_layout_block::positioned::ColumnPart;
use elidex_plugin::transform_math::Perspective;
use elidex_plugin::{
    ComputedStyle, Direction, TextOrientation, TextTransform, Visibility, WritingMode,
};
use elidex_text::FontDatabase;

use crate::display_list::{DisplayItem, DisplayList};

use super::inline::{
    emit_text_segment, emit_vertical_text_segment, vertical_text_orientation, InlineGroups,
    StyledTextSegment,
};
use super::text::shape_segment;
use super::{bidi_visual_order, walk, PaintContext};

/// Whether a persisted [`InlineFragment`] belongs to the page currently being
/// walked: every fragment off the paged path (`expected == None` — a
/// non-fragmented flow has exactly one), else only the one stamped with this
/// page's generation. The consume gate and the `emit_inline_flow` paint loop
/// share this predicate so they never disagree on which fragments paint (D4).
pub(super) fn fragment_matches_page(frag: &InlineFragment, expected: Option<u32>) -> bool {
    expected.is_none_or(|g| frag.generation == g)
}

/// Consume a layout-produced [`InlineFlow`]: paint each line's members at their
/// absolute, already-projected coordinates. This is the converged path — render no
/// longer re-collects / re-collapses / re-measures the DOM, and (unlike the legacy
/// single-line `emit_styled_segments`) honours layout's per-line line-breaking and
/// per-line `text-align`. Two member kinds:
/// - [`InlineFlowRun::Text`]: shaped + emitted at `inline_start` with the run
///   entity's `ComputedStyle`.
/// - [`InlineFlowRun::AtomicBox`]: an atomic inline-level box, painted by
///   `walk()`-ing the entity (chrome + descendants + its own inner IFC) at the
///   `LayoutBox` layout repositioned to the member's line position. Atomic members
///   are collected during the borrow-scoped text loop and walked **after** the
///   `InlineFlow` borrow drops — `walk()` needs `&mut ctx`, which conflicts with the
///   read borrow; render is read-only on the DOM, so this avoids cloning the flow.
///
/// Layout applied the writing-mode projection at persist, so each scalar holds the
/// absolute physical coordinate for its axis; render reads them without a transform
/// and only branches the per-run glyph emit on `writing_mode` — the IFC parent's,
/// i.e. the writing mode layout used when projecting these coordinates (the caller
/// reads it from the parent, not per member):
/// - **horizontal**: `inline_start` = physical x, `block_start` = physical line top.
/// - **vertical**: `block_start` + `baseline` = the glyph-column center x;
///   `inline_start` = physical y (pen top). `text_orientation` selects the shaping.
///
/// **Bidi (UAX #9 L2)**: layout persists each line's `Text` runs in **logical**
/// order; render owns the paint-time visual reorder (master §4.2 — bidi is a
/// paint-time transform of already-collapsed, already-positioned logical runs; it
/// does not change layout advance). Per line: build the `(text, idx)` adapter from
/// the line's `Text` runs only and ask `bidi_visual_order` for the visual order
/// under the IFC parent's `direction`. The common LTR case is an identity
/// permutation → paint each run at its baked logical `inline_start` (no change). A
/// non-identity line is painted in visual order from the line's visual inline-start
/// (`min(inline_start)` = leftmost baked logical position = the span's left edge,
/// since text-align/justify offset is already baked into every run), the shared
/// cursor advancing by each run's shaped width (a hidden run still advances the
/// cursor — its reserved width is preserved — but paints nothing; see
/// `emit_flow_text_run`). Atomics are NOT in the adapter (Option (c)): they stay
/// collected + `walk()`-painted at their layout-baked `LayoutBox`, so an atomic+bidi
/// line is a net fix over legacy (which flattened atomics to text). LIMITATION: an
/// atomic *between* reordered text runs is not treated as a UAX #9 object-replacement
/// (U+FFFC) member — the text cursor does not reserve its width, so reordered text can
/// paint across the atomic's baked box, and the atomic is not visually repositioned.
/// This is one facet of the deferred **full-UBA bidi-fidelity** program, slot
/// `#11-bidi-full-uba-fidelity` (with paragraph-level cross-line level resolution and
/// cross-sub-flow reorder; larger scope = elidex-bidi object modelling +
/// box-reposition-at-paint). The current path runs the per-segment `analyze_bidi_simple`
/// per persisted line — the same approximation level as the legacy path (master §4.2).
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_inline_flow(
    ctx: &mut PaintContext,
    parent: Entity,
    run: &[Entity],
    writing_mode: WritingMode,
    text_orientation: TextOrientation,
    direction: Direction,
    depth: usize,
    child_perspective: &Perspective,
    in_transform: bool,
) {
    let first = run[0];
    let style = FlowStyle {
        parent,
        writing_mode,
        orient: vertical_text_orientation(writing_mode, text_orientation),
        direction,
    };
    // On the paged path, paint only the fragment(s) belonging to this page
    // (`expected_generation`); off it (`None`), paint every fragment — a
    // non-fragmented flow has exactly one (generation 0). The matching
    // gate mirrors the consume check in `emit_persisted_run`.
    let expected = ctx.expected_generation;
    let dom = ctx.dom;
    let mut groups = InlineGroups::default();
    let mut backgrounds = super::paint::InlineBackgrounds::default();
    let in_columns = !ctx.columns.effects.is_empty();
    let mut atomics = Vec::new();
    let paint_atomic = |ctx: &mut PaintContext, atomic| {
        let perspective = perspective_for_child(ctx.dom, parent, atomic, *child_perspective);
        ctx.paint_child(atomic, &perspective, |ctx, perspective, columns| {
            walk(ctx, atomic, depth + 1, perspective, in_transform, columns);
        });
    };
    let mut index = 0;
    loop {
        let Ok(flow) = dom.world().get::<&InlineFlow>(first) else {
            return;
        };
        let Some(fragment) = flow.fragments.get(index) else {
            break;
        };
        index += 1;
        if !fragment_matches_page(fragment, expected) || fragment.lines.is_empty() {
            continue;
        }
        if in_columns
            && ctx
                .open_effects(ColumnPart::Line(first, fragment.column))
                .is_none()
        {
            continue;
        }
        let mut tree = FragmentPaint::for_fragment(ctx, parent, run, fragment, &mut groups);
        let start = atomics.len();
        style.emit_lines(
            ctx,
            fragment,
            tree.as_mut(),
            &mut groups,
            &mut backgrounds,
            &mut atomics,
        );
        let last = index == flow.fragments.len();
        drop(flow);
        groups.close(|item| ctx.opacity_boundary(item));
        if let Some(mut tree) = tree {
            tree.add_atomics(ctx, parent, &mut groups, atomics.drain(start..));
            tree.paint(ctx, parent, &paint_atomic);
        }
        if last {
            break;
        }
    }
    // Preserve the deferred order for boxes without a translucent inline ancestor.
    for atomic in atomics {
        paint_atomic(ctx, atomic);
    }
}

struct FlowStyle {
    parent: Entity,
    writing_mode: WritingMode,
    orient: TextOrientation,
    direction: Direction,
}

impl FlowStyle {
    fn emit_lines(
        &self,
        ctx: &mut PaintContext,
        fragment: &InlineFragment,
        mut tree: Option<&mut FragmentPaint>,
        groups: &mut InlineGroups,
        backgrounds: &mut super::paint::InlineBackgrounds,
        atomics: &mut Vec<Entity>,
    ) {
        let Self {
            parent,
            writing_mode,
            orient,
            direction,
        } = *self;
        let vertical = !writing_mode.is_horizontal();
        let dom = ctx.dom;
        let canvas_source = ctx.canvas_source;
        backgrounds.begin_fragment();
        for line in &fragment.lines {
            let fonts = ctx.output.font_db;
            let mut cached_style = None;
            visit_line(line, direction, atomics, |entity, item| {
                // The box start and its first text run usually share a style.
                if !matches!(&cached_style, Some((owner,_)) if *owner == entity) {
                    let Ok(style) = dom.world().get::<&ComputedStyle>(entity) else {
                        return;
                    };
                    cached_style = Some((entity, style));
                }
                let Some((_, style)) = &cached_style else {
                    return;
                };
                if matches!(item, LineItem::Background(_)) {
                    if canvas_source == Some(entity)
                        || !super::paint::InlineBackgrounds::eligible(style)
                        || !super::paint::InlineBackgrounds::in_run(dom, parent, entity)
                    {
                        return;
                    }
                    if style.background_color.a == 0 && style.background_lists.is_none() {
                        let _ = backgrounds.layers(entity, &mut ctx.output);
                        return;
                    }
                }
                groups.path_to(dom, parent, Some(entity));
                let buffered = if let Some(tree) = tree.as_deref_mut() {
                    Some(tree.text(parent, &groups.path))
                } else {
                    groups.switch(|item| ctx.opacity_boundary(item));
                    None
                };
                let dl = buffered.unwrap_or(&mut *ctx.dl);
                let (text, cursor, baseline) = match item {
                    LineItem::Text(text, cursor, baseline) => (text, cursor, baseline),
                    LineItem::Background(piece) => {
                        backgrounds.paint(
                            dom,
                            entity,
                            piece,
                            style,
                            writing_mode,
                            fragment,
                            &mut ctx.output,
                            dl,
                        );
                        return;
                    }
                };
                emit_flow_text_run(
                    style,
                    entity,
                    text,
                    cursor,
                    vertical,
                    orient,
                    line.block_start + baseline,
                    line.justify_word_spacing,
                    fonts,
                    dl,
                );
            });
        }
    }
}

enum LineItem<'a> {
    Background(usize),
    Text(&'a str, &'a mut f32, f32),
}

/// Visit backgrounds and text in paint order. Atomic boxes are collected for
/// traversal once the borrow of the stored flow has ended.
fn visit_line(
    line: &InlineFlowLine,
    direction: Direction,
    atomics: &mut Vec<Entity>,
    mut emit: impl FnMut(Entity, LineItem<'_>),
) {
    let text_runs = split_runs(&line.runs, atomics);
    let order = visual_order(&text_runs, direction);
    if let Some(order) = order {
        // The line needs reorder: paint runs in visual order from the line's
        // visual inline-start, the shared cursor advancing by each run's shaped
        // width (exactly the legacy `emit_styled_segments` loop, now per line).
        //
        // justify + bidi LIMITATION: this branch re-derives positions from a
        // fresh visual-order cursor (it must — the runs paint in visual, not
        // logical, order), so it discards layout's baked between-run `cum` and
        // re-accrues the justify expansion at *visually*-adjacent boundaries via
        // `justify_word_spacing`. For a single-direction line (pure RTL) that
        // matches (visual order = reversed logical, same word pairs), but for a
        // MIXED-direction justified line the expanded gaps can land between
        // different word pairs than layout measured. Full justify-through-bidi
        // fidelity (carry the per-run cumulative offsets through the reorder) is
        // part of the deferred UBA program, slot `#11-bidi-full-uba-fidelity`.
        let line_start = text_runs
            .iter()
            .map(|&(_, _, inline_start, _)| inline_start)
            .fold(f32::INFINITY, f32::min);
        let mut cursor = line_start;
        for &vi in &order {
            let (entity, text, _, baseline) = text_runs[vi];
            emit(entity, LineItem::Text(text, &mut cursor, baseline));
        }
    } else {
        // Logical order (LTR fast path, single RTL run, or empty line): paint
        // each run at its baked logical `inline_start` — unchanged behavior, no
        // LTR regression. The cursor is reset per run (positions are absolute).
        let mut starts = line.boxes.iter().filter(|b| !b.geometry_only).peekable();
        for (index, member) in line.runs.iter().enumerate() {
            while let Some(start) = starts.next_if(|start| start.before_run == index) {
                emit(start.element, LineItem::Background(start.fragment));
            }
            if let InlineFlowRun::Text {
                entity,
                text,
                inline_start,
                baseline,
            } = member
            {
                let mut cursor = *inline_start;
                emit(*entity, LineItem::Text(text, &mut cursor, *baseline));
            }
        }
        for start in starts {
            emit(start.element, LineItem::Background(start.fragment));
        }
    }
}

fn split_runs<'a>(
    runs: &'a [InlineFlowRun],
    atomics: &mut Vec<Entity>,
) -> Vec<(Entity, &'a str, f32, f32)> {
    // Split the line's runs: `Text` runs (bidi-reordered for paint) vs atomics
    // (collected here, `walk()`-ed after the flow borrow drops — Option (c):
    // atomics are NOT in the reorder adapter, they paint at their baked box).
    let mut text_runs = Vec::new();
    for run in runs {
        match run {
            InlineFlowRun::Text {
                entity,
                text,
                inline_start,
                baseline,
            } => text_runs.push((*entity, text.as_str(), *inline_start, *baseline)),
            InlineFlowRun::AtomicBox { entity, .. } => atomics.push(*entity),
        }
    }
    text_runs
}

// CSS Color 4 §3.3, CSS Break 3 §5.5. Each inline ancestor has one
// slot at its first contribution in this fragment. Text positions are
// already final (including bidi, justification and vertical projection).
#[derive(Default)]
struct FragmentPaint(std::collections::HashMap<Entity, Vec<Piece>>);

enum Piece {
    Text(DisplayList),
    Atomic(Entity),
    Group(Entity, f32),
    End,
}

impl FragmentPaint {
    fn for_fragment(
        ctx: &mut PaintContext,
        parent: Entity,
        run: &[Entity],
        fragment: &InlineFragment,
        groups: &mut InlineGroups,
    ) -> Option<Self> {
        let dom = ctx.dom;
        fragment
            .lines
            .iter()
            .flat_map(|line| &line.runs)
            .any(|member| {
                let InlineFlowRun::AtomicBox { entity, .. } = member else {
                    return false;
                };
                // Top-level run members have no intervening box (only
                // display:contents is flattened). Bound the membership
                // scan to keep the cost per atomic box constant.
                if run.len() <= 8 && run.contains(entity) {
                    return false;
                }
                let owner = dom.parent_of_reached_child(*entity);
                !groups.path_to(dom, parent, owner).path.is_empty()
            })
            .then(Self::default)
    }

    fn children(&mut self, mut parent: Entity, path: &[(Entity, f32)]) -> &mut Vec<Piece> {
        for &(entity, alpha) in path.iter().rev() {
            if !self.0.contains_key(&entity) {
                self.0
                    .entry(parent)
                    .or_default()
                    .push(Piece::Group(entity, alpha));
            }
            parent = entity;
        }
        self.0.entry(parent).or_default()
    }

    fn text(&mut self, parent: Entity, path: &[(Entity, f32)]) -> &mut DisplayList {
        let children = self.children(parent, path);
        if !matches!(children.last(), Some(Piece::Text(_))) {
            children.push(Piece::Text(DisplayList::default()));
        }
        let Some(Piece::Text(dl)) = children.last_mut() else {
            unreachable!()
        };
        dl
    }

    fn add_atomics(
        &mut self,
        ctx: &mut PaintContext,
        parent: Entity,
        groups: &mut InlineGroups,
        atomics: impl Iterator<Item = Entity>,
    ) {
        for atomic in atomics {
            let owner = ctx.dom.parent_of_reached_child(atomic);
            groups.path_to(ctx.dom, parent, owner);
            self.children(parent, &groups.path)
                .push(Piece::Atomic(atomic));
        }
    }

    fn paint(
        mut self,
        ctx: &mut PaintContext,
        parent: Entity,
        atomic: &impl Fn(&mut PaintContext, Entity),
    ) {
        // Use an explicit stack even for deeply nested spans. The column
        // effects stay open around the whole fragment, including atomics.
        let mut pending = self.0.remove(&parent).unwrap_or_default();
        pending.reverse();
        while let Some(piece) = pending.pop() {
            match piece {
                Piece::Text(mut list) => ctx.dl.0.append(&mut list.0),
                Piece::Atomic(entity) => atomic(ctx, entity),
                Piece::Group(entity, alpha) => {
                    ctx.opacity_boundary(DisplayItem::PushOpacity { alpha });
                    pending.push(Piece::End);
                    if let Some(children) = self.0.remove(&entity) {
                        pending.extend(children.into_iter().rev());
                    }
                }
                Piece::End => ctx.opacity_boundary(DisplayItem::PopOpacity),
            }
        }
    }
}

// UAX #9 L2 visual reorder (logical → visual) of this line's `Text` runs,
// under the IFC parent's paragraph direction. Fast path: under an **LTR**
// base, a line with NO strong-RTL character never reorders (every run
// resolves to the even base level 0), so skip the adapter allocation + bidi
// analysis and paint logical — the overwhelmingly common case, zero
// overhead. The fast path is gated on `direction == Ltr` because under an
// **RTL** base even neutral-only runs (punctuation/spaces) inherit the odd
// paragraph level and can be reordered by L2, which `text_has_rtl` (strong
// R/AL/AN only) would miss — so an RTL container always runs bidi. Otherwise
// build the `(text, idx)` adapter the legacy path also feeds
// `bidi_visual_order` — from `Text` runs ONLY (atomics excluded → no
// cross-type index confusion) — and reorder unless the result is still
// identity (e.g. a single run, or no actual L2 swap).
fn visual_order(
    text_runs: &[(Entity, &str, f32, f32)],
    direction: Direction,
) -> Option<Vec<usize>> {
    let needs_bidi = direction == Direction::Rtl
        || text_runs
            .iter()
            .any(|&(_, text, ..)| elidex_text::text_has_rtl(text));
    needs_bidi
        .then(|| {
            let adapter: Vec<(String, usize)> = text_runs
                .iter()
                .enumerate()
                .map(|(i, (_, text, ..))| ((*text).to_string(), i))
                .collect();
            bidi_visual_order(&adapter, direction)
        })
        .filter(|order| order.iter().enumerate().any(|(i, &vi)| i != vi))
}

/// Paint one `InlineFlow` `Text` run at `cursor` (the inline-axis pen), advancing it
/// by the run's shaped width. Shared by the converged `emit_inline_flow` identity
/// (per-run baked `inline_start`) and reorder (shared accumulating cursor) branches.
/// `baseline` is on the block axis, from layout: horizontal → y of the alphabetic
/// baseline; vertical → glyph-column center x. The run's `text-transform` was applied by
/// layout before measuring, so the persisted `text` is final — paint it verbatim
/// (force the segment transform to `None` so the shared emit path does not
/// re-transform; CSS Text 3 §2.1, render = paint-only).
#[allow(clippy::too_many_arguments)]
fn emit_flow_text_run(
    style: &ComputedStyle,
    entity: Entity,
    text: &str,
    cursor: &mut f32,
    vertical: bool,
    orient: TextOrientation,
    baseline: f32,
    justify_word_spacing: f32,
    font_db: &FontDatabase,
    dl: &mut DisplayList,
) {
    // visibility: hidden text reserves its advance but is not painted — pass
    // `visible` to the emit so the shared reorder cursor still moves past a hidden
    // run (CSS 2.1 §11.2; the bidi-reorder branch shares one accumulating cursor).
    let visible = style.visibility == Visibility::Visible;
    // Style-only segment: the collapsed text comes from the flow member (`text`),
    // so the segment's own text field is unused.
    let mut seg = StyledTextSegment::from_style(entity, String::new(), style);
    seg.text_transform = TextTransform::None;
    if vertical {
        // Vertical text is start-aligned (no inter-word justification on the block
        // axis, CSS Text 3 §6.4) — layout always persists `justify_word_spacing = 0`
        // for vertical, so there is no value to thread into the vertical emit.
        emit_vertical_text_segment(text, &seg, orient, baseline, cursor, visible, font_db, dl);
    } else {
        // `text-align: justify` extra advance (CSS Text 3 §6.4), applied by
        // `place_glyphs` at each within-run word-separator cluster. In the identity
        // branch the between-run expansion is already baked into the run's
        // `inline_start` (layout); in the bidi-reorder branch the shared cursor
        // re-accumulates it (the cursor advances by the justify-expanded run width) —
        // either way this one per-line value is all render needs.
        let axis = elidex_text::ShapeAxis::Horizontal;
        if let Some(shaped) = shape_segment(text, &seg, font_db, axis, justify_word_spacing) {
            emit_text_segment(&shaped, &seg, cursor, baseline, visible, font_db, dl);
        }
    }
}
