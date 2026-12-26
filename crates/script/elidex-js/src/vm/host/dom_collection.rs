//! Live DOM collections — `HTMLCollection` + `NodeList` (WHATWG DOM
//! §4.2.10 / §4.2.10.1).
//!
//! Both interfaces are implemented as payload-free `ObjectKind`
//! variants ([`ObjectKind::HtmlCollection`]
//! / [`ObjectKind::NodeList`])
//! with their filter state held in
//! [`VmInner::live_collection_states`](super::super::VmInner::live_collection_states)
//! as engine-independent
//! [`elidex_dom_api::LiveCollection`] values. Form-related accessors use
//! [`FormCollectionCache`] to select the wrapper prototype. The elements
//! getters currently share the HTMLCollection implementation of `namedItem`.
//!
//! ## Liveness
//!
//! Per spec, `HTMLCollection` is always live and `NodeList` is
//! live *except* when returned by `querySelectorAll` (§4.2.6).
//! That single static case is represented by
//! [`elidex_dom_api::CollectionFilter::Snapshot`] and constructed
//! via [`elidex_dom_api::LiveCollection::new_snapshot`]; every other
//! filter exposes the *observable* semantics that mutations made
//! after the collection is obtained are visible on subsequent
//! `length` / `item(i)` / indexed accesses.
//!
//! Cache validation against
//! [`elidex_ecs::EcsDom::inclusive_descendants_version`] lives
//! entirely inside the engine-independent
//! [`elidex_dom_api::LiveCollection`]; this
//! module supplies the marshalling + brand-check + named-property
//! lookup glue and forwards `length` / `item` / iteration calls
//! straight to the API's [`snapshot`](elidex_dom_api::LiveCollection::snapshot)
//! / [`item`](elidex_dom_api::LiveCollection::item) /
//! [`length`](elidex_dom_api::LiveCollection::length) accessors.
//!
//! ## GC contract
//!
//! The prototypes are rooted via the `proto_roots` array (gc.rs).
//! [`elidex_dom_api::LiveCollection`] stores only `Entity`, owned
//! `String` / `Vec<String>` (filter needles for
//! `ByTagName` / `ByName` / `ByClassNames`), `Vec<Entity>` (cached
//! snapshot + `Snapshot`-variant frozen list), and `u64` (cached
//! subtree version) — **no `ObjectId` references** — so the trace
//! step has nothing to fan out. The sweep tail prunes
//! `live_collection_states` entries whose key `ObjectId` was
//! collected, same pattern as `headers_states` / `blob_data`.
//!
//! ## Brand check
//!
//! Methods on both prototypes route through
//! [`require_collection_receiver`] which extracts the backing
//! filter kind and issues "Illegal invocation" TypeError for
//! non-collection receivers (so `HTMLCollection.prototype.item.call({})`
//! throws, matching WebIDL brand semantics).

#![cfg(feature = "engine")]

use elidex_dom_api::{CollectionFilter, CollectionKind, LiveCollection};
use elidex_ecs::Entity;

use super::super::shape;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, VmError, ARRAY_ITER_KIND_VALUES,
};
use super::super::wrapper_intern::{WrapperKey, WrapperKind};
use super::super::{NativeFn, StringPool, VmInner};

// -------------------------------------------------------------------------
// Prototype registration
// -------------------------------------------------------------------------

