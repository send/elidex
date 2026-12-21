//! Pre-order tree walk for display list building.

use std::sync::Arc;

use elidex_ecs::{
    BackgroundImages, BoxFragment, EcsDom, Entity, FragmentContent, ImageData, ListItemMarker,
    MAX_ANCESTOR_DEPTH,
};
use elidex_form::FormControlState;
use elidex_layout_block::paint_order::{collect_sc_participants, is_float_entity, is_positioned};
use elidex_plugin::background::{BgRepeat, BgRepeatAxis};
use elidex_plugin::transform_math::{resolve_child_perspective, Perspective};
use elidex_plugin::{
    BorderCollapse, BoxDecorationBreak, BoxModel, ComputedStyle, Display, EmptyCells, LayoutBox,
    ListStyleType, MulticolInfo, Rect, Size, Visibility, WritingMode,
};
use elidex_plugin::{Point, Vector};
use elidex_style::counter::{apply_implicit_list_counters_from_dom, CounterState};
use elidex_text::FontDatabase;

use crate::display_list::{DisplayItem, DisplayList};
use crate::font_cache::FontCache;

use super::form::emit_form_control;
use super::paint::emit_track_background;
use super::slice::{
    block_axis_extent, break_edges, slice_bg_offset, sliced_box, square_broken_corners,
};
use super::transform::{element_transform, TransformResult};
use super::{emit_background, emit_borders, emit_inline_run, emit_list_marker_with_counter};

/// Shared mutable state threaded through the display list walk.
///
/// Groups the invariant references and mutable buffers that every
/// recursive `walk` call needs, reducing per-call argument counts.
pub(crate) struct PaintContext<'a> {
    pub(crate) dom: &'a EcsDom,
    pub(crate) font_db: &'a FontDatabase,
    pub(crate) font_cache: &'a mut FontCache,
    pub(crate) dl: &'a mut DisplayList,
    pub(crate) caret_visible: bool,
    /// Viewport scroll offset.
    ///
    /// This is the same value used for the root-level `PushScrollOffset`
    /// in `build_display_list_with_scroll()`. Fixed elements re-push this
    /// value after their `PopScrollOffset`/walk/`PushScrollOffset` sequence.
    pub(crate) scroll_offset: Vector,
    /// CSS counter state machine (CSS Lists Level 3 §4 Automatic Numbering).
    ///
    /// Retained ONLY to populate document counters for paged-media margin boxes
    /// (`emit_margin_boxes`): per-page running-header counter values depend on
    /// post-pagination page assignment, so they cannot be precomputed pre-layout.
    /// Document generated content (pseudo `content`, list-item markers) is resolved
    /// once before layout by `elidex-style` and read from components — render no
    /// longer derives it here. Mutated only when `paged` (see [`Self::paged`]).
    pub(crate) counter_state: CounterState,
    /// Whether this walk feeds a paged-media display list.
    ///
    /// Gates the `counter_state` mutation: only the paged builders populate
    /// document counters for margin boxes. Off the paged path the counter machine
    /// would do unused work (markers/pseudo read pre-layout components), so its
    /// reset/increment processing is skipped (scope push/pop stay for balance).
    pub(crate) paged: bool,
    /// The element that already contributed its background color to the screen canvas.
    pub(crate) canvas_source: Option<Entity>,
    /// Expected layout generation for per-fragment paged media rendering.
    ///
    /// When `Some(gen)`, the walk skips entities whose `LayoutBox.layout_generation`
    /// doesn't match. When `None` (non-paged path), all entities are visited.
    pub(crate) expected_generation: Option<u32>,
    /// Entities that are continuations from a previous page fragment.
    ///
    /// For these entities, `counter-increment` is suppressed per CSS
    /// Fragmentation Level 3 §4.
    pub(crate) continuation_entities: Option<std::collections::HashSet<elidex_ecs::Entity>>,
}

impl PaintContext<'_> {
    // CSS Backgrounds 3 §2.11.2: the propagated color has its initial used
    // value on the source. Images stay on the box or track until canvas image
    // propagation lands in #11-background-gradient-layer-geometry.
    fn background_color(&self, entity: Entity, style: &ComputedStyle) -> elidex_plugin::CssColor {
        if self.canvas_source == Some(entity) {
            elidex_plugin::CssColor::TRANSPARENT
        } else {
            style.background_color
        }
    }
}

