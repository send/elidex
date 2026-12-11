//! `CharacterData` interface method handlers.

use elidex_ecs::{CommentData, EcsDom, Entity, NodeKind, TextContent};
use elidex_plugin::JsValue;
use elidex_script_session::{
    apply_replace_data, ComponentKind, DomApiError, DomApiErrorKind, DomApiHandler, SessionCore,
};

use crate::char_data::split_text::{split_text_at_offset, SplitTextError};
use crate::util::require_dom_string_arg;

// ===========================================================================
// CharacterData helpers
// ===========================================================================

/// Read the character data (text or comment) of an entity.
pub(crate) fn get_char_data(
    entity: Entity,
    dom: &EcsDom,
) -> Result<elidex_plugin::DomString, DomApiError> {
    if let Ok(tc) = dom.world().get::<&TextContent>(entity) {
        return Ok(tc.0.clone());
    }
    if let Ok(cd) = dom.world().get::<&CommentData>(entity) {
        return Ok(cd.0.clone());
    }
    Err(DomApiError {
        kind: DomApiErrorKind::InvalidStateError,
        message: "entity is not a CharacterData node".into(),
    })
}

/// Extract a required numeric argument as `usize`.
pub(crate) fn require_usize_arg(args: &[JsValue], index: usize) -> Result<usize, DomApiError> {
    match args.get(index) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(JsValue::Number(n)) => Ok(*n as usize),
        _ => Err(DomApiError {
            kind: DomApiErrorKind::TypeError,
            message: format!("argument {index} must be a number"),
        }),
    }
}

/// Return an `IndexSizeError` for out-of-bounds offsets.
pub(crate) fn index_size_error(message: &str) -> DomApiError {
    DomApiError {
        kind: DomApiErrorKind::IndexSizeError,
        message: format!("IndexSizeError: {message}"),
    }
}

// ===========================================================================
// CharacterData handlers
// ===========================================================================

/// DOM §4.11: concatenate contiguous Text nodes in tree order.
pub struct GetWholeText;

impl DomApiHandler for GetWholeText {
    fn method_name(&self) -> &str {
        "wholeText.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let is_text = |node: &Entity| {
            matches!(
                dom.node_kind(*node),
                Some(NodeKind::Text | NodeKind::CdataSection)
            )
        };
        if !is_text(&this) {
            return Err(DomApiError {
                kind: DomApiErrorKind::TypeError,
                message: "wholeText requires a Text receiver".into(),
            });
        }
        let mut first = this;
        while let Some(previous) = dom.prev_exposed_sibling(first).filter(is_text) {
            first = previous;
        }
        let mut units = Vec::new();
        let mut node = Some(first);
        while let Some(current) = node {
            let data = dom
                .world()
                .get::<&TextContent>(current)
                .map_err(|_| DomApiError {
                    kind: DomApiErrorKind::InvalidStateError,
                    message: "Text node lacks TextContent".into(),
                })?;
            units.extend(data.0.units());
            node = dom.next_exposed_sibling(current).filter(is_text);
        }
        Ok(JsValue::String(elidex_plugin::DomString::from_units(units)))
    }
}

/// `characterData.data` getter.
pub struct GetData;

impl DomApiHandler for GetData {
    fn method_name(&self) -> &str {
        "data.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let data = get_char_data(this, dom)?;
        Ok(JsValue::String(data))
    }
}

/// `characterData.data` setter.
pub struct SetData;

impl DomApiHandler for SetData {
    fn method_name(&self) -> &str {
        "data.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let new = require_dom_string_arg(args, 0)?;
        // setData(new) == replaceData(0, length, new) (WHATWG DOM §4.10).
        let old_data = get_char_data(this, dom)?;
        if let Some(record) = apply_replace_data(dom, this, 0, old_data.len(), &new, old_data) {
            session.push_notify_record(record);
        }
        Ok(JsValue::Undefined)
    }
}

/// `characterData.length` getter.
///
/// Returns the number of UTF-16 code units per WHATWG DOM §4.10
/// (`#dom-characterdata-length`).
pub struct GetLength;

impl DomApiHandler for GetLength {
    fn method_name(&self) -> &str {
        "length.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let data = get_char_data(this, dom)?;
        // WHATWG DOM §4.10: CharacterData.length returns the number of
        // UTF-16 code units, not Unicode code points.
        #[allow(clippy::cast_precision_loss)] // DOM IDL uses f64 for all numeric values
        Ok(JsValue::Number(data.len() as f64))
    }
}

/// `characterData.substringData(offset, count)`.
pub struct SubstringData;

impl DomApiHandler for SubstringData {
    fn method_name(&self) -> &str {
        "substringData"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let offset = require_usize_arg(args, 0)?;
        let count = require_usize_arg(args, 1)?;
        let data = get_char_data(this, dom)?;
        let len = data.len();
        if offset > len {
            return Err(index_size_error("offset exceeds data length"));
        }
        let end = offset.saturating_add(count).min(len);
        let slice = data
            .slice(offset..end)
            .ok_or_else(|| index_size_error("invalid substring range"))?;
        Ok(JsValue::String(slice))
    }
}

/// `characterData.appendData(data)`.
pub struct AppendData;