impl VmInner {
    /// Allocate `HTMLCollection.prototype` and install `length` /
    /// `item` / `namedItem` / `[Symbol.iterator]`.  Shared methods
    /// (`length` / `item` / `@@iterator`) use HTMLCollection-tagged
    /// wrappers so brand-check failures surface `"HTMLCollection"`
    /// in the error message rather than the shared-native default.
    pub(in crate::vm) fn register_html_collection_prototype(&mut self) {
        let obj_proto = self.object_prototype;
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: obj_proto,
            extensible: true,
        });
        self.html_collection_prototype = Some(proto_id);

        self.install_accessor_pair(
            proto_id,
            self.well_known.length,
            native_hc_length_get,
            None,
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        self.install_native_method(
            proto_id,
            self.well_known.item,
            native_hc_item,
            shape::PropertyAttrs::METHOD,
        );
        self.install_native_method(
            proto_id,
            self.well_known.named_item,
            native_collection_named_item,
            shape::PropertyAttrs::METHOD,
        );
        self.install_symbol_iterator(proto_id, native_hc_iterator);
    }

    /// Allocate `NodeList.prototype` and install `length` / `item` /
    /// `forEach` / `[Symbol.iterator]`.  Shared methods use
    /// NodeList-tagged wrappers so brand-check error messages
    /// say `"NodeList"` when reached via `NodeList.prototype.*`.
    pub(in crate::vm) fn register_node_list_prototype(&mut self) {
        let obj_proto = self.object_prototype;
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: obj_proto,
            extensible: true,
        });
        self.node_list_prototype = Some(proto_id);

        self.install_accessor_pair(
            proto_id,
            self.well_known.length,
            native_nl_length_get,
            None,
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        self.install_native_method(
            proto_id,
            self.well_known.item,
            native_nl_item,
            shape::PropertyAttrs::METHOD,
        );
        self.install_native_method(
            proto_id,
            self.well_known.for_each,
            native_node_list_for_each,
            shape::PropertyAttrs::METHOD,
        );
        self.install_symbol_iterator(proto_id, native_nl_iterator);
    }

    /// Install `[Symbol.iterator]` pointing at the per-interface
    /// iterator wrapper so brand-check errors reflect the prototype
    /// the user reached through.
    fn install_symbol_iterator(&mut self, proto_id: ObjectId, iter_fn: NativeFn) {
        let fn_id = self.create_native_function("[Symbol.iterator]", iter_fn);
        let sym_key = PropertyKey::Symbol(self.well_known_symbols.iterator);
        self.define_shaped_property(
            proto_id,
            sym_key,
            PropertyValue::Data(JsValue::Object(fn_id)),
            shape::PropertyAttrs::METHOD,
        );
    }

    /// Allocate `HTMLOptionsCollection.prototype` chained to
    /// [`Self::html_collection_prototype`] (HTML §2.6.4.3).
    /// Inherits `length` / `item` / `namedItem` / `[Symbol.iterator]`
    /// from the parent prototype and adds the four Options-only
    /// members:
    ///
    /// - `add(opt, before?)` — same algorithm as
    ///   `HTMLSelectElement.prototype.add` (HTML §4.10.7.5).
    /// - `remove(idx)` — option-at-index detach.
    /// - `length` setter — extends with bare `<option>` elements or
    ///   truncates from the end.
    /// - `selectedIndex` (R/W) — alias for
    ///   `HTMLSelectElement.prototype.selectedIndex`.
    pub(in crate::vm) fn register_html_options_collection_prototype(&mut self) {
        let parent = self
            .html_collection_prototype
            .expect("register_html_options_collection_prototype before HTMLCollection.prototype");
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(parent),
            extensible: true,
        });
        self.html_options_collection_prototype = Some(proto_id);

        let m = shape::PropertyAttrs::METHOD;
        self.install_native_method(
            proto_id,
            self.well_known.add,
            super::html_options_collection::native_options_add,
            m,
        );
        self.install_native_method(
            proto_id,
            self.well_known.remove,
            super::html_options_collection::native_options_remove,
            m,
        );

        let attrs = shape::PropertyAttrs::WEBIDL_RO_ACCESSOR;
        // `length` getter is inherited from HTMLCollection.prototype;
        // we install an OWN accessor pair so the setter can write
        // through to the option list.  The getter delegates to the
        // shared `native_hc_length_get` body used by HTMLCollection.
        self.install_accessor_pair(
            proto_id,
            self.well_known.length,
            native_hc_length_get,
            Some(super::html_options_collection::native_options_set_length),
            attrs,
        );
        self.install_accessor_pair(
            proto_id,
            self.well_known.selected_index,
            super::html_options_collection::native_options_get_selected_index,
            Some(super::html_options_collection::native_options_set_selected_index),
            attrs,
        );
    }

    /// Allocate a new collection wrapper backed by `coll`. The
    /// returned `ObjectId` carries `ObjectKind::HtmlCollection` or
    /// `ObjectKind::NodeList` (chosen by the collection's
    /// [`CollectionKind`]) and points at the matching prototype.
    ///
    /// `HtmlCollection`-kinded collections whose filter is
    /// [`CollectionFilter::Options`] route to
    /// [`Self::html_options_collection_prototype`] (a subclass of
    /// `HTMLCollection.prototype`) so `select.options.add` / `remove`
    /// / `length =` / `selectedIndex` reach the Options-only
    /// members.
    ///
    /// Convention: do **not** add new collection variants by
    /// extending [`ObjectKind`]; extend
    /// [`elidex_dom_api::CollectionFilter`] (and where needed
    /// [`elidex_dom_api::CollectionKind`]) instead. The two-enum
    /// split here is purely engine-bound (`ObjectKind` selects a
    /// prototype + brand) — collection *shape* belongs in the
    /// engine-independent crate.
    pub(crate) fn alloc_collection(&mut self, coll: LiveCollection) -> ObjectId {
        let (object_kind, proto) = match coll.kind() {
            CollectionKind::HtmlCollection => {
                let proto = if matches!(coll.filter(), CollectionFilter::Options) {
                    self.html_options_collection_prototype.expect(
                        "alloc_collection(Options) before register_html_options_collection_prototype",
                    )
                } else {
                    self.html_collection_prototype
                        .expect("alloc_collection before register_html_collection_prototype")
                };
                (ObjectKind::HtmlCollection, proto)
            }
            CollectionKind::NodeList => (
                ObjectKind::NodeList,
                self.node_list_prototype
                    .expect("alloc_collection before register_node_list_prototype"),
            ),
        };
        let id = self.alloc_object(Object {
            kind: object_kind,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(proto),
            extensible: true,
        });
        self.insert_collection(id, coll);
        id
    }

    /// Give the wrapper its row, and charge what the row owns to the GC
    /// (VM-defined). What a later read adds is charged by [`with_collection`].
    fn insert_collection(&mut self, id: ObjectId, coll: LiveCollection) {
        self.gc_bytes_since_last = self
            .gc_bytes_since_last
            .saturating_add(coll.retained_bytes());
        self.live_collection_states.insert(id, coll);
    }
}