/// Pre-order walk: emit paint commands for this entity, then recurse.
///
/// Children are grouped into "inline runs" (consecutive non-block children)
/// and "block children" (those with a `LayoutBox`). Inline runs have their
/// text collected and rendered as a single item; block children are
/// recursed into normally.
///
/// For stacking contexts, children are painted in CSS 2.1 Appendix E order:
/// Layer 2 (negative z) → Layer 3 (blocks) → Layer 4 (floats) →
/// Layer 5 (inline) → Layer 6 (positioned auto + z:0) → Layer 7 (positive z).
///
/// Recursion is capped at `MAX_ANCESTOR_DEPTH` to prevent stack overflow.
#[allow(clippy::too_many_lines)]
pub(crate) fn walk(
    ctx: &mut PaintContext,
    entity: Entity,
    depth: usize,
    parent_perspective: &Perspective,
    in_transform: bool,
) {
    if depth > MAX_ANCESTOR_DEPTH {
        return;
    }
    // `<template>` content is inert by construction: it lives in a *detached*
    // `TemplateContents` fragment (HTML §4.12.3), so no light-tree walk reaches
    // it. The `<template>` element itself stays in the tree but has no light
    // children to render.

    // Per-fragment paged media: skip entities not belonging to this page.
    // Only check entities that HAVE a LayoutBox — text nodes and other
    // non-layout entities don't have one and should be visited normally
    // (their visibility is determined by their parent's generation).
    if let Some(expected_gen) = ctx.expected_generation {
        if let Ok(lb) = ctx.dom.world().get::<&LayoutBox>(entity) {
            if lb.layout_generation != expected_gen {
                return;
            }
        }
    }

    // CSS counter scope (CSS Lists 3 §4.3 Nested Counters and Scope): push scope
    // on entry / pop on exit unconditionally to keep the scope stack balanced.
    // The counter MUTATION (reset/set/increment) runs only on the paged path —
    // its sole remaining consumer is paged-media margin boxes; document content
    // (pseudo text, list markers) is resolved pre-layout and read from components.
    ctx.counter_state.push_scope();
    if ctx.paged {
        if let Some(mut style) = ctx
            .dom
            .world()
            .get::<&ComputedStyle>(entity)
            .ok()
            .map(|s| (*s).clone())
            // CSS Lists 3 §4.5: an element with `display: none` generates no box and
            // cannot set/reset/increment a counter — skip its counter processing
            // (matching the pre-layout pass, so paged document counters agree).
            .filter(|style| style.display != Display::None)
        {
            // Apply implicit list-item counters for <ol>, <ul>, <li> (CSS Lists 3 §4.6).
            apply_implicit_list_counters_from_dom(ctx.dom, entity, &mut style);
            // CSS Fragmentation L3 §4: suppress counter-increment on continuation
            // entities (those that started on a previous page fragment).
            let is_continuation = ctx
                .continuation_entities
                .as_ref()
                .is_some_and(|set| set.contains(&entity));
            ctx.counter_state.process_element(&style, is_continuation);
        }
    }

    // Fetch ComputedStyle once for display/visibility/painting checks.
    let style_ref = ctx.dom.world().get::<&ComputedStyle>(entity).ok();

    // Check for display: none — skip this subtree entirely.
    if let Some(ref style) = style_ref {
        if style.display == Display::None {
            ctx.counter_state.pop_scope();
            return;
        }
        // CSS 2.1 §11.2: visibility: collapse on table-row, table-column,
        // table-row-group, or table-column-group hides the entire row/column
        // (equivalent to display: none for rendering purposes).
        if style.visibility == Visibility::Collapse && style.display.is_table_internal() {
            ctx.counter_state.pop_scope();
            return;
        }
    }

    // Check visibility — hidden elements skip painting but still occupy space
    // and children can override visibility, so we must recurse.
    // For non-table elements, 'collapse' is treated the same as 'hidden'.
    let is_visible = style_ref
        .as_ref()
        .is_none_or(|s| s.visibility == Visibility::Visible);

    // ── Chrome + overflow clip + content, emitted over a per-entity *fragment
    // source* (terminal-Z C-1, the unified fragment-walk). Per-entity concerns
    // (transform / perspective / replaced content / form) run once; the chrome +
    // clip + content emission loops the source. The source is mechanical: a
    // consumable multicol mid-break entity (direct-child IFC, store-flagged) yields
    // its N per-column `BoxFragment`s — so it paints per-column chrome (css-break-3
    // §5.4 slice), per-column overflow clip (css-multicol-1 §8.1), and per-column
    // clipped content; every other entity yields its one `LayoutBox` (N=1, a
    // 1-iteration loop byte-identical to the pre-C-1 display list). Both geometry
    // carriers implement `BoxModel`, so the loop body is geometry-source-agnostic.
    //
    // The geometry is cloned into owned locals so the source borrows neither `ctx`
    // nor the ECS world across the child-dispatch recursion (which needs `&mut ctx`).
    let lb_owned: Option<LayoutBox> = ctx
        .dom
        .world()
        .get::<&LayoutBox>(entity)
        .ok()
        .map(|l| (*l).clone());
    // Store-consumable source (§2.2), **screen path only** (`!ctx.paged`, §2.8): both
    // paged renderers keep the per-page LayoutBox path until paged×multicol store
    // unification. NOTE the gate is `!ctx.paged`, NOT `expected_generation.is_none()` —
    // the legacy `build_paged_display_lists` renderer sets `paged: true` with
    // `expected_generation: None`, so a generation-based gate would (wrongly) consume
    // the screen store on that paged path (Codex PR#321 R8-F2). The cheap `!is_empty()`
    // arena check skips the per-entity consumable lookup on the common no-multicol page.
    //
    // Mixed-consumability cannot occur (so routing all `fragments_for(entity)` through
    // the per-fragment loop is sound): `is_consumable` is true iff a column drained an
    // IFC line carrier, and the carrier is written only on the IFC `parent_entity` and
    // drained keyed on the spanning direct child — they coincide ONLY when the direct
    // child IS the IFC container (a block establishing an IFC ⇒ all in-flow children
    // inline-level, CSS 2 §9.2.1). Such an entity continues the SAME inline run across
    // every column it spans, so every one of its fragments carries (all nodes
    // consumable) and none is a nested-block fragment. A nested-block / deeper-IFC
    // mid-break writes no carrier on the direct child ⇒ NOT consumable ⇒ the single
    // `LayoutBox` arm. (See `fill.rs` `FragmentSnapshot` for the carrier-drain invariant.)
    let store_frags: Vec<BoxFragment> = if !ctx.paged
        && !ctx.dom.fragment_tree().is_empty()
        && ctx.dom.fragment_tree().is_consumable(entity)
    {
        ctx.dom
            .fragment_tree()
            .fragments_for(entity)
            .map(|n| {
                let FragmentContent::Box(bf) = &n.content;
                bf.clone()
            })
            .collect()
    } else {
        Vec::new()
    };

    // Child dispatch is the "content" emitter for both the box and no-box arms; the
    // children list + stacking-context flag are identical in both (a box arm has
    // `style` in scope, the no-box arm reads it via `style_ref` — same predicate), so
    // compute them once here. Only `child_perspective` differs (a box anchors it to its
    // border box; a box-less element has none), so it stays per-arm.
    let children = ctx.dom.composed_children(entity);
    let children = elidex_layout_block::flatten_contents(ctx.dom, &children);
    let is_sc = style_ref
        .as_ref()
        .is_some_and(|s| s.creates_stacking_context())
        || ctx.dom.get_parent(entity).is_none(); // root is always a SC

    let mut has_transform_push = false;
    // The box paint runs only with BOTH a LayoutBox and a ComputedStyle (a LayoutBox
    // without style emitted no chrome/transform/clip pre-C-1 — preserved).
    if let (Some(lb), Some(style)) = (lb_owned.as_ref(), style_ref.as_deref()) {
        // CSS Transforms: per-entity, once (§2.7), from the entity's single LayoutBox.
        match element_transform(style, lb, parent_perspective) {
            TransformResult::BackfaceHidden => {
                // CSS Transforms L2 §5: back-facing → skip entire subtree.
                ctx.counter_state.pop_scope();
                return;
            }
            TransformResult::Affine(affine) => {
                ctx.dl.push(DisplayItem::PushTransform { affine });
                has_transform_push = true;
            }
            TransformResult::None => {}
        }

        // CSS 2.1 §17.5.1: empty-cells: hide suppresses background/border for empty
        // table cells when border-collapse is separate.
        let skip_cell_paint = is_visible
            && style.display == Display::TableCell
            && style.empty_cells == EmptyCells::Hide
            && style.border_collapse == BorderCollapse::Separate
            && is_cell_empty(ctx.dom, entity);

        // The fragment source (BoxModel items, fragmentainer order). Single-box ⇒
        // N=1 (the entity's LayoutBox); consumable multicol ⇒ N store fragments. The
        // loop indexes the source directly (no per-box `Vec` allocation on the common
        // N=1 path).
        let single_box = store_frags.is_empty();
        let n = if single_box { 1 } else { store_frags.len() };
        // A row or a row group draws nothing itself (CSS Tables 3 §5.3.2), and `overflow`
        // does not apply to it (CSS Overflow 3 §3.1).
        let is_track = elidex_layout_block::table_parts::is_table_row_track(style.display);
        let clips = style.clips_overflow() && !is_track;
        // On the PAGED path (`ctx.paged`, both renderers) the store fragments are not
        // consumed per-fragment (§2.8 — paged×multicol store unification is
        // committed-next), so a consumable clipping mid-break would otherwise clip its
        // converged all-column `InlineFlow` to the single last-column `LayoutBox` and
        // lose the earlier columns (the #316 loss, on the paged path — a regression the
        // global `do_carrier` enablement introduced). Clip instead to the UNION of the
        // entity's per-column padding boxes: overflow is clipped to the element's
        // overall extent (no content loss — every column survives), the least-bad
        // interim. LIMITATION (Codex PR#321 R8-F3, slot `#11-paged-multicol-per-fragment-clip`):
        // the union spans the inter-column gaps, so a descendant overflowing sideways
        // INTO a gap is not clipped — a true per-fragment paged clip needs the paged
        // store (committed-next). Still strictly better than the single-clip loss or the
        // no-clip full bleed. The store is queried directly (gated out of `store_frags`).
        let paged_union_clip: Option<Rect> = if clips
            && ctx.paged
            && !ctx.dom.fragment_tree().is_empty()
            && ctx.dom.fragment_tree().is_consumable(entity)
        {
            ctx.dom
                .fragment_tree()
                .fragments_for(entity)
                .map(|node| {
                    let FragmentContent::Box(bf) = &node.content;
                    bf.padding_box()
                })
                .reduce(|a, b| a.union(&b))
        } else {
            None
        };
        let slice = style.box_decoration_break == BoxDecorationBreak::Slice;
        // The slice break axis is the FRAGMENTATION CONTEXT's block-flow direction =
        // the multicol CONTAINER's writing mode (css-break-3: one block-flow direction
        // from the fragmentation root, even if the fragmented child sets a different
        // writing-mode). Find the container by walking up to the nearest `MulticolInfo`
        // ancestor — NOT `get_parent`, because multicol builds its segments from
        // `composed_children_flat`, which flattens `display: contents` wrappers, so the
        // consumable child's DOM parent may be such a wrapper (Codex PR#321 R9), with a
        // different writing-mode than the real container. Single-box ⇒ no slicing, so the
        // child's own writing mode is harmless there.
        let frag_wm = if single_box {
            style.writing_mode
        } else {
            multicol_container_writing_mode(ctx.dom, entity).unwrap_or(style.writing_mode)
        };

        // Per-iteration "content" inputs (loop-invariant). `child_perspective` is
        // box-anchored, so it is computed here (not hoisted); `children` / `is_sc` were
        // computed once above the box/no-box split.
        let child_perspective = resolve_child_perspective(style, &lb.border_box());
        let child_in_transform = in_transform || has_transform_push;
        let bg_images = ctx.dom.world().get::<&BackgroundImages>(entity).ok();

        // The single chrome + clip + content loop. `cum_block` accumulates the
        // block-axis extent of prior fragments for the slice background-position
        // offset (css-break-3 §5.4.1). On a fragment with `overflow:hidden` the
        // content is re-emitted under each disjoint per-column clip (each line
        // survives in exactly one column); without a clip it is emitted once.
        let mut cum_block = 0.0_f32;
        // `i` indexes the source but also drives `break_edges` / the single-box branch,
        // and the single-box arm has no `store_frags` to iterate — a range loop is the
        // natural form here.
        #[allow(clippy::needless_range_loop)]
        for i in 0..n {
            let frag: &dyn BoxModel = if single_box { lb } else { &store_frags[i] };
            // box-decoration-break: slice (css-break-3 §5.4) — at each column break no
            // border/padding is inserted and border-radius applies to the unbroken
            // whole box. Build this fragment's paint geometry: omit the broken border
            // edges, zero their padding (the sliced clip / bg box), square the broken
            // corners, and offset the bg-position for tiling continuity (§5.4.1).
            // clone / single-box (n == 1) ⇒ no slicing → byte-identical to pre-C-1.
            let omit = if slice && n > 1 {
                break_edges(i, n, frag_wm)
            } else {
                [false; 4]
            };
            let sliced = omit.iter().any(|&o| o).then(|| sliced_box(frag, omit));
            let paint_box: &dyn BoxModel = sliced.as_ref().map_or(frag, |s| s as &dyn BoxModel);
            let radii = if sliced.is_some() {
                square_broken_corners(style.border_radii, omit)
            } else {
                style.border_radii
            };
            let bg_offset = if slice && n > 1 {
                slice_bg_offset(frag_wm, cum_block)
            } else {
                Vector::<f32>::ZERO
            };

            if is_visible && !skip_cell_paint && !is_track {
                if single_box && style.display == Display::TableCell {
                    emit_backgrounds_of_tracks(ctx, entity, lb);
                }
                let color = ctx.background_color(entity, style);
                emit_background(
                    paint_box,
                    color,
                    radii,
                    style.opacity,
                    bg_images.as_deref(),
                    style,
                    bg_offset,
                    ctx.dl,
                );
                emit_borders(paint_box, style, omit, radii, ctx.dl);

                // Per-entity replaced content / form / column rules: single-box only
                // (a consumable multicol IFC mid-break carries none of these
                // components). Kept in the pre-C-1 paint order — background, border,
                // then column-rules / image / iframe / form.
                if single_box {
                    if let Ok(info) = ctx.dom.world().get::<&MulticolInfo>(entity) {
                        super::paint::emit_column_rules(lb, style, &info, ctx.dl);
                    }
                    if let Ok(image_data) = ctx.dom.world().get::<&ImageData>(entity) {
                        if style.opacity > 0.0 && image_data.width > 0 && image_data.height > 0 {
                            ctx.dl.push(DisplayItem::Image {
                                painting_area: lb.content,
                                pixels: Arc::clone(&image_data.pixels),
                                image_width: image_data.width,
                                image_height: image_data.height,
                                position: Point::ZERO,
                                size: lb.content.size,
                                repeat: BgRepeat {
                                    x: BgRepeatAxis::NoRepeat,
                                    y: BgRepeatAxis::NoRepeat,
                                },
                                gap: Size::ZERO,
                                opacity: style.opacity,
                            });
                        }
                    }
                    // Iframe DOM children are fallback content — emit the iframe's own
                    // display list and skip child painting (break the loop; the
                    // after-loop cleanup pops the transform + scope). No clip is pushed
                    // this iteration yet, so nothing is left unbalanced.
                    if let Ok(iframe_dl) = ctx
                        .dom
                        .world()
                        .get::<&crate::display_list::IframeDisplayList>(entity)
                    {
                        ctx.dl.push(DisplayItem::SubDisplayList {
                            offset: lb.content.origin,
                            clip: lb.content,
                            list: Arc::clone(&iframe_dl.0),
                        });
                        break;
                    }
                    // The engine draws a control's content only where layout substitutes
                    // it (`is_replaced`); a `<button>` with children, `<meter>`, `<progress>`
                    // and `<output>` paint their laid-out children instead.
                    if elidex_layout_block::helpers::is_replaced(ctx.dom, entity) {
                        if let Ok(fcs) = ctx.dom.world().get::<&FormControlState>(entity) {
                            emit_form_control(entity, lb, &fcs, style, ctx);
                        }
                    }
                }
            }

            // overflow clipping → clip content to this fragment's (sliced) padding box
            // (CSS Overflow §3 / css-multicol-1 §8.1: per-column clip; at a slice break
            // the padding is removed, so adjacent columns' clips abut at the content
            // edge). On the paged path a consumable entity uses the all-column union
            // clip (R6-F2) — single-box there, so this iteration runs once.
            if clips {
                ctx.dl.push(DisplayItem::PushClip {
                    rect: paged_union_clip.unwrap_or_else(|| paint_box.padding_box()),
                    radii: [0.0; 4],
                });
            }
            // Content: clipping ⇒ once per fragment (under each disjoint column clip);
            // non-clipping ⇒ once (after all chrome — the last/only iteration).
            if clips || i == n - 1 {
                dispatch_children(
                    ctx,
                    entity,
                    &children,
                    depth,
                    &child_perspective,
                    child_in_transform,
                    is_sc,
                );
            }
            if clips {
                ctx.dl.push(DisplayItem::PopClip);
            }

            // Accumulate the (sliced) PADDING-box block extent — the background
            // painting area is the padding box (`emit_background`), and slice inserts
            // no border/padding at a break (§5.4), so consecutive fragments' sliced
            // padding boxes are contiguous in the composite; the bg-position offset is
            // measured in that same box, along the fragmentation block axis.
            cum_block += block_axis_extent(paint_box.padding_box(), frag_wm);
        }

        if has_transform_push {
            ctx.dl.push(DisplayItem::PopTransform);
        }
        ctx.counter_state.pop_scope();
        return;
    }

    // No LayoutBox (or no ComputedStyle): no chrome / transform / clip — recurse
    // children once (the pre-C-1 no-LayoutBox behavior). Perspective defaults with no
    // border box to anchor it; `children` / `is_sc` were computed above the split.
    let child_perspective = Perspective::default();
    dispatch_children(
        ctx,
        entity,
        &children,
        depth,
        &child_perspective,
        in_transform,
        is_sc,
    );

    // CSS counter scope: pop scope on element exit.
    ctx.counter_state.pop_scope();
}

