//! Layout for absolutely positioned elements.
//!
//! CSS 2.1 §10.3.7 / §10.6.4 constraint equations, extended for writing modes
//! per CSS Writing Modes L3 §4.3 and CSS Positioned Layout L3.

use std::collections::HashMap;

use elidex_ecs::{EcsDom, Entity, MAX_ANCESTOR_DEPTH};
use elidex_plugin::{Point, Position, Rect, Size, Vector, WritingModeContext};

use crate::{
    adjust_min_max_for_border_box, clamp_min_max, get_style, horizontal_pb, resolve_min_max,
    resolve_padding, sanitize_border, try_get_style, LayoutInput, SizeOrigin, MAX_LAYOUT_DEPTH,
};

use super::constraints::{
    resolve_block_axis, resolve_inline_axis, resolve_size_value, shrink_to_fit_width,
    BlockAxisProps, InlineAxisProps,
};
use super::resolve_offset;

/// Layout all absolutely positioned descendants owned by this containing block.
///
/// Called after the containing block's normal-flow layout is complete.
/// `static_positions` maps entities to their hypothetical static position.
#[allow(clippy::implicit_hasher)]
pub fn layout_positioned_children(
    dom: &mut EcsDom,
    entity: Entity,
    cb_padding_box: &Rect,
    static_positions: &HashMap<Entity, Point>,
    env: &crate::LayoutEnv<'_>,
) {
    if env.depth >= MAX_LAYOUT_DEPTH {
        return;
    }
    let (abs_children, fixed_children) = super::collect_positioned_descendants(dom, entity);

    let owner_style = if dom.is_document_root(entity) {
        None
    } else {
        try_get_style(dom, entity)
    };
    let owner = owner_style.as_ref().map(|style| (entity, style));
    // Layout absolute children against this element's padding box.
    for child in abs_children {
        let sp = static_positions
            .get(&child)
            .copied()
            .unwrap_or(cb_padding_box.origin);
        layout_absolutely_positioned(dom, child, cb_padding_box, owner, sp, env);
    }

    // Layout fixed children.
    //
    // `collect_positioned_descendants` stops fixed collection at transform
    // boundaries (CSS Transforms L1 §2), so every fixed child collected here
    // belongs to THIS element as its containing block.
    //
    // - If this element has `has_transform`, it is the CB per CSS Transforms L1 §2.
    // - Otherwise, this is a positioned/root element with no intervening transform,
    //   so the viewport is the CB per CSS Positioned Layout L3 §3.
    let has_transform = owner_style.as_ref().is_some_and(|s| s.has_transform);
    if !lays_out_fixed_descendants(dom, entity, env.viewport.is_some()) {
        return;
    }
    for child in fixed_children {
        let (cb, sp_default, scroll_limits) = if has_transform {
            (*cb_padding_box, cb_padding_box.origin, env.scroll_limits)
        } else if dom.is_document_root(entity) {
            // CSS Position 3 §2.1: the initial fixed containing block
            // starts at the page area's origin in paged media.
            (
                *cb_padding_box,
                cb_padding_box.origin,
                env.scroll_limits.for_viewport(),
            )
        } else if let Some(vp) = env.viewport {
            (
                Rect::new(0.0, 0.0, vp.width, vp.height),
                Point::ZERO,
                env.scroll_limits.for_viewport(),
            )
        } else {
            continue;
        };
        let sp = static_positions.get(&child).copied().unwrap_or(sp_default);
        layout_absolutely_positioned(
            dom,
            child,
            &cb,
            owner,
            sp,
            &crate::LayoutEnv {
                scroll_limits,
                ..*env
            },
        );
    }
}

/// Whether a containing block lays out the fixed boxes that
/// [`collect_positioned_descendants`](super::collect_positioned_descendants) gives it: it is
/// transformed (CSS Transforms 1 §2), it is the Document, or its input carries the viewport.
/// Inputs without one (a float, an atomic inline, a grid item, a table part) drop them.
#[must_use]
pub fn lays_out_fixed_descendants(dom: &EcsDom, entity: Entity, has_viewport: bool) -> bool {
    has_viewport
        || dom.is_document_root(entity)
        || try_get_style(dom, entity).is_some_and(|style| style.has_transform)
}

/// Whether an owner of positioned descendants with this style contains a box with this
/// `position`: a fixed one only if the owner is transformed (CSS Transforms 1 §2).
fn contains_position(owner: &elidex_plugin::ComputedStyle, position: Position) -> bool {
    position != Position::Fixed || owner.has_transform
}