// -------------------------------------------------------------------------
// `[SameObject]`-cached form collection helper
// -------------------------------------------------------------------------

/// Identifies which `[SameObject]` wrapper kind backs a form-related
/// HTMLCollection accessor.  Used by [`cached_form_collection`] to
/// pick the correct [`WrapperKind`] for the unified wrapper-identity
/// store without exposing the seam key details to every prototype
/// call site.
#[derive(Clone, Copy)]
pub(super) enum FormCollectionCache {
    /// The wrapper key combines [`WrapperKind::FormControlsCollection`]
    /// with the form or fieldset entity. The key identifies the accessor's
    /// receiver even when the collection's members have other form owners.
    FormControls,
    /// `select.options` → [`WrapperKind::OptionsCollection`], keyed by
    /// the owner `<select>` entity.
    Options,
}

impl FormCollectionCache {
    /// The unified [`WrapperKind`] backing this form-collection accessor.
    fn kind(self) -> WrapperKind {
        match self {
            Self::FormControls => WrapperKind::FormControlsCollection,
            Self::Options => WrapperKind::OptionsCollection,
        }
    }
}

/// HTML §4.10.4 gives each control a live NodeList. Hidden inputs
/// return null without discarding the previously exposed list.
pub(super) fn control_labels(ctx: &mut NativeContext<'_>, receiver: Option<Entity>) -> JsValue {
    let Some(control) = receiver else {
        return JsValue::Object(ctx.vm.alloc_collection(LiveCollection::new_snapshot(
            Vec::new(),
            CollectionKind::NodeList,
        )));
    };
    let dom = ctx.host().dom();
    if !elidex_form::is_labelable_element(dom, control) {
        return JsValue::Null;
    }
    elidex_form::ensure_label_index(dom, control);
    JsValue::Object(
        ctx.vm
            .intern_wrapper(WrapperKey::entity(control, WrapperKind::Labels), |vm| {
                vm.alloc_collection(LiveCollection::new(
                    control,
                    CollectionFilter::Labels,
                    CollectionKind::NodeList,
                ))
            }),
    )
}

