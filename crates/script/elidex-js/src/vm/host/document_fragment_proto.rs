//! `DocumentFragment.prototype` intrinsic (WHATWG DOM §4.7).
//!
//! Inherits `Node.prototype` and carries the full ParentNode mixin
//! (WHATWG §4.2.6) — mutation methods (`prepend` / `append` /
//! `replaceChildren`) via
//! [`super::super::VmInner::install_parent_node_mixin`] and the read
//! surface (`children` / `firstElementChild` / `lastElementChild` /
//! `childElementCount` / `querySelector` / `querySelectorAll`) via
//! [`super::super::VmInner::install_parent_node_readers`].  Both
//! installs are shared with `Element.prototype` and the Document
//! wrapper.
//!
//! Used by:
//! - `document.createDocumentFragment()` wrappers
//! - `<template>.content` wrappers (via
//!   `super::html_template_proto::create_fragment_wrapper`)
//! - `ShadowRoot` wrappers (via the prototype chain set by
//!   [`super::shadow_root_proto`])
//!
//! DOM §4.2.4 also includes NonElementParentNode here. ShadowRoot
//! inherits getElementById through this prototype.

#![cfg(feature = "engine")]

use super::super::shape;
use super::super::value::{JsValue, NativeContext, Object, ObjectKind, PropertyStorage, VmError};
use super::super::VmInner;

impl VmInner {
    /// Allocate `DocumentFragment.prototype` with `Node.prototype`
    /// parent + install the ParentNode mixin (mutation + read).
    /// Must run after `register_node_prototype` and before any
    /// inheritor (`register_shadow_root_prototype`).
    pub(in crate::vm) fn register_document_fragment_prototype(&mut self) {
        let node_proto = self
            .node_prototype
            .expect("register_document_fragment_prototype before register_node_prototype");
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(node_proto),
            extensible: true,
        });
        self.document_fragment_prototype = Some(proto_id);

        let by_id = self.strings.intern("getElementById");
        self.install_native_method(
            proto_id,
            by_id,
            super::document::native_fragment_get_element_by_id,
            shape::PropertyAttrs::METHOD,
        );
        self.install_parent_node_mixin(proto_id);
        self.install_parent_node_readers(proto_id);
        if matches!(self.global_scope_kind, crate::vm::GlobalScopeKind::Window) {
            // Web IDL §3.7.1. Read the intrinsic before script can rebind Node.
            let Some(JsValue::Object(node)) =
                self.own_data(node_proto, self.well_known.constructor)
            else {
                panic!("Node must be installed before DocumentFragment");
            };
            let ctor = self.create_constructor_only_function_with_arity(
                "DocumentFragment",
                construct_fragment,
                0,
            );
            self.get_object_mut(ctor).prototype = Some(node);
            self.wire_constructor_global("DocumentFragment", ctor, proto_id);
        }
    }
}

/// DOM §4.7. The receiver carries the prototype selected by `new_receiver`.
/// Only the factory's primary wrapper escapes. Native dispatch disables GC
/// through the factory call and the final internal prototype assignment.
fn construct_fragment(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(receiver) = this else {
        return Err(VmError::internal("Missing DocumentFragment receiver"));
    };
    let prototype = ctx.vm.get_object(receiver).prototype;
    let document = ctx
        .vm
        .host_data
        .as_deref()
        .and_then(super::super::host_data::HostData::document_entity_opt)
        .ok_or_else(|| VmError::type_error("DocumentFragment requires a bound document"))?;
    let fragment = super::dom_bridge::invoke_dom_api(ctx, "createDocumentFragment", document, &[])?;
    let JsValue::Object(wrapper) = fragment else {
        unreachable!("createDocumentFragment always returns a node wrapper");
    };
    ctx.vm.get_object_mut(wrapper).prototype = prototype;
    Ok(fragment)
}
