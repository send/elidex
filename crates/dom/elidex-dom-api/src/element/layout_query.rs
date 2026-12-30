//! Layout query handlers: getBoundingClientRect, offset*, client*, scroll*.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::BoxModel;
use elidex_plugin::{ComputedStyle, JsValue, LayoutBox, Position};
use elidex_plugin::{InlineClientRects, Rect};

use elidex_script_session::{ComponentKind, DomApiError, DomApiHandler, SessionCore};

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
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        session.refresh_boxes(dom, this)?;
        let Some(bb) = border_box(dom, this) else {
            return Ok(dom_rect_value(0.0, 0.0, 0.0, 0.0));
        };
        // Subtract accumulated scroll offsets from ancestor scroll containers
        // to convert document coordinates to viewport-relative coordinates
        // (CSSOM View §5 getBoundingClientRect).
        let (scroll_x, scroll_y) = accumulated_scroll_offset(dom, this);
        Ok(dom_rect_value(bb.0 - scroll_x, bb.1 - scroll_y, bb.2, bb.3))
    }
}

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
    dom.has_tag(entity, "body")
        && dom.is_html_namespace(entity)
        && dom.get_parent(entity).is_some_and(|html| {
            dom.has_tag(html, "html")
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
    let offset = dom
        .world()
        .get::<&elidex_ecs::ScrollState>(entity)
        .map_or(0.0, |s| s.scroll_offset.y);
    JsValue::Number(f64::from(offset))
});

/// `element.scrollLeft` — horizontal scroll position.
pub struct GetScrollLeft;
impl_layout_handler!(GetScrollLeft, "scrollLeft.get", |dom, entity| {
    let offset = dom
        .world()
        .get::<&elidex_ecs::ScrollState>(entity)
        .map_or(0.0, |s| s.scroll_offset.x);
    JsValue::Number(f64::from(offset))
});

// ---------------------------------------------------------------------------
// getClientRects
// ---------------------------------------------------------------------------

/// `element.getClientRects()` — returns a list of `DOMRect` values.
///
/// For inline elements spanning multiple lines, returns one rect per line
/// via the `InlineClientRects` ECS component (populated during inline layout).
/// For block elements or single-line inlines, returns one rect (border box).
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
        let (scroll_x, scroll_y) = accumulated_scroll_offset(dom, this);

        // Check for per-line rects (inline elements spanning multiple lines).
        // InlineClientRects is stored as Vec<Rect> in the ECS by inline layout.
        if let Ok(line_rects) = dom.world().get::<&elidex_plugin::InlineClientRects>(this) {
            let entries: Vec<String> = line_rects
                .0
                .iter()
                .map(|r| {
                    format!(
                        "{},{},{},{}",
                        r.origin.x - scroll_x,
                        r.origin.y - scroll_y,
                        r.size.width,
                        r.size.height
                    )
                })
                .collect();
            return Ok(JsValue::String(entries.join("\n").into()));
        }

        // Fallback: single rect from border box. Without a box the list is empty (CSSOM View §6).
        let Some(bb) = border_box(dom, this) else {
            return Ok(JsValue::String(String::new().into()));
        };
        Ok(dom_rect_value(bb.0 - scroll_x, bb.1 - scroll_y, bb.2, bb.3))
    }
}

// ---------------------------------------------------------------------------
// scrollIntoView
// ---------------------------------------------------------------------------