/// Reuse a bound receiver's wrapper for repeated reads of `form.elements`,
/// `fieldset.elements` and `select.options`. An unbound call gets a fresh
/// empty snapshot. Both paths choose the prototype through the cache kind.
///
/// Options use HTMLOptionsCollection. Both elements getters currently use
/// HTMLCollection, as required for fieldset (HTML §4.10.15). A form needs
/// HTMLFormControlsCollection (§§4.10.3 and 2.6.4.2), whose namedItem
/// returns a RadioNodeList for multiple matches (`#11-tags-radionodelist`).
pub(super) fn cached_form_collection(
    vm: &mut VmInner,
    entity: Option<Entity>,
    filter: CollectionFilter,
    cache: FormCollectionCache,
) -> ObjectId {
    let Some(entity) = entity else {
        let snapshot = LiveCollection::new_snapshot(Vec::new(), CollectionKind::HtmlCollection);
        return alloc_form_collection_wrapper(vm, snapshot, cache);
    };
    vm.intern_wrapper(WrapperKey::entity(entity, cache.kind()), |vm| {
        let coll = LiveCollection::new(entity, filter, CollectionKind::HtmlCollection);
        alloc_form_collection_wrapper(vm, coll, cache)
    })
}

/// Allocate a collection wrapper whose prototype matches `cache`'s
/// subclass (rather than [`VmInner::alloc_collection`]'s
/// filter-derived choice).  Needed for the unbound-fallback path
/// where `LiveCollection::new_snapshot` carries
/// `CollectionFilter::Snapshot` instead of the actual filter, so
/// `alloc_collection` can't infer the subclass on its own.
fn alloc_form_collection_wrapper(
    vm: &mut VmInner,
    coll: LiveCollection,
    cache: FormCollectionCache,
) -> ObjectId {
    let proto = match cache {
        FormCollectionCache::Options => vm.html_options_collection_prototype.expect(
            "alloc_form_collection_wrapper(Options) before register_html_options_collection_prototype",
        ),
        FormCollectionCache::FormControls => vm
            .html_collection_prototype
            .expect("alloc_form_collection_wrapper before register_html_collection_prototype"),
    };
    let id = vm.alloc_object(Object {
        kind: ObjectKind::HtmlCollection,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: Some(proto),
        extensible: true,
    });
    vm.insert_collection(id, coll);
    id
}

// -------------------------------------------------------------------------
// Native methods
// -------------------------------------------------------------------------