/// Draw the backgrounds of the row group and the row of a cell, below the cell's own.
fn emit_backgrounds_of_tracks(ctx: &mut PaintContext, cell: Entity, cell_box: &LayoutBox) {
    let world = ctx.dom.world();
    for track in elidex_layout_block::table_parts::row_tracks_of_cell(ctx.dom, cell)
        .into_iter()
        .flatten()
    {
        let (Ok(track_box), Ok(style)) = (
            world.get::<&LayoutBox>(track),
            world.get::<&ComputedStyle>(track),
        ) else {
            continue;
        };
        if style.visibility == Visibility::Visible {
            let images = world.get::<&BackgroundImages>(track).ok();
            emit_track_background(
                &*track_box,
                cell_box,
                images.as_deref(),
                &style,
                ctx.background_color(track, &style),
                ctx.dl,
            );
        }
    }
}

/// Writing mode of the nearest ancestor multicol container (the entity with
/// `MulticolInfo`) — the fragmentation context whose block-flow direction drives the
/// slice break axis (css-break-3). Walks the DOM ancestor chain (skipping any
/// `display: contents` wrappers the multicol flattened away in `composed_children_flat`,
/// Codex PR#321 R9). `None` if no multicol ancestor (cannot happen for a consumable
/// entity, which is a multicol's mid-break child by construction).
fn multicol_container_writing_mode(dom: &EcsDom, entity: Entity) -> Option<WritingMode> {
    let mut current = entity;
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let parent = dom.get_parent(current)?;
        // `MulticolInfo` records the container's own writing mode (layout-authoritative).
        if let Ok(info) = dom.world().get::<&MulticolInfo>(parent) {
            return Some(info.writing_mode);
        }
        current = parent;
    }
    None
}

