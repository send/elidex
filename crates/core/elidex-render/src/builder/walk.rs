//! Pre-order tree walk for display list building.

use elidex_ecs::containing_box::{owns_positioned_descendants, perspective_for_child};
use elidex_ecs::{EcsDom, Entity, FragmentContent, ListItemMarker, MAX_ANCESTOR_DEPTH};
use elidex_form::FormControlState;
use elidex_layout_block::column_effects::{
    fragments_to_paint, overflow_clip, BoxEffects, InColumns,
};
use elidex_layout_block::helpers::transformable_box;
use elidex_layout_block::paint_order::{collect_sc_participants, is_float_entity, is_positioned};
use elidex_layout_block::positioned::fragment_flow;
use elidex_layout_block::slice::{
    block_axis_extent, break_edges, slice_bg_offset, sliced_box, square_broken_corners,
};
use elidex_plugin::transform_math::{resolve_child_perspective, Perspective};
use elidex_plugin::Vector;
use elidex_plugin::{
    BorderCollapse, BoxDecorationBreak, BoxModel, ComputedStyle, Display, EmptyCells, LayoutBox,
    ListStyleType, MulticolInfo, Position, Size, Visibility,
};
use elidex_style::counter::{apply_implicit_list_counters_from_dom, CounterState};

use crate::display_list::{DisplayItem, DisplayList};

use super::backgrounds::{BackgroundSite, Output};
use super::clips::{ClippedGroup, Open};
use super::columns::PaintColumns;
use super::form::emit_form_control;
use super::paint::emit_track_background;
use super::transform::{element_transform, TransformResult};
use super::{emit_background, emit_borders, emit_inline_run, emit_list_marker_with_counter};

