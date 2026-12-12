//! `Text.prototype` intrinsic (WHATWG DOM §4.11).
//!
//! Intermediate prototype layer for Text wrappers:
//!
//! ```text
//! text wrapper
//!   → Text.prototype          (this intrinsic)
//!     → CharacterData.prototype
//!       → Node.prototype
//!         → EventTarget.prototype
//!           → Object.prototype
//! ```
//!
//! Holds Text-only members that WHATWG does not define on
//! `CharacterData` (which Text shares with Comment / ProcessingInstruction):
//!
//! - `splitText(offset)` — splits this Text at `offset` and returns
//!   the new Text node covering the trailing portion.
//!
//! The Slottable mixin adds the read-only `assignedSlot` getter (DOM §4.2.9).

#![cfg(feature = "engine")]

use super::super::shape;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectKind, PropertyKey, PropertyStorage, PropertyValue,
    VmError,
};
use super::super::VmInner;
use super::event_target::entity_from_this;

use elidex_ecs::NodeKind;

impl VmInner {
    /// Allocate `Text.prototype` with `CharacterData.prototype` as
    /// its parent.  Must run after `register_character_data_prototype`.
    pub(in crate::vm) fn register_text_prototype(&mut self) {
        let parent = self
            .character_data_prototype
            .expect("register_text_prototype called before register_character_data_prototype");
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(parent),
            extensible: true,
        });
        self.text_prototype = Some(proto_id);
        let cdata_proto = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(proto_id),
            extensible: true,
        });
        self.cdata_section_prototype = Some(cdata_proto);
        for (prototype, name) in [(proto_id, "Text"), (cdata_proto, "CDATASection")] {
            let tag = self.strings.intern(name);
            self.define_shaped_property(
                prototype,
                PropertyKey::Symbol(self.well_known_symbols.to_string_tag),
                PropertyValue::Data(JsValue::String(tag)),
                shape::PropertyAttrs {
                    configurable: true,
                    ..shape::PropertyAttrs::BUILTIN
                },
            );
        }
        let whole_text = self.strings.intern("wholeText");
        self.install_accessor_pair(
            proto_id,
            whole_text,
            native_whole_text,
            None,
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        let assigned_slot = self.strings.intern("assignedSlot");
        self.install_accessor_pair(
            proto_id,
            assigned_slot,
            super::slottable::text_assigned_slot,
            None,
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );

        self.install_native_method(
            proto_id,
            self.well_known.split_text,
            native_text_split_text,
            shape::PropertyAttrs::METHOD,
        );
    }
}

// ---------------------------------------------------------------------------
// Natives
// ---------------------------------------------------------------------------

fn text_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
) -> Result<elidex_ecs::Entity, VmError> {
    entity_from_this(ctx, this)
        .filter(|&node| {
            matches!(
                ctx.host().dom().node_kind(node),
                Some(NodeKind::Text | NodeKind::CdataSection)
            )
        })
        .ok_or_else(|| VmError::type_error("Text member requires a Text receiver"))
}

fn native_whole_text(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity = text_receiver(ctx, this)?;
    super::dom_bridge::invoke_dom_api(ctx, "wholeText.get", entity, &[])
}

/// DOM §4.11 splitText. Web IDL receiver, arity and offset conversion precede
/// the registered handler, which reads the current DOM and queues split records.
fn native_text_split_text(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity = text_receiver(ctx, this)?;
    let arg = args
        .first()
        .ok_or_else(|| VmError::type_error("splitText requires an offset"))?;
    let offset = super::super::coerce::to_uint32(ctx.vm, *arg)?;
    super::dom_bridge::invoke_dom_api(
        ctx,
        "splitText",
        entity,
        &[JsValue::Number(f64::from(offset))],
    )
}
