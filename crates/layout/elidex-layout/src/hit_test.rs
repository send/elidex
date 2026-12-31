//! Hit testing: find which DOM element is at a given viewport coordinate.
//!
//! Uses stacking context layer order (CSS 2.1 Appendix E) so that
//! higher z-index elements are hit first. Within each layer,
//! later DOM-order entities win (painter's order = front-most).

use elidex_ecs::containing_box::perspective_for_child;
use elidex_ecs::{EcsDom, Entity, InlinePieces, PseudoElementMarker};
use elidex_layout_block::column_effects::{
    is_clipped_away, overflow_clip, point_in_drawn, BoxEffects, ColumnEffects, InColumns,
};
use elidex_layout_block::paint_order::{collect_sc_participants, is_positioned};
use elidex_layout_block::table_parts::is_table_row_track;
use elidex_plugin::transform_math::{
    compute_element_transform, mul_affine, resolve_child_perspective, Perspective, IDENTITY,
};
use elidex_plugin::{ComputedStyle, Display, LayoutBox, Point, Rect, Vector, Visibility};

/// The node a hit is reported for, before event dispatch and shadow retargeting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublicTarget(Entity);

impl PublicTarget {
    /// Selectors Level 4 §3.6.2 binds a pseudo-element to its originating element.
    /// CSS Pseudo-Elements Level 4 §4.1: when computed `content` is not `none`,
    /// `::before` and `::after` generate boxes as if they were its immediate children.
    /// CSSOM View §5 leaves the details of hit testing unspecified.
    ///
    /// elidex-defined: report a hit on either pseudo-element to its recorded origin.
    /// Table fixup can change the box parent. If the origin is missing or outside
    /// the document being rendered, report no hit.
    fn from_box(dom: &EcsDom, node: Entity) -> Option<Self> {
        if dom.world().satisfies::<&PseudoElementMarker>(node) {
            let origin = dom.pseudo_origin(node)?;
            // A different document can still be connected before the next layout.
            return dom
                .is_document_root(dom.find_tree_root_composed(origin))
                .then_some(Self(origin));
        }
        Some(Self(node))
    }

    /// The node for input, focus and scrolling.
    #[must_use]
    pub fn entity(self) -> Entity {
        self.0
    }
}

/// Result of a hit test.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitTestResult {
    /// The node to which the hit is reported.
    pub target: PublicTarget,
    /// The front-most box, for geometry.
    pub box_entity: Entity,
    /// The hit point in the coordinates of that box, without scroll or transforms.
    pub point: Point,
}

#[derive(Clone, Copy)]
struct BoxHit {
    entity: Entity,
    point: Point,
}

/// Immutable query parameters for a hit test.
///
/// Groups viewport coordinates and scroll offset so they can be threaded
/// through the recursive walk by reference instead of as four separate scalars.
pub struct HitTestQuery {
    /// Viewport coordinates.
    pub point: Point,
    /// Viewport scroll offset (displacement).
    pub scroll: Vector,
}

impl HitTestQuery {
    /// Fixed elements use viewport coordinates; others use scrolled coordinates.
    fn point_in(&self, fixed: bool) -> Point {
        if fixed {
            self.point
        } else {
            self.point + self.scroll
        }
    }
}

/// Transform + fixed/scroll state propagated through the hit test tree walk.
#[derive(Clone, Copy)]
struct TransformContext {
    cumulative: [f64; 6],
    perspective: Perspective,
    /// `true` when this element or an ancestor is viewport-fixed
    /// (`position: fixed` with no transform ancestor), meaning scroll
    /// offset is not applied for hit testing.
    in_fixed: bool,
    /// `true` when an ancestor has CSS transform (fixed behaves as absolute).
    in_transform: bool,
}

/// Find the front-most entity at viewport coordinates `(x, y)`.
///
/// Coordinates are viewport-relative (top-left = 0,0) and must be finite.
/// Returns `None` for non-finite inputs.
///
/// Uses stacking context layer order so that higher z-index elements win.
///
/// This is a convenience wrapper around [`hit_test_with_scroll`] with zero scroll offset.
#[must_use]
pub fn hit_test(dom: &EcsDom, point: Point) -> Option<HitTestResult> {
    hit_test_with_scroll(
        dom,
        &HitTestQuery {
            point,
            scroll: Vector::<f32>::ZERO,
        },
    )
}

