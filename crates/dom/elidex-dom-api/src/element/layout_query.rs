//! Layout query handlers: getBoundingClientRect, offset*, client*, scroll*.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{ComputedStyle, JsValue, LayoutBox, Position};
use elidex_script_session::{DomApiError, DomApiHandler, SessionCore};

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
        impl DomApiHandler for $name {
            fn method_name(&self) -> &str {
                $method
            }

            fn invoke(
                &self,
                this: Entity,
                _args: &[JsValue],
                _session: &mut SessionCore,
                $dom: &mut EcsDom,
            ) -> Result<JsValue, DomApiError> {
                let $entity = this;
                Ok($body)
            }
        }
    };
}

// ---------------------------------------------------------------------------
// offset* properties
// ---------------------------------------------------------------------------

/// `element.offsetWidth` — border box width.
pub struct GetOffsetWidth;
impl_layout_handler!(GetOffsetWidth, "offsetWidth.get", |dom, entity| {
    let bb = get_border_box(dom, entity);
    JsValue::Number(f64::from(bb.2))
});

/// `element.offsetHeight` — border box height.
pub struct GetOffsetHeight;
impl_layout_handler!(GetOffsetHeight, "offsetHeight.get", |dom, entity| {
    let bb = get_border_box(dom, entity);
    JsValue::Number(f64::from(bb.3))
});

/// `element.offsetTop` — distance from top of offsetParent's content.
pub struct GetOffsetTop;
impl_layout_handler!(GetOffsetTop, "offsetTop.get", |dom, entity| {
    let (_, offset_y) = offset_from_parent(dom, entity);
    JsValue::Number(f64::from(offset_y))
});

/// `element.offsetLeft` — distance from left of offsetParent's content.
pub struct GetOffsetLeft;
impl_layout_handler!(GetOffsetLeft, "offsetLeft.get", |dom, entity| {
    let (offset_x, _) = offset_from_parent(dom, entity);
    JsValue::Number(f64::from(offset_x))
});

/// `element.offsetParent` — nearest positioned ancestor, or null.
pub struct GetOffsetParent;

impl DomApiHandler for GetOffsetParent {
    fn method_name(&self) -> &str {
        "offsetParent.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        match find_offset_parent(dom, this) {
            Some(parent) => Ok(JsValue::ObjectRef(parent.to_bits().get())),
            None => Ok(JsValue::Null),
        }
    }
}

// ---------------------------------------------------------------------------
// client* properties
// ---------------------------------------------------------------------------

/// `element.clientWidth` — content width + padding (no border, no scrollbar).
pub struct GetClientWidth;
impl_layout_handler!(GetClientWidth, "clientWidth.get", |dom, entity| {
    let pb = get_padding_box(dom, entity);
    JsValue::Number(f64::from(pb.2))
});

/// `element.clientHeight` — content height + padding (no border, no scrollbar).
pub struct GetClientHeight;
impl_layout_handler!(GetClientHeight, "clientHeight.get", |dom, entity| {
    let pb = get_padding_box(dom, entity);
    JsValue::Number(f64::from(pb.3))
});

/// `element.clientTop` — top border width.
pub struct GetClientTop;
impl_layout_handler!(GetClientTop, "clientTop.get", |dom, entity| {
    let border_top = dom
        .world()
        .get::<&LayoutBox>(entity)
        .map_or(0.0, |lb| lb.border.top);
    JsValue::Number(f64::from(border_top))
});