/// Shared mutable state threaded through the display list walk.
///
/// Groups the invariant references and mutable buffers that every
/// recursive `walk` call needs, reducing per-call argument counts.
pub(crate) struct PaintContext<'a> {
    pub(crate) dom: &'a EcsDom,
    pub(crate) output: Output<'a>,
    /// Shared effect stack storage. Only paint returns the resulting list.
    pub(crate) dl: &'a mut DisplayList,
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
    /// The element that already contributed its background to the screen canvas.
    pub(crate) canvas_source: Option<Entity>,
    /// Its opacity encloses the screen canvas as well as the box tree.
    pub(crate) screen_root: Option<Entity>,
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
    /// The boxes around the current one that are broken over columns.
    pub(crate) columns: PaintColumns,
    /// The clips and transforms around the current box, outermost first.
    pub(crate) open: Vec<Open>,
    /// Opacity starts under clips and the shallowest depth reached by their children.
    pub(crate) clipped_groups: Vec<ClippedGroup>,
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
/// `in_columns` says how this box is in columns, `None` if in none or whole in one.
///
/// Recursion is capped at `MAX_ANCESTOR_DEPTH` to prevent stack overflow.
#[allow(clippy::too_many_lines)]
pub(crate) fn walk(
    ctx: &mut PaintContext,
    entity: Entity,
    depth: usize,
    parent_perspective: &Perspective,
    in_transform: bool,
    in_columns: Option<InColumns>,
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

    // Background, border and clip are painted for each fragment of a box that is broken over
    // columns, and once from the `LayoutBox` for every other box. The children are visited
    // once in both cases (css-break-3 §5.5: effects are applied per fragment, so a child of a
    // broken box is painted under those of its own column).
    //
    // The geometry is cloned so that nothing borrows the world while the children are visited.
    let lb_owned: Option<LayoutBox> = ctx
        .dom
        .world()
        .get::<&LayoutBox>(entity)
        .ok()
        .map(|l| (*l).clone());
    let (fragments, is_open) = match in_columns {
        None => (Vec::new(), false),
        Some(InColumns::Broken(fragments)) => (fragments, false),
        Some(InColumns::Open) => (Vec::new(), true),
    };

    // Child dispatch is the "content" emitter for both the box and no-box arms; the
    // children list + stacking-context flag are identical in both (a box arm has
    // `style` in scope, the no-box arm reads it via `style_ref` — same predicate), so
    // compute them once here. Only `child_perspective` differs (a box anchors it to its
    // border box; a box-less element has none), so it stays per-arm.
    let is_sc = style_ref
        .as_ref()
        .is_some_and(|s| s.creates_stacking_context())
        || ctx.dom.get_parent(entity).is_none(); // root is always a SC
    let children = if is_sc
        || style_ref
            .as_ref()
            .is_some_and(|s| elidex_layout_block::items::is_item_container(s.display))
    {
        elidex_layout_block::paint_order::paint_children(ctx.dom, entity)
    } else {
        elidex_layout_block::composed_children_flat(ctx.dom, entity)
    };

    let alpha = style_ref
        .as_deref()
        .and_then(super::group_alpha)
        .filter(|_| ctx.screen_root != Some(entity));
    let skip_cell_paint = is_visible
        && style_ref.as_deref().is_some_and(|style| {
            style.display == Display::TableCell
                && hides_empty_cells(style)
                && is_cell_empty(ctx.dom, &children)
        });
    // CSS Tables 3 §5.3.2 and CSS Color 4 §3.3: draw each ancestor layer
    // before the first descendant opacity group, retaining the transforms.
    if fragments.is_empty() && alpha.is_some() {
        if let (Some(lb), Some(style)) = (lb_owned.as_ref(), style_ref.as_deref()) {
            match style.display {
                Display::TableRow => {
                    with_track_transform(ctx, style, lb, parent_perspective, |ctx| {
                        let perspective = resolve_child_perspective(style, &lb.border_box());
                        emit_row_group(ctx, &children, &perspective);
                    });
                }
                Display::TableCell if is_visible && !skip_cell_paint => {
                    with_track_transform(ctx, style, lb, parent_perspective, |ctx| {
                        emit_backgrounds_of_tracks(ctx, entity, lb);
                    });
                }
                _ => {}
            }
        }
    }
    let opacity = ctx.begin_opacity(entity, alpha, &fragments, is_open);
    let mut has_transform_push = false;
    let outside = ctx.open.len();
    // The box paint runs only with BOTH a LayoutBox and a ComputedStyle (a LayoutBox
    // without style emitted no chrome/transform/clip pre-C-1 — preserved).
    if let (Some(lb), Some(style)) = (lb_owned.as_ref(), style_ref.as_deref()) {
        let transformable = transformable_box(ctx.dom, entity, style);
        let border_box = lb.border_box();
        let clip = overflow_clip(style, lb.padding_box());
        let effects = if fragments.is_empty() {
            let own = transformable.then_some((border_box, style));
            is_open.then(|| BoxEffects::open(entity, own, parent_perspective).clipped(clip))
        } else {
            Some(BoxEffects::broken(
                ctx.dom,
                entity,
                style,
                &fragments,
                &ctx.columns.effects,
                parent_perspective,
            ))
        };
        if fragments.is_empty() && transformable {
            match element_transform(style, lb, parent_perspective) {
                TransformResult::BackfaceHidden => {
                    // CSS Transforms L2 §5: back-facing → skip entire subtree.
                    ctx.end_opacity(opacity);
                    ctx.counter_state.pop_scope();
                    return;
                }
                TransformResult::Affine(affine) => {
                    ctx.open_transform(affine);
                    has_transform_push = true;
                }
                TransformResult::None => {}
            }
        }

        let single_box = fragments.is_empty();
        let n = fragments.len().max(1);
        // A row or a row group draws nothing itself (CSS Tables 3 §5.3.2).
        let is_track = elidex_layout_block::table_parts::is_table_row_track(style.display);
        let slice = style.box_decoration_break == BoxDecorationBreak::Slice;
        let frag_wm = fragment_flow(ctx.dom, style, &fragments);

        // Per-iteration "content" inputs (loop-invariant). `child_perspective` is
        // box-anchored, so it is computed here (not hoisted); `children` / `is_sc` were
        // computed once above the box/no-box split.
        let child_perspective = if transformable {
            resolve_child_perspective(style, &border_box)
        } else {
            Perspective::default()
        };
        let child_in_transform = in_transform
            || has_transform_push
            // Also with a matrix that does nothing (CSS Transforms 1 §2).
            || (style.has_transform && owns_positioned_descendants(style))
            || (!single_box && transformable
                && (style.has_transform || effects.as_ref().is_some_and(BoxEffects::transforms)));
        let bg_images = ctx.dom.background_source(entity);

        let mut has_children = true;
        // The block-axis extent of the fragments before this one, for the offset of the
        // background position of `slice` (css-break-3 §5.4.1).
        let mut cum_block = 0.0_f32;
        for i in 0..n {
            let frag: &dyn BoxModel = match fragments.get(i) {
                Some(node) => {
                    let FragmentContent::Box(fragment) = &node.content;
                    fragment
                }
                None => lb,
            };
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

            if alpha.is_some() {
                if let Some(node) = fragments.get(i) {
                    ctx.select_fragment(node.fragmentainer);
                }
            }
            if i == 0 && style.display == Display::ListItem {
                maybe_emit_list_marker(ctx, entity);
            }
            let shown = match (fragments.get(i), &effects) {
                (Some(node), Some(effects)) => {
                    ctx.open_fragment(node.fragmentainer, effects.matrix(i))
                }
                _ => Some(ctx.open.len()),
            };
            if is_visible && !skip_cell_paint && !is_track && shown.is_some() {
                if single_box && style.display == Display::TableCell && alpha.is_none() {
                    emit_backgrounds_of_tracks(ctx, entity, lb);
                }
                if ctx.canvas_source != Some(entity) {
                    emit_background(
                        paint_box,
                        style.background_color,
                        radii,
                        Some(bg_images),
                        style,
                        bg_offset,
                        ctx.dl,
                        ctx.output.layers(BackgroundSite::Fragment(i), entity),
                    );
                }
                // HTML §15.4.1: a connected iframe replaces its children in both walks.
                let frame = single_box
                    .then(|| ctx.dom.iframe_navigable(entity))
                    .flatten();
                has_children = frame.is_none();
                emit_borders(paint_box, style, omit, radii, ctx.dl);
                if single_box {
                    if let Ok(info) = ctx.dom.world().get::<&MulticolInfo>(entity) {
                        super::paint::emit_column_rules(lb, style, &info, ctx.dl);
                    }
                    if let Some(image_data) = ctx.dom.image_for_paint(entity) {
                        if image_data.width > 0 && image_data.height > 0 {
                            ctx.dl.push(DisplayItem::Image {
                                painting_area: lb.content,
                                pixels: image_data.pixels,
                                image_width: image_data.width,
                                image_height: image_data.height,
                                pattern: crate::TilePattern::new(lb.content, Size::ZERO, [0.; 4]),
                            });
                        }
                    }
                    if let Some(navigable) = frame {
                        ctx.dl.push(DisplayItem::Frame {
                            navigable,
                            offset: lb.content.origin,
                            clip: lb.content,
                        });
                    } else if elidex_layout_block::helpers::is_replaced(ctx.dom, entity) {
                        if let Ok(fcs) = ctx.dom.world().get::<&FormControlState>(entity) {
                            emit_form_control(entity, lb, &fcs, style, ctx);
                        }
                    }
                }
                if !has_children {
                    break;
                }
            }

            if let Some(outside) = shown {
                ctx.close_to(outside);
            }

            // Accumulate the (sliced) PADDING-box block extent — the background
            // painting area is the padding box (`emit_background`), and slice inserts
            // no border/padding at a break (§5.4), so consecutive fragments' sliced
            // padding boxes are contiguous in the composite; the bg-position offset is
            // measured in that same box, along the fragmentation block axis.
            cum_block += block_axis_extent(paint_box.padding_box(), frag_wm);
        }

        // The transform of an open box is one of its effects, and opened again in the run.
        if is_open {
            ctx.close_to(outside);
        }
        if has_children {
            let content = |ctx: &mut PaintContext<'_>| {
                dispatch_children(
                    ctx,
                    entity,
                    &children,
                    depth,
                    &child_perspective,
                    child_in_transform,
                    is_sc,
                );
            };
            if let Some(effects) = effects {
                ctx.paint_content(effects, content);
            } else {
                if let Some(rect) = clip {
                    ctx.open_clip(entity, rect);
                }
                content(ctx);
            }
        }
        // The effects of a broken or open box are closed with those of the columns.
        if single_box && !is_open {
            ctx.close_to(outside);
        }
        ctx.end_opacity(opacity);
        ctx.counter_state.pop_scope();
        return;
    }

    // No LayoutBox (or no ComputedStyle): no chrome / transform / clip — recurse
    // children once (the pre-C-1 no-LayoutBox behavior). Perspective defaults with no
    // border box to anchor it; `children` / `is_sc` were computed above the split.
    let child_perspective = Perspective::default();
    let content = |ctx: &mut PaintContext<'_>| {
        dispatch_children(
            ctx,
            entity,
            &children,
            depth,
            &child_perspective,
            in_transform,
            is_sc,
        );
    };
    if is_open {
        ctx.paint_content(BoxEffects::open(entity, None, parent_perspective), content);
    } else {
        content(ctx);
    }

    ctx.end_opacity(opacity);
    // CSS counter scope: pop scope on element exit.
    ctx.counter_state.pop_scope();
}

