//! `HTMLOptionsCollection.prototype` intrinsic — the `select.options`
//! mutable surface (HTML §2.6.4.3 `#the-htmloptionscollection-interface`).
//! Subclass of `HTMLCollection.prototype`; everything inherited (`length` /
//! `item` / `namedItem` / `[Symbol.iterator]`) flows through the
//! parent prototype, while this module installs the four
//! Options-only members:
//!
//! - `add(option, before?)` — same algorithm as
//!   `HTMLSelectElement.prototype.add` (HTML §4.10.7 `#dom-select-add`),
//!   reached here via the collection's root entity.
//! - `remove(idx)` — option-at-index detach.  Mirrors
//!   `HTMLSelectElement.prototype.remove(idx)` numeric overload
//!   (HTML §4.10.7 `#dom-select-remove` / §2.6.4.3
//!   `#dom-htmloptionscollection-remove`).
//! - `length` setter — extends with bare `<option>` elements or
//!   truncates from the end (HTML §2.6.4.3
//!   `#dom-htmloptionscollection-length`).  The getter is
//!   inherited from `HTMLCollection.prototype.length` accessor.
//! - `selectedIndex` (R/W) — alias for `select.selectedIndex`,
//!   exposed on the collection per HTML §2.6.4.3.
//!
//! ## Layering
//!
//! Per CLAUDE.md "Layering mandate", the option insert/remove/length
//! **algorithm** + `MutationRecord` production lives in the
//! engine-independent dom-api handlers
//! (`elidex_dom_api::element::select::{OptionsAdd, OptionsRemove,
//! OptionsSetLength}`); this module + `html_select_proto` only marshal
//! (brand-check + WebIDL union / `ToInt32` / `ToUint32` coercion) and
//! route through the shared `dispatch_options_*` helpers (B1.2b-2-select
//! convergence — One handler, both receivers).  `selectedIndex` stays a
//! selectedness query hoisted to `elidex_form` (D-3 / D-4 drift-hoist).
//!
//! ## Brand check
//!
//! The receiver must be an [`ObjectKind::HtmlCollection`] whose
//! backing [`elidex_dom_api::LiveCollection`] has
//! `CollectionFilter::Options`.  A non-Options HTMLCollection (e.g.
//! `getElementsByTagName` result) reaches a separate branch via the
//! `OPTIONS_INTERFACE` brand string and throws "Illegal invocation"
//! — preserving the WebIDL invariant that `.call(other_kind)` is
//! rejected.

#![cfg(feature = "engine")]

use elidex_dom_api::CollectionFilter;
use elidex_ecs::Entity;

use super::super::host_data::HostData;
use super::super::value::{JsValue, NativeContext, ObjectId, ObjectKind, VmError};
use super::super::VmInner;
use super::dom_collection::released_error;
use super::html_select_proto::{
    dispatch_options_add, dispatch_options_remove_index, dispatch_options_set_length,
    select_set_selected_index_impl,
};

const OPTIONS_INTERFACE: &str = "HTMLOptionsCollection";

/// What an object is as a list of options. The three option readers (the
/// receiver check below, and the indexed setter's `[[Set]]` and
/// `[[DefineOwnProperty]]` in [`super::legacy_own`]) all ask [`options_list`],
/// so a kept row is never read on an unbound VM. All but the last answer are
/// VM-defined.
pub(super) enum OptionsList {
    /// Not an `HtmlCollection` object.
    NotCollection,
    /// The VM is unbound; the row is not read.
    Unbound,
    /// Bound without a row: the document was released, and the filter went
    /// with the row, so an options list is not told from any other.
    Released,
    /// The empty object an unbound `select.options` read gives (see
    /// [`super::dom_collection::cached_form_collection`]): it has the options
    /// prototype and no `<select>`.
    Snapshot,
    /// A collection of something else.
    Other,
    /// The options of this `<select>`.
    Select(Entity),
}

pub(super) fn options_list(vm: &VmInner, id: ObjectId) -> OptionsList {
    if !matches!(vm.get_object(id).kind, ObjectKind::HtmlCollection) {
        return OptionsList::NotCollection;
    }
    if !vm.host_data.as_deref().is_some_and(HostData::is_bound) {
        return OptionsList::Unbound;
    }
    let Some(coll) = vm.live_collection_states.get(&id) else {
        return OptionsList::Released;
    };
    match (coll.filter(), coll.root()) {
        (CollectionFilter::Options, Some(select)) => OptionsList::Select(select),
        (CollectionFilter::Snapshot, _) => OptionsList::Snapshot,
        _ => OptionsList::Other,
    }
}

/// Brand check of `add`, `remove`, `length =` and `selectedIndex`. Returns the
/// `<select>` for the caller to forward to a select-side algorithm, or `None`
/// when the wrapper is inert (unbound, or the snapshot object). A released
/// object and every other receiver throw `TypeError`.
fn require_options_collection_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &'static str,
) -> Result<Option<Entity>, VmError> {
    let illegal = || {
        VmError::type_error(format!(
            "Failed to execute '{method}' on '{OPTIONS_INTERFACE}': Illegal invocation"
        ))
    };
    let JsValue::Object(id) = this else {
        return Err(illegal());
    };
    match options_list(ctx.vm, id) {
        OptionsList::Select(select) => Ok(Some(select)),
        OptionsList::Unbound | OptionsList::Snapshot => Ok(None),
        OptionsList::Released => Err(released_error()),
        OptionsList::NotCollection | OptionsList::Other => Err(illegal()),
    }
}

pub(super) fn native_options_add(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(select_entity) = require_options_collection_receiver(ctx, this, "add")? else {
        return Ok(JsValue::Undefined);
    };
    dispatch_options_add(ctx, select_entity, args)
}

pub(super) fn native_options_remove(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(select_entity) = require_options_collection_receiver(ctx, this, "remove")? else {
        return Ok(JsValue::Undefined);
    };
    let idx_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    dispatch_options_remove_index(ctx, select_entity, idx_arg)
}

pub(super) fn native_options_set_length(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(select_entity) = require_options_collection_receiver(ctx, this, "length")? else {
        return Ok(JsValue::Undefined);
    };
    dispatch_options_set_length(ctx, select_entity, args)
}

pub(super) fn native_options_get_selected_index(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(select_entity) = require_options_collection_receiver(ctx, this, "selectedIndex")?
    else {
        return Ok(JsValue::Number(-1.0));
    };
    let value = elidex_form::select_selected_index(ctx.host().dom(), select_entity);
    Ok(JsValue::Number(f64::from(value)))
}

pub(super) fn native_options_set_selected_index(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(select_entity) = require_options_collection_receiver(ctx, this, "selectedIndex")?
    else {
        return Ok(JsValue::Undefined);
    };
    select_set_selected_index_impl(ctx, select_entity, args)
}