/// Dispatch an entity's children: stacking-context elements use CSS 2.1 Appendix E
/// 7-layer order, others paint in DOM order. The single "content" emitter shared by
/// the N=1 and the per-column multicol arms of the fragment-walk (`walk`).
fn dispatch_children(
    ctx: &mut PaintContext,
    entity: Entity,
    children: &[Entity],
    depth: usize,
    child_perspective: &Perspective,
    in_transform: bool,
    is_sc: bool,
) {
    if is_sc {
        paint_stacking_context_layers(
            ctx,
            entity,
            children,
            depth,
            child_perspective,
            in_transform,
        );
    } else {
        paint_non_sc(
            ctx,
            entity,
            children,
            depth,
            child_perspective,
            in_transform,
        );
    }
}

/// Paint children in CSS 2.1 Appendix E stacking context layer order.
#[allow(clippy::similar_names)] // layer6 vs layers — intentional CSS layer numbering
fn paint_stacking_context_layers(
    ctx: &mut PaintContext,
    entity: Entity,
    children: &[Entity],
    depth: usize,
    child_perspective: &Perspective,
    in_transform: bool,
) {
    let parent_display = elidex_layout_block::try_get_style(ctx.dom, entity).map(|s| s.display);
    let layers = collect_sc_participants(ctx.dom, children, parent_display);

    // Layer 2: negative z stacking contexts (z ascending).
    for &child in &layers.negative_z {
        walk_child_with_fixed_check(ctx, child, depth, child_perspective, in_transform);
    }

    // Layer 3: in-flow non-positioned blocks (DOM order).
    for &child in &layers.in_flow_blocks {
        maybe_emit_list_marker(ctx, child);
        walk_child_with_fixed_check(ctx, child, depth, child_perspective, in_transform);
    }

    // Layer 4: non-positioned floats (DOM order).
    for &child in &layers.floats {
        walk_child_with_fixed_check(ctx, child, depth, child_perspective, in_transform);
    }

    // Layer 5: inline content (DOM order, positioned excluded).
    {
        let mut inline_run = Vec::new();
        for &child in &layers.all_children {
            // Positioned children are painted in Layer 6/7, not here — skip them
            // WITHOUT flushing, so they do not split the inline run. This matches
            // `paint_non_sc` (which `continue`s on positioned) and layout's IFC
            // grouping (`stack_block_children` keeps inline content contiguous
            // across an out-of-flow sibling); a split here would diverge from the
            // run-start key layout persisted `InlineFlow` under and from layout's
            // line geometry (CSS 2 §9.2.1.1 anonymous block boxes).
            if is_positioned(ctx.dom, child) {
                continue;
            }
            if is_block_child(ctx.dom, child) || is_float_entity(ctx.dom, child) {
                if !inline_run.is_empty() {
                    emit_inline_run(
                        ctx,
                        entity,
                        &inline_run,
                        depth,
                        child_perspective,
                        in_transform,
                    );
                    inline_run.clear();
                }
            } else {
                inline_run.push(child);
            }
        }
        if !inline_run.is_empty() {
            emit_inline_run(
                ctx,
                entity,
                &inline_run,
                depth,
                child_perspective,
                in_transform,
            );
        }
    }

    // Layer 6: positioned auto + z:0 SC — DOM-order interleave.
    let mut layer6: Vec<Entity> = layers
        .positioned_auto
        .iter()
        .chain(layers.zero_z.iter())
        .copied()
        .collect();
    layer6.sort_by(|&a, &b| ctx.dom.tree_order_cmp(a, b));
    for &child in &layer6 {
        walk_child_with_fixed_check(ctx, child, depth, child_perspective, in_transform);
    }

    // Layer 7: positive z stacking contexts (z ascending).
    for &child in &layers.positive_z {
        walk_child_with_fixed_check(ctx, child, depth, child_perspective, in_transform);
    }
}

