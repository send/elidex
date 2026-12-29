//! `document.createElement` / `createTextNode` / `createComment` /
//! `createDocumentFragment` natives (WHATWG DOM §4.5 Interface Document
//! factory methods).  Pure-move split from `document.rs` (C0 D-14 (b));
//! the method table stays in `document.rs`.
//!
//! The handlers anchor the new node's "node document" (WHATWG DOM §4.4)
//! to the receiver Document so `clonedDoc.create*().ownerDocument ===
//! clonedDoc`.  Text wrappers chain through `Text.prototype →
//! CharacterData.prototype → Node.prototype → EventTarget.prototype`;
//! Comment wrappers through `CharacterData.prototype`; Fragment wrappers
//! through `Node.prototype`.

#![cfg(feature = "engine")]

use super::super::value::{JsValue, NativeContext, VmError};
use super::document::document_receiver;
use super::dom_bridge::{coerce_first_arg_to_string_id, invoke_dom_api};

// ---------------------------------------------------------------------------
// createElement / createTextNode
// ---------------------------------------------------------------------------
//
// A receiver that is not a Document platform object throws `TypeError`
// (`document_receiver`, bound or not).  An unbound VM cannot classify a
// retained `HostObject`, so a `document` reference kept across an
// `unbind()` boundary gets the default (`null`) instead of a throw, the
// same as the other Document members.

pub(super) fn native_document_create_element(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(doc_entity) = document_receiver(ctx, this, "createElement")? else {
        return Ok(JsValue::Null);
    };
    // WebIDL ARGUMENT CONVERSION first (ToString of the tag, then the
    // options union — conversion TypeErrors precede every method
    // step), then DOM §4.5 method step 1 (localName validity →
    // InvalidCharacterError), then step 3 flatten (conflict / foreign
    // NotSupportedErrors). The handler re-validates and lowercases;
    // the pre-check here exists purely for the spec-mandated error
    // ORDER (shared predicate:
    // `elidex_dom_api::document::is_valid_element_tag_name`).
    let tag_sid = coerce_first_arg_to_string_id(ctx, args)?;
    let converted =
        super::custom_elements::creation::convert_create_element_options(ctx, args.get(1))?;
    let tag = ctx.vm.strings.get_utf8(tag_sid);
    if !elidex_dom_api::document::is_valid_element_tag_name(&tag) {
        return Err(VmError::dom_exception(
            ctx.vm.well_known.dom_exc_invalid_character_error,
            format!("Failed to execute 'createElement' on 'Document': Invalid tag name: {tag}"),
        ));
    }
    let flattened = super::custom_elements::creation::flatten_converted_options(ctx, converted)?;
    let mut handler_args = vec![JsValue::String(tag_sid)];
    if let Some(is_sid) = flattened.is {
        handler_args.push(JsValue::String(is_sid));
    } else if flattened.null_registry {
        // `Null` = explicit `customElementRegistry: null` (mutually
        // exclusive with `is` per flatten step 3.2.1) — the handler
        // marks the created element's `RegistryAssociation::Null`.
        handler_args.push(JsValue::Null);
    }
    let result = invoke_dom_api(ctx, "createElement", doc_entity, &handler_args)?;
    // Post-handler hook: ask `elidex_form::create_form_control_state`
    // to attach a `FormControlState` component if the just-created
    // element is a form-control tag (`<input>`, `<button>`,
    // `<textarea>`, `<select>`, `<output>`, `<meter>`, `<progress>`).
    // The helper inspects TagType / Attributes itself and returns
    // without inserting for non-form-control tags, so this call is
    // O(tag-lookup) on the no-op path; we don't pre-filter here to
    // keep the tag list canonically owned by elidex-form.
    // Marshalling-layer wiring — the algorithm itself lives in
    // `elidex_form::create_form_control_state`.  Necessary so
    // JS-created form controls behave correctly under label
    // association, validation, Selection API, and form reset.
    if let JsValue::Object(obj_id) = result {
        if let crate::vm::value::ObjectKind::HostObject { entity_bits } =
            ctx.vm.get_object(obj_id).kind
        {
            if let Some(entity) = elidex_ecs::Entity::from_bits(entity_bits) {
                let _ = elidex_form::create_form_control_state(ctx.host().dom(), entity);
                // D-17 `#11-custom-elements-vm` — per-VM upgrade
                // routing for the `CustomElementState` the engine-
                // indep createElement handler just derived (DOM §4.9
                // "create an element" step 6.3 via
                // `CustomElementState::for_created_element`): an
                // Upgrade reaction fires if the matching definition
                // is already registered, else the entity is queued
                // pending the next `customElements.define()`.
                super::custom_elements::creation::route_custom_element_upgrade(ctx, entity);
            }
        }
    }
    Ok(result)
}

