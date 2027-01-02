//! Layout query handlers: getBoundingClientRect, offset*, client*, scroll*.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::BoxModel;
use elidex_plugin::{ComputedStyle, JsValue, LayoutBox, Position};
use elidex_plugin::{InlineClientRects, Rect};

use elidex_script_session::{ComponentKind, DomApiError, DomApiHandler, SessionCore};

mod rects;
pub use rects::{bounding_client_rect, GetBoundingClientRect, GetClientRects};

// ---------------------------------------------------------------------------
// Macro for simple layout property handlers
// ---------------------------------------------------------------------------

/// Macro for simple layout property handlers that return a `JsValue`.
macro_rules! impl_layout_handler {
    ($name:ident, $method:expr, |$dom:ident, $entity:ident| $body:expr) => {
        impl_layout_handler!($name, $method, |$dom, $entity, _args| $body);
    };
    ($name:ident, $method:expr, |$dom:ident, $entity:ident, $args:ident| $body:expr) => {
        impl DomApiHandler for $name {
            fn method_name(&self) -> &str {
                $method
            }

            fn invoke(
                &self,
                this: Entity,
                $args: &[JsValue],
                session: &mut SessionCore,
                $dom: &mut EcsDom,
            ) -> Result<JsValue, DomApiError> {
                let $entity = this;
                session.refresh_boxes($dom, $entity)?;
                Ok($body)
            }
        }
    };
}

// ---------------------------------------------------------------------------
// offset* properties
// ---------------------------------------------------------------------------

// CSSOM View §7, offsetWidth/Height step 2. Layout supplies line fragments
// in document coordinates, without transforms. Split block descendants
// are not separately recorded in InlineClientRects.
fn offset_bounds(dom: &EcsDom, entity: Entity) -> Rect {
    let Some(screen) = dom.screen_geometry() else {
        return Rect::default();
    };
    let mut union: Option<Rect> = None;
    if dom.visit_inline_pieces(entity, None, |rect, _| {
        union = Some(union.map_or(rect, |old| old.union(&rect)));
    }) {
        return union.unwrap_or_default();
    }
    dom.output::<InlineClientRects>(entity)
        .and_then(|lines| lines.0.iter().copied().reduce(|a, b| a.union(&b)))
        .or_else(|| screen.union_border_boxes(entity))
        .unwrap_or_default()
}

// CSSOM View §§6–7 return Web IDL long (#idl-long). Saturate at the
// signed limits and discard negative zero before exposing the JS number.
#[allow(clippy::cast_possible_truncation)]
fn metric(value: impl Into<f64>) -> JsValue {
    JsValue::Number(f64::from(value.into().round() as i32))
}

/// `element.offsetWidth` — border box width.
pub struct GetOffsetWidth;
impl_layout_handler!(GetOffsetWidth, "offsetWidth.get", |dom, entity| {
    metric(offset_bounds(dom, entity).size.width)
});

/// `element.offsetHeight` — border box height.
pub struct GetOffsetHeight;
impl_layout_handler!(GetOffsetHeight, "offsetHeight.get", |dom, entity| {
    metric(offset_bounds(dom, entity).size.height)
});

/// `element.offsetTop` — distance from top of the offset parent's padding edge.
pub struct GetOffsetTop;
impl_layout_handler!(GetOffsetTop, "offsetTop.get", |dom, entity| {
    let (_, offset_y) = offset_from_parent(dom, entity);
    metric(offset_y)
});

/// `element.offsetLeft` — distance from left of the offset parent's padding edge.
pub struct GetOffsetLeft;
impl_layout_handler!(GetOffsetLeft, "offsetLeft.get", |dom, entity| {
    let (offset_x, _) = offset_from_parent(dom, entity);
    metric(offset_x)
});

/// CSSOM View §7, `HTMLElement.offsetParent`.
pub struct GetOffsetParent;

impl DomApiHandler for GetOffsetParent {
    fn method_name(&self) -> &str {
        "offsetParent.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        session.refresh_boxes(dom, this)?;
        match find_offset_parent(dom, this) {
            Some(parent) => Ok(JsValue::ObjectRef(
                session
                    .get_or_create_wrapper(parent, ComponentKind::Element)
                    .to_raw(),
            )),
            None => Ok(JsValue::Null),
        }
    }
}