/// Paint children of a non-SC element in DOM order, skipping positioned
/// children (they are painted by the parent stacking context).
///
/// The `in_transform` flag is propagated to all children so that
/// `position: fixed` descendants inside a transform ancestor are
/// correctly treated as absolute (CSS Transforms L1 §2).
fn paint_non_sc(
    ctx: &mut PaintContext,
    entity: Entity,
    children: &[Entity],
    depth: usize,
    child_perspective: &Perspective,
    in_transform: bool,
) {
    let mut inline_run = Vec::new();

    for &child in children {
        // Skip positioned children — they're painted by the parent SC.
        if is_positioned(ctx.dom, child) {
            continue;
        }

        if is_block_child(ctx.dom, child) {
            // Flush any pending inline run before the block child.
            if !inline_run.is_empty() {
                emit_inline_run(
                    ctx,
                    entity,
                    &inline_run,
                    depth,
                    child_perspective,
                    in_transform,
                );
                inline_run.clear();
            }

            maybe_emit_list_marker(ctx, child);

            // Recurse into block child.
            walk(ctx, child, depth + 1, child_perspective, in_transform);
        } else {
            // Text node or inline element — add to current run.
            inline_run.push(child);
        }
    }

    // Flush trailing inline run.
    if !inline_run.is_empty() {
        emit_inline_run(
            ctx,
            entity,
            &inline_run,
            depth,
            child_perspective,
            in_transform,
        );
    }
}