/// Viewport-fixed boxes follow the static position only on axes with two
/// auto insets (CSS Position 3 §§2.1, 3.5.3). Match the owner used by layout
/// until #11-fixed-box-in-positioned-box-ignores-outer-transform is resolved.
pub(crate) fn descendant_shift(dom: &EcsDom, child: Entity, mut delta: Vector) -> Vector {
    let Ok(style) = dom.world().get::<&elidex_plugin::ComputedStyle>(child) else {
        return delta;
    };
    if style.position != Position::Fixed {
        return delta;
    }
    // The first absolute containing block owns the fixed placement too.
    let owner = containing_box_around(dom, child, Position::Absolute);
    if owner.is_some_and(|node| {
        dom.world()
            .get::<&elidex_plugin::ComputedStyle>(node)
            .is_ok_and(|owner| contains_position(&owner, style.position))
    }) {
        return delta;
    }
    if !style.left.is_auto() || !style.right.is_auto() {
        delta.x = 0.;
    }
    if !style.top.is_auto() || !style.bottom.is_auto() {
        delta.y = 0.;
    }
    delta
}

/// The box against which layout places a box with this `position` that `owner` lays out:
/// `owner`, or `None` for the viewport or the initial containing block.
fn containing_box(
    owner: Option<(Entity, &elidex_plugin::ComputedStyle)>,
    position: Position,
) -> Option<(Entity, &elidex_plugin::ComputedStyle)> {
    owner.filter(|(_, style)| contains_position(style, position))
}

/// The box that contains this absolutely positioned box; `None` for the viewport and the
/// initial containing block. It is for readers after layout. It goes up the flat tree: an
/// absolute box is in the first owner of positioned descendants, a fixed one in the first that
/// is also transformed. Layout uses the same box, but for a fixed box in a positioned box
/// without a transform: layout places that one against the viewport, also if a box further out
/// is transformed (`#11-fixed-box-in-positioned-box-ignores-outer-transform`).
#[must_use]
pub fn containing_box_of(dom: &EcsDom, entity: Entity) -> Option<Entity> {
    let position = dom
        .world()
        .get::<&elidex_plugin::ComputedStyle>(entity)
        .ok()?
        .position;
    containing_box_around(dom, entity, position)
}

/// The nodes around `entity`, inside out, that are inside the box of [`containing_box_of`], if
/// `entity` has this `position`. It goes up only as far as it is read.
pub fn nodes_inside_containing_box(
    dom: &EcsDom,
    entity: Entity,
    position: Position,
) -> impl Iterator<Item = Entity> + '_ {
    nodes_around(dom, entity).take_while(move |&node| !contains_box(dom, node, position))
}

/// The nearest box around `entity`, not itself, that contains a box with this `position`.
fn containing_box_around(dom: &EcsDom, entity: Entity, position: Position) -> Option<Entity> {
    nodes_around(dom, entity).find(|&node| contains_box(dom, node, position))
}

/// Inverse of [`super::positioned_children`] up to the document (CSS Shadow 1 §4.1).
/// Only generated siblings stop using their physical parent in BX-3.
fn nodes_around(dom: &EcsDom, entity: Entity) -> impl Iterator<Item = Entity> + '_ {
    let parent = |node| {
        dom.current_assigned_slot(node, false).or_else(|| {
            let physical = dom.get_parent(node)?;
            Some(dom.shadow_host(physical).unwrap_or(physical))
        })
    };
    std::iter::successors(parent(entity), move |&node| parent(node))
        .take(MAX_ANCESTOR_DEPTH)
        .take_while(|&node| !dom.is_document_root(node))
}

/// Whether the box of `node` contains a box with this `position` further in.
fn contains_box(dom: &EcsDom, node: Entity, position: Position) -> bool {
    let style = dom.world().get::<&elidex_plugin::ComputedStyle>(node);
    style.is_ok_and(|style| {
        contains_position(&style, position)
            && (super::owns_positioned_descendants(&style) || dom.get_parent(node).is_none())
    })
}

