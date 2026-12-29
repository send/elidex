//! `Attr.prototype` intrinsic + `Attr` wrapper allocation
//! (WHATWG DOM §4.9.2).
//!
//! `Attr` represents a single attribute on an Element — the
//! wrapper returned by `getAttributeNode` /
//! `NamedNodeMap.{item, getNamedItem}` and the argument type
//! accepted by `setAttributeNode` / `NamedNodeMap.setNamedItem`.
//!
//! ## Backing state
//!
//! `ObjectKind::Attr` is payload-free; the (owner Element,
//! qualified-name) tuple lives in [`VmInner::attr_states`] keyed
//! by this `ObjectId`.  Attribute values are stored on the owner's
//! `Attributes` ECS component — we never duplicate them here.
//! Removing the attribute via `element.removeAttribute(name)`
//! leaves the Attr wrapper intact but its `ownerElement` returns
//! `null` and `value` retains the removed value.
//!
//! ## Identity
//!
//! Live `Attr` wrappers are interned in the unified wrapper store
//! (`WrapperKind::Attr`) keyed by
//! `(owner Element entity, qualified-name StringId)`, so repeated
//! `getAttributeNode('id')` returns the same `ObjectId` (DOM returns
//! the attribute node itself, §4.9).  The qualified-name `StringId` is
//! interned from the exact resolved name at every lookup and removal,
//! including isolated surrogates shared with NamedNodeMap snapshots.
//!
//! Removal and replacement freeze the previous value on the old wrapper
//! and release its cache key. Attaching a detached Attr installs that
//! same object under its new owner. Live registrations span turns in the
//! same World and are released with the document.
//!
//! ## Phase 2 simplification
//!
//! `namespaceURI` / `prefix` return `null` for every Attr;
//! `localName` equals the qualified name.  Full XML namespace
//! support lands in Phase 3 alongside XML document handling
//! (`m4-12-pr5b.md` Deferred #21).

#![cfg(feature = "engine")]

use elidex_ecs::Entity;

use super::super::shape;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyStorage, VmError,
};
use super::super::wrapper_intern::{WrapperKey, WrapperKind};
use super::super::{NativeFn, StringId, VmInner};

/// DOM §4.9.2. A detached attribute owns its snapshot and retains
/// its node document independently of any former owner element.
#[derive(Clone, Copy)]
pub(crate) enum AttrBinding {
    Live(Entity),
    Detached {
        document: Option<Entity>,
        value: StringId,
    },
}

pub(crate) struct AttrState {
    pub(crate) binding: AttrBinding,
    pub(crate) qualified_name: StringId,
}

impl AttrState {
    pub(crate) fn owner(&self) -> Option<Entity> {
        match self.binding {
            AttrBinding::Live(owner) => Some(owner),
            AttrBinding::Detached { .. } => None,
        }
    }
}