/// Check whether a child entity is a block-level child.
///
/// Block children are recursed into separately; non-block children (text
/// nodes and inline elements) are collected into inline runs.
///
/// An entity is block-level if it has a `LayoutBox` AND a block-level
/// display type. Inline elements may also have a `LayoutBox` (assigned
/// during inline layout for background/border rendering) but should
/// still be treated as part of an inline run.
pub(crate) fn is_block_child(dom: &EcsDom, entity: Entity) -> bool {
    if dom.world().get::<&LayoutBox>(entity).is_err() {
        return false;
    }
    // Check display type — inline elements with LayoutBox are NOT block children.
    dom.world()
        .get::<&ComputedStyle>(entity)
        .is_ok_and(|style| elidex_layout_block::block::is_block_level(style.display))
}

/// Walk a child entity, wrapping `position: fixed` (viewport-attached) elements
/// with `PopScrollOffset`/`PushScrollOffset` so they remain visually unscrolled.
///
/// The `PopScrollOffset`/`PushScrollOffset` pair must always be balanced:
/// both are emitted unconditionally when `is_viewport_fixed` is true,
/// and `walk()` never early-returns after the Pop has been emitted.
fn walk_child_with_fixed_check(
    ctx: &mut PaintContext,
    child: Entity,
    depth: usize,
    child_perspective: &Perspective,
    in_transform: bool,
) {
    let is_fixed_vp = is_viewport_fixed(ctx.dom, child, in_transform);
    if is_fixed_vp {
        ctx.dl.push(DisplayItem::PopScrollOffset);
    }
    walk(ctx, child, depth + 1, child_perspective, in_transform);
    if is_fixed_vp {
        ctx.dl.push(DisplayItem::PushScrollOffset {
            scroll_offset: ctx.scroll_offset,
        });
    }
}

