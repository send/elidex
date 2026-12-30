//! Layout for absolutely positioned elements.
//!
//! CSS 2.1 §10.3.7 / §10.6.4 constraint equations, extended for writing modes
//! per CSS Writing Modes L3 §4.3 and CSS Positioned Layout L3.

use std::collections::HashMap;

use elidex_ecs::{EcsDom, Entity};
use elidex_form::BoxTree;
use elidex_plugin::{CssSize, Dimension, Point, Position, Rect, Size, Vector, WritingModeContext};

use crate::{
    adjust_min_max_for_border_box, clamp_min_max, get_style, horizontal_pb, resolve_min_max,
    resolve_padding, sanitize_border, try_get_style, LayoutInput, SizeOrigin,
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
    if crate::limit::reached(env.depth) {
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
    let owner = BoxTree::containing_box_around(dom, child, Position::Absolute);
    if owner.is_some_and(|node| {
        dom.world()
            .get::<&elidex_plugin::ComputedStyle>(node)
            .is_ok_and(|owner| BoxTree::contains_position(dom, node, &owner, style.position))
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
fn containing_box<'a>(
    dom: &EcsDom,
    owner: Option<(Entity, &'a elidex_plugin::ComputedStyle)>,
    position: Position,
) -> Option<(Entity, &'a elidex_plugin::ComputedStyle)> {
    owner.filter(|(node, style)| BoxTree::contains_position(dom, *node, style, position))
}

/// Whether `found`, the answer of [`BoxTree::containing_box_of`] for a box with this `position`, agrees
/// with the box that layout uses for it.
fn agrees_with_layout(
    dom: &EcsDom,
    found: Option<Entity>,
    owner: Option<(Entity, &elidex_plugin::ComputedStyle)>,
    position: Position,
) -> bool {
    let used = containing_box(dom, owner, position).map(|(entity, _)| entity);
    // #11-fixed-box-in-positioned-box-ignores-outer-transform: `owner` is not transformed, so
    // layout uses the viewport, but a box around `owner` is transformed.
    let is_that_slot = || {
        position == Position::Fixed
            && used.is_none()
            && found.is_some()
            && owner.is_some_and(|(owner, _)| {
                found == BoxTree::containing_box_around(dom, owner, position)
            })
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

/// The content-box size, inline then block, that the box takes in a trial layout. It leaves its
/// minimum and maximum block size out there, so that the caller sees whether they change it.
fn trial_size(
    dom: &mut EcsDom,
    entity: Entity,
    env: &crate::LayoutEnv<'_>,
    basis: crate::PercentageBasis,
    containing: CssSize,
    wm: WritingModeContext,
) -> (f32, f32) {
    let horizontal = wm.is_horizontal();
    let input = LayoutInput {
        containing,
        assigned: crate::UsedAssignment {
            limits_by_parent: Size {
                width: !horizontal,
                height: horizontal,
            },
            ..Default::default()
        },
        ..LayoutInput::probe(env, basis, containing.width)
    };
    let size = env
        .dispatch
        .layout(dom, entity, &input)
        .layout_box
        .content
        .size;
    if horizontal {
        (size.width, size.height)
    } else {
        (size.height, size.width)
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
    let containing = containing_box(dom, owner, style.position);
    debug_assert!(
        agrees_with_layout(
            dom,
            BoxTree::containing_box_of(dom, entity),
            owner,
            style.position
        ),
        "the containing block that readers find is the one of this layout: {:?}, {:?}",
        BoxTree::containing_box_of(dom, entity),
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

    // HTML §15.5.3: "act as if the element is a replaced element", so its size is found before the
    // equations and opposing insets do not stretch it, but the size is that of its contents.
    let fits_content = crate::helpers::is_button_with_formatter(dom, entity, &style);
    let natural = crate::helpers::sizing_natural_size(dom, entity, &style, None);
    let intrinsic = natural.map(|natural| {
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
    let stated_inline =
        resolve_size_value(inline_size_dim, cb_inline_size, inline_pb, is_border_box);
    let block_size_specified = intrinsic_block
        .or_else(|| resolve_size_value(block_size_dim, cb_block_size, block_pb, is_border_box));
    let limited = |size: f32, [min, max]: [&Dimension; 2], containing: f32, pb: f32| {
        if intrinsic.is_some() {
            return size;
        }
        let mut min = resolve_min_max(min, containing, 0.0);
        let mut max = resolve_min_max(max, containing, f32::INFINITY);
        if is_border_box {
            adjust_min_max_for_border_box(&mut min, &mut max, pb);
        }
        clamp_min_max(size, min, max)
    };
    let limited_inline = |size| limited(size, [inline_min, inline_max], cb_inline_size, inline_pb);
    let limited_block = |size| limited(size, [block_min, block_max], cb_block_size, block_pb);
    let (fitted_inline, fitted_block) = (fits_content
        && (stated_inline.is_none() || block_size_specified.is_none()))
    .then(|| {
        let insets = inline_start.unwrap_or(0.0) + inline_end.unwrap_or(0.0);
        let room = (cb_inline_size - insets).max(0.0);
        let containing = if wm.is_horizontal() {
            CssSize::width_only(room)
        } else {
            CssSize::definite(cb.size.width, room)
        };
        trial_size(dom, entity, env, basis, containing, wm)
    })
    .unzip();
    let inline_size_specified = intrinsic_inline
        .or(stated_inline)
        .or(fitted_inline)
        .map(|size| {
            if fits_content {
                limited_inline(size)
            } else {
                size
            }
        });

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

    // Apply min/max inline-size.
    let content_inline = limited_inline(inline_result.size);

    // -----------------------------------------------------------------------
    // Resolve block-size
    // -----------------------------------------------------------------------
    // If block-size is auto, do preliminary layout to get content size.
    let content_block_from_layout = block_size_specified.is_none().then(|| {
        fitted_block.unwrap_or_else(|| {
            let containing = CssSize::width_only(content_inline);
            trial_size(dom, entity, env, basis, containing, wm).1
        })
    });

    // -----------------------------------------------------------------------
    // Block axis constraint equation
    // -----------------------------------------------------------------------
    let limited_content_block = content_block_from_layout.map(limited_block);
    let block_result = resolve_block_axis(&BlockAxisProps {
        start: block_start,
        end: block_end,
        size: if fits_content {
            block_size_specified
                .map(limited_block)
                .or(limited_content_block)
        } else {
            block_size_specified
        },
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
    let content_block = limited_block(block_result.size);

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
    let block_origin = if block_size_specified.is_some()
        || (!fits_content && block_start.is_some() && block_end.is_some())
    {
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