impl DomApiHandler for AppendData {
    fn method_name(&self) -> &str {
        "appendData"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let append_str = require_dom_string_arg(args, 0)?;
        // `appendData(s)` == `replaceData(length, 0, s)` (WHATWG DOM §4.10).
        let old_data = get_char_data(this, dom)?;
        let len = old_data.len();
        if let Some(record) = apply_replace_data(dom, this, len, 0, &append_str, old_data) {
            session.push_notify_record(record);
        }
        Ok(JsValue::Undefined)
    }
}

/// `characterData.insertData(offset, data)`.
pub struct InsertData;

impl DomApiHandler for InsertData {
    fn method_name(&self) -> &str {
        "insertData"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let offset = require_usize_arg(args, 0)?;
        let insert_str = require_dom_string_arg(args, 1)?;
        let old_data = get_char_data(this, dom)?;
        if offset > old_data.len() {
            return Err(index_size_error("offset exceeds data length"));
        }
        // `insertData(offset, s)` == `replaceData(offset, 0, s)`.
        if let Some(record) = apply_replace_data(dom, this, offset, 0, &insert_str, old_data) {
            session.push_notify_record(record);
        }
        Ok(JsValue::Undefined)
    }
}

/// `characterData.deleteData(offset, count)`.
pub struct DeleteData;

impl DomApiHandler for DeleteData {
    fn method_name(&self) -> &str {
        "deleteData"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let offset = require_usize_arg(args, 0)?;
        let count = require_usize_arg(args, 1)?;
        let old_data = get_char_data(this, dom)?;
        if offset > old_data.len() {
            return Err(index_size_error("offset exceeds data length"));
        }
        // `deleteData(offset, count)` == `replaceData(offset, count, "")`.
        if let Some(record) = apply_replace_data(
            dom,
            this,
            offset,
            count,
            &elidex_plugin::DomString::default(),
            old_data,
        ) {
            session.push_notify_record(record);
        }
        Ok(JsValue::Undefined)
    }
}

/// `characterData.replaceData(offset, count, data)`.
pub struct ReplaceData;

impl DomApiHandler for ReplaceData {
    fn method_name(&self) -> &str {
        "replaceData"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let offset = require_usize_arg(args, 0)?;
        let count = require_usize_arg(args, 1)?;
        let replace_str = require_dom_string_arg(args, 2)?;
        let old_data = get_char_data(this, dom)?;
        if offset > old_data.len() {
            return Err(index_size_error("offset exceeds data length"));
        }
        if let Some(record) = apply_replace_data(dom, this, offset, count, &replace_str, old_data) {
            session.push_notify_record(record);
        }
        Ok(JsValue::Undefined)
    }
}

/// `text.splitText(offset)` — splits a Text node at the given offset.
///
/// Delegates to the engine-independent [`split_text_at_offset`] which
/// owns the canonical WHATWG DOM §4.11 "split a Text node" algorithm:
/// `insert new_node → fire_split_text → set_text_data(head)`.
/// Range live-tracking via the [`elidex_ecs::MutationEvent::SplitText`]
/// event (consumed by [`crate::LiveRangeBridge`] through
/// `elidex_js::vm::consumer_dispatcher::ConsumerDispatcher`) falls out of the ordering —
/// boundaries on the original node at off > split_offset migrate to
/// (new_node, off - offset) BEFORE the head-truncate would clamp them
/// down.
pub struct SplitText;

impl DomApiHandler for SplitText {
    fn method_name(&self) -> &str {
        "splitText"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        // The binding has already performed Web IDL unsigned long conversion.
        // Direct callers must supply the same normalized numeric offset.
        let offset = match args.first() {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            Some(JsValue::Number(n))
                if (0.0..=f64::from(u32::MAX)).contains(n) && n.fract() == 0.0 =>
            {
                *n as u32
            }
            _ => {
                return Err(DomApiError {
                    kind: DomApiErrorKind::TypeError,
                    message: "splitText requires an unsigned 32-bit integer offset".into(),
                })
            }
        };
        let (new_node, records) =
            split_text_at_offset(this, offset as usize, dom).map_err(|e| match e {
                SplitTextError::NotTextNode => DomApiError {
                    kind: DomApiErrorKind::InvalidStateError,
                    message: "splitText: not a Text node".into(),
                },
                SplitTextError::MissingTextContent => DomApiError {
                    kind: DomApiErrorKind::InvalidStateError,
                    message: "splitText: missing TextContent payload".into(),
                },
                SplitTextError::OffsetOutOfBounds { offset, len } => {
                    index_size_error(&format!("offset {offset} exceeds data length {len}"))
                }
                SplitTextError::InsertFailed | SplitTextError::InternalInvariant => DomApiError {
                    kind: DomApiErrorKind::InvalidStateError,
                    message: "splitText: internal invariant violation".into(),
                },
            })?;
        // §4.11 split-a-Text-node records ([childList insert?,
        // characterData truncate]) → push through the session, drained at
        // the `invoke_dom_api` boundary like the 5 CharacterData methods.
        for record in records {
            session.push_notify_record(record);
        }
        let obj_ref = session.get_or_create_wrapper(new_node, ComponentKind::TextNode);
        Ok(JsValue::ObjectRef(obj_ref.to_raw()))
    }
}