/// Find the front-most entity at viewport coordinates,
/// accounting for viewport scroll offset.
///
/// **Sign convention:** rendering translates content by `(-scroll.x, -scroll.y)`,
/// so to find which content-space element is under a viewport point we add
/// `+scroll` to the point: `content_coord = viewport_point + scroll_offset`.
/// `position: fixed` elements (without a transform ancestor) bypass this
/// adjustment and are tested at the original viewport `point`.
#[must_use]
pub fn hit_test_with_scroll(dom: &EcsDom, query: &HitTestQuery) -> Option<HitTestResult> {
    if !query.point.is_finite() {
        return None;
    }
    debug_assert!(query.scroll.is_finite(), "scroll offset must be finite");
    let mut pass = HitTestPass::default();
    let ctx = TransformContext {
        cumulative: IDENTITY,
        perspective: Perspective::default(),
        in_fixed: false,
        in_transform: false,
    };
    if let Some(document) = dom.document_root() {
        hit_test_subtree(dom, document, query, &mut pass, 0, ctx);
    }
    let hit = pass.result?;
    Some(HitTestResult {
        target: PublicTarget::from_box(dom, hit.entity)?,
        box_entity: hit.entity,
        point: hit.point,
    })
}

#[derive(Default)]
struct HitTestPass {
    result: Option<BoxHit>,
    /// The boxes around the current one that are broken over columns. Their matrices are not
    /// in [`TransformContext::cumulative`].
    columns: ColumnEffects,
    /// The boxes around the current one whose `overflow` clips the point away. They cut only
    /// what they contain (CSS 2 §11.1.1), so nothing is skipped before it has the point.
    missed: Vec<Entity>,
    /// Matrix before translating each moving scrollport's contents.
    scrolling: Vec<(Entity, [f64; 6])>,
}

impl HitTestPass {
    fn enter_scroll(&mut self, dom: &EcsDom, entity: Entity, outside: [f64; 6]) -> [f64; 6] {
        let Ok(scroll) = dom.world().get::<&elidex_ecs::ScrollState>(entity) else {
            return outside;
        };
        let offset = scroll.scroll_offset;
        if offset == Vector::<f32>::ZERO {
            return outside;
        }
        self.scrolling.push((entity, outside));
        mul_affine(
            outside,
            [1., 0., 0., 1., -f64::from(offset.x), -f64::from(offset.y)],
        )
    }
}

/// Walk the subtree of a child, under the matrices of its own column if the box is broken.
fn hit_test_subtree(
    dom: &EcsDom,
    entity: Entity,
    query: &HitTestQuery,
    pass: &mut HitTestPass,
    depth: u32,
    mut ctx: TransformContext,
) {
    if elidex_layout_block::helpers::is_text_node(dom, entity) {
        return;
    }
    // CSS 2 §11.1.1. Leave the same scrollports as painting before
    // applying the child's own effects, and restore them for its siblings.
    let mut keep = pass.scrolling.len();
    if keep != 0 {
        let position = dom
            .world()
            .get::<&ComputedStyle>(entity)
            .map_or(elidex_plugin::Position::Static, |s| s.position);
        if matches!(
            position,
            elidex_plugin::Position::Absolute | elidex_plugin::Position::Fixed
        ) {
            let mut inside = elidex_layout_block::helpers::BoxTree::nodes_inside_containing_box(
                dom, entity, position,
            );
            for &(port, outside) in pass.scrolling.iter().rev() {
                if !inside.any(|node| node == port) {
                    break;
                }
                ctx.cumulative = outside;
                keep -= 1;
            }
        }
    }
    let left = pass.scrolling.split_off(keep);
    hit_in_columns(dom, entity, query, pass, depth, ctx);
    pass.scrolling.truncate(keep);
    pass.scrolling.extend(left);
}

