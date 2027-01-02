//! CSSOM View §6. Refresh boxes after a deferred style read, otherwise
//! use the last completed screen layout
//! (#11-forced-style-layout-flush-on-script-read). Layout supplies the
//! fragments: #11-split-inline-block-range-not-in-union,
//! #11-nested-inline-has-no-fragment, #11-inline-fragments-stop-at-first-column,
//! #11-table-caption-inside-grid-box and #11-svg-layout-model still limit them.
use elidex_ecs::{EcsDom, Entity};
use elidex_form_core::BoxTree;
use elidex_plugin::transform_math::apply_affine;
use elidex_plugin::{BoxModel, InlineClientRects, JsValue, Point, Rect};
use elidex_script_session::{DomApiError, DomApiHandler, SessionCore};

/// A viewport rectangle in CSS pixels: x, y, width, height.
type ClientRect = [f64; 4];

// Keep translation separate until the union: at 1e20 even successive
// line origins would round to the same viewport coordinate.
type Fragment = (ClientRect, [f64; 2]);

fn translate(([x, y, w, h], [dx, dy]): Fragment) -> ClientRect {
    [x + dx, y + dy, w, h]
}

fn project(matrix: &[f64; 6], rect: Rect) -> Fragment {
    // Project the two edge vectors separately. Computing a span from
    // translated endpoints loses small sizes at large viewport offsets.
    let [a, b, c, d, tx, ty] = *matrix;
    let Point { x, y } = apply_affine(&[a, b, c, d, 0., 0.], rect.origin.to_f64());
    let (source_width, source_height) = (f64::from(rect.size.width), f64::from(rect.size.height));
    let span = |origin: f64, first: f64, second: f64| {
        let low = first.min(0.) + second.min(0.);
        (origin + low, first.abs() + second.abs())
    };
    let (left, width) = span(x, a * source_width, c * source_height);
    let (top, height) = span(y, b * source_width, d * source_height);
    ([left, top, width, height], [tx, ty])
}

fn client_rects(dom: &EcsDom, entity: Entity, stop: Option<Entity>) -> Vec<Fragment> {
    let Some(screen) = dom.screen_geometry() else {
        return Vec::new();
    };
    let map = |rect, column| {
        project(
            &BoxTree::part_transform(
                &screen,
                entity,
                rect,
                column,
                elidex_ecs::column::ColumnPart::Node(entity),
                stop,
            ),
            rect,
        )
    };
    let mut pieces = Vec::new();
    if dom.visit_inline_pieces(entity, None, |rect, part| {
        let matrix = BoxTree::part_transform(&screen, entity, rect, None, part, stop);
        pieces.push(project(&matrix, rect));
    }) {
        return pieces;
    }
    if let Some(lines) = dom.output::<InlineClientRects>(entity) {
        return lines.0.iter().map(|&line| map(line, None)).collect();
    }
    screen
        .box_fragments(entity)
        .map(|f| map(f.box_model.border_box(), f.fragmentainer))
        .collect()
}

pub(super) enum ScrollTarget {
    Bounds(Rect),
    Skipped(elidex_plugin::Vector),
}