/// `position: fixed` with no transform ancestor → viewport-attached (scroll excluded).
///
/// CSS Transforms L1 §2: a transform ancestor establishes a containing block
/// for fixed descendants, so they scroll with the transform ancestor.
#[must_use]
fn is_viewport_fixed(dom: &EcsDom, entity: Entity, in_transform: bool) -> bool {
    if in_transform {
        return false;
    }
    dom.world()
        .get::<&ComputedStyle>(entity)
        .is_ok_and(|s| s.position == elidex_plugin::Position::Fixed)
}

/// Emit a list marker for a block child if it is a `list-item` with a visible marker.
///
/// The marker text is resolved pre-layout (CSS Lists 3 §4.6 implicit `list-item`
/// counter, §4.7 `counter()` formatting) and stored in the [`ListItemMarker`]
/// component by `elidex-style`'s generated-content pass — the single source of
/// marker text. Render reads it here, owning only the `visibility` paint guard.
fn maybe_emit_list_marker(ctx: &mut PaintContext, child: Entity) {
    if let Ok(child_style) = ctx.dom.world().get::<&ComputedStyle>(child) {
        if child_style.display == Display::ListItem
            && child_style.list_style_type != ListStyleType::None
            && child_style.visibility == Visibility::Visible
        {
            let marker_text = match ctx.dom.world().get::<&ListItemMarker>(child) {
                Ok(m) => m.0.clone(),
                Err(_) => return,
            };
            if let Ok(child_lb) = ctx.dom.world().get::<&LayoutBox>(child) {
                emit_list_marker_with_counter(
                    &child_lb,
                    &child_style,
                    &marker_text,
                    ctx.font_db,
                    ctx.font_cache,
                    ctx.dl,
                );
            }
        }
    }
}

