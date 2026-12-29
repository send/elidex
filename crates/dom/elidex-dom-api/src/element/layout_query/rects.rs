//! CSSOM View §6. Use the last completed screen layout
//! (#11-forced-style-layout-flush-on-script-read). Layout supplies the
//! fragments: #11-split-inline-block-range-not-in-union,
//! #11-nested-inline-has-no-fragment, #11-inline-fragments-stop-at-first-column,
//! #11-table-caption-inside-grid-box and #11-svg-layout-model still limit them.
use super::*;
use elidex_form_core::BoxTree;
use elidex_plugin::{transform_math::apply_affine, Point};

/// A viewport rectangle in CSS pixels: x, y, width, height.
type ClientRect = [f64; 4];

fn project(matrix: &[f64; 6], rect: Rect) -> ClientRect {
    let Point { x, y } = rect.origin.to_f64();
    let right = x + f64::from(rect.size.width);
    let bottom = y + f64::from(rect.size.height);
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for (u, v) in [(x, y), (right, y), (x, bottom), (right, bottom)] {
        let p = apply_affine(matrix, Point::new(u, v));
        bounds[0] = bounds[0].min(p.x);
        bounds[1] = bounds[1].min(p.y);
        bounds[2] = bounds[2].max(p.x);
        bounds[3] = bounds[3].max(p.y);
    }
    let [left, top, right, bottom] = bounds;
    [left, top, right - left, bottom - top]
}

fn client_rects(dom: &EcsDom, entity: Entity) -> Vec<ClientRect> {
    let Some(screen) = dom.screen_geometry() else {
        return Vec::new();
    };
    let map = |rect, column| {
        project(
            &BoxTree::viewport_transform(&screen, entity, rect, column),
            rect,
        )
    };
    if let Some(lines) = dom.output::<InlineClientRects>(entity) {
        return lines.0.iter().map(|&line| map(line, None)).collect();
    }
    screen
        .box_fragments(entity)
        .map(|f| map(f.box_model.border_box(), f.fragmentainer))
        .collect()
}

/// CSSOM View §6, get the bounding box. If every rectangle is degenerate,
/// return the first. Otherwise include lines and exclude only points.
#[must_use]
pub fn bounding_client_rect(dom: &EcsDom, entity: Entity) -> [f64; 4] {
    let rects = client_rects(dom, entity);
    if rects.iter().all(|r| r[2] == 0. || r[3] == 0.) {
        return rects.first().copied().unwrap_or_default();
    }
    let [mut left, mut top, mut right, mut bottom] = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for [x, y, w, h] in rects {
        if w != 0. || h != 0. {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + w);
            bottom = bottom.max(y + h);
        }
    }
    [left, top, right - left, bottom - top]
}

pub(super) fn encode([x, y, w, h]: ClientRect) -> String {
    format!("{x},{y},{w},{h}")
}

// ---------------------------------------------------------------------------
// getBoundingClientRect
// ---------------------------------------------------------------------------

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
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Ok(JsValue::String(
            encode(bounding_client_rect(dom, this)).into(),
        ))
    }
}

// ---------------------------------------------------------------------------
// getClientRects
// ---------------------------------------------------------------------------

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
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let entries: Vec<_> = client_rects(dom, this).into_iter().map(encode).collect();
        Ok(JsValue::String(entries.join("\n").into()))
    }
}