fn hit_in_columns(
    dom: &EcsDom,
    entity: Entity,
    query: &HitTestQuery,
    pass: &mut HitTestPass,
    depth: u32,
    mut ctx: TransformContext,
) {
    // The first column can be clipped or singular while a later line is
    // visible. Keep ancestor effects open for the lines and their children.
    let index = dom.inline_pieces(entity);
    let subject = (entity, index.as_ref());
    if !pass.columns.is_empty() && index.is_some() {
        let columns = Some((InColumns::Open, (ctx.cumulative, pass.missed.len())));
        return hit_test_box(dom, subject, query, pass, depth, ctx, columns);
    }
    let Some((part, columns)) = pass.columns.of_child(dom, entity) else {
        return;
    };
    let outside = ctx.cumulative;
    let missed = pass.missed.len();
    let Some(part) = part else {
        let columns = columns.map(|columns| (columns, (outside, missed)));
        return hit_test_box(dom, subject, query, pass, depth, ctx, columns);
    };
    // A fixed child has another point, but then none of these boxes contains it.
    let point = query.point_in(ctx.in_fixed);
    pass.missed.extend(part.clips_without(outside, point));
    ctx.cumulative = part.matrix(outside);
    ctx.perspective = part.child_perspective(&ctx.perspective);
    if part.is_open {
        let columns = columns.map(|columns| (columns, (outside, missed)));
        hit_test_box(dom, subject, query, pass, depth, ctx, columns);
        return pass.missed.truncate(missed);
    }
    let around = std::mem::take(&mut pass.columns);
    let columns = columns.map(|columns| (columns, (ctx.cumulative, pass.missed.len())));
    hit_test_box(dom, subject, query, pass, depth, ctx, columns);
    pass.columns = around;
    pass.missed.truncate(missed);
}

/// Column effects precede the subject's own transform. In columns its
/// descendants receive the latter through BoxEffects::open exactly once.
fn inline_hit(
    dom: &EcsDom,
    entity: Entity,
    index: &InlinePieces<'_>,
    pass: &mut HitTestPass,
    point: Point,
    ctx: &TransformContext,
    own: Option<(Rect, &ComputedStyle)>,
) -> Option<Point> {
    let mut hit = None;
    index.visit_until(|rect, part| {
        let mut matrix = ctx.cumulative;
        let mut perspective = ctx.perspective;
        if !pass.columns.is_empty() {
            let Some(effects) = pass.columns.of_part(dom, part) else {
                return false;
            };
            matrix = effects.matrix(matrix);
            perspective = effects.child_perspective(&perspective);
            let missed = pass.missed.len();
            pass.missed
                .extend(effects.clips_without(ctx.cumulative, point));
            let clipped = is_clipped(dom, entity, &pass.missed);
            pass.missed.truncate(missed);
            if clipped {
                return false;
            }
        }
        if let Some((area, style)) =
            own.filter(|(_, s)| s.has_transform || perspective.distance.is_some())
        {
            let Some(transform) = compute_element_transform(style, &area, &perspective) else {
                return false;
            };
            matrix = mul_affine(matrix, transform);
        }
        if let Some(local) = point_in_drawn(&rect, matrix, point) {
            hit = Some(local);
        }
        false
    });
    hit
}