/// CSSOM View §6 step 1, before applying the scrollport's own displacement.
pub(super) fn scroll_target(
    dom: &EcsDom,
    entity: Entity,
    port: Entity,
    block: &str,
) -> Option<ScrollTarget> {
    let screen = dom.screen_geometry()?;
    let container = screen.principal_fragment(port);
    if !BoxTree::containing_nodes(dom, entity).any(|node| node == port) {
        // A positioned descendant may skip the DOM scroller. Preserve the
        // original border alignment here. Remove this branch when
        // #11-scroll-into-view-viewport-effect-lost selects scroll ancestors
        // along the containing box chain.
        // The legacy layout output was overwritten by the last column.
        let target = screen.box_fragments(entity).last()?.box_model.border_box();
        let outer = container.map(|b| b.border_box()).unwrap_or_default();
        let y = match block {
            "end" => target.origin.y + target.size.height - outer.origin.y - outer.size.height,
            "center" => {
                target.origin.y - outer.origin.y - (outer.size.height - target.size.height) / 2.
            }
            _ => target.origin.y - outer.origin.y,
        };
        return Some(ScrollTarget::Skipped(elidex_plugin::Vector::new(
            target.origin.x - outer.origin.x,
            y,
        )));
    }
    let origin = container
        .map(|b| b.padding_box().origin)
        .unwrap_or_default();
    let pieces = client_rects(dom, entity, Some(port));
    if pieces.is_empty() {
        return None;
    }
    let [x, y, w, h] = union(&pieces);
    let pos = Point::new(x - f64::from(origin.x), y - f64::from(origin.y)).to_f32();
    let size = elidex_plugin::Vector::new(w, h).to_f32();
    Some(ScrollTarget::Bounds(Rect::new(
        pos.x, pos.y, size.x, size.y,
    )))
}

/// CSSOM View §6, get the bounding box. If every rectangle is degenerate,
/// return the first. Otherwise include lines and exclude only points.
///
/// # Errors
/// Propagates failure to refresh deferred layout.
pub fn bounding_client_rect(
    session: &mut SessionCore,
    dom: &mut EcsDom,
    entity: Entity,
) -> Result<[f64; 4], DomApiError> {
    session.refresh_boxes(dom, entity)?;
    Ok(union(&client_rects(dom, entity, None)))
}

pub(super) fn union(rects: &[Fragment]) -> ClientRect {
    let Some(&first) = rects.first() else {
        return [0.; 4];
    };
    let Some(&(_, mut offset)) = rects.iter().find(|(r, _)| r[2] != 0. && r[3] != 0.) else {
        return translate(first);
    };
    let included = rects.iter().filter(|(r, _)| r[2] != 0. || r[3] != 0.);
    // Defer translation on each axis shared by all included fragments.
    for (_, translation) in included.clone() {
        for (common, value) in offset.iter_mut().zip(translation) {
            if *common != *value {
                *common = 0.;
            }
        }
    }
    let delta = |x: f64, y: f64| if x == y { 0. } else { x - y };
    let boxes =
        included.map(|&(r, [x, y])| translate((r, [delta(x, offset[0]), delta(y, offset[1])])));
    let (left, top) = boxes
        .clone()
        .fold((f64::INFINITY, f64::INFINITY), |(x, y), r| {
            (x.min(r[0]), y.min(r[1]))
        });
    // Measure the union relative to its origin for the same reason.
    let (width, height) = boxes.fold((0_f64, 0_f64), |(w, h), [x, y, dx, dy]| {
        (w.max(delta(x, left) + dx), h.max(delta(y, top) + dy))
    });
    translate(([left, top, width, height], offset))
}

pub(super) fn encode([x, y, w, h]: ClientRect) -> String {
    format!("{x},{y},{w},{h}")
}

/// `element.getBoundingClientRect()` — returns a `DOMRect` with viewport-relative coordinates.
pub struct GetBoundingClientRect;

impl DomApiHandler for GetBoundingClientRect {
    fn method_name(&self) -> &str {
        "getBoundingClientRect"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Ok(JsValue::String(
            encode(bounding_client_rect(session, dom, this)?).into(),
        ))
    }
}

/// `element.getClientRects()` — returns a list of `DOMRect` values.
///
/// One entry per supplied line or box fragment, in layout order.
pub struct GetClientRects;

impl DomApiHandler for GetClientRects {
    fn method_name(&self) -> &str {
        "getClientRects"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        session.refresh_boxes(dom, this)?;
        let entries: Vec<_> = client_rects(dom, this, None)
            .into_iter()
            .map(translate)
            .map(encode)
            .collect();
        Ok(JsValue::String(entries.join("\n").into()))
    }
}