/// Brand-check helper — recover the `ObjectId` + whether the
/// receiver is an HTMLCollection (vs NodeList), enforcing per-method
/// interface contracts.
///
/// `interface` is the name of the prototype the method was installed
/// on (`"HTMLCollection"` or `"NodeList"`).  It drives both the
/// error message AND the accepted receiver kinds: HTMLCollection's
/// prototype accepts HTMLCollection receivers, NodeList's prototype
/// accepts NodeList receivers.  Shared methods (`length` / `item` /
/// `@@iterator`) are installed on BOTH prototypes via per-interface
/// wrapper natives so the error message reflects the prototype the
/// caller reached through — e.g.
/// `NodeList.prototype.length.call({})` reports
/// `"Failed to execute 'length' on 'NodeList'"`.
///
/// Returns a TypeError for non-collection receivers or mismatched
/// collection kinds so `.call({})` and cross-interface
/// `.call(otherKind)` both throw a `TypeError` (WebIDL brand check; the
/// "Illegal invocation" message text is not spec-prescribed).
fn require_collection_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &'static str,
    interface: &'static str,
) -> Result<(ObjectId, bool), VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on '{interface}': Illegal invocation"
        )));
    };
    let kind_is_html = matches!(ctx.vm.get_object(id).kind, ObjectKind::HtmlCollection);
    let kind_is_node_list = matches!(ctx.vm.get_object(id).kind, ObjectKind::NodeList);
    // `interface == "NodeList"` accepts only NodeList receivers;
    // every other interface value (including the two wrapper-less
    // HTMLCollection-only natives below) accepts only HTMLCollection.
    let ok = if interface == "NodeList" {
        kind_is_node_list
    } else {
        kind_is_html
    };
    if !ok {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on '{interface}': Illegal invocation"
        )));
    }
    Ok((id, kind_is_html))
}

/// Run `f` against the receiver's `LiveCollection`, the bound DOM and the string
/// pool. Rows of `live_collection_states` are read in two places: here, and in
/// [`super::html_options_collection::options_list`], which asks only for the root
/// and the filter. Both tell apart the two states in which there is nothing to
/// read; here (VM-defined):
///
/// - unbound: `fallback`, and the row is left as it was;
/// - bound without a row (the document was released): `TypeError`.
pub(super) fn with_collection<R>(
    vm: &mut VmInner,
    id: ObjectId,
    fallback: R,
    f: impl FnOnce(&elidex_ecs::EcsDom, &StringPool, &mut LiveCollection) -> R,
) -> Result<R, VmError> {
    let Some(host) = vm.host_data.as_deref().filter(|h| h.is_bound()) else {
        return Ok(fallback);
    };
    let Some(coll) = vm.live_collection_states.get_mut(&id) else {
        return Err(released_error());
    };
    let before = coll.snapshot_bytes();
    let out = f(host.dom_shared(), &vm.strings, coll);
    // A live list fills its snapshot at a read, not at allocation. The filter,
    // the other part of the charge, never changes.
    let grown = coll.snapshot_bytes().saturating_sub(before);
    vm.gc_bytes_since_last = vm.gc_bytes_since_last.saturating_add(grown);
    Ok(out)
}

/// A collection held past the end of its document. VM-defined.
pub(super) fn released_error() -> VmError {
    VmError::type_error("Failed to access a collection: its document has been released")
}

/// Resolve the backing entity list for a live collection receiver as
/// an owned `Vec`. Used by methods that need to hand the slice to JS
/// (`@@iterator`, `forEach`); fast-path
/// methods like `length` / `item(i)` should use [`with_collection`]
/// directly to avoid the per-call clone.
fn resolve_receiver_entities(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
) -> Result<Vec<Entity>, VmError> {
    with_collection(ctx.vm, id, Vec::new(), |dom, _, coll| {
        coll.snapshot(dom).to_vec()
    })
}

// Per-interface `length` getter wrappers — shared body, per-
// interface brand-failure message.
fn native_hc_length_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    collection_length_get_impl(ctx, this, "HTMLCollection")
}

fn native_nl_length_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    collection_length_get_impl(ctx, this, "NodeList")
}

fn collection_length_get_impl(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    interface: &'static str,
) -> Result<JsValue, VmError> {
    let (id, _) = require_collection_receiver(ctx, this, "length", interface)?;
    // Direct `LiveCollection::length` call avoids the per-access Vec
    // clone that `resolve_receiver_entities` performs.
    let len = with_collection(ctx.vm, id, 0, |dom, _, coll| coll.length(dom))?;
    #[allow(clippy::cast_precision_loss)]
    Ok(JsValue::Number(len as f64))
}

// Per-interface `item` wrappers.
fn native_hc_item(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    collection_item_impl(ctx, this, args, "HTMLCollection")
}