impl VmInner {
    /// Allocate `Attr.prototype` with `Node.prototype` as parent
    /// and install the `name` / `value` / `ownerElement` /
    /// `namespaceURI` / `prefix` / `localName` / `specified`
    /// accessor suite (WHATWG §4.9.2).
    pub(in crate::vm) fn register_attr_prototype(&mut self) {
        let parent = if matches!(
            self.global_scope_kind,
            super::super::GlobalScopeKind::Window
        ) {
            self.node_prototype
        } else {
            self.object_prototype
        };
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: parent,
            extensible: true,
        });
        self.attr_prototype = Some(proto_id);

        // Read-only accessors.
        for (name_sid, getter) in [
            (self.well_known.name, native_attr_get_name as NativeFn),
            (self.well_known.owner_element, native_attr_get_owner_element),
            (self.well_known.namespace_uri, native_attr_get_namespace_uri),
            (self.well_known.prefix, native_attr_get_prefix),
            (self.well_known.local_name, native_attr_get_local_name),
            (self.well_known.specified, native_attr_get_specified),
        ] {
            self.install_accessor_pair(
                proto_id,
                name_sid,
                getter,
                None,
                shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
        // `value` is read/write (§4.9.2).
        self.install_accessor_pair(
            proto_id,
            self.well_known.value,
            native_attr_get_value,
            Some(native_attr_set_value),
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
    }

    /// Allocate a fresh `Attr` wrapper backed by `state`.  Called
    /// from NamedNodeMap and `element.getAttributeNode`.
    pub(crate) fn alloc_attr(&mut self, state: AttrState) -> ObjectId {
        let proto = self
            .attr_prototype
            .expect("alloc_attr before register_attr_prototype");
        let id = self.alloc_object(Object {
            kind: ObjectKind::Attr,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(proto),
            extensible: false,
        });
        self.attr_states.insert(id, state);
        id
    }

    /// Identity-preserving allocation for *live* `Attr` wrappers
    /// (WHATWG DOM §4.9.2).  Returns the cached `ObjectId` for
    /// `(owner, qualified_name)` if one already exists, otherwise
    /// allocates a fresh wrapper via [`Self::alloc_attr`] and
    /// caches it.  Callers must only invoke this for attributes
    /// known to be present on the owner — detached wrappers are
    /// never cached and must go through [`Self::alloc_attr`]
    /// directly with `AttrBinding::Detached`.
    pub(crate) fn cached_or_alloc_attr_live(
        &mut self,
        owner: Entity,
        qualified_name: StringId,
    ) -> ObjectId {
        self.intern_wrapper(
            WrapperKey::entity_named(owner, WrapperKind::Attr, qualified_name),
            |vm| {
                vm.alloc_attr(AttrState {
                    binding: AttrBinding::Live(owner),
                    qualified_name,
                })
            },
        )
    }

    /// Drop the cached `Attr` wrapper for `(owner, qualified_name)`
    /// when the named attribute is leaving the owner's attribute
    /// list (`removeAttribute` / `removeAttributeNode` /
    /// `toggleAttribute(off)` / `removeNamedItem` /
    /// `setAttributeNode` / `setNamedItem`).  A subsequent
    /// `getAttributeNode` for the same name allocates a fresh
    /// wrapper distinct from any caller-held handle to the prior
    /// incarnation.  No-op when no entry exists.
    pub(crate) fn invalidate_attr_cache_entry(&mut self, owner: Entity, qualified_name: StringId) {
        if let Some(hd) = self.host_data.as_deref_mut() {
            hd.wrapper_store.remove(&WrapperKey::entity_named(
                owner,
                WrapperKind::Attr,
                qualified_name,
            ));
        }
    }
}

// -------------------------------------------------------------------------
// Brand check
// -------------------------------------------------------------------------

/// Recover the `AttrState` for a receiver, or throw
/// "Illegal invocation" TypeError when the receiver isn't an Attr.
fn require_attr_receiver<'a>(
    ctx: &'a NativeContext<'_>,
    this: JsValue,
    accessor: &'static str,
) -> Result<(ObjectId, &'a AttrState), VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error(format!(
            "Failed to execute '{accessor}' on 'Attr': Illegal invocation"
        )));
    };
    if !matches!(ctx.vm.get_object(id).kind, ObjectKind::Attr) {
        return Err(VmError::type_error(format!(
            "Failed to execute '{accessor}' on 'Attr': Illegal invocation"
        )));
    }
    let state = ctx.vm.attr_states.get(&id).ok_or_else(|| {
        VmError::type_error(format!(
            "Failed to execute '{accessor}' on 'Attr': Illegal invocation"
        ))
    })?;
    Ok((id, state))
}

// -------------------------------------------------------------------------
// Accessors
// -------------------------------------------------------------------------

pub(super) fn native_attr_get_name(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, state) = require_attr_receiver(ctx, this, "name")?;
    Ok(JsValue::String(state.qualified_name))
}

/// `localName` — Phase 2 simplification returns the same value as
/// `name` (XML namespace parsing lands in Phase 3).
fn native_attr_get_local_name(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, state) = require_attr_receiver(ctx, this, "localName")?;
    Ok(JsValue::String(state.qualified_name))
}

/// `namespaceURI` / `prefix` — always `null` under HTML-only
/// handling (plan §Deferred #21).
fn native_attr_get_namespace_uri(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_attr_receiver(ctx, this, "namespaceURI")?;
    Ok(JsValue::Null)
}

fn native_attr_get_prefix(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_attr_receiver(ctx, this, "prefix")?;
    Ok(JsValue::Null)
}

/// `specified` — legacy, always `true` per WHATWG §4.9.2.
fn native_attr_get_specified(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_attr_receiver(ctx, this, "specified")?;
    Ok(JsValue::Boolean(true))
}

pub(super) fn is_attr(ctx: &NativeContext<'_>, this: JsValue) -> bool {
    matches!(this, JsValue::Object(id) if ctx.vm.attr_states.contains_key(&id))
}

pub(super) fn native_attr_get_owner_document(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let binding = require_attr_receiver(ctx, this, "ownerDocument")?.1.binding;
    let document = attr_document(ctx, binding);
    Ok(super::dom_bridge::wrap_entity_or_null(ctx.vm, document))
}