// ---------------------------------------------------------------------------
// client* properties
// ---------------------------------------------------------------------------

// CSSOM View §§6–7 read the last layout until #11-forced-style-layout-flush-on-script-read,
// which `SessionCore::refresh_boxes` renews only after a style read of a new element.
// elidex paints no scrollbars, so the scrollbar contribution on every edge is zero.
fn is_document_body(dom: &EcsDom, entity: Entity) -> bool {
    dom.matches_element_name(entity, elidex_ecs::ElementNameQuery::Html("body"))
        && dom.get_parent(entity).is_some_and(|html| {
            dom.matches_element_name(html, elidex_ecs::ElementNameQuery::Html("html"))
                && dom
                    .get_parent(html)
                    .is_some_and(|p| dom.is_document_root(p))
                && crate::char_data::first_body_or_frameset_child(dom, html) == Some(entity)
        })
}

fn client_box(dom: &EcsDom, entity: Entity) -> Option<elidex_ecs::BoxFragment> {
    if dom
        .output::<elidex_ecs::NonAtomicInlineBox>(entity)
        .is_some()
    {
        return None;
    }
    dom.screen_geometry()?.principal_fragment(entity)
}

fn client_size(
    dom: &EcsDom,
    entity: Entity,
    args: &[JsValue],
    dimension: fn(&elidex_ecs::BoxFragment) -> f32,
) -> JsValue {
    let Some(lb) = client_box(dom, entity) else {
        return JsValue::Number(0.0);
    };
    let use_viewport = dom
        .get_parent(entity)
        .is_some_and(|p| dom.is_document_root(p));
    let value = match args.first() {
        Some(JsValue::Number(size)) if use_viewport => *size,
        _ => f64::from(dimension(&lb)),
    };
    metric(value)
}

// Standards mode. The compat body exception depends on #11-document-mode.
pub struct GetClientWidth;
impl_layout_handler!(GetClientWidth, "clientWidth.get", |dom, entity, args| {
    client_size(dom, entity, args, |lb| lb.padding_box().size.width)
});

pub struct GetClientHeight;
impl_layout_handler!(GetClientHeight, "clientHeight.get", |dom, entity, args| {
    client_size(dom, entity, args, |lb| lb.padding_box().size.height)
});

pub struct GetClientTop;
impl_layout_handler!(GetClientTop, "clientTop.get", |dom, entity| {
    metric(client_box(dom, entity).map_or(0., |lb| {
        dom.world()
            .get::<&ComputedStyle>(entity)
            .map_or(lb.border.top, |s| s.border_top.width)
    }))
});

pub struct GetClientLeft;
impl_layout_handler!(GetClientLeft, "clientLeft.get", |dom, entity| {
    metric(client_box(dom, entity).map_or(0., |lb| {
        dom.world()
            .get::<&ComputedStyle>(entity)
            .map_or(lb.border.left, |s| s.border_left.width)
    }))
});

// ---------------------------------------------------------------------------
// scroll* properties
// ---------------------------------------------------------------------------

/// `element.scrollWidth` — total scrollable width (content + overflow).
pub struct GetScrollWidth;
impl_layout_handler!(GetScrollWidth, "scrollWidth.get", |dom, entity| {
    // Simplified: return clientWidth (no overflow tracking yet).
    let pb = get_padding_box(dom, entity);
    JsValue::Number(f64::from(pb.2))
});

/// `element.scrollHeight` — total scrollable height (content + overflow).
pub struct GetScrollHeight;
impl_layout_handler!(GetScrollHeight, "scrollHeight.get", |dom, entity| {
    let pb = get_padding_box(dom, entity);
    JsValue::Number(f64::from(pb.3))
});

/// `element.scrollTop` — vertical scroll position.
pub struct GetScrollTop;
impl_layout_handler!(GetScrollTop, "scrollTop.get", |dom, entity| {
    let offset = elidex_ecs::scroll_offset(dom, entity).y;
    JsValue::Number(f64::from(offset))
});