fn hides_empty_cells(style: &ComputedStyle) -> bool {
    style.empty_cells == EmptyCells::Hide && style.border_collapse == BorderCollapse::Separate
}

fn with_track_transform(
    ctx: &mut PaintContext,
    style: &ComputedStyle,
    lb: &LayoutBox,
    perspective: &Perspective,
    paint: impl FnOnce(&mut PaintContext),
) {
    match element_transform(style, lb, perspective) {
        TransformResult::BackfaceHidden => {}
        TransformResult::None => paint(ctx),
        TransformResult::Affine(matrix) => {
            let outside = ctx.open.len();
            ctx.open_transform(matrix);
            paint(ctx);
            ctx.close_to(outside);
        }
    }
}

/// A translucent row needs the group background under the entire row.
/// Use the same cell areas as the normal cell walk, including empty-cells.
fn emit_row_group(ctx: &mut PaintContext, children: &[Entity], perspective: &Perspective) {
    let world = ctx.dom.world();
    for &cell in children {
        let (Ok(style), Ok(lb)) = (
            world.get::<&ComputedStyle>(cell),
            world.get::<&LayoutBox>(cell),
        ) else {
            continue;
        };
        if style.display != Display::TableCell
            || style.visibility != Visibility::Visible
            || ctx
                .expected_generation
                .is_some_and(|generation| generation != lb.layout_generation)
            || (hides_empty_cells(&style)
                && is_cell_empty(
                    ctx.dom,
                    &elidex_layout_block::composed_children_flat(ctx.dom, cell),
                ))
            || ctx.dom.fragment_tree().is_consumable(cell)
        {
            continue;
        }
        let [Some(group), _] = elidex_layout_block::table_parts::row_tracks_of_cell(ctx.dom, cell)
        else {
            continue;
        };
        with_track_transform(ctx, &style, &lb, perspective, |ctx| {
            emit_track(ctx, cell, group, &lb);
        });
    }
}