fn attr_document(ctx: &mut NativeContext<'_>, binding: AttrBinding) -> Option<Entity> {
    ctx.host_if_bound().and_then(|host| match binding {
        AttrBinding::Live(owner) => host.dom().node_document(owner),
        AttrBinding::Detached { document, .. } => {
            document.and_then(|doc| host.dom().node_document(doc))
        }
    })
}

/// DOM §4.4, clone a single node, attribute branch. Read after conversion.
pub(super) fn copy_attr(
    ctx: &mut NativeContext<'_>,
    source: JsValue,
    destination: Option<Entity>,
) -> Result<JsValue, VmError> {
    let state = require_attr_receiver(ctx, source, "clone")?.1;
    let qualified_name = state.qualified_name;
    let binding = state.binding;
    let document = destination.or_else(|| attr_document(ctx, binding));
    let JsValue::String(value) = native_attr_get_value(ctx, source, &[])? else {
        unreachable!()
    };
    Ok(JsValue::Object(ctx.vm.alloc_attr(AttrState {
        qualified_name,
        binding: AttrBinding::Detached { document, value },
    })))
}

fn native_attr_get_owner_element(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, state) = require_attr_receiver(ctx, this, "ownerElement")?;
    // Detached wrappers always report `null` — the snapshot is
    // frozen and ignores any subsequent same-name mutations on
    // the former owner.
    let Some(owner) = state.owner() else {
        return Ok(JsValue::Null);
    };
    let qname = state.qualified_name;
    // Resolve the attribute name outside the ECS borrow.
    let name_str = ctx.vm.strings.dom_string(qname);
    // Post-unbind: treat as detached — return `null` rather than
    // panicking via `HostData::dom()` is_bound assert.
    let still_attached = ctx
        .host_if_bound()
        .is_some_and(|host| host.dom().has_attribute(owner, &name_str));
    if still_attached {
        Ok(JsValue::Object(ctx.vm.create_element_wrapper(owner)))
    } else {
        Ok(JsValue::Null)
    }
}

pub(super) fn native_attr_get_value(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (_, state) = require_attr_receiver(ctx, this, "value")?;
    // Detached wrappers return the snapshot captured at detach
    // time, regardless of any post-detachment state on the former
    // owner.
    let owner = match state.binding {
        AttrBinding::Live(owner) => owner,
        AttrBinding::Detached { value, .. } => return Ok(JsValue::String(value)),
    };
    let qname = state.qualified_name;
    let empty = ctx.vm.well_known.empty;
    // Post-unbind live Attr: report empty string rather than
    // panicking via `HostData::dom()` is_bound assert.  Split the
    // dom + strings borrow so the borrowed value can be interned
    // without the per-call `String::from` clone the owned getter
    // would allocate.
    let sid = match ctx.dom_and_strings_if_bound() {
        Some((dom, strings)) => {
            let name_str = strings.dom_string(qname);
            dom.with_attribute(owner, &name_str, |v| match v {
                None => empty,
                Some(s) => strings.intern_or_alias(empty, s),
            })
        }
        None => empty,
    };
    Ok(JsValue::String(sid))
}

pub(super) fn native_attr_set_value(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (attr_id, _) = require_attr_receiver(ctx, this, "value")?;
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    // Web IDL §3.2.10 ToString can remove or reattach this Attr. DOM
    // §4.9.2 reads attachment only after that conversion succeeds.
    let value_sid = super::super::coerce::to_string(ctx.vm, val)?;
    let Some(state) = ctx.vm.attr_states.get_mut(&attr_id) else {
        return Ok(JsValue::Undefined);
    };
    // Detached wrappers update the snapshot in place (WHATWG §4.9.2
    // "set an existing attribute value" step 1: element == null →
    // mutate the Attr's value but DON'T reach a former owner). This is
    // record-less by construction (no chokepoint write → no
    // `apply_set_attribute` call → no record, invariant I1; A2×A2
    // corner). Live wrappers with a still-attached backing attribute
    // write through to the owner's `Attributes` component (step 5).
    // Live wrappers whose attribute was already removed are ignored —
    // this avoids silently re-attaching a removed attr.
    let owner = match &mut state.binding {
        AttrBinding::Live(owner) => *owner,
        AttrBinding::Detached { value, .. } => {
            *value = value_sid;
            return Ok(JsValue::Undefined);
        }
    };
    let name_str = ctx.vm.strings.dom_string(state.qualified_name);
    // Post-unbind live Attr: setter is a no-op — matches the
    // detached-Attr doc ("setter does not reach the former
    // owner") and avoids panicking via `HostData::dom()`.
    let Some(host) = ctx.host_if_bound() else {
        return Ok(JsValue::Undefined);
    };
    let attached = host.dom().has_attribute(owner, &name_str);
    if attached {
        let new_value = ctx.vm.strings.dom_string(value_sid);
        // One-issue-one-way (B2-Slice-3): the attached `attr.value = …` write is
        // the SAME record-producing shim as the reflected IDL setters —
        // `apply_set_attribute` (the `EcsDom::set_attribute` chokepoint + the
        // §4.9 "attributes" record, a same-value write still records, I4) +
        // `commit_notify_records` (push bound to drain, I9). Delegate to
        // `attr_set` rather than re-inline it. The Attr's verbatim qualified name
        // is the key (NO resolver — node-identity op, §4.2); `attr_set` returns a
        // `bool` `did_set` this site ignores.
        super::element_attrs::attr_set(ctx, owner, &name_str, new_value);
    }
    Ok(JsValue::Undefined)
}