pub(super) fn native_document_create_text_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(doc_entity) = document_receiver(ctx, this, "createTextNode")? else {
        return Ok(JsValue::Null);
    };
    let data_sid = coerce_first_arg_to_string_id(ctx, args)?;
    invoke_dom_api(
        ctx,
        "createTextNode",
        doc_entity,
        &[JsValue::String(data_sid)],
    )
}

/// `document.createComment(data)` — WHATWG DOM §4.5.  Allocates a
/// Comment entity with the coerced `data` string and returns its
/// wrapper.  Unbound receiver → `null` (matches the rest of the
/// document method family).
pub(super) fn native_document_create_comment(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(doc_entity) = document_receiver(ctx, this, "createComment")? else {
        return Ok(JsValue::Null);
    };
    let data_sid = coerce_first_arg_to_string_id(ctx, args)?;
    invoke_dom_api(
        ctx,
        "createComment",
        doc_entity,
        &[JsValue::String(data_sid)],
    )
}

/// `document.createDocumentFragment()` — WHATWG DOM §4.5.  Allocates
/// a `DocumentFragment` entity that is **not** linked into any tree
/// and returns its wrapper.  A non-Document receiver throws `TypeError`;
/// an unbound VM with a retained `HostObject` returns `null`.
pub(super) fn native_document_create_document_fragment(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(doc_entity) = document_receiver(ctx, this, "createDocumentFragment")? else {
        return Ok(JsValue::Null);
    };
    invoke_dom_api(ctx, "createDocumentFragment", doc_entity, &[])
}

/// Web IDL §3.2.25 and §3.2.17. Finish conversion before DOM §4.5 step 1.
fn import_options(
    ctx: &mut NativeContext<'_>,
    raw: JsValue,
) -> Result<(bool, Option<super::custom_elements::RegistryMember>), VmError> {
    use super::super::value::PropertyKey;
    use super::custom_elements::{convert_custom_element_registry_member, RegistryMember};
    let id = match raw {
        JsValue::Null => return Ok((true, None)),
        JsValue::Object(id) => id,
        other => return Ok((super::super::coerce::to_boolean(ctx.vm, other), None)),
    };
    let key = PropertyKey::String(ctx.vm.strings.intern("customElementRegistry"));
    let member = match ctx.vm.get_property_value(id, key)? {
        JsValue::Undefined => None,
        value => match convert_custom_element_registry_member(ctx, value, "importNode")? {
            RegistryMember::Null => {
                return Err(VmError::type_error(
                    "importNode: customElementRegistry is not nullable".to_owned(),
                ))
            }
            member => Some(member),
        },
    };
    let key = PropertyKey::String(ctx.vm.strings.intern("selfOnly"));
    let self_only = ctx.vm.get_property_value(id, key)?;
    Ok((!super::super::coerce::to_boolean(ctx.vm, self_only), member))
}

/// DOM §4.5, Document.importNode. Attr has its own wrapper representation.
pub(super) fn native_document_import_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    use super::super::value::ObjectKind;
    use super::custom_elements::{reject_foreign_registry_member, RegistryMember};
    use elidex_custom_elements::RegistryAssociation;
    use elidex_ecs::{NodeKind, ShadowRoot};
    let Some(doc) = document_receiver(ctx, this, "importNode")? else {
        return Err(VmError::type_error(
            "importNode: unbound document".to_owned(),
        ));
    };
    let arg = args.first().copied();
    let source = match arg {
        Some(JsValue::Object(id))
            if matches!(ctx.vm.get_object(id).kind, ObjectKind::Attr)
                && ctx.vm.attr_states.contains_key(&id) =>
        {
            None
        }
        _ => Some(super::node_proto::require_node_arg_required(
            ctx,
            arg,
            "Document",
            "importNode",
        )?),
    };
    let (deep, member) = import_options(ctx, args.get(1).copied().unwrap_or(JsValue::Undefined))?;
    if let Some(entity) = source {
        let dom = ctx.host().dom();
        if dom.node_kind(entity) == Some(NodeKind::Document)
            || dom.world().get::<&ShadowRoot>(entity).is_ok()
        {
            return Err(VmError::dom_exception(
                ctx.vm.well_known.dom_exc_not_supported_error,
                "importNode: cannot import a document or shadow root".to_owned(),
            ));
        }
    }
    let active = super::document_accessors::document_has_browsing_context(ctx, doc);
    if let Some(member) = member {
        let member = if active {
            member
        } else {
            RegistryMember::Foreign
        };
        reject_foreign_registry_member(ctx, &member, "importNode")?;
    }
    let Some(entity) = source else {
        return super::attr_proto::import_attr(ctx, args[0], doc);
    };
    let registry = if active {
        RegistryAssociation::Document
    } else {
        RegistryAssociation::Null
    };
    let cloned =
        elidex_dom_api::node_methods::import_node(ctx.host().dom(), entity, deep, doc, registry)
            .ok_or_else(|| VmError::type_error("importNode: invalid source".to_owned()))?;
    ctx.vm.drain_notify_records();
    Ok(JsValue::Object(ctx.vm.create_element_wrapper(cloned)))
}