/// `element.clientLeft` — left border width.
pub struct GetClientLeft;
impl_layout_handler!(GetClientLeft, "clientLeft.get", |dom, entity| {
    let border_left = dom
        .world()
        .get::<&LayoutBox>(entity)
        .map_or(0.0, |lb| lb.border.left);
    JsValue::Number(f64::from(border_left))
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
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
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
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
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

/// Find the nearest positioned ancestor (offsetParent) per CSSOM View §6.
///
/// Returns `Some(body)` if no positioned ancestor is found, or `None` if the
/// element has no parent (i.e., it is the root).
fn find_offset_parent(dom: &EcsDom, entity: Entity) -> Option<Entity> {
    let mut current = dom.get_parent(entity)?;
    let mut depth = 0;
    loop {
        if depth > elidex_ecs::MAX_ANCESTOR_DEPTH {
            return None;
        }
        // Check if this ancestor is positioned (not static).
        if let Ok(style) = dom.world().get::<&ComputedStyle>(current) {
            if style.position != Position::Static {
                return Some(current);
            }
        }
        // Check if this is the body/html element (fallback offsetParent).
        if let Ok(tag) = dom.world().get::<&elidex_ecs::TagType>(current) {
            if tag.0 == "body" || tag.0 == "html" {
                return Some(current);
            }
        }
        current = dom.get_parent(current)?;
        depth += 1;
    }
}

/// Compute offset from the offsetParent's border box origin.
fn offset_from_parent(dom: &EcsDom, entity: Entity) -> (f32, f32) {
    let (ex, ey, _, _) = get_border_box(dom, entity);
    let parent = find_offset_parent(dom, entity);
    let (px, py) = parent.map_or((0.0, 0.0), |p| {
        let (x, y, _, _) = get_border_box(dom, p);
        (x, y)
    });
    (ex - px, ey - py)
}

/// The scroll offsets that move the box of `entity`: those of what contains it, so not that of
/// the document for a box that is fixed to the viewport. The layout boxes do not have them, and
/// the rectangles of CSSOM View §6 are relative to the viewport.
fn accumulated_scroll_offset(dom: &EcsDom, entity: Entity) -> (f32, f32) {
    let world = dom.world();
    elidex_ecs::containing_box::containing_nodes(dom, entity)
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
mod tests {
    use super::*;
    use elidex_ecs::Attributes;
    use elidex_plugin::Display;

    #[test]
    fn border_box_from_layout_box() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(root, div);

        let lb = LayoutBox {
            content: elidex_plugin::Rect::new(10.0, 20.0, 100.0, 50.0),
            padding: elidex_plugin::EdgeSizes::new(5.0, 5.0, 5.0, 5.0),
            border: elidex_plugin::EdgeSizes::new(2.0, 2.0, 2.0, 2.0),
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(div, lb);

        let (x, y, w, h) = get_border_box(&dom, div);
        // border_box = content expanded by padding, then by border
        // content: (10, 20, 100, 50)
        // padding_box: (5, 15, 110, 60)
        // border_box: (3, 13, 114, 64)
        assert!((x - 3.0).abs() < f32::EPSILON);
        assert!((y - 13.0).abs() < f32::EPSILON);
        assert!((w - 114.0).abs() < f32::EPSILON);
        assert!((h - 64.0).abs() < f32::EPSILON);
    }

    /// CSSOM View §6: the rectangle is relative to the viewport. A box moves with the scroll
    /// offsets of what contains it.
    #[test]
    fn only_containing_boxes_scroll_a_box() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let mut add_as = |display, parent, position, has_transform| {
            let node = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(parent, node));
            let style = ComputedStyle {
                display,
                position,
                has_transform,
                ..Default::default()
            };
            let _ = dom.world_mut().insert_one(node, style);
            node
        };
        let boxless = add_as(Display::Contents, root, Position::Fixed, false);
        let mut add = |parent, position, turned| add_as(Display::Block, parent, position, turned);
        let in_boxless = add(boxless, Position::Static, false);
        let fixed = add(root, Position::Fixed, false);
        let in_fixed = add(fixed, Position::Static, false);
        let turned = add(root, Position::Static, true);
        let fixed_in_turned = add(turned, Position::Fixed, false);
        let owner = add(root, Position::Relative, false);
        let scroller = add(owner, Position::Static, false);
        let absolute = add(scroller, Position::Absolute, false);
        let in_absolute = add(absolute, Position::Static, false);
        let normal = add(scroller, Position::Relative, false);
        let in_page = add(root, Position::Absolute, false);
        for (node, y) in [(root, 50.0), (scroller, 7.0)] {
            let state = elidex_ecs::ScrollState {
                scroll_offset: elidex_plugin::Vector::new(0.0, y),
                ..Default::default()
            };
            let _ = dom.world_mut().insert_one(node, state);
        }
        let lb = LayoutBox {
            content: elidex_plugin::Rect::new(0.0, 60.0, 10.0, 10.0),
            ..Default::default()
        };
        for (what, node, top) in [
            ("fixed", fixed, 60),
            ("in a fixed box", in_fixed, 60),
            ("in a fixed node without a box", in_boxless, 10),
            ("fixed in a transformed box", fixed_in_turned, 10),
            ("absolute in a box further out", absolute, 10),
            ("in that absolute box", in_absolute, 10),
            ("in the scroller", normal, 3),
            ("absolute in the page", in_page, 10),
        ] {
            let _ = dom.world_mut().insert_one(node, lb.clone());
            let rect = GetBoundingClientRect.invoke(node, &[], &mut SessionCore::new(), &mut dom);
            let want = JsValue::String(format!("0,{top},10,10").into());
            assert_eq!(rect.unwrap(), want, "{what}");
        }
    }

    /// No box, no scroll: the rectangle is zero and the list is empty.
    #[test]
    fn a_node_without_a_box_has_no_rectangle_when_the_page_is_scrolled() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let state = elidex_ecs::ScrollState {
            scroll_offset: elidex_plugin::Vector::new(0.0, 50.0),
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(root, state);
        let new =
            |dom: &mut EcsDom| dom.create_element_ownerless_fixture("div", Attributes::default());
        let [in_page, detached, absolute] = [(); 3].map(|()| new(&mut dom));
        assert!(dom.append_child(root, in_page));
        let style = ComputedStyle {
            position: Position::Absolute,
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(absolute, style);
        for node in [in_page, detached, absolute] {
            let session = &mut SessionCore::new();
            let rect = GetBoundingClientRect.invoke(node, &[], session, &mut dom);
            assert_eq!(rect.unwrap(), JsValue::String("0,0,0,0".into()));
            let rects = GetClientRects.invoke(node, &[], session, &mut dom);
            assert_eq!(rects.unwrap(), JsValue::String("".into()));
        }
        let offsets = [in_page, detached, absolute].map(|n| accumulated_scroll_offset(&dom, n).1);
        assert_eq!(offsets, [50.0, 0.0, 0.0]);
    }

    /// A slotted box is in the box around its slot (CSS Shadow 1 §4.1).
    #[test]
    fn a_scroller_around_a_slot_scrolls_the_slotted_box() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let new = |dom: &mut EcsDom, tag| {
            dom.create_element_ownerless_fixture(tag, Attributes::default())
        };
        let [host, scroller, child] = ["div"; 3].map(|tag| new(&mut dom, tag));
        let slot = new(&mut dom, "slot");
        assert!(dom.append_child(root, host));
        let shadow = dom.attach_shadow(host, elidex_ecs::ShadowRootMode::Open);
        assert!(dom.append_child(shadow.unwrap(), scroller));
        assert!(dom.append_child(scroller, slot));
        assert!(dom.append_child(host, child));
        let state = elidex_ecs::ScrollState {
            scroll_offset: elidex_plugin::Vector::new(2.0, 7.0),
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(scroller, state);
        assert_eq!(accumulated_scroll_offset(&dom, child), (2.0, 7.0));
    }

    #[test]
    fn offset_parent_finds_positioned_ancestor() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        let _ = dom.append_child(root, body);
        let positioned = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(body, positioned);
        let child = dom.create_element_ownerless_fixture("span", Attributes::default());
        let _ = dom.append_child(positioned, child);

        // Make positioned div have position: relative.
        let _ = dom.world_mut().insert_one(
            positioned,
            ComputedStyle {
                position: Position::Relative,
                ..Default::default()
            },
        );

        let op = find_offset_parent(&dom, child);
        assert_eq!(op, Some(positioned));
    }

    #[test]
    fn offset_parent_falls_back_to_body() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        let _ = dom.append_child(root, body);
        let child = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(body, child);

        // No positioned ancestor — should fall back to body.
        let op = find_offset_parent(&dom, child);
        assert_eq!(op, Some(body));
    }

    #[test]
    fn client_top_returns_border_width() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(root, div);

        let lb = LayoutBox {
            border: elidex_plugin::EdgeSizes::new(3.0, 2.0, 1.0, 4.0),
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(div, lb);

        let mut session = SessionCore::new();
        let result = GetClientTop
            .invoke(div, &[], &mut session, &mut dom)
            .unwrap();
        assert_eq!(result, JsValue::Number(3.0));
    }

    #[test]
    fn dom_rect_value_format() {
        let rect = dom_rect_value(10.0, 20.0, 100.0, 50.0);
        if let JsValue::String(s) = rect {
            // Comma-separated format: "x,y,width,height"
            let s = s.to_scalar();
            let parts: Vec<&str> = s.split(',').collect();
            assert_eq!(parts.len(), 4);
            assert!((parts[0].parse::<f32>().unwrap() - 10.0).abs() < f32::EPSILON);
            assert!((parts[1].parse::<f32>().unwrap() - 20.0).abs() < f32::EPSILON);
            assert!((parts[2].parse::<f32>().unwrap() - 100.0).abs() < f32::EPSILON);
            assert!((parts[3].parse::<f32>().unwrap() - 50.0).abs() < f32::EPSILON);
        } else {
            panic!("Expected string");
        }
    }

    #[test]
    fn get_bounding_client_rect_subtracts_scroll() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(root, parent);
        let child = dom.create_element_ownerless_fixture("span", Attributes::default());
        let _ = dom.append_child(parent, child);

        // Give child a layout box at document position (100, 200).
        let lb = LayoutBox {
            content: elidex_plugin::Rect::new(100.0, 200.0, 50.0, 30.0),
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(child, lb);

        // Add a ScrollState to the parent with offset (10, 20).
        let scroll = elidex_ecs::ScrollState {
            scroll_offset: elidex_plugin::Vector::new(10.0, 20.0),
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(parent, scroll);

        let mut session = SessionCore::new();
        let result = GetBoundingClientRect
            .invoke(child, &[], &mut session, &mut dom)
            .unwrap();
        if let JsValue::String(s) = result {
            let s = s.to_scalar();
            let parts: Vec<f32> = s.split(',').map(|p| p.parse().unwrap()).collect();
            // x = 100 - 10 = 90, y = 200 - 20 = 180
            assert!((parts[0] - 90.0).abs() < f32::EPSILON);
            assert!((parts[1] - 180.0).abs() < f32::EPSILON);
        } else {
            panic!("Expected string");
        }
    }

    #[test]
    fn get_client_rects_returns_single_rect() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(root, div);

        let lb = LayoutBox {
            content: elidex_plugin::Rect::new(10.0, 20.0, 100.0, 50.0),
            ..Default::default()
        };
        let _ = dom.world_mut().insert_one(div, lb);

        let mut session = SessionCore::new();
        let result = GetClientRects
            .invoke(div, &[], &mut session, &mut dom)
            .unwrap();
        // Should return same format as getBoundingClientRect.
        if let JsValue::String(s) = result {
            let s = s.to_scalar();
            let parts: Vec<f32> = s.split(',').map(|p| p.parse().unwrap()).collect();
            assert_eq!(parts.len(), 4);
        } else {
            panic!("Expected string");
        }
    }

    #[test]
    fn scroll_into_view_adjusts_scroll_state() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let scroller = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(root, scroller);
        let child = dom.create_element_ownerless_fixture("span", Attributes::default());
        let _ = dom.append_child(scroller, child);

        // Scroller at (0, 0) with 400x300 border box, child at (50, 200).
        let _ = dom.world_mut().insert_one(
            scroller,
            LayoutBox {
                content: elidex_plugin::Rect::new(0.0, 0.0, 400.0, 300.0),
                ..Default::default()
            },
        );
        let _ = dom.world_mut().insert_one(
            child,
            LayoutBox {
                content: elidex_plugin::Rect::new(50.0, 200.0, 80.0, 20.0),
                ..Default::default()
            },
        );
        // scroll_size > client_size so max_scroll allows the target offsets.
        let _ = dom.world_mut().insert_one(
            scroller,
            elidex_ecs::ScrollState {
                scroll_offset: elidex_plugin::Vector::new(0.0, 0.0),
                scroll_size: elidex_plugin::Size::new(800.0, 600.0),
                client_size: elidex_plugin::Size::new(400.0, 300.0),
            },
        );

        let mut session = SessionCore::new();
        ScrollIntoView
            .invoke(child, &[], &mut session, &mut dom)
            .unwrap();

        let scroll = dom
            .world()
            .get::<&elidex_ecs::ScrollState>(scroller)
            .unwrap();
        // Child at (50, 200), scroller at (0, 0), so scroll should be (50, 200).
        assert!((scroll.scroll_offset.x - 50.0).abs() < f32::EPSILON);
        assert!((scroll.scroll_offset.y - 200.0).abs() < f32::EPSILON);
    }

    #[test]
    fn scroll_into_view_block_end() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let scroller = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(root, scroller);
        let child = dom.create_element_ownerless_fixture("span", Attributes::default());
        let _ = dom.append_child(scroller, child);

        let _ = dom.world_mut().insert_one(
            scroller,
            LayoutBox {
                content: elidex_plugin::Rect::new(0.0, 0.0, 400.0, 300.0),
                ..Default::default()
            },
        );
        let _ = dom.world_mut().insert_one(
            child,
            LayoutBox {
                content: elidex_plugin::Rect::new(0.0, 500.0, 80.0, 40.0),
                ..Default::default()
            },
        );
        let _ = dom.world_mut().insert_one(
            scroller,
            elidex_ecs::ScrollState {
                scroll_offset: elidex_plugin::Vector::new(0.0, 0.0),
                scroll_size: elidex_plugin::Size::new(400.0, 800.0),
                client_size: elidex_plugin::Size::new(400.0, 300.0),
            },
        );

        let mut session = SessionCore::new();
        // block: "end" → element bottom aligns with container bottom.
        ScrollIntoView
            .invoke(
                child,
                &[JsValue::String("end".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();

        let scroll = dom
            .world()
            .get::<&elidex_ecs::ScrollState>(scroller)
            .unwrap();
        // target_y = (500 + 40) - 0 - 300 = 240
        assert!((scroll.scroll_offset.y - 240.0).abs() < f32::EPSILON);
    }

    #[test]
    fn scroll_into_view_clamped_to_max() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let scroller = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(root, scroller);
        let child = dom.create_element_ownerless_fixture("span", Attributes::default());
        let _ = dom.append_child(scroller, child);

        let _ = dom.world_mut().insert_one(
            scroller,
            LayoutBox {
                content: elidex_plugin::Rect::new(0.0, 0.0, 400.0, 300.0),
                ..Default::default()
            },
        );
        // Child far down in the document.
        let _ = dom.world_mut().insert_one(
            child,
            LayoutBox {
                content: elidex_plugin::Rect::new(0.0, 900.0, 80.0, 20.0),
                ..Default::default()
            },
        );
        // max_scroll_y = 700 - 300 = 400
        let _ = dom.world_mut().insert_one(
            scroller,
            elidex_ecs::ScrollState {
                scroll_offset: elidex_plugin::Vector::new(0.0, 0.0),
                scroll_size: elidex_plugin::Size::new(400.0, 700.0),
                client_size: elidex_plugin::Size::new(400.0, 300.0),
            },
        );

        let mut session = SessionCore::new();
        ScrollIntoView
            .invoke(child, &[], &mut session, &mut dom)
            .unwrap();

        let scroll = dom
            .world()
            .get::<&elidex_ecs::ScrollState>(scroller)
            .unwrap();
        // Target would be 900, but clamped to max_scroll_y = 400.
        assert!((scroll.scroll_offset.y - 400.0).abs() < f32::EPSILON);
    }
}