/// Whether `found`, the answer of [`containing_box_of`] for a box with this `position`, agrees
/// with the box that layout uses for it.
fn agrees_with_layout(
    dom: &EcsDom,
    found: Option<Entity>,
    owner: Option<(Entity, &elidex_plugin::ComputedStyle)>,
    position: Position,
) -> bool {
    let used = containing_box(owner, position).map(|(entity, _)| entity);
    // #11-fixed-box-in-positioned-box-ignores-outer-transform: `owner` is not transformed, so
    // layout uses the viewport, but a box around `owner` is transformed.
    let is_that_slot = || {
        position == Position::Fixed
            && used.is_none()
            && found.is_some()
            && owner.is_some_and(|(owner, _)| found == containing_box_around(dom, owner, position))
    };
    found == used || is_that_slot()
}

/// CSS Writing Modes 4 §8.1: the initial containing block and viewport
/// inherit the principal writing mode.
fn containing_block_flow(
    dom: &EcsDom,
    containing: Option<(Entity, &elidex_plugin::ComputedStyle)>,
    env: &crate::LayoutEnv<'_>,
) -> WritingModeContext {
    match containing {
        Some((entity, style)) => env.scroll_limits.flow_for_children(dom, entity, style),
        None => env.scroll_limits.viewport_flow,
    }
}

