//! `Element.prototype` intrinsic (WHATWG DOM §4.9).
//!
//! Holds sibling tree navigation
//! (`nextElementSibling`, `previousElementSibling`), attribute
//! manipulation (`getAttribute`, `setAttribute`, …), selector
//! helpers (`matches`, `closest`), `tagName` / `id` / `className`,
//! and the `ChildNode` mixin. The ParentNode
//! mixin's read surface (`children`, `firstElementChild`,
//! `querySelector`, …) is installed via
//! [`install_parent_node_readers`](crate::vm::VmInner::install_parent_node_readers) and so
//! reaches Element / DocumentFragment / ShadowRoot uniformly.
//!
//! Node-common members — `parentNode`, `parentElement`,
//! `firstChild`, `nodeType`, `textContent`, `appendChild`,
//! `removeChild`, etc. — live on `Node.prototype` and so apply to
//! Text / Comment / Document / DocumentFragment wrappers too.
//!
//! ## Prototype chain
//!
//! ```text
//! element wrapper (HostObject)
//!   → Element.prototype        (this intrinsic)
//!     → Node.prototype         (Node-common accessors + mutation)
//!       → EventTarget.prototype
//!         → Object.prototype   (bootstrap)
//! ```
//!
//! Text and Comment wrappers skip `Element.prototype` and chain
//! directly to `Node.prototype` → `EventTarget.prototype`.  This
//! keeps Element-specific names off Text instances
//! (`textNode.getAttribute` is `undefined`, matching browsers)
//! while still exposing Node-common members on them.
//!
//! ## Why a shared prototype?
//!
//! The alternative — installing methods directly on each element
//! wrapper — would allocate one native-function per method per
//! element (tens of methods × thousands of elements).  A single
//! shared prototype is what WebIDL §3.7.7 prescribes (regular operations
//! live on the interface prototype object) and aligns with
//! how other intrinsics (`Array.prototype`, `Window.prototype`) are
//! structured elsewhere in the VM.

#![cfg(feature = "engine")]

use super::super::shape;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyStorage, VmError,
};
use super::super::{NativeFn, VmInner};
use super::dom_bridge::{
    coerce_first_arg_to_string, coerce_first_arg_to_string_id, invoke_dom_api, tree_nav_getter,
    wrap_entities_as_array,
};
use super::element_attrs::{
    native_element_get_attribute, native_element_get_attribute_names,
    native_element_get_attribute_node, native_element_get_attributes,
    native_element_get_class_list, native_element_get_class_name, native_element_get_id,
    native_element_get_tag_name, native_element_has_attribute, native_element_remove_attribute,
    native_element_remove_attribute_node, native_element_set_attribute,
    native_element_set_attribute_node, native_element_set_class_name, native_element_set_id,
    native_element_toggle_attribute,
};
use elidex_dom_api::element::ScrollAxis;

use elidex_ecs::NodeKind;

