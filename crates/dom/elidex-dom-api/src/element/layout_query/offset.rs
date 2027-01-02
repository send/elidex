//! CSSOM View §6, `scrollTop` and `scrollLeft`, in standards mode.
//! Quirks root and body behavior depends on #11-document-mode.
use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::JsValue;
use elidex_script_session::{DomApiError, DomApiHandler, SessionCore};

/// Physical axis of a CSSOM View scroll offset.
#[derive(Clone, Copy)]
pub enum ScrollAxis {
    /// `scrollLeft`
    Left,
    /// `scrollTop`
    Top,
}

impl ScrollAxis {
    fn read(self, dom: &EcsDom, target: Entity) -> f64 {
        let offset = elidex_ecs::scroll_offset(dom, target);
        f64::from(match self {
            Self::Left => offset.x,
            Self::Top => offset.y,
        })
    }
}

/// Read or set an element offset after Web IDL conversion. `None` delegates
/// to the caller's viewport, which may have a request awaiting layout.
///
/// # Errors
/// Returns the renderer's error if synchronous layout cannot proceed.
#[allow(clippy::cast_possible_truncation)]
pub fn element_scroll_offset(
    session: &mut SessionCore,
    dom: &mut EcsDom,
    active: Option<Entity>,
    target: Entity,
    axis: ScrollAxis,
    value: Option<f64>,
) -> Result<Option<f64>, DomApiError> {
    session.ensure_layout(dom, target)?;
    let Some(doc) = active.filter(|&doc| dom.node_document(target) == Some(doc)) else {
        return Ok(Some(0.));
    };
    if dom.first_element_child(doc) == Some(target) {
        return Ok(None);
    }
    if !dom.is_connected(target)
        || dom
            .screen_geometry()
            .and_then(|screen| screen.principal_fragment(target))
            .is_none()
    {
        return Ok(Some(0.));
    }
    if let Some(value) = value {
        // A finite double outside f32 becomes an infinity, clamped to
        // the corresponding endpoint by ScrollState::clamp_scroll.
        let position = if value.is_finite() { value as f32 } else { 0. };
        let mut wanted = elidex_ecs::scroll_offset(dom, target);
        match axis {
            ScrollAxis::Left => wanted.x = position,
            ScrollAxis::Top => wanted.y = position,
        }
        elidex_ecs::scroll_to(dom, target, wanted);
    }
    Ok(Some(axis.read(dom, target)))
}

macro_rules! offset_getter {
    ($name:ident, $method:literal, $axis:ident) => {
        #[doc = concat!("`", $method, "`")]
        pub struct $name;

        impl DomApiHandler for $name {
            fn method_name(&self) -> &str {
                $method
            }

            fn invoke(
                &self,
                target: Entity,
                _: &[JsValue],
                session: &mut SessionCore,
                dom: &mut EcsDom,
            ) -> Result<JsValue, DomApiError> {
                let doc = dom.document_root();
                let axis = ScrollAxis::$axis;
                let offset = element_scroll_offset(session, dom, doc, target, axis, None)?
                    .or_else(|| doc.map(|doc| axis.read(dom, doc)));
                Ok(JsValue::Number(offset.unwrap_or_default()))
            }
        }
    };
}

offset_getter!(GetScrollTop, "scrollTop.get", Top);
offset_getter!(GetScrollLeft, "scrollLeft.get", Left);