/// Pass the containing element and its style, or None for the initial containing block.
///
/// Layout a single absolutely positioned element against its containing block.
///
/// CSS 2.1 §10.3.7 / §10.6.4 constraint equations, extended for writing modes
/// per CSS Writing Modes L3 §4.3 and CSS Positioned Layout L3.
///
/// The inline axis gets shrink-to-fit behavior, direction-dependent over-constrained
/// handling, and direction-dependent static position. The block axis gets stretch
/// behavior and always-equal-split auto margins.
#[allow(clippy::too_many_lines, clippy::similar_names)]
pub fn layout_absolutely_positioned(
    dom: &mut EcsDom,
    entity: Entity,
    cb: &Rect,
    owner: Option<(Entity, &elidex_plugin::ComputedStyle)>,
    static_position: Point,
    env: &crate::LayoutEnv<'_>,
) {
    let style = get_style(dom, entity);
    let containing = containing_box(owner, style.position);
    debug_assert!(
        agrees_with_layout(dom, containing_box_of(dom, entity), owner, style.position),
        "the containing block that readers find is the one of this layout: {:?}, {:?}",
        containing_box_of(dom, entity),
        containing.map(|(entity, _)| entity),
    );
    let owner_flow = containing_block_flow(dom, containing, env);
    let wm = WritingModeContext::new(style.writing_mode, style.direction);

    // CSS Box Model L3 §5.3: percentage padding/margin resolve against the
    // containing block's *inline size*.
    let basis = crate::PercentageBasis::new(Some(cb.size.width), Some(cb.size.height), owner_flow);
    let inline_containing = if owner_flow.is_horizontal() {
        cb.size.width
    } else {
        cb.size.height
    };

    let padding = resolve_padding(&style, inline_containing);
    let border = sanitize_border(&style);
    let h_pb = horizontal_pb(&padding, &border);
    let v_pb = crate::vertical_pb(&padding, &border);
    let is_border_box = style.box_sizing == elidex_plugin::BoxSizing::BorderBox;

    // Resolve all four physical margins against inline containing size.
    let margin_top_raw = crate::block::resolve_margin(&style.margin_top, inline_containing);
    let margin_bottom_raw = crate::block::resolve_margin(&style.margin_bottom, inline_containing);
    let margin_left_raw = crate::block::resolve_margin(&style.margin_left, inline_containing);
    let margin_right_raw = crate::block::resolve_margin(&style.margin_right, inline_containing);

    // Resolve all four physical offsets.
    let left = resolve_offset(&style.left, cb.size.width);
    let right = resolve_offset(&style.right, cb.size.width);
    let top = resolve_offset(&style.top, cb.size.height);
    let bottom = resolve_offset(&style.bottom, cb.size.height);

    let intrinsic = crate::helpers::replaced_size(dom, entity, None).map(|natural| {
        crate::block::used_replaced_size(
            &style,
            natural,
            crate::UsedAssignment::default(),
            basis.size,
            &padding,
            &border,
            None,
        )
    });

    // Map physical properties to logical axes based on writing mode.
    // In horizontal-tb: inline axis = horizontal, block axis = vertical.
    // In vertical-rl/lr: inline axis = vertical, block axis = horizontal.
    let (
        inline_start,
        inline_end,
        block_start,
        block_end,
        inline_size_dim,
        block_size_dim,
        inline_min,
        inline_max,
        block_min,
        block_max,
        inline_pb,
        block_pb,
        inline_margin_start_raw,
        inline_margin_end_raw,
        block_margin_start_raw,
        block_margin_end_raw,
        inline_margin_start_auto,
        inline_margin_end_auto,
        block_margin_start_auto,
        block_margin_end_auto,
        cb_inline_size,
        cb_block_size,
        static_inline,
        static_block,
        intrinsic_inline,
        intrinsic_block,
    ) = if wm.is_horizontal() {
        // horizontal-tb
        let (is, ie) = if wm.is_inline_reversed() {
            (right, left) // RTL: inline-start = right
        } else {
            (left, right)
        };
        let (ms_raw, me_raw) = if wm.is_inline_reversed() {
            (margin_right_raw, margin_left_raw)
        } else {
            (margin_left_raw, margin_right_raw)
        };
        let (ms_auto, me_auto) = if wm.is_inline_reversed() {
            (style.margin_right.is_auto(), style.margin_left.is_auto())
        } else {
            (style.margin_left.is_auto(), style.margin_right.is_auto())
        };
        let static_i = if wm.is_inline_reversed() {
            cb.size.width - (static_position.x - cb.origin.x)
        } else {
            static_position.x - cb.origin.x
        };
        (
            is,
            ie,
            top,
            bottom,
            &style.width,
            &style.height,
            &style.min_width,
            &style.max_width,
            &style.min_height,
            &style.max_height,
            h_pb,
            v_pb,
            ms_raw,
            me_raw,
            margin_top_raw,
            margin_bottom_raw,
            ms_auto,
            me_auto,
            style.margin_top.is_auto(),
            style.margin_bottom.is_auto(),
            cb.size.width,
            cb.size.height,
            static_i,
            static_position.y - cb.origin.y,
            intrinsic.map(|s| s.width),
            intrinsic.map(|s| s.height),
        )
    } else {
        // vertical-rl / vertical-lr
        // Inline axis = vertical (top/bottom/height)
        // Block axis = horizontal (left/right/width)
        let (is, ie) = if wm.is_inline_reversed() {
            (bottom, top) // RTL: inline-start = bottom
        } else {
            (top, bottom)
        };
        let (bs, be) = if wm.is_block_reversed() {
            (right, left) // vertical-rl: block-start = right
        } else {
            (left, right)
        };
        let (ims_raw, ime_raw) = if wm.is_inline_reversed() {
            (margin_bottom_raw, margin_top_raw)
        } else {
            (margin_top_raw, margin_bottom_raw)
        };
        let (bms_raw, bme_raw) = if wm.is_block_reversed() {
            (margin_right_raw, margin_left_raw)
        } else {
            (margin_left_raw, margin_right_raw)
        };
        let (ims_auto, ime_auto) = if wm.is_inline_reversed() {
            (style.margin_bottom.is_auto(), style.margin_top.is_auto())
        } else {
            (style.margin_top.is_auto(), style.margin_bottom.is_auto())
        };
        let (bms_auto, bme_auto) = if wm.is_block_reversed() {
            (style.margin_right.is_auto(), style.margin_left.is_auto())
        } else {
            (style.margin_left.is_auto(), style.margin_right.is_auto())
        };
        let static_i = if wm.is_inline_reversed() {
            cb.size.height - (static_position.y - cb.origin.y)
        } else {
            static_position.y - cb.origin.y
        };
        let static_b = if wm.is_block_reversed() {
            cb.size.width - (static_position.x - cb.origin.x)
        } else {
            static_position.x - cb.origin.x
        };
        (
            is,
            ie,
            bs,
            be,
            &style.height, // inline-size = height
            &style.width,  // block-size = width
            &style.min_height,
            &style.max_height,
            &style.min_width,
            &style.max_width,
            v_pb, // inline pb = vertical pb
            h_pb, // block pb = horizontal pb
            ims_raw,
            ime_raw,
            bms_raw,
            bme_raw,
            ims_auto,
            ime_auto,
            bms_auto,
            bme_auto,
            cb.size.height, // CB inline size
            cb.size.width,  // CB block size
            static_i,
            static_b,
            intrinsic.map(|s| s.height), // intrinsic inline = height
            intrinsic.map(|s| s.width),  // intrinsic block = width
        )
    };

    // -----------------------------------------------------------------------
    // Resolve inline-size (specified or intrinsic)
    // -----------------------------------------------------------------------
    let inline_size_specified = intrinsic_inline
        .or_else(|| resolve_size_value(inline_size_dim, cb_inline_size, inline_pb, is_border_box));

    // -----------------------------------------------------------------------
    // Inline axis constraint equation
    // -----------------------------------------------------------------------
    let inline_result = resolve_inline_axis(
        &InlineAxisProps {
            start: inline_start,
            end: inline_end,
            size: inline_size_specified,
            margin_start_raw: inline_margin_start_raw,
            margin_end_raw: inline_margin_end_raw,
            margin_start_auto: inline_margin_start_auto,
            margin_end_auto: inline_margin_end_auto,
            pb: inline_pb,
            containing: cb_inline_size,
            static_offset: static_inline,
        },
        || {
            // Shrink-to-fit: always computes in physical width for now.
            shrink_to_fit_width(dom, entity, env.font_db, env.depth, cb.size.width, h_pb)
        },
    );

    // Map inline result back to physical width/height.
    let mut content_inline = inline_result.size;

    // Apply min/max inline-size.
    if intrinsic.is_none() {
        let mut min_i = resolve_min_max(inline_min, cb_inline_size, 0.0);
        let mut max_i = resolve_min_max(inline_max, cb_inline_size, f32::INFINITY);
        if is_border_box {
            adjust_min_max_for_border_box(&mut min_i, &mut max_i, inline_pb);
        }
        content_inline = clamp_min_max(content_inline, min_i, max_i);
    }

    // -----------------------------------------------------------------------
    // Resolve block-size
    // -----------------------------------------------------------------------
    let block_size_specified = intrinsic_block
        .or_else(|| resolve_size_value(block_size_dim, cb_block_size, block_pb, is_border_box));

    let block_limits = intrinsic.is_none().then(|| {
        let mut min_b = resolve_min_max(block_min, cb_block_size, 0.0);
        let mut max_b = resolve_min_max(block_max, cb_block_size, f32::INFINITY);
        if is_border_box {
            adjust_min_max_for_border_box(&mut min_b, &mut max_b, block_pb);
        }
        (min_b, max_b)
    });
    let limited = |size: f32| block_limits.map_or(size, |(min, max)| clamp_min_max(size, min, max));

    // If block-size is auto, do preliminary layout to get content size. The box leaves its
    // minimum and maximum out there, so that it is known below whether they change that size.
    let content_block_from_layout = if block_size_specified.is_none() {
        let child_input = LayoutInput {
            viewport: env.viewport,
            assigned: crate::UsedAssignment {
                limits_by_parent: Size {
                    width: !wm.is_horizontal(),
                    height: wm.is_horizontal(),
                },
                ..Default::default()
            },
            ..LayoutInput::probe(env, basis, content_inline)
        };
        let lb = env.dispatch.layout(dom, entity, &child_input).layout_box;
        // Content block from layout: in horizontal = height, in vertical = width.
        Some(if wm.is_horizontal() {
            lb.content.size.height
        } else {
            lb.content.size.width
        })
    } else {
        None
    };

    // -----------------------------------------------------------------------
    // Block axis constraint equation
    // -----------------------------------------------------------------------
    let limited_content_block = content_block_from_layout.map(limited);
    let block_result = resolve_block_axis(&BlockAxisProps {
        start: block_start,
        end: block_end,
        size: block_size_specified,
        content_size: limited_content_block,
        margin_start_raw: block_margin_start_raw,
        margin_end_raw: block_margin_end_raw,
        margin_start_auto: block_margin_start_auto,
        margin_end_auto: block_margin_end_auto,
        pb: block_pb,
        containing: cb_block_size,
        static_offset: static_block,
    });

    // Apply min/max block-size.
    let content_block = limited(block_result.size);

    // -----------------------------------------------------------------------
    // Convert logical results back to physical coordinates
    // -----------------------------------------------------------------------
    let (
        content_width,
        content_height,
        used_left,
        used_top,
        margin_left,
        margin_right,
        margin_top,
        margin_bottom,
    ) = if wm.is_horizontal() {
        let (ml, mr) = if wm.is_inline_reversed() {
            (inline_result.margin_end, inline_result.margin_start)
        } else {
            (inline_result.margin_start, inline_result.margin_end)
        };
        // Inline offset → left offset. For RTL, inline-start offset is from
        // the right edge, so convert: left = cb_width - offset - size - pb - margins.
        let used_left = if wm.is_inline_reversed() {
            cb_inline_size
                - inline_result.offset
                - content_inline
                - inline_pb
                - inline_result.margin_start
                - inline_result.margin_end
        } else {
            inline_result.offset
        };
        (
            content_inline,
            content_block,
            used_left,
            block_result.offset,
            ml,
            mr,
            block_result.margin_start,
            block_result.margin_end,
        )
    } else {
        // Vertical modes: inline axis = Y, block axis = X.
        // Inline result → used_top, block result → used_left.
        let (mt, mb) = if wm.is_inline_reversed() {
            (inline_result.margin_end, inline_result.margin_start)
        } else {
            (inline_result.margin_start, inline_result.margin_end)
        };
        let (ml, mr) = if wm.is_block_reversed() {
            (block_result.margin_end, block_result.margin_start)
        } else {
            (block_result.margin_start, block_result.margin_end)
        };
        // Convert inline-start offset to physical top.
        let used_top = if wm.is_inline_reversed() {
            cb_inline_size
                - inline_result.offset
                - content_inline
                - inline_pb
                - inline_result.margin_start
                - inline_result.margin_end
        } else {
            inline_result.offset
        };
        // Convert block-start offset to physical left.
        let used_left = if wm.is_block_reversed() {
            cb_block_size
                - block_result.offset
                - content_block
                - block_pb
                - block_result.margin_start
                - block_result.margin_end
        } else {
            block_result.offset
        };
        (
            content_block,  // physical width = block size
            content_inline, // physical height = inline size
            used_left,
            used_top,
            ml,
            mr,
            mt,
            mb,
        )
    };

    let margin =
        elidex_plugin::EdgeSizes::new(margin_top, margin_right, margin_bottom, margin_left);
    // Compute final position relative to viewport (cb origin + offset).
    let margin_origin = cb.origin + Vector::new(used_left, used_top);
    let content_origin = margin_origin
        + Vector::new(
            margin.left + border.left + padding.left,
            margin.top + border.top + padding.top,
        );

    // CSS 2 §10.5, §10.6.4: a content-derived block size positions the
    // box but cannot resolve descendant percentages. Opposing insets can.
    let block_origin =
        if block_size_specified.is_some() || (block_start.is_some() && block_end.is_some()) {
            SizeOrigin::Definite
        } else if limited_content_block == content_block_from_layout {
            // A size within the limits keeps its bits.
            SizeOrigin::Content
        } else {
            SizeOrigin::Set
        };
    let (width_origin, height_origin) = if wm.is_horizontal() {
        (SizeOrigin::Definite, block_origin)
    } else {
        (block_origin, SizeOrigin::Definite)
    };
    // Final layout with resolved dimensions.
    let child_input = LayoutInput {
        available_height_if_indefinite: None,
        basis,
        item_context: crate::ItemContext::NormalFlow,
        assigned: crate::UsedAssignment {
            content: Size {
                width: Some(content_width),
                height: Some(content_height),
            },
            origin: Size {
                width: width_origin,
                height: height_origin,
            },
            // The equation of an absolutely positioned box is solved above.
            margin: elidex_plugin::EdgeSizes {
                top: Some(margin.top),
                right: Some(margin.right),
                bottom: Some(margin.bottom),
                left: Some(margin.left),
            },
            ..Default::default()
        },
        containing: elidex_plugin::CssSize::definite(content_width, content_height),
        offset: margin_origin,
        font_db: env.font_db,
        depth: env.depth + 1,
        float_ctx: None,
        scroll_limits: env.scroll_limits,
        viewport: env.viewport,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: env.layout_generation,
        // Inherit the ancestor-probe flag (P1): `layout_positioned_children` is
        // reached during an ancestor's probe too (its `pos_env` carries
        // `input.is_probe`), so an abspos multicol laid here while an ancestor is
        // probing must still suppress its fragment-tree store write. `false` only
        // in real (definitive) layout, where `env.is_probe` is already false.
        is_probe: env.is_probe,
    };
    let child_lb = env.dispatch.layout(dom, entity, &child_input).layout_box;

    // Overwrite the LayoutBox with correct position and margins.
    let lb = elidex_plugin::LayoutBox {
        content: Rect::from_origin_size(content_origin, Size::new(content_width, content_height)),
        padding,
        border,
        margin,
        first_baseline: child_lb.first_baseline,
        layout_generation: env.layout_generation,
    };
    dom.put_output(entity, lb, env.placement());

    // Shift descendants to match final position.
    let delta = content_origin - child_lb.content.origin;
    if delta.x.abs() > f32::EPSILON || delta.y.abs() > f32::EPSILON {
        let grandchildren = dom.composed_children(entity);
        crate::block::children::shift_descendants(dom, &grandchildren, delta, env.is_probe);
    }
}