impl VmInner {
    /// Allocate `Element.prototype` whose parent is
    /// `Node.prototype`.
    ///
    /// Called from `register_globals()` **after**
    /// `register_node_prototype` so the chain can climb through
    /// `Node.prototype` → `EventTarget.prototype` → `Object.prototype`.
    ///
    /// # Panics
    ///
    /// Panics if `node_prototype` has not been populated (would mean
    /// `register_node_prototype` was skipped or called in the wrong
    /// order).
    pub(in crate::vm) fn register_element_prototype(&mut self) {
        let node_proto = self
            .node_prototype
            .expect("register_element_prototype called before register_node_prototype");
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(node_proto),
            extensible: true,
        });
        self.element_prototype = Some(proto_id);
        let assigned_slot = self.strings.intern("assignedSlot");
        self.install_accessor_pair(
            proto_id,
            assigned_slot,
            super::slottable::element_assigned_slot,
            None,
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        self.install_non_document_type_child_node_mixin(proto_id);
        self.install_element_attributes(proto_id);
        self.install_child_node_mixin(proto_id);
        // ParentNode mixin (WHATWG §4.2.6) — mutation (`prepend` /
        // `append` / `replaceChildren`) + read surface (`children` /
        // `firstElementChild` / `lastElementChild` /
        // `childElementCount` / `querySelector` / `querySelectorAll`).
        // Same install fns also run on `DocumentFragment.prototype`
        // (ShadowRoot inherits via that chain).  `Document.prototype`
        // routes the same native bodies via `DOCUMENT_RO_ACCESSORS` + the
        // `DOCUMENT_METHODS_*` tables (installed once in
        // `register_document_prototype`) rather than calling
        // `install_parent_node_readers`.
        self.install_parent_node_mixin(proto_id);
        self.install_parent_node_readers(proto_id);
        self.install_element_matches(proto_id);
        if matches!(
            self.global_scope_kind,
            super::super::GlobalScopeKind::Window
        ) {
            self.install_adjacent_html_and_has_attributes(proto_id);
            let top = self.strings.intern("scrollTop");
            self.install_accessor_pair(
                proto_id,
                top,
                |ctx, this, _| scroll_offset(ctx, this, ScrollAxis::Top, None),
                Some(|ctx, this, args| scroll_offset(ctx, this, ScrollAxis::Top, Some(args))),
                shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
            let left = self.strings.intern("scrollLeft");
            self.install_accessor_pair(
                proto_id,
                left,
                |ctx, this, _| scroll_offset(ctx, this, ScrollAxis::Left, None),
                Some(|ctx, this, args| scroll_offset(ctx, this, ScrollAxis::Left, Some(args))),
                shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
        self.install_element_shadow_dom(proto_id);
        self.install_element_inner_html(proto_id);
        // CSSOM View §6, Web IDL #es-operations.
        let sid = self.strings.intern("getBoundingClientRect");
        let method =
            self.create_native_with_arity("getBoundingClientRect", bounding_client_rect, 0);
        self.define_shaped_property(
            proto_id,
            super::super::value::PropertyKey::String(sid),
            super::super::value::PropertyValue::Data(JsValue::Object(method)),
            shape::PropertyAttrs::DATA,
        );

        self.install_ro_accessors(
            proto_id,
            &[
                ("clientWidth", |ctx, this, _| {
                    let size = ctx.vm.viewport.inner_width;
                    client_metric(ctx, this, "clientWidth.get", &[JsValue::Number(size)])
                }),
                ("clientHeight", |ctx, this, _| {
                    let size = ctx.vm.viewport.inner_height;
                    client_metric(ctx, this, "clientHeight.get", &[JsValue::Number(size)])
                }),
                ("clientTop", |ctx, this, _| {
                    client_metric(ctx, this, "clientTop.get", &[])
                }),
                ("clientLeft", |ctx, this, _| {
                    client_metric(ctx, this, "clientLeft.get", &[])
                }),
            ],
        );
    }

    /// Install `attachShadow` method + `shadowRoot` accessor on
    /// `Element.prototype` (WHATWG DOM §4.9 "Interface Element").  ShadowRoot
    /// wrapper / state-cache plumbing lives in
    /// [`super::shadow_root_proto`].
    fn install_element_shadow_dom(&mut self, proto_id: ObjectId) {
        let attach_shadow_sid = self.strings.intern("attachShadow");
        self.install_native_method(
            proto_id,
            attach_shadow_sid,
            super::element_shadow::native_element_attach_shadow,
            shape::PropertyAttrs::METHOD,
        );
        let shadow_root_sid = self.strings.intern("shadowRoot");
        self.install_accessor_pair(
            proto_id,
            shadow_root_sid,
            super::element_shadow::native_element_get_shadow_root,
            None,
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
    }

    /// Install `innerHTML` / `outerHTML` accessors + `setHTMLUnsafe`
    /// and `getHTML` methods on `Element.prototype` (HTML §8.5, DOM parsing
    /// and serialization APIs).  ShadowRoot's parallel set installs
    /// from [`super::shadow_root_proto`]; the shared native bodies
    /// live in [`super::dom_inner_html`].
    fn install_element_inner_html(&mut self, proto_id: ObjectId) {
        self.install_accessor_pair(
            proto_id,
            self.well_known.inner_html,
            super::dom_inner_html::native_element_get_inner_html,
            Some(super::dom_inner_html::native_element_set_inner_html),
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        self.install_accessor_pair(
            proto_id,
            self.well_known.outer_html,
            super::dom_inner_html::native_element_get_outer_html,
            Some(super::dom_inner_html::native_element_set_outer_html),
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        self.install_native_method(
            proto_id,
            self.well_known.set_html_unsafe,
            super::dom_inner_html::native_element_set_html_unsafe,
            shape::PropertyAttrs::METHOD,
        );
        self.install_native_method(
            proto_id,
            self.well_known.get_html,
            super::dom_inner_html::native_element_get_html,
            shape::PropertyAttrs::METHOD,
        );
    }

    /// DOM §4.2.7. Element and CharacterData include NonDocumentTypeChildNode.
    pub(in crate::vm) fn install_non_document_type_child_node_mixin(&mut self, proto_id: ObjectId) {
        for (name_sid, getter) in [
            (
                self.well_known.next_element_sibling,
                native_get_next_element_sibling as NativeFn,
            ),
            (
                self.well_known.previous_element_sibling,
                native_get_previous_element_sibling,
            ),
        ] {
            self.install_accessor_pair(
                proto_id,
                name_sid,
                getter,
                None,
                shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
    }

    /// Install Element attribute-manipulation methods + `id` /
    /// `className` / `tagName` accessors on `proto_id`.
    fn install_element_attributes(&mut self, proto_id: ObjectId) {
        // `tagName` — read-only accessor (WHATWG §4.9, uppercase for
        // HTML).
        self.install_accessor_pair(
            proto_id,
            self.well_known.tag_name,
            native_element_get_tag_name,
            None,
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );

        // `id` / `className` — read/write accessors (WHATWG §3.5).
        // `WEBIDL_RO_ACCESSOR`'s `writable` bit is meaningless for
        // accessors; the RW-ness comes from the setter slot below.
        for (name_sid, getter, setter) in [
            (
                self.well_known.id,
                native_element_get_id as NativeFn,
                native_element_set_id as NativeFn,
            ),
            (
                self.well_known.class_name,
                native_element_get_class_name,
                native_element_set_class_name,
            ),
        ] {
            self.install_accessor_pair(
                proto_id,
                name_sid,
                getter,
                Some(setter),
                shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }

        // `attributes` accessor — returns a live `NamedNodeMap`
        // backed by the element's `Attributes` component
        // (WHATWG §4.9).
        self.install_accessor_pair(
            proto_id,
            self.well_known.attributes,
            native_element_get_attributes,
            None,
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );

        // `classList` accessor — returns an identity-preserving
        // `DOMTokenList` wrapper backed by the element's `class`
        // attribute (WHATWG DOM §3.5).  Defined on Element rather
        // than HTMLElement per the spec interface boundary.
        #[cfg(feature = "engine")]
        self.install_accessor_pair(
            proto_id,
            self.well_known.class_list,
            native_element_get_class_list,
            Some(|ctx, this, args| {
                super::dom_bridge::forward_tokens(ctx, this, args, "classList", |ctx, this, key| {
                    super::event_target::require_receiver(ctx, this, "Element", key, |k| {
                        k == elidex_ecs::NodeKind::Element
                    })
                })
            }),
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );

        // Attribute methods.
        for (name_sid, func) in [
            (
                self.well_known.get_attribute,
                native_element_get_attribute as NativeFn,
            ),
            (self.well_known.set_attribute, native_element_set_attribute),
            (
                self.well_known.remove_attribute,
                native_element_remove_attribute,
            ),
            (self.well_known.has_attribute, native_element_has_attribute),
            (
                self.well_known.get_attribute_names,
                native_element_get_attribute_names,
            ),
            (
                self.well_known.toggle_attribute,
                native_element_toggle_attribute,
            ),
            // Attr-typed methods — WHATWG §4.9.2.
            (
                self.well_known.get_attribute_node,
                native_element_get_attribute_node,
            ),
            (
                self.well_known.set_attribute_node,
                native_element_set_attribute_node,
            ),
            (
                self.well_known.set_attribute_node_ns,
                native_element_set_attribute_node,
            ),
            (
                self.well_known.remove_attribute_node,
                native_element_remove_attribute_node,
            ),
        ] {
            self.install_native_method(proto_id, name_sid, func, shape::PropertyAttrs::METHOD);
        }
    }

    /// Install `matches(selector)` / `closest(selector)` +
    /// `insertAdjacentElement` / `insertAdjacentText` +
    /// `getElementsByTagName` / `getElementsByClassName` on
    /// `proto_id`.  The ParentNode-mixin selector pair
    /// (`querySelector` / `querySelectorAll`) installs via
    /// [`Self::install_parent_node_readers`].
    fn install_element_matches(&mut self, proto_id: ObjectId) {
        for (name_sid, func) in [
            (self.well_known.matches, native_element_matches as NativeFn),
            (self.well_known.closest, native_element_closest),
            (
                self.well_known.insert_adjacent_element,
                super::element_insert_adjacent::native_element_insert_adjacent_element,
            ),
            (
                self.well_known.insert_adjacent_text,
                super::element_insert_adjacent::native_element_insert_adjacent_text,
            ),
            (
                self.well_known.get_elements_by_tag_name,
                native_element_get_elements_by_tag_name,
            ),
            (
                self.well_known.get_elements_by_class_name,
                native_element_get_elements_by_class_name,
            ),
        ] {
            self.install_native_method(proto_id, name_sid, func, shape::PropertyAttrs::METHOD);
        }
    }
}

// ---------------------------------------------------------------------------
// Natives: tree-navigation accessors
// ---------------------------------------------------------------------------

fn native_get_next_element_sibling(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    tree_nav_getter(ctx, this, elidex_ecs::EcsDom::next_element_sibling)
}

fn native_get_previous_element_sibling(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    tree_nav_getter(ctx, this, elidex_ecs::EcsDom::prev_element_sibling)
}

// ---------------------------------------------------------------------------
// Natives: matches / closest
// ---------------------------------------------------------------------------

fn native_element_matches(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) =
        super::event_target::require_receiver(ctx, this, "Element", "matches", |k| {
            k == NodeKind::Element
        })?
    else {
        return Ok(JsValue::Boolean(false));
    };
    let target_sid = coerce_first_arg_to_string_id(ctx, args)?;
    invoke_dom_api(ctx, "matches", entity, &[JsValue::String(target_sid)])
}

fn native_element_closest(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) =
        super::event_target::require_receiver(ctx, this, "Element", "closest", |k| {
            k == NodeKind::Element
        })?
    else {
        return Ok(JsValue::Null);
    };
    let target_sid = coerce_first_arg_to_string_id(ctx, args)?;
    invoke_dom_api(ctx, "closest", entity, &[JsValue::String(target_sid)])
}

// ---------------------------------------------------------------------------
// Element.prototype.getElementsByTagName / getElementsByClassName — WHATWG §4.2.6
// ---------------------------------------------------------------------------

/// `Element.prototype.getElementsByTagName(qualifiedName)` — WHATWG §4.2.6.2.
///
/// Scope is **descendants of the receiver only**; the receiver is
/// never a match candidate.  Shares
/// `collect_descendants_by_tag_name` with the Document-level form
/// so `*` handling and ASCII case-folding cannot drift.
pub(super) fn native_element_get_elements_by_tag_name(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    // WebIDL brand check runs BEFORE argument conversion — otherwise
    // `Element.prototype.getElementsByTagName.call({}, {toString(){ ... }})`
    // would trigger user code via ToString even though the invalid
    // receiver should be a silent no-op.
    let Some(root) =
        super::event_target::require_receiver(ctx, this, "Element", "getElementsByTagName", |k| {
            k == NodeKind::Element
        })?
    else {
        return Ok(wrap_entities_as_array(ctx.vm, &[]));
    };
    let tag = coerce_first_arg_to_string(ctx, args)?;
    let id = ctx.vm.alloc_collection(elidex_dom_api::LiveCollection::new(
        root,
        elidex_dom_api::CollectionFilter::ByTagName(tag),
        elidex_dom_api::CollectionKind::HtmlCollection,
    ));
    Ok(JsValue::Object(id))
}

/// `Element.prototype.getElementsByClassName(classNames)` —
/// WHATWG §4.2.6.2.  Descendant-only, live.
pub(super) fn native_element_get_elements_by_class_name(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(root) = super::event_target::require_receiver(
        ctx,
        this,
        "Element",
        "getElementsByClassName",
        |k| k == NodeKind::Element,
    )?
    else {
        return Ok(wrap_entities_as_array(ctx.vm, &[]));
    };
    let sid = coerce_first_arg_to_string_id(ctx, args)?;
    let filter = elidex_dom_api::CollectionFilter::by_class_names(&ctx.vm.strings.dom_string(sid));
    let id = ctx.vm.alloc_collection(elidex_dom_api::LiveCollection::new(
        root,
        filter,
        elidex_dom_api::CollectionKind::HtmlCollection,
    ));
    Ok(JsValue::Object(id))
}

fn scroll_offset(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    axis: ScrollAxis,
    args: Option<&[JsValue]>,
) -> Result<JsValue, VmError> {
    let name = match axis {
        ScrollAxis::Top => "scrollTop",
        ScrollAxis::Left => "scrollLeft",
    };
    let target = super::event_target::require_receiver(ctx, this, "Element", name, |kind| {
        kind == elidex_ecs::NodeKind::Element
    })?
    .ok_or_else(|| VmError::type_error("Illegal invocation"))?;
    // A valueOf hook can change the document, layout or the other axis.
    let value = args
        .map(|args| {
            super::super::coerce::to_number(
                ctx.vm,
                args.first().copied().unwrap_or(JsValue::Undefined),
            )
        })
        .transpose()?;
    let active = ctx.host().document_entity_opt();
    let offset = ctx
        .host()
        .with_session_and_dom(|session, dom| {
            elidex_dom_api::element::element_scroll_offset(
                session, dom, active, target, axis, value,
            )
        })
        .map_err(|err| super::dom_bridge::dom_api_error_to_vm_error(ctx.vm, err))?;
    if let Some(value) = value {
        if offset.is_none() {
            let (left, top) = match axis {
                ScrollAxis::Left => (Some(value), None),
                ScrollAxis::Top => (None, Some(value)),
            };
            super::window_viewport::request_scroll(ctx, left, top);
        }
        return Ok(JsValue::Undefined);
    }
    Ok(JsValue::Number(offset.unwrap_or(match axis {
        ScrollAxis::Left => ctx.vm.viewport.scroll_x,
        ScrollAxis::Top => ctx.vm.viewport.scroll_y,
    })))
}

// CSSOM View §6. Pass the host dimension, never the replaceable JS innerWidth/Height.
fn client_metric(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    name: &'static str,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity = super::event_target::require_receiver(ctx, this, "Element", name, |k| {
        k == elidex_ecs::NodeKind::Element
    })?
    .ok_or_else(|| VmError::type_error("Illegal invocation"))?;
    invoke_dom_api(ctx, name, entity, args)
}

fn bounding_client_rect(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity = super::event_target::require_receiver(
        ctx,
        this,
        "Element",
        "getBoundingClientRect",
        |kind| kind == NodeKind::Element,
    )?
    .ok_or_else(|| VmError::type_error("Illegal invocation"))?;
    let coords = ctx
        .host()
        .with_session_and_dom(|session, dom| {
            elidex_dom_api::element::bounding_client_rect(session, dom, entity)
        })
        .map_err(|err| super::dom_bridge::dom_api_error_to_vm_error(ctx.vm, err))?;
    Ok(ctx.vm.build_dom_rect(coords))
}
