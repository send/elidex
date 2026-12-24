//! Hit testing: find which DOM element is at a given viewport coordinate.
//!
//! Uses stacking context layer order (CSS 2.1 Appendix E) so that
//! higher z-index elements are hit first. Within each layer,
//! later DOM-order entities win (painter's order = front-most).

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::column_effects::{is_drawn_over, BoxEffects, ColumnEffects, InColumns};
use elidex_layout_block::paint_order::{collect_sc_participants, is_positioned};
use elidex_layout_block::table_parts::is_table_row_track;
use elidex_plugin::transform_math::{
    compute_element_transform, mul_affine, resolve_child_perspective, Perspective, IDENTITY,
};
use elidex_plugin::{ComputedStyle, Display, LayoutBox, Point, Vector, Visibility};

/// Result of a hit test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HitTestResult {
    /// The entity at the hit point (front-most in painter's order).
    pub entity: Entity,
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
    pass.result
}

#[derive(Default)]
struct HitTestPass {
    result: Option<HitTestResult>,
    /// The boxes around the current one that are broken over columns. Their matrices are not
    /// in [`TransformContext::cumulative`].
    columns: ColumnEffects,
}

/// Walk the subtree of a child. If the current box is broken over columns, the child is under
/// the matrices of its own column.
fn hit_test_subtree(
    dom: &EcsDom,
    entity: Entity,
    query: &HitTestQuery,
    pass: &mut HitTestPass,
    depth: u32,
    mut ctx: TransformContext,
) {
    let Some((part, columns)) = pass.columns.of_child(dom, entity) else {
        return;
    };
    let outside = ctx.cumulative;
    let Some(part) = part else {
        let columns = columns.map(|columns| (columns, outside));
        return hit_test_box(dom, entity, query, pass, depth, ctx, columns);
    };
    ctx.cumulative = part.matrix(outside);
    ctx.perspective = part.perspective;
    if part.is_open {
        let columns = columns.map(|columns| (columns, outside));
        return hit_test_box(dom, entity, query, pass, depth, ctx, columns);
    }
    let around = std::mem::take(&mut pass.columns);
    let columns = columns.map(|columns| (columns, ctx.cumulative));
    hit_test_box(dom, entity, query, pass, depth, ctx, columns);
    pass.columns = around;
}