/// The row group is already painted if the row opened its own opacity group.
fn emit_backgrounds_of_tracks(ctx: &mut PaintContext, cell: Entity, cell_box: &LayoutBox) {
    let [group, Some(row)] = elidex_layout_block::table_parts::row_tracks_of_cell(ctx.dom, cell)
    else {
        return;
    };
    if let Some(group) = group {
        let world = ctx.dom.world();
        let painted = world
            .get::<&ComputedStyle>(row)
            .is_ok_and(|style| super::group_alpha(&style).is_some())
            && ctx.screen_root != Some(row)
            && world.get::<&LayoutBox>(row).is_ok()
            && !ctx.dom.fragment_tree().is_consumable(row);
        if !painted {
            emit_track(ctx, cell, group, cell_box);
        }
    }
    emit_track(ctx, cell, row, cell_box);
}

fn emit_track(ctx: &mut PaintContext, cell: Entity, track: Entity, cell_box: &LayoutBox) {
    let world = ctx.dom.world();
    let (Ok(track_box), Ok(style)) = (
        world.get::<&LayoutBox>(track),
        world.get::<&ComputedStyle>(track),
    ) else {
        return;
    };
    if ctx.canvas_source != Some(track) && style.visibility == Visibility::Visible {
        let images = ctx.dom.background_source(track);
        emit_track_background(
            &*track_box,
            cell_box,
            Some(images),
            &style,
            ctx.dl,
            ctx.output.layers(BackgroundSite::Cell(cell), track),
        );
    }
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
        walk_child_with_fixed_check(ctx, entity, child, depth, child_perspective, in_transform);
    }

    // Layer 3: in-flow non-positioned blocks (DOM order).
    for &child in &layers.in_flow_blocks {
        walk_child_with_fixed_check(ctx, entity, child, depth, child_perspective, in_transform);
    }

    // Layer 4: non-positioned floats (DOM order).
    for &child in &layers.floats {
        walk_child_with_fixed_check(ctx, entity, child, depth, child_perspective, in_transform);
    }

    // Layer 5: inline content (DOM order, positioned excluded).
    if parent_display.is_some_and(elidex_layout_block::items::is_item_container) {
        paint_items(
            ctx,
            entity,
            children,
            depth,
            child_perspective,
            in_transform,
            true,
        );
    } else {
        let mut inline_run = Vec::new();
        for &child in children {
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

    // Layer 6: collection already interleaves auto and zero in box order.
    for &child in &layers.layer6 {
        walk_child_with_fixed_check(ctx, entity, child, depth, child_perspective, in_transform);
    }

    // Layer 7: positive z stacking contexts (z ascending).
    for &child in &layers.positive_z {
        walk_child_with_fixed_check(ctx, entity, child, depth, child_perspective, in_transform);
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
    if ctx
        .dom
        .world()
        .get::<&ComputedStyle>(entity)
        .is_ok_and(|s| elidex_layout_block::items::is_item_container(s.display))
    {
        paint_items(
            ctx,
            entity,
            children,
            depth,
            child_perspective,
            in_transform,
            false,
        );
        return;
    }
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

            // Recurse into block child.
            ctx.paint_child(child, child_perspective, |ctx, perspective, columns| {
                walk(ctx, child, depth + 1, perspective, in_transform, columns);
            });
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

/// Walk a child entity, an absolute or fixed one outside the clips that do not cut it.
/// `position: fixed` (viewport-attached) elements are wrapped with
/// `PopScrollOffset`/`PushScrollOffset` so they remain visually unscrolled.
///
/// The `PopScrollOffset`/`PushScrollOffset` pair must always be balanced:
/// both are emitted unconditionally when `is_fixed_vp` is true,
/// and `walk()` never early-returns after the Pop has been emitted.
fn walk_child_with_fixed_check(
    ctx: &mut PaintContext,
    source: Entity,
    child: Entity,
    depth: usize,
    child_perspective: &Perspective,
    in_transform: bool,
) {
    let style = ctx.dom.world().get::<&ComputedStyle>(child);
    let position = style.map_or(Position::Static, |style| style.position);
    // CSS Transforms L1 §2: a transform ancestor establishes a containing block for fixed
    // descendants, so they scroll with the transform ancestor.
    let is_fixed_vp = position == Position::Fixed && !in_transform;
    // In a viewport-fixed box the scroll offset is closed already, so a fixed box in it does
    // not close it again.
    let in_transform = in_transform || is_fixed_vp;
    let perspective = perspective_for_child(ctx.dom, source, child, *child_perspective);
    ctx.paint_child(child, &perspective, |ctx, perspective, columns| {
        let left = match position {
            Position::Absolute | Position::Fixed => ctx.leave_clips(child, position),
            _ => Vec::new(),
        };
        if is_fixed_vp {
            ctx.dl.push(DisplayItem::PopScrollOffset);
        }
        walk(ctx, child, depth + 1, perspective, in_transform, columns);
        if is_fixed_vp {
            ctx.dl.push(DisplayItem::PushScrollOffset {
                scroll_offset: ctx.scroll_offset,
            });
        }
        ctx.open_again(left);
    });
}

/// Emit a list marker for a block child if it is a `list-item` with a visible marker.
///
/// The marker text is resolved pre-layout (CSS Lists 3 §4.6 implicit `list-item`
/// counter, §4.7 `counter()` formatting) and stored in the [`ListItemMarker`]
/// component by `elidex-style`'s generated-content pass — the single source of
/// marker text. Render reads it here, owning only the `visibility` paint guard.
fn maybe_emit_list_marker(ctx: &mut PaintContext, child: Entity) {
    let fonts = ctx.output.font_db;
    if let Ok(child_style) = ctx.dom.world().get::<&ComputedStyle>(child) {
        if child_style.display == Display::ListItem
            && child_style.list_style_type != ListStyleType::None
            && child_style.visibility == Visibility::Visible
        {
            let marker_text = match ctx.dom.world().get::<&ListItemMarker>(child) {
                Ok(m) => m.0.clone(),
                Err(_) => return,
            };
            // A later fragment continues the item, so the marker is beside the first one.
            let fragments = fragments_to_paint(ctx.dom, child);
            let content = match fragments.first() {
                Some(node) => {
                    let FragmentContent::Box(fragment) = &node.content;
                    fragment.content
                }
                None => match ctx.dom.world().get::<&LayoutBox>(child) {
                    Ok(layout_box) => layout_box.content,
                    Err(_) => return,
                },
            };
            if ctx.open_for_marker(child, &fragments) {
                emit_list_marker_with_counter(content, &child_style, &marker_text, fonts, ctx.dl);
            }
        }
    }
}

/// CSS 2 §17.6.1.1: floats and in-flow boxes count even when empty.
/// The caller has already expanded slots and display: contents (CSS Display 3 §2.5).
fn is_cell_empty(dom: &EcsDom, children: &[Entity]) -> bool {
    let world = dom.world();
    children.iter().all(|&child| {
        // Generated boxes have both style and text, including for content: "".
        if let Ok(style) = world.get::<&ComputedStyle>(child) {
            return style.display == Display::None
                || elidex_layout_block::positioned::is_absolutely_positioned(&style);
        }
        let Ok(text) = world.get::<&elidex_ecs::TextContent>(child) else {
            return true;
        };
        // The text can inherit from a slot or a contents element with no box.
        // This text already came from a composed child list. Its parent can
        // differ only at a shadow boundary. Avoid rechecking the entire
        // sibling list for each ordinary text node.
        let parent = dom.get_parent(child).and_then(|parent| {
            if dom.is_shadow_root(parent) || dom.get_shadow_root(parent).is_some() {
                dom.flat_tree_parent(child)
            } else {
                Some(parent)
            }
        });
        let white_space = parent
            .and_then(|parent| world.get::<&ComputedStyle>(parent).ok())
            .map_or_else(Default::default, |style| style.white_space);
        elidex_layout_block::inline::collapses_away(&text.0.to_scalar(), white_space)
    })
}

// Split before skipping positioned elements. A missing item flow (including
// on another page) must never trigger legacy measurement at the parent origin.
fn paint_items(
    ctx: &mut PaintContext,
    entity: Entity,
    mut children: &[Entity],
    depth: usize,
    child_perspective: &Perspective,
    in_transform: bool,
    is_sc: bool,
) {
    use elidex_layout_block::items::{next_item, Item};
    while let Some(item) = next_item(ctx.dom, &mut children) {
        match item {
            Item::Text(nodes) => {
                super::inline::emit_persisted_run(
                    ctx,
                    entity,
                    &nodes,
                    depth,
                    child_perspective,
                    in_transform,
                );
            }
            Item::Element(child) => {
                // The stacking context already walked boxes in their layer.
                // Boxless children still split runs but have nothing to paint.
                if !is_sc && !is_positioned(ctx.dom, child) && is_block_child(ctx.dom, child) {
                    ctx.paint_child(child, child_perspective, |ctx, perspective, columns| {
                        walk(ctx, child, depth + 1, perspective, in_transform, columns);
                    });
                }
            }
        }
    }
}