/// `element.scrollLeft` — horizontal scroll position.
pub struct GetScrollLeft;
impl_layout_handler!(GetScrollLeft, "scrollLeft.get", |dom, entity| {
    let offset = elidex_ecs::scroll_offset(dom, entity).x;
    JsValue::Number(f64::from(offset))
});

// ---------------------------------------------------------------------------
// scrollIntoView
// ---------------------------------------------------------------------------

/// Scroll the nearest scrollable ancestor. The optional string selects
/// block start (default), end, center or nearest. Inline defaults to nearest.
/// The ancestor's committed range bounds both displacements.
pub struct ScrollIntoView;

impl ScrollIntoView {
    /// CSSOM View §6, determine the scroll-into-view position, steps 10.4 and 10.8.
    /// Compare the offsets that would align the two physical edges with the
    /// current offset. The nearest choice is symmetric under axis reversal.
    #[must_use]
    pub fn nearest(low: f32, extent: f32, port: f32, current: f32) -> f32 {
        let right = low + extent;
        let past_end = right > current + port;
        if low < current && past_end {
            current
        } else if (low < current && extent < port) || (past_end && extent > port) {
            low
        } else if (low < current && extent > port) || (past_end && extent < port) {
            right - port
        } else {
            current
        }
    }
}

impl DomApiHandler for ScrollIntoView {
    fn method_name(&self) -> &str {
        "scrollIntoView"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        session.refresh_boxes(dom, this)?;
        let block = match args.first() {
            Some(JsValue::String(s)) => s.to_scalar(),
            _ => "start".into(),
        };

        // Walk up ancestors to find the nearest scroll container.
        let mut current = dom.get_parent(this);
        let mut depth = 0;
        while let Some(ancestor) = current {
            if depth > elidex_ecs::MAX_ANCESTOR_DEPTH {
                break;
            }
            let offset = dom
                .world()
                .get::<&elidex_ecs::ScrollState>(ancestor)
                .ok()
                .map(|state| (state.scroll_offset, state.client_size));
            if let Some((current, client)) = offset {
                let target = match rects::scroll_target(dom, this, ancestor, &block) {
                    Some(rects::ScrollTarget::Bounds(bounds)) => bounds,
                    Some(rects::ScrollTarget::Skipped(wanted)) => {
                        elidex_ecs::scroll_to(dom, ancestor, wanted);
                        break;
                    }
                    None => break,
                };
                let (x, y) = (target.origin.x, target.origin.y);
                let (width, height) = (target.size.width, target.size.height);
                let (port_width, port_height) = (client.width, client.height);
                let axes = if dom.is_document_root(ancestor) {
                    elidex_ecs::principal_flow(dom)
                } else {
                    dom.world().get::<&ComputedStyle>(ancestor).map_or_else(
                        |_| elidex_plugin::WritingModeContext::default(),
                        |s| elidex_plugin::WritingModeContext::new(s.writing_mode, s.direction),
                    )
                };
                let align_block = |low: f32, extent: f32, port: f32, offset: f32| match block
                    .as_ref()
                {
                    "nearest" => Self::nearest(low, extent, port, offset),
                    "center" => low + (extent - port) / 2.,
                    edge if (edge == "end") != axes.is_block_reversed() => low + (extent - port),
                    _ => low,
                };
                let (target_x, target_y) = if axes.is_horizontal() {
                    (
                        Self::nearest(x, width, port_width, current.x),
                        align_block(y, height, port_height, current.y),
                    )
                } else {
                    (
                        align_block(x, width, port_width, current.x),
                        Self::nearest(y, height, port_height, current.y),
                    )
                };

                elidex_ecs::scroll_to(
                    dom,
                    ancestor,
                    elidex_plugin::Vector::new(target_x, target_y),
                );
                break;
            }
            current = dom.get_parent(ancestor);
            depth += 1;
        }

        Ok(JsValue::Undefined)
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Get padding box as (x, y, width, height).
fn get_padding_box(dom: &EcsDom, entity: Entity) -> (f32, f32, f32, f32) {
    dom.world()
        .get::<&LayoutBox>(entity)
        .map_or((0.0, 0.0, 0.0, 0.0), |lb| {
            let pb = lb.padding_box();
            (pb.origin.x, pb.origin.y, pb.size.width, pb.size.height)
        })
}

// DOM §4.2.2: a slotted node must not expose a closed root's internal boxes.
fn hidden_from(dom: &EcsDom, mut ancestor: Entity, entity: Entity) -> bool {
    for _ in 0..elidex_ecs::MAX_ANCESTOR_DEPTH {
        let root = dom.find_tree_root(ancestor);
        let Some(host) = dom.shadow_host(root) else {
            return false;
        };
        if dom.is_host_including_ancestor_or_self(root, entity) {
            return false;
        }
        if dom
            .world()
            .get::<&elidex_ecs::ShadowRoot>(root)
            .is_ok_and(|s| s.mode == elidex_ecs::ShadowRootMode::Closed)
        {
            return true;
        }
        ancestor = host;
    }
    true
}

fn first_border_box(dom: &EcsDom, entity: Entity) -> Option<Rect> {
    let screen = dom.screen_geometry()?;
    if let Some(index) = dom.inline_pieces(entity) {
        let mut first = None;
        index.visit_until(|rect, _| {
            first = Some(rect);
            true
        });
        return first;
    }
    dom.output::<InlineClientRects>(entity)
        .and_then(|lines| lines.0.first().copied())
        .or_else(|| screen.principal_fragment(entity).map(|b| b.border_box()))
}

// CSSOM View §7, offsetParent steps 1–2. Layout records transforms but
// does not yet publish the full fixed containing-block chain or effective zoom.
fn find_offset_parent(dom: &mut EcsDom, entity: Entity) -> Option<Entity> {
    first_border_box(dom, entity)?;
    offset_parent_of_box(dom, entity)
}

fn offset_parent_of_box(dom: &mut EcsDom, entity: Entity) -> Option<Entity> {
    if is_document_body(dom, entity)
        || dom
            .get_parent(entity)
            .is_some_and(|p| dom.is_document_root(p))
    {
        return None;
    }
    let position = dom
        .world()
        .get::<&ComputedStyle>(entity)
        .map_or(Position::Static, |s| s.position);
    let mut current = entity;
    for _ in 0..elidex_ecs::MAX_ANCESTOR_DEPTH {
        current = dom.prepare_flat_tree_parent(current)?;
        if dom.is_document_root(current) {
            return None;
        }
        let (positioned, transformed) = dom
            .world()
            .get::<&ComputedStyle>(current)
            .map_or((false, false), |s| {
                (s.position != Position::Static, s.has_transform)
            });
        let table = position == Position::Static
            && dom.is_html_namespace(current)
            && dom
                .classify_known_element(current, |_, tag| matches!(tag, "td" | "th" | "table"))
                .unwrap_or(false);
        let normal = position != Position::Fixed;
        let containing =
            (transformed || (normal && positioned)) && first_border_box(dom, current).is_some();
        if (containing || (normal && (table || is_document_body(dom, current))))
            && !hidden_from(dom, current, entity)
        {
            return Some(current);
        }
    }
    None
}

// CSSOM View §7, offsetTop/Left steps 1–3, in untransformed document coordinates.
fn offset_from_parent(dom: &mut EcsDom, entity: Entity) -> (f32, f32) {
    let Some(first) = first_border_box(dom, entity) else {
        return (0., 0.);
    };
    if is_document_body(dom, entity) {
        return (0., 0.);
    }
    let Some(parent) = offset_parent_of_box(dom, entity) else {
        return (first.origin.x, first.origin.y);
    };
    let origin = first_border_box(dom, parent).unwrap_or_default().origin;
    let (left, top) = dom
        .screen_geometry()
        .and_then(|s| s.principal_fragment(parent))
        .map_or((0., 0.), |lb| (lb.border.left, lb.border.top));
    (
        first.origin.x - origin.x - left,
        first.origin.y - origin.y - top,
    )
}

#[cfg(test)]
mod tests;