/// Test a box, then its children. `in_columns` is `None` for a box that is in no column or
/// whole in one, else how it is in them, and the matrix without those of `pass.columns`.
///
/// For stacking contexts, children are tested in layer order (Layer 2 through 7).
/// "Last hit wins" within each layer, and higher layers overwrite lower ones.
fn hit_test_box(
    dom: &EcsDom,
    entity: Entity,
    query: &HitTestQuery,
    pass: &mut HitTestPass,
    depth: u32,
    ctx: TransformContext,
    in_columns: Option<(InColumns, [f64; 6])>,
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
    let has_transform = style_opt.as_ref().is_some_and(|s| s.has_transform);
    let child_in_transform = ctx.in_transform || has_transform;

    // Determine if this element is viewport-fixed (position:fixed with no transform ancestor).
    let is_this_fixed = style_opt
        .as_ref()
        .is_some_and(|s| s.position == elidex_plugin::Position::Fixed);
    let effective_fixed = ctx.in_fixed || (is_this_fixed && !ctx.in_transform);

    let layout_box_opt = dom.world().get::<&LayoutBox>(entity).ok();
    let border_box = layout_box_opt.as_ref().map(|lb| lb.border_box());
    let box_and_style = border_box.zip(style_opt.as_deref());

    // Fixed elements use viewport coordinates; others use scrolled coordinates.
    let point = if effective_fixed {
        query.point
    } else {
        query.point + query.scroll
    };
    let mut child_cumulative = ctx.cumulative;
    let mut effects = None;
    let outside = in_columns.as_ref().map(|(_, outside)| *outside);
    let is_hit = match (in_columns, box_and_style) {
        // A box that is broken over columns is hit in each fragment (css-break-3 §5.5).
        (Some((InColumns::Broken(fragments), outside)), Some((area, style))) => {
            let (outer, perspective) = (&pass.columns, &ctx.perspective);
            let broken = BoxEffects::broken(entity, style, area, &fragments, outer, perspective);
            let broken = effects.insert(broken);
            broken.is_hit(&fragments, outer, outside, point)
        }
        _ => {
            if let Some((area, style)) = box_and_style
                .filter(|(_, style)| style.has_transform || ctx.perspective.distance.is_some())
            {
                let affine = compute_element_transform(style, &area, &ctx.perspective);
                // backface-hidden and facing away — skip subtree
                let Some(affine) = affine else { return };
                child_cumulative = mul_affine(ctx.cumulative, affine);
            }
            border_box.is_some_and(|area| is_drawn_over(&area, child_cumulative, point))
        }
    };
    if let Some(outside) = outside {
        // Without fragments its content can be in other columns than the box.
        effects.get_or_insert_with(|| BoxEffects::open(entity, box_and_style, &ctx.perspective));
        child_cumulative = outside;
    }
    if is_hit
        && can_be_hit(style_opt.as_deref())
        && !(is_table_row_track(display) && cell_is_hit(dom, entity, pass))
    {
        pass.result = Some(HitTestResult { entity });
    }

    let child_ctx = TransformContext {
        cumulative: child_cumulative,
        perspective: box_and_style.map_or(Perspective::default(), |(area, style)| {
            resolve_child_perspective(style, &area)
        }),
        in_fixed: effective_fixed,
        in_transform: child_in_transform,
    };

    // Determine if this element is a stacking context.
    let is_sc = style_opt
        .as_ref()
        .is_some_and(|s| s.creates_stacking_context())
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
#[allow(clippy::similar_names)] // layer6 vs layers — intentional CSS layer numbering
fn hit_test_sc_layers(
    dom: &EcsDom,
    entity: Entity,
    query: &HitTestQuery,
    pass: &mut HitTestPass,
    depth: u32,
    ctx: TransformContext,
) {
    let children = dom.composed_children(entity);
    let children = elidex_layout_block::flatten_contents(dom, &children);
    let parent_display = elidex_layout_block::try_get_style(dom, entity).map(|s| s.display);
    let layers = collect_sc_participants(dom, &children, parent_display);

    // Layer 2: negative z (z ascending → last wins for same z).
    for &child in &layers.negative_z {
        hit_test_subtree(dom, child, query, pass, depth + 1, ctx);
    }
    // Layer 3: in-flow blocks.
    for &child in &layers.in_flow_blocks {
        hit_test_subtree(dom, child, query, pass, depth + 1, ctx);
    }
    // Layer 4: floats.
    for &child in &layers.floats {
        hit_test_subtree(dom, child, query, pass, depth + 1, ctx);
    }
    // Layer 5: inline (DOM order, non-positioned).
    for &child in &layers.all_children {
        if !is_positioned(dom, child) && !is_block_or_float(dom, child) {
            hit_test_subtree(dom, child, query, pass, depth + 1, ctx);
        }
    }
    // Layer 6: positioned auto + z:0 (DOM order interleave).
    let mut layer6: Vec<Entity> = layers
        .positioned_auto
        .iter()
        .chain(layers.zero_z.iter())
        .copied()
        .collect();
    layer6.sort_by(|&a, &b| dom.tree_order_cmp(a, b));
    for &child in &layer6 {
        hit_test_subtree(dom, child, query, pass, depth + 1, ctx);
    }
    // Layer 7: positive z (z ascending).
    for &child in &layers.positive_z {
        hit_test_subtree(dom, child, query, pass, depth + 1, ctx);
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
    let children = dom.composed_children(entity);
    let children = elidex_layout_block::flatten_contents(dom, &children);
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
mod tests {
    use super::*;
    use elidex_ecs::Attributes;
    use elidex_plugin::{EdgeSizes, Position, Rect};

    fn elem(dom: &mut EcsDom, tag: &str) -> Entity {
        dom.create_element_ownerless_fixture(tag, Attributes::default())
    }

    fn set_layout(dom: &mut EcsDom, entity: Entity, x: f32, y: f32, w: f32, h: f32) {
        let lb = LayoutBox {
            content: Rect::new(x, y, w, h),
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(entity, lb);
    }

    fn set_style(dom: &mut EcsDom, entity: Entity, display: Display) {
        let style = ComputedStyle {
            display,
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(entity, style);
    }

    #[test]
    fn empty_dom_returns_none() {
        let dom = EcsDom::new();
        assert_eq!(hit_test(&dom, Point::new(100.0, 100.0)), None);
    }

    #[test]
    fn miss_returns_none() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(doc, e);
        set_layout(&mut dom, e, 0.0, 0.0, 100.0, 100.0);
        // Click outside the box.
        assert_eq!(hit_test(&dom, Point::new(200.0, 200.0)), None);
    }

    #[test]
    fn single_box_hit() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(doc, e);
        set_layout(&mut dom, e, 10.0, 10.0, 100.0, 50.0);
        let result = hit_test(&dom, Point::new(50.0, 30.0));
        assert_eq!(result, Some(HitTestResult { entity: e }));
    }

    #[test]
    fn nested_returns_innermost() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let outer = elem(&mut dom, "div");
        let _ = dom.append_child(doc, outer);
        let inner = elem(&mut dom, "span");
        let _ = dom.append_child(outer, inner);

        set_layout(&mut dom, outer, 0.0, 0.0, 200.0, 200.0);
        set_layout(&mut dom, inner, 50.0, 50.0, 50.0, 50.0);

        // Click inside inner.
        let result = hit_test(&dom, Point::new(60.0, 60.0));
        assert_eq!(result, Some(HitTestResult { entity: inner }));

        // Click outside inner but inside outer.
        let result = hit_test(&dom, Point::new(10.0, 10.0));
        assert_eq!(result, Some(HitTestResult { entity: outer }));
    }

    #[test]
    fn siblings_later_wins() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let parent = elem(&mut dom, "div");
        let _ = dom.append_child(doc, parent);
        let a = elem(&mut dom, "span");
        let b = elem(&mut dom, "span");
        let _ = dom.append_child(parent, a);
        let _ = dom.append_child(parent, b);

        // Overlapping boxes — b is later in tree order so it wins.
        set_layout(&mut dom, parent, 0.0, 0.0, 200.0, 200.0);
        set_layout(&mut dom, a, 0.0, 0.0, 100.0, 100.0);
        set_layout(&mut dom, b, 50.0, 50.0, 100.0, 100.0);

        let result = hit_test(&dom, Point::new(75.0, 75.0));
        assert_eq!(result, Some(HitTestResult { entity: b }));
    }

    #[test]
    fn display_none_skipped() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let parent = elem(&mut dom, "div");
        let _ = dom.append_child(doc, parent);
        let hidden = elem(&mut dom, "span");
        let _ = dom.append_child(parent, hidden);

        set_layout(&mut dom, parent, 0.0, 0.0, 200.0, 200.0);
        set_layout(&mut dom, hidden, 0.0, 0.0, 200.0, 200.0);
        set_style(&mut dom, hidden, Display::None);

        // Hidden element should be skipped — parent wins.
        let result = hit_test(&dom, Point::new(50.0, 50.0));
        assert_eq!(result, Some(HitTestResult { entity: parent }));
    }

    #[test]
    fn edge_exact_hit() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(doc, e);
        set_layout(&mut dom, e, 10.0, 10.0, 100.0, 50.0);

        // Exactly at top-left corner.
        assert_eq!(
            hit_test(&dom, Point::new(10.0, 10.0)),
            Some(HitTestResult { entity: e })
        );
        // Exactly at bottom-right (exclusive) — miss.
        assert_eq!(hit_test(&dom, Point::new(110.0, 60.0)), None);
        // Just inside bottom-right.
        assert_eq!(
            hit_test(&dom, Point::new(109.99, 59.99)),
            Some(HitTestResult { entity: e })
        );
    }

    #[test]
    fn zero_size_box_no_hit() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(doc, e);
        set_layout(&mut dom, e, 50.0, 50.0, 0.0, 0.0);
        assert_eq!(hit_test(&dom, Point::new(50.0, 50.0)), None);
    }

    /// An element with a box and a `visibility`.
    fn boxed(dom: &mut EcsDom, parent: Entity, rect: Rect, visibility: Visibility) -> Entity {
        let e = elem(dom, "div");
        let _ = dom.append_child(parent, e);
        let style = ComputedStyle {
            display: Display::Block,
            visibility,
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(e, style);
        set_layout(
            dom,
            e,
            rect.origin.x,
            rect.origin.y,
            rect.size.width,
            rect.size.height,
        );
        e
    }

    #[test]
    fn invisible_box_no_hit() {
        for visibility in [Visibility::Hidden, Visibility::Collapse] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
            let behind = boxed(&mut dom, doc, rect, Visibility::Visible);
            let _invisible = boxed(&mut dom, doc, rect, visibility);
            let hit = hit_test(&dom, Point::new(50.0, 50.0));
            assert_eq!(hit, Some(HitTestResult { entity: behind }));
        }
    }

    #[test]
    fn visible_child_of_invisible_box_hit() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let outer = Rect::new(0.0, 0.0, 100.0, 100.0);
        let inner = Rect::new(20.0, 20.0, 20.0, 20.0);
        let behind = boxed(&mut dom, doc, outer, Visibility::Visible);
        let hidden = boxed(&mut dom, doc, outer, Visibility::Hidden);
        let child = boxed(&mut dom, hidden, inner, Visibility::Visible);
        let hit = |x, y| hit_test(&dom, Point::new(x, y)).map(|hit| hit.entity);
        assert_eq!(hit(30.0, 30.0), Some(child));
        assert_eq!(hit(60.0, 60.0), Some(behind));
    }

    /// Each box counts by its own value.
    #[test]
    fn invisible_child_of_visible_box_no_hit() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
        let parent = boxed(&mut dom, doc, rect, Visibility::Visible);
        let _child = boxed(&mut dom, parent, rect, Visibility::Hidden);
        let hit = hit_test(&dom, Point::new(50.0, 50.0));
        assert_eq!(hit, Some(HitTestResult { entity: parent }));
    }

    /// An inline box with text, and a replaced box, in a line of a visible block.
    #[test]
    fn invisible_inline_and_replaced_box_no_hit() {
        for (tag, visibility) in [
            ("span", Visibility::Visible),
            ("span", Visibility::Hidden),
            ("iframe", Visibility::Visible),
            ("iframe", Visibility::Hidden),
        ] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let fonts = ["Arial", "Helvetica", "Liberation Sans", "DejaVu Sans"];
            let style = |display, visibility| ComputedStyle {
                display,
                visibility,
                font_family: fonts.iter().map(|&f| f.to_string()).collect(),
                ..Default::default()
            };
            let block = elem(&mut dom, "div");
            assert!(dom.append_child(doc, block));
            let _ = dom
                .world_mut()
                .insert_one(block, style(Display::Block, Visibility::Visible));
            let inline = elem(&mut dom, tag);
            assert!(dom.append_child(block, inline));
            let _ = dom
                .world_mut()
                .insert_one(inline, style(Display::Inline, visibility));
            if tag == "iframe" {
                let data = elidex_ecs::IframeData::default();
                let _ = dom.world_mut().insert_one(inline, data);
            } else {
                let text = dom.create_text_ownerless_fixture("some text");
                assert!(dom.append_child(inline, text));
            }
            let viewport = elidex_plugin::Size::new(800.0, 600.0);
            crate::layout_tree(&mut dom, viewport, &elidex_text::FontDatabase::new());

            let bb = dom.world().get::<&LayoutBox>(inline).unwrap().border_box();
            assert!(
                bb.size.width > 10.0 && bb.size.height > 5.0,
                "{tag}: {bb:?}"
            );
            let entity = if visibility == Visibility::Visible {
                inline
            } else {
                block
            };
            let hit = hit_test(&dom, bb.center());
            assert_eq!(hit, Some(HitTestResult { entity }), "{tag} {visibility:?}");
        }
    }

    #[test]
    fn deep_nesting() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut parent = elem(&mut dom, "div");
        let _ = dom.append_child(doc, parent);
        set_layout(&mut dom, parent, 0.0, 0.0, 500.0, 500.0);
        let root = parent;

        let mut deepest = parent;
        for i in 0..10 {
            let child = elem(&mut dom, "div");
            let _ = dom.append_child(parent, child);

            #[allow(clippy::cast_precision_loss)]
            let offset = (i + 1) as f32 * 10.0;
            set_layout(
                &mut dom,
                child,
                offset,
                offset,
                500.0 - offset * 2.0,
                500.0 - offset * 2.0,
            );
            parent = child;
            deepest = child;
        }
        let _ = root;

        let result = hit_test(&dom, Point::new(250.0, 250.0));
        assert_eq!(result, Some(HitTestResult { entity: deepest }));
    }

    #[test]
    fn with_padding_and_border() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(doc, e);
        let lb = LayoutBox {
            content: Rect::new(20.0, 20.0, 60.0, 60.0),
            padding: EdgeSizes::uniform(5.0),
            border: EdgeSizes::uniform(5.0),
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(e, lb);

        // Border box: x=10, y=10, w=80, h=80 → [10,90) × [10,90).
        assert_eq!(
            hit_test(&dom, Point::new(10.0, 10.0)),
            Some(HitTestResult { entity: e })
        );
        assert_eq!(hit_test(&dom, Point::new(9.0, 9.0)), None);
    }

    #[test]
    fn nan_returns_none() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(doc, e);
        set_layout(&mut dom, e, 0.0, 0.0, 100.0, 100.0);

        assert_eq!(hit_test(&dom, Point::new(f32::NAN, 50.0)), None);
        assert_eq!(hit_test(&dom, Point::new(50.0, f32::NAN)), None);
        assert_eq!(hit_test(&dom, Point::new(f32::INFINITY, 50.0)), None);
    }

    #[test]
    fn scroll_offset_shifts_hit() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(doc, e);
        // Element at (100, 100, 50, 50) in layout space.
        set_layout(&mut dom, e, 100.0, 100.0, 50.0, 50.0);

        // Without scroll, clicking (110, 110) hits.
        assert!(hit_test(&dom, Point::new(110.0, 110.0)).is_some());

        // With scroll_y=80, viewport (30, 30) maps to layout (30+0, 30+80) = (30, 110).
        // That misses the element at x=100.
        assert!(hit_test_with_scroll(
            &dom,
            &HitTestQuery {
                point: Point::new(30.0, 30.0),
                scroll: Vector::new(0.0, 80.0)
            }
        )
        .is_none());

        // With scroll_y=80, viewport (110, 20) maps to layout (110, 100) → hit.
        assert_eq!(
            hit_test_with_scroll(
                &dom,
                &HitTestQuery {
                    point: Point::new(110.0, 20.0),
                    scroll: Vector::new(0.0, 80.0)
                }
            ),
            Some(HitTestResult { entity: e })
        );
    }

    #[test]
    fn scroll_offset_misses() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(doc, e);
        set_layout(&mut dom, e, 0.0, 0.0, 100.0, 100.0);

        // Without scroll, (50, 50) hits.
        assert!(hit_test(&dom, Point::new(50.0, 50.0)).is_some());

        // With scroll_y=200, viewport (50, 50) maps to layout (50, 250) → miss.
        assert!(hit_test_with_scroll(
            &dom,
            &HitTestQuery {
                point: Point::new(50.0, 50.0),
                scroll: Vector::new(0.0, 200.0)
            }
        )
        .is_none());
    }

    #[test]
    fn fixed_ignores_scroll() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let parent = elem(&mut dom, "div");
        let _ = dom.append_child(doc, parent);
        set_layout(&mut dom, parent, 0.0, 0.0, 1000.0, 2000.0);
        let _ = dom.world_mut().insert_one(
            parent,
            ComputedStyle {
                display: Display::Block,
                ..Default::default()
            },
        );

        let fixed = elem(&mut dom, "div");
        let _ = dom.append_child(parent, fixed);
        set_layout(&mut dom, fixed, 0.0, 0.0, 100.0, 50.0);
        let _ = dom.world_mut().insert_one(
            fixed,
            ComputedStyle {
                display: Display::Block,
                position: Position::Fixed,
                z_index: Some(0),
                ..Default::default()
            },
        );

        // Fixed element at (0,0,100,50) should be hit at viewport (50, 25)
        // regardless of scroll offset.
        assert_eq!(
            hit_test_with_scroll(
                &dom,
                &HitTestQuery {
                    point: Point::new(50.0, 25.0),
                    scroll: Vector::new(0.0, 500.0)
                }
            ),
            Some(HitTestResult { entity: fixed })
        );
    }

    #[test]
    fn fixed_inside_transform_scrolls() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let parent = elem(&mut dom, "div");
        let _ = dom.append_child(doc, parent);
        set_layout(&mut dom, parent, 0.0, 0.0, 1000.0, 2000.0);
        let _ = dom.world_mut().insert_one(
            parent,
            ComputedStyle {
                display: Display::Block,
                has_transform: true, // transform ancestor
                ..Default::default()
            },
        );

        let fixed = elem(&mut dom, "div");
        let _ = dom.append_child(parent, fixed);
        set_layout(&mut dom, fixed, 0.0, 0.0, 100.0, 50.0);
        let _ = dom.world_mut().insert_one(
            fixed,
            ComputedStyle {
                display: Display::Block,
                position: Position::Fixed,
                ..Default::default()
            },
        );

        // Fixed inside transform → behaves like absolute → scroll applies.
        // With scroll_y=200, viewport (50, 25) maps to layout (50, 225).
        // The fixed child at (0,0,100,50) is missed; parent (1000x2000) is hit.
        let result = hit_test_with_scroll(
            &dom,
            &HitTestQuery {
                point: Point::new(50.0, 25.0),
                scroll: Vector::new(0.0, 200.0),
            },
        );
        assert_eq!(result, Some(HitTestResult { entity: parent }));

        // Without scroll, (50, 25) hits the fixed child (front-most).
        let result = hit_test_with_scroll(
            &dom,
            &HitTestQuery {
                point: Point::new(50.0, 25.0),
                scroll: Vector::<f32>::ZERO,
            },
        );
        assert_eq!(result, Some(HitTestResult { entity: fixed }));
    }

    #[test]
    fn backward_compat_hit_test() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(doc, e);
        set_layout(&mut dom, e, 10.0, 10.0, 100.0, 50.0);

        // hit_test() should give same result as hit_test_with_scroll(0,0).
        let r1 = hit_test(&dom, Point::new(50.0, 30.0));
        let r2 = hit_test_with_scroll(
            &dom,
            &HitTestQuery {
                point: Point::new(50.0, 30.0),
                scroll: Vector::<f32>::ZERO,
            },
        );
        assert_eq!(r1, r2);
    }

    #[test]
    fn negative_scroll_offset_clamps_hit() {
        // Negative scroll offsets (after clamping, should be 0) — verify hit test
        // still works correctly even if a negative value slips through.
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(doc, e);
        set_layout(&mut dom, e, 0.0, 0.0, 100.0, 50.0);

        // With negative scroll (-10, -10), viewport (50, 25) maps to (40, 15).
        // Element at (0,0,100,50) still contains (40, 15) → hit.
        assert_eq!(
            hit_test_with_scroll(
                &dom,
                &HitTestQuery {
                    point: Point::new(50.0, 25.0),
                    scroll: Vector::new(-10.0, -10.0),
                }
            ),
            Some(HitTestResult { entity: e })
        );
    }

    #[test]
    fn very_large_scroll_offset_misses() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(doc, e);
        set_layout(&mut dom, e, 0.0, 0.0, 100.0, 50.0);

        // Huge scroll offset pushes the test point far beyond the element.
        assert!(hit_test_with_scroll(
            &dom,
            &HitTestQuery {
                point: Point::new(50.0, 25.0),
                scroll: Vector::new(100_000.0, 100_000.0),
            }
        )
        .is_none());
    }

    #[test]
    fn multiple_fixed_elements_z_order_with_scroll() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let parent = elem(&mut dom, "div");
        let _ = dom.append_child(doc, parent);
        set_layout(&mut dom, parent, 0.0, 0.0, 1000.0, 2000.0);
        let _ = dom.world_mut().insert_one(
            parent,
            ComputedStyle {
                display: Display::Block,
                ..Default::default()
            },
        );

        // Two overlapping fixed elements with different z-index.
        let low_z = elem(&mut dom, "div");
        let _ = dom.append_child(parent, low_z);
        set_layout(&mut dom, low_z, 0.0, 0.0, 100.0, 50.0);
        let _ = dom.world_mut().insert_one(
            low_z,
            ComputedStyle {
                display: Display::Block,
                position: Position::Fixed,
                z_index: Some(1),
                ..Default::default()
            },
        );

        let high_z = elem(&mut dom, "div");
        let _ = dom.append_child(parent, high_z);
        set_layout(&mut dom, high_z, 0.0, 0.0, 100.0, 50.0);
        let _ = dom.world_mut().insert_one(
            high_z,
            ComputedStyle {
                display: Display::Block,
                position: Position::Fixed,
                z_index: Some(5),
                ..Default::default()
            },
        );

        // Higher z-index fixed element wins, regardless of scroll.
        let result = hit_test_with_scroll(
            &dom,
            &HitTestQuery {
                point: Point::new(50.0, 25.0),
                scroll: Vector::new(0.0, 800.0),
            },
        );
        assert_eq!(result, Some(HitTestResult { entity: high_z }));
    }

    #[test]
    fn z_hit_test_respects_order() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let parent = elem(&mut dom, "div");
        let _ = dom.append_child(doc, parent);
        set_layout(&mut dom, parent, 0.0, 0.0, 200.0, 200.0);
        let _ = dom.world_mut().insert_one(
            parent,
            ComputedStyle {
                display: Display::Block,
                z_index: Some(0),
                position: Position::Relative,
                ..Default::default()
            },
        );

        // low-z child (z:1) placed first in DOM
        let low = elem(&mut dom, "div");
        let _ = dom.append_child(parent, low);
        set_layout(&mut dom, low, 0.0, 0.0, 100.0, 100.0);
        let _ = dom.world_mut().insert_one(
            low,
            ComputedStyle {
                display: Display::Block,
                position: Position::Absolute,
                z_index: Some(1),
                ..Default::default()
            },
        );

        // high-z child (z:5) placed second but overlapping
        let high = elem(&mut dom, "div");
        let _ = dom.append_child(parent, high);
        set_layout(&mut dom, high, 0.0, 0.0, 100.0, 100.0);
        let _ = dom.world_mut().insert_one(
            high,
            ComputedStyle {
                display: Display::Block,
                position: Position::Absolute,
                z_index: Some(5),
                ..Default::default()
            },
        );

        // high-z should win
        let result = hit_test(&dom, Point::new(50.0, 50.0));
        assert_eq!(result, Some(HitTestResult { entity: high }));
    }
}