fn native_nl_item(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    collection_item_impl(ctx, this, args, "NodeList")
}

fn collection_item_impl(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    interface: &'static str,
) -> Result<JsValue, VmError> {
    let (id, _) = require_collection_receiver(ctx, this, "item", interface)?;
    // WebIDL `getter Element?/Node? item(unsigned long index)` declares a
    // REQUIRED argument — a zero-arg call throws `TypeError`, it does not
    // return null (matches the VM-wide canonical arity message).
    let Some(&raw) = args.first() else {
        return Err(VmError::type_error(format!(
            "Failed to execute 'item' on '{interface}': 1 argument required, but only 0 present."
        )));
    };
    let index = match raw {
        JsValue::Number(n) if n.is_finite() => {
            let trunc = n.trunc();
            if trunc < 0.0 {
                return Ok(JsValue::Null);
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let idx = trunc as usize;
            idx
        }
        v => {
            // WebIDL `unsigned long` — coerce; negatives / NaN map
            // to out-of-range (null).
            let n = super::super::coerce::to_int32(ctx.vm, v)?;
            if n < 0 {
                return Ok(JsValue::Null);
            }
            #[allow(clippy::cast_sign_loss)]
            let idx = n as usize;
            idx
        }
    };
    // Direct `LiveCollection::item` call avoids the per-access Vec
    // clone; the entity is copied out before `create_element_wrapper`
    // re-acquires `&mut ctx.vm`.
    let entity = with_collection(ctx.vm, id, None, |dom, _, coll| coll.item(index, dom))?;
    Ok(match entity {
        Some(e) => JsValue::Object(ctx.vm.create_element_wrapper(e)),
        None => JsValue::Null,
    })
}

fn native_collection_named_item(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    // HTMLCollection-only method — unconditionally brand-check
    // against HTMLCollection.  A NodeList receiver fails at the
    // require_collection_receiver call since `interface`=HTMLCollection
    // rejects non-HTMLCollection kinds.
    let (id, _is_html_collection) =
        require_collection_receiver(ctx, this, "namedItem", "HTMLCollection")?;
    collection_named_item(ctx, id, args)
}

pub(super) fn collection_named_item(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(arg) = args.first().copied() else {
        return Err(VmError::type_error("Failed to execute 'namedItem' on 'HTMLCollection': 1 argument required, but only 0 present."));
    };
    let sid = super::super::coerce::to_string(ctx.vm, arg)?;
    let result = with_collection(ctx.vm, id, None, |dom, strings, coll| {
        coll.named_item(dom, strings.get(sid))
    })?;
    Ok(super::dom_bridge::wrap_entity_or_null(ctx.vm, result))
}

// Per-interface `@@iterator` wrappers.
fn native_hc_iterator(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    collection_iterator_impl(ctx, this, args, "HTMLCollection")
}

fn native_nl_iterator(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    collection_iterator_impl(ctx, this, args, "NodeList")
}

fn collection_iterator_impl(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
    interface: &'static str,
) -> Result<JsValue, VmError> {
    let (id, _) = require_collection_receiver(ctx, this, "@@iterator", interface)?;
    let entities = resolve_receiver_entities(ctx, id)?;
    let values: Vec<JsValue> = entities
        .into_iter()
        .map(|e| JsValue::Object(ctx.vm.create_element_wrapper(e)))
        .collect();
    // Wrap the snapshot Array in an `ArrayIterator` so standard
    // `for ... of` consumption walks the snapshot.  The
    // `ARRAY_ITER_KIND_VALUES` discriminant selects the values-
    // yielding iterator (vs keys / entries).  Note: this iterator
    // reflects the *snapshot* at `@@iterator` time, not live DOM
    // changes that occur during iteration — consistent with
    // WHATWG §4.2.10 where the collection is live on access but
    // iteration uses IteratorProtocol over a captured Array.
    let array_id = ctx.vm.create_array_object(values);
    let proto = ctx.vm.array_iterator_prototype;
    let iter_obj = ctx.vm.alloc_object(Object {
        kind: ObjectKind::ArrayIterator(super::super::value::ArrayIterState {
            array_id: Some(array_id),
            index: 0,
            kind: ARRAY_ITER_KIND_VALUES,
        }),
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    Ok(JsValue::Object(iter_obj))
}

fn native_node_list_for_each(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    // NodeList-only method — brand-check against NodeList.
    let (id, _) = require_collection_receiver(ctx, this, "forEach", "NodeList")?;
    let callback = args.first().copied().unwrap_or(JsValue::Undefined);
    let this_arg = args.get(1).copied().unwrap_or(JsValue::Undefined);
    let callable = match callback {
        JsValue::Object(oid) => ctx.vm.get_object(oid).kind.is_callable(),
        _ => false,
    };
    if !callable {
        return Err(VmError::type_error(
            "Failed to execute 'forEach' on 'NodeList': callback is not callable".to_string(),
        ));
    }
    let entities = resolve_receiver_entities(ctx, id)?;
    for (idx, entity) in entities.into_iter().enumerate() {
        let value = JsValue::Object(ctx.vm.create_element_wrapper(entity));
        #[allow(clippy::cast_precision_loss)]
        let index_val = JsValue::Number(idx as f64);
        ctx.vm
            .call_value(callback, this_arg, &[value, index_val, this])?;
    }
    Ok(JsValue::Undefined)
}

// -------------------------------------------------------------------------
// Indexed property access (called from `ops_property::get_element`)
// -------------------------------------------------------------------------

/// Try to resolve `collection[index]` for HTMLCollection / NodeList
/// receivers.  Returns `Some(entity)` when the key is a valid
/// numeric index (or a numeric-string for HTMLCollection's legacy
/// named property fallback).  Returns `None` when the caller
/// should fall through to the regular property / prototype lookup
/// path (so non-index lookups like `coll.length` still see the
/// prototype accessor).
///
/// A key that is not an index returns `None` for a `NodeList` before the
/// row is read: a `NodeList` has no names, so even a released one falls
/// through for them.
///
/// Returns the backing `Entity` rather than a wrapped `JsValue`: the
/// wrapper is made after the DOM borrow in [`with_collection`] has ended.
pub(crate) fn try_indexed_get(
    vm: &mut VmInner,
    id: ObjectId,
    key: JsValue,
) -> Result<Option<Entity>, VmError> {
    let is_html_collection = matches!(vm.get_object(id).kind, ObjectKind::HtmlCollection);
    match key {
        JsValue::Number(n) if n.is_finite() => {
            let trunc = n.trunc();
            if (trunc - n).abs() > f64::EPSILON || trunc < 0.0 {
                Ok(None)
            } else {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let idx = trunc as usize;
                with_collection(vm, id, None, |dom, _, coll| coll.item(idx, dom))
            }
        }
        JsValue::String(sid) => {
            // Canonical array-index parse (ECMA-262 §7.1.22
            // CanonicalNumericIndexString): rejects
            // non-canonical forms like "01" / "+1" / "1.0" so
            // `coll['01']` does NOT alias `coll[1]`.  Reuses the
            // shared `parse_array_index_u32` helper that already
            // enforces the leading-zero + length constraints.
            let index = super::super::coerce_format::parse_array_index_u32(vm.strings.get(sid));
            if let Some(idx_u32) = index {
                let idx = idx_u32 as usize;
                with_collection(vm, id, None, |dom, _, coll| coll.item(idx, dom))
            } else if !is_html_collection {
                // Non-canonical-index string on a NodeList → no
                // named-property path (WHATWG; see HTMLCollection-
                // only `namedItem` below).
                Ok(None)
            } else {
                with_collection(vm, id, None, |dom, strings, coll| {
                    coll.named_item(dom, strings.get(sid))
                })
            }
        }
        _ => Ok(None),
    }
}