/// Check if a table cell is empty (CSS 2.1 §17.5.1).
///
/// A cell is considered empty if it has no children or all children are
/// whitespace-only text nodes.
fn is_cell_empty(dom: &EcsDom, entity: Entity) -> bool {
    let children: Vec<_> = dom.children_iter(entity).collect();
    if children.is_empty() {
        return true;
    }
    children.iter().all(|&child| {
        dom.world()
            .get::<&elidex_ecs::TextContent>(child)
            .is_ok_and(|text| text.0.to_scalar().trim().is_empty())
    })
}

#[cfg(test)]
mod frag_wm_tests {
    use super::multicol_container_writing_mode;
    use elidex_ecs::{Attributes, EcsDom};
    use elidex_plugin::{MulticolInfo, WritingMode};

    #[test]
    fn frag_wm_skips_display_contents_to_the_multicol_container() {
        // Codex PR#321 R9: the multicol flattens `display: contents` wrappers in
        // `composed_children_flat`, so a consumable child's DOM parent may be such a
        // wrapper. The fragmentation writing mode must come from the nearest
        // `MulticolInfo` ancestor (the real container), NOT the DOM parent.
        let mut dom = EcsDom::new();
        let container = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.world_mut().insert_one(
            container,
            MulticolInfo {
                column_width: 100.0,
                column_gap: 0.0,
                writing_mode: WritingMode::VerticalRl, // the fragmentation context
                segments: vec![],
            },
        );
        // A `display: contents` wrapper with a DIFFERENT writing mode, no MulticolInfo.
        let wrapper = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(container, wrapper);
        // The consumable mid-break child (its DOM parent is the wrapper).
        let child = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(wrapper, child);

        assert_eq!(
            multicol_container_writing_mode(&dom, child),
            Some(WritingMode::VerticalRl),
            "reads the multicol container's writing mode, skipping the display:contents wrapper"
        );
        // No multicol ancestor ⇒ None (the caller falls back to the child's own mode).
        let orphan = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert_eq!(multicol_container_writing_mode(&dom, orphan), None);
    }
}