/// DOM §4.4. Tree wrappers and attributes can occupy either argument.
#[derive(Clone, Copy)]
pub(super) enum Relation {
    Same,
    Equal,
    Contains,
    Position,
}

struct NodeInput {
    id: ObjectId,
    entity: Option<Entity>,
    name: Option<StringId>,
}

impl NodeInput {
    fn read(ctx: &mut NativeContext<'_>, value: JsValue, method: &str) -> Result<Self, VmError> {
        let JsValue::Object(id) = value else {
            return Err(VmError::type_error("Expected Node"));
        };
        if let Some(attr) = ctx.vm.attr_states.get(&id) {
            return Ok(Self {
                id,
                entity: attr.owner(),
                name: Some(attr.qualified_name),
            });
        }
        let node = super::node_proto::require_node_arg(ctx, value, method)?;
        Ok(Self {
            id,
            entity: Some(node),
            name: None,
        })
    }

    fn position(&self, ctx: &mut NativeContext<'_>, other: &Self) -> u32 {
        use elidex_ecs::{
            DOCUMENT_POSITION_DISCONNECTED, DOCUMENT_POSITION_FOLLOWING,
            DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC, DOCUMENT_POSITION_PRECEDING,
        };
        if self.id == other.id {
            return 0;
        }
        if let (Some(a), Some(b)) = (self.entity, other.entity) {
            let left = self.name.map(|name| ctx.vm.strings.dom_string(name));
            let right = other.name.map(|name| ctx.vm.strings.dom_string(name));
            if let Some(order) = ctx.host_if_bound().and_then(|host| {
                elidex_dom_api::node_methods::compare_with_attributes(
                    host.dom(),
                    a,
                    left.as_ref(),
                    b,
                    right.as_ref(),
                )
            }) {
                return order;
            }
        }
        DOCUMENT_POSITION_DISCONNECTED
            | DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC
            | if self.id.0 < other.id.0 {
                DOCUMENT_POSITION_FOLLOWING
            } else {
                DOCUMENT_POSITION_PRECEDING
            }
    }
}

/// Tree-only calls keep their existing handler and unbound behavior.
pub(super) fn attribute_relation(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    relation: Relation,
) -> Result<Option<JsValue>, VmError> {
    let other = args.first().copied().unwrap_or(JsValue::Undefined);
    if !is_attr(ctx, this) && !is_attr(ctx, other) {
        return Ok(None);
    }
    let method = match relation {
        Relation::Same => "isSameNode",
        Relation::Equal => "isEqualNode",
        Relation::Contains => "contains",
        Relation::Position => "compareDocumentPosition",
    };
    let a = NodeInput::read(ctx, this, method)?;
    if !matches!(relation, Relation::Position)
        && matches!(other, JsValue::Null | JsValue::Undefined)
    {
        return Ok(Some(JsValue::Boolean(false)));
    }
    let b = NodeInput::read(ctx, other, method)?;
    let result = match relation {
        Relation::Position => JsValue::Number(f64::from(a.position(ctx, &b))),
        Relation::Equal if a.name.is_some() && a.name == b.name => {
            let left = native_attr_get_value(ctx, this, &[])?;
            let right = native_attr_get_value(ctx, other, &[])?;
            JsValue::Boolean(left == right)
        }
        Relation::Equal | Relation::Same | Relation::Contains => JsValue::Boolean(a.id == b.id),
    };
    Ok(Some(result))
}