/// Test a box, then its children. `in_columns` is `None` for a box that is in no column or
/// whole in one, else how it is in them, and the matrix and the number of missed clips
/// without those of `pass.columns`.
///
/// For stacking contexts, children are tested in layer order (Layer 2 through 7).
/// "Last hit wins" within each layer, and higher layers overwrite lower ones.
fn hit_test_box(
    dom: &EcsDom,
    (entity, index): (Entity, Option<&InlinePieces<'_>>),
    query: &HitTestQuery,
    pass: &mut HitTestPass,
    depth: u32,
    ctx: TransformContext,
    in_columns: Option<(InColumns, ([f64; 6], usize))>,
) {
    if depth >= elidex_layout_block::MAX_LAYOUT_DEPTH {
        return;
    }

    // Skip display:none subtrees.
    let style_opt = dom.world().get::<&ComputedStyle>(entity).ok();
    let display = style_opt.as_ref().map_or(Display::default(), |s| s.display);
    if display == Display::None {
        return;
    }

    // CSS Transforms L1 §2: a transform ancestor makes fixed behave like absolute.
    let transformable = style_opt
        .as_ref()
        .is_some_and(|style| elidex_layout_block::helpers::transformable_box(dom, entity, style));
    let has_transform = transformable && style_opt.as_ref().is_some_and(|s| s.has_transform);
    let child_in_transform = ctx.in_transform || has_transform;

    // Determine if this element is viewport-fixed (position:fixed with no transform ancestor).
    let is_this_fixed = style_opt
        .as_ref()
        .is_some_and(|s| s.position == elidex_plugin::Position::Fixed);
    let effective_fixed = ctx.in_fixed || (is_this_fixed && !ctx.in_transform);

    let layout_box_opt = dom.world().get::<&LayoutBox>(entity).ok();
    let border_box = layout_box_opt.as_ref().map(|lb| lb.border_box());
    let box_and_style = border_box.zip(style_opt.as_deref());
    let transform_box = box_and_style.filter(|_| transformable);
    let clip = layout_box_opt.as_ref().zip(style_opt.as_deref());
    let clip = clip.and_then(|(lb, style)| overflow_clip(style, lb.padding_box()));

    let point = query.point_in(effective_fixed);
    let mut child_cumulative = ctx.cumulative;
    let mut effects = None;
    let outside = in_columns.as_ref().map(|(_, outside)| *outside);
    let local = if let (Some((InColumns::Broken(fragments), (outside, _))), Some((_, style))) =
        (in_columns, box_and_style)
    {
        // A box that is broken over columns is hit in each fragment (css-break-3 §5.5).
        let (outer, perspective) = (&pass.columns, &ctx.perspective);
        let broken = BoxEffects::broken(dom, entity, style, &fragments, outer, perspective);
        let broken = effects.insert(broken);
        broken.hit_point(&fragments, outer, outside, point)
    } else {
        if index.is_none() || outside.is_none() {
            if let Some((area, style)) = transform_box
                .filter(|(_, style)| style.has_transform || ctx.perspective.distance.is_some())
            {
                let affine = compute_element_transform(style, &area, &ctx.perspective);
                // backface-hidden and facing away — skip subtree
                let Some(affine) = affine else { return };
                child_cumulative = mul_affine(ctx.cumulative, affine);
            }
        }
        if let Some(index) = index {
            inline_hit(dom, entity, index, pass, point, &ctx, transform_box)
        } else {
            // Invert the transform once. A multi-line inline can have gaps in
            // the union of its line fragments (CSS 2 §9.5, CSSOM View §6).
            border_box
                .and_then(|area| point_in_drawn(&area, child_cumulative, point))
                .filter(|local| {
                    dom.output::<elidex_plugin::InlineClientRects>(entity)
                        .is_none_or(|rects| rects.0.iter().any(|rect| rect.contains(*local)))
                })
        }
    };
    if let Some((matrix, _)) = outside {
        // Without fragments its content can be in other columns than the box.
        let open = || BoxEffects::open(entity, transform_box, &ctx.perspective).clipped(clip);
        effects.get_or_insert_with(open);
        child_cumulative = matrix;
    }
    if let Some(point) = local.filter(|_| {
        can_be_hit(style_opt.as_deref())
            && !is_clipped(dom, entity, &pass.missed)
            && !(is_table_row_track(display) && cell_is_hit(dom, entity, pass))
    }) {
        pass.result = Some(BoxHit { entity, point });
    }
    let around = outside.map_or(pass.missed.len(), |(_, missed)| missed);
    pass.missed.truncate(around);
    // The clips of a box in columns are among its effects.
    if outside.is_none() && is_clipped_away(clip, child_cumulative, point) {
        pass.missed.push(entity);
    }

    if clip.is_some() {
        child_cumulative = pass.enter_scroll(dom, entity, child_cumulative);
    }
    let child_ctx = TransformContext {
        cumulative: child_cumulative,
        perspective: transform_box.map_or(Perspective::default(), |(area, style)| {
            resolve_child_perspective(style, &area)
        }),
        in_fixed: effective_fixed,
        in_transform: child_in_transform,
    };

    // Determine if this element is a stacking context.
    let is_sc = style_opt
        .as_ref()
        .is_some_and(|s| s.creates_stacking_context(|| transformable))
        || dom.get_parent(entity).is_none();

    let pushed = effects.is_some_and(|effects| pass.columns.push(effects));
    if is_sc {
        hit_test_sc_layers(dom, entity, query, pass, depth, child_ctx);
    } else {
        hit_test_non_sc(dom, entity, query, pass, depth, child_ctx);
    }
    if pushed {
        pass.columns.pop();
    }
    pass.missed.truncate(around);
}

/// Whether one of the boxes that clip the point away contains `entity`.
fn is_clipped(dom: &EcsDom, entity: Entity, missed: &[Entity]) -> bool {
    !missed.is_empty()
        && elidex_layout_block::helpers::BoxTree::containing_nodes(dom, entity)
            .any(|node| missed.contains(&node))
}

/// Whether a box with this style takes hits. An invisible one does not (CSS Display 4 §6),
/// and CSS UI 4 §6.2 excludes only this box. Descendants can override both properties.
/// CSS UI 4 §6.2 leaves SVG keywords undefined outside SVG. Elidex uses
/// normal box hits for every value except none. SVG fill, stroke and
/// visibility exceptions belong to #11-svg-layout-model.
fn can_be_hit(style: Option<&ComputedStyle>) -> bool {
    style.is_none_or(|style| {
        style.visibility == Visibility::Visible
            && style.pointer_events != elidex_plugin::PointerEvents::None
    })
}

/// Whether the hit so far is in a cell of the table that `track`, a row or a row group,
/// is in. A cell that spans into a later row lies over that row, although the row comes
/// after it in the tree: rows draw nothing themselves (CSS Tables 3 §5.3.2).
fn cell_is_hit(dom: &EcsDom, track: Entity, pass: &HitTestPass) -> bool {
    // The nearest cell and table around an entity.
    let cell_and_table = |entity: Entity| {
        let mut cell = None;
        let mut current = Some(entity);
        while let Some(entity) = current {
            match elidex_layout_block::try_get_style(dom, entity).map(|s| s.display) {
                Some(Display::TableCell) => cell = Some(entity),
                Some(Display::Table | Display::InlineTable) => return Some((cell, entity)),
                _ => {}
            }
            current = dom.flat_tree_parent(entity);
        }
        None
    };
    let Some((_, table)) = cell_and_table(track) else {
        return false;
    };
    let mut current = pass.result.map(|hit| hit.entity);
    while let Some((cell, around)) = current.and_then(cell_and_table) {
        if around == table {
            return cell.is_some();
        }
        // The hit is in a table inside a cell.
        current = dom.flat_tree_parent(around);
    }
    false
}

/// Hit test children in stacking context layer order.
fn hit_test_sc_layers(
    dom: &EcsDom,
    entity: Entity,
    query: &HitTestQuery,
    pass: &mut HitTestPass,
    depth: u32,
    ctx: TransformContext,
) {
    let children = elidex_layout_block::paint_order::paint_children(dom, entity);
    let parent_display = elidex_layout_block::try_get_style(dom, entity).map(|s| s.display);
    let layers = collect_sc_participants(dom, &children, parent_display);

    let child_context = |child| TransformContext {
        perspective: perspective_for_child(dom, entity, child, ctx.perspective),
        ..ctx
    };
    // Layer 2: negative z (z ascending → last wins for same z).
    for &child in &layers.negative_z {
        hit_test_subtree(dom, child, query, pass, depth + 1, child_context(child));
    }
    // Layer 3: in-flow blocks.
    for &child in &layers.in_flow_blocks {
        hit_test_subtree(dom, child, query, pass, depth + 1, child_context(child));
    }
    // Layer 4: floats.
    for &child in &layers.floats {
        hit_test_subtree(dom, child, query, pass, depth + 1, child_context(child));
    }
    // Layer 5: inline (DOM order, non-positioned).
    for &child in &children {
        if !is_positioned(dom, child) && !is_block_or_float(dom, child) {
            hit_test_subtree(dom, child, query, pass, depth + 1, child_context(child));
        }
    }
    // Layer 6: collection already interleaves auto and zero in box order.
    for &child in &layers.layer6 {
        hit_test_subtree(dom, child, query, pass, depth + 1, child_context(child));
    }
    // Layer 7: positive z (z ascending).
    for &child in &layers.positive_z {
        hit_test_subtree(dom, child, query, pass, depth + 1, child_context(child));
    }
}

/// Hit test children of a non-SC element (DOM order, skip positioned).
fn hit_test_non_sc(
    dom: &EcsDom,
    entity: Entity,
    query: &HitTestQuery,
    pass: &mut HitTestPass,
    depth: u32,
    ctx: TransformContext,
) {
    let children = elidex_layout_block::composed_children_flat(dom, entity);
    for child in children {
        if is_positioned(dom, child) {
            continue;
        }
        hit_test_subtree(dom, child, query, pass, depth + 1, ctx);
    }
}

fn is_block_or_float(dom: &EcsDom, entity: Entity) -> bool {
    dom.world().get::<&ComputedStyle>(entity).is_ok_and(|s| {
        elidex_layout_block::block::is_block_level(s.display)
            || s.float != elidex_plugin::Float::None
    })
}

#[cfg(test)]
#[path = "hit_test_point_tests.rs"]
mod point_tests;

#[cfg(test)]
mod tests;