/// `element.scrollIntoView(arg?)` — scroll the nearest scrollable ancestor so the
/// element is visible.
///
/// Accepts an optional `args[0]` string specifying the block alignment:
/// - `"start"` (default): element top aligns with container top
/// - `"end"`: element bottom aligns with container bottom
/// - `"center"`: element centered vertically in container
/// - `"nearest"`: minimal scroll (treated as `"start"` for simplicity)
///
/// Scroll offsets are clamped to `[0, max_scroll]` where
/// `max_scroll = scroll_size - client_size`.
pub struct ScrollIntoView;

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

        let bb = get_border_box(dom, this);
        let elem_x = bb.0;
        let elem_y = bb.1;
        let elem_h = bb.3;

        // Walk up ancestors to find the nearest scroll container.
        let mut current = dom.get_parent(this);
        let mut depth = 0;
        while let Some(ancestor) = current {
            if depth > elidex_ecs::MAX_ANCESTOR_DEPTH {
                break;
            }
            if dom
                .world()
                .get::<&elidex_ecs::ScrollState>(ancestor)
                .is_ok()
            {
                let container_bb = get_border_box(dom, ancestor);
                let container_h = container_bb.3;

                let target_x = elem_x - container_bb.0;
                let target_y = match block.as_ref() {
                    "end" => elem_y + elem_h - container_bb.1 - container_h,
                    "center" => elem_y - container_bb.1 - (container_h - elem_h) / 2.0,
                    // "start" | "nearest" | _
                    _ => elem_y - container_bb.1,
                };

                // Read max scrollable extents from ScrollState dimensions.
                let (max_scroll_x, max_scroll_y) = dom
                    .world()
                    .get::<&elidex_ecs::ScrollState>(ancestor)
                    .map_or((f32::MAX, f32::MAX), |s| {
                        let mx = (s.scroll_size.width - s.client_size.width).max(0.0);
                        let my = (s.scroll_size.height - s.client_size.height).max(0.0);
                        (mx, my)
                    });

                if let Ok(mut scroll) = dom
                    .world_mut()
                    .get::<&mut elidex_ecs::ScrollState>(ancestor)
                {
                    scroll.scroll_offset.x = target_x.clamp(0.0, max_scroll_x);
                    scroll.scroll_offset.y = target_y.clamp(0.0, max_scroll_y);
                }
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

/// Get border box as (x, y, width, height).
fn get_border_box(dom: &EcsDom, entity: Entity) -> (f32, f32, f32, f32) {
    border_box(dom, entity).unwrap_or_default()
}

/// The border box as (x, y, width, height); `None` for a node without a box.
fn border_box(dom: &EcsDom, entity: Entity) -> Option<(f32, f32, f32, f32)> {
    dom.world()
        .get::<&LayoutBox>(entity)
        .map(|lb| {
            let bb = lb.border_box();
            (bb.origin.x, bb.origin.y, bb.size.width, bb.size.height)
        })
        .ok()
}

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
    dom.output::<InlineClientRects>(entity)
        .and_then(|lines| lines.0.first().copied())
        .or_else(|| screen.principal_fragment(entity).map(|b| b.border_box()))
}

// CSSOM View §7, offsetParent steps 1–2. Layout records transforms but
// does not yet publish the full fixed containing-block chain or effective zoom.
fn find_offset_parent(dom: &mut EcsDom, entity: Entity) -> Option<Entity> {
    first_border_box(dom, entity)?;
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
            && dom.with_tag_name(current, |tag| matches!(tag, Some("td" | "th" | "table")));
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
    let Some(parent) = find_offset_parent(dom, entity) else {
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

/// The scroll offsets that move the box of `entity`: those of what contains it, so not that of
/// the document for a box that is fixed to the viewport. The layout boxes do not have them, and
/// the rectangles of CSSOM View §6 are relative to the viewport.
fn accumulated_scroll_offset(dom: &EcsDom, entity: Entity) -> (f32, f32) {
    let world = dom.world();
    elidex_form_core::BoxTree::containing_nodes(dom, entity)
        .filter_map(|node| world.get::<&elidex_ecs::ScrollState>(node).ok())
        .fold((0.0, 0.0), |(x, y), scroll| {
            (x + scroll.scroll_offset.x, y + scroll.scroll_offset.y)
        })
}

/// Create a `JsValue` representing a `DOMRect`.
///
/// Returns coordinates as a comma-separated string `"x,y,width,height"`.
/// The JS bridge parses this and constructs a proper `DOMRect` object with
/// all 8 properties (`x`, `y`, `width`, `height`, `top`, `right`, `bottom`, `left`).
fn dom_rect_value(x: f32, y: f32, w: f32, h: f32) -> JsValue {
    JsValue::String(format!("{x},{y},{w},{h}").into())
}

#[cfg(test)]
mod tests;
