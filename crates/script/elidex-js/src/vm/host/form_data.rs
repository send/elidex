//! `FormData` interface (WHATWG XHR §4).
//!
//! `FormData` is a WebIDL interface rooted at `Object` — not an
//! `EventTarget`, not a `Node`.  Prototype chain:
//!
//! ```text
//! FormData instance (ObjectKind::FormData, payload-free)
//!   → FormData.prototype  (this module)
//!     → Object.prototype
//! ```
//!
//! ## State storage
//!
//! Per-instance state lives **out-of-band** in
//! [`super::super::VmInner::form_data_states`], keyed by the
//! instance's own `ObjectId`.  The variant
//! [`super::super::value::ObjectKind::FormData`] is payload-free so
//! the per-variant size discipline of
//! [`super::super::value::ObjectKind`] is preserved.
//!
//! ## GC contract
//!
//! Each entry's value is either a `StringId` (pool-permanent) or the
//! `ObjectId` of a `File` (GC-managed).  The trace step in
//! `gc::trace::trace_work_list` (private to the [`super::super::gc`] module) walks the
//! `form_data_states` entry whose key is a marked FormData wrapper
//! and re-marks every `FormDataValue::File(id)` so the files
//! survive as long as the FormData itself is reachable.  The sweep
//! tail prunes dead-key entries from `form_data_states`.
//!
//! ## Implemented
//!
//! - The XHR §4 constructor accepts an optional HTMLFormElement and an
//!   optional nullable submitter. With no form it creates an empty list.
//!   For a form it takes the entry list of [`elidex_form::construct_entry_list`],
//!   which fires `formdata`.
//! - `.append(name, value, filename?)` /
//!   `.delete(name)` / `.get(name)` / `.getAll(name)` /
//!   `.has(name)` / `.set(name, value, filename?)`.
//! - `.forEach(callback, thisArg?)` / `.keys()` / `.values()` /
//!   `.entries()` / `[@@iterator]` (aliased to `.entries()`).

#![cfg(feature = "engine")]

use elidex_ecs::{DocumentEncoding, ElementNameQuery};
use elidex_form::{EntryValue, SubmitterError};

use super::super::shape::{self, PropertyAttrs};
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, StringId, VmError,
};
use super::super::webidl_string::to_usv_string;
use super::super::{NativeFn, VmInner};
use super::pair_iterator::{Kind, Source};

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// The value of an entry: a string or a `File` (XHR §4 `FormDataEntryValue`).
#[derive(Debug, Clone, Copy)]
pub(crate) enum FormDataValue {
    String(StringId),
    /// An object of the kind [`ObjectKind::File`].
    File(ObjectId),
}

/// One row in [`super::super::VmInner::form_data_states`].
#[derive(Debug, Clone, Copy)]
pub struct FormDataEntry {
    pub(crate) name: StringId,
    pub(crate) value: FormDataValue,
}

// ---------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------

impl VmInner {
    /// Allocate `FormData.prototype`, install its method suite +
    /// `[Symbol.iterator]`, and expose the `FormData` constructor
    /// on the global object.
    ///
    /// Called from `register_globals()` after `register_blob_global`
    /// so that the Blob fast path inside `append` / `set` can rely
    /// on a fully-installed `Blob.prototype`.
    ///
    /// # Panics
    ///
    /// Panics if `object_prototype` is `None` — would mean
    /// `register_prototypes` was skipped or the wrong order.
    pub(in crate::vm) fn register_form_data_global(&mut self) {
        let object_proto = self
            .object_prototype
            .expect("register_form_data_global called before register_prototypes");

        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(object_proto),
            extensible: true,
        });
        self.install_form_data_members(proto_id);
        self.form_data_prototype = Some(proto_id);

        let ctor = self.create_constructor_only_function("FormData", native_form_data_constructor);
        let proto_key = PropertyKey::String(self.well_known.prototype);
        self.define_shaped_property(
            ctor,
            proto_key,
            PropertyValue::Data(JsValue::Object(proto_id)),
            PropertyAttrs::BUILTIN,
        );
        let ctor_key = PropertyKey::String(self.well_known.constructor);
        self.define_shaped_property(
            proto_id,
            ctor_key,
            PropertyValue::Data(JsValue::Object(ctor)),
            PropertyAttrs::METHOD,
        );
        let name_sid = self.well_known.form_data_global;
        self.define_global_property(
            name_sid,
            PropertyValue::Data(JsValue::Object(ctor)),
            PropertyAttrs::METHOD,
        );
    }

    fn install_form_data_members(&mut self, proto_id: ObjectId) {
        let wk = &self.well_known;
        let entries = [
            (wk.append, native_fd_append as NativeFn),
            (wk.delete_str, native_fd_delete as NativeFn),
            (wk.get, native_fd_get as NativeFn),
            (wk.get_all, native_fd_get_all as NativeFn),
            (wk.has, native_fd_has as NativeFn),
            (wk.set, native_fd_set as NativeFn),
            (wk.for_each, native_fd_for_each as NativeFn),
            (wk.keys, native_fd_keys as NativeFn),
            (wk.values, native_fd_values as NativeFn),
            (wk.entries, native_fd_entries as NativeFn),
        ];
        let entries_sid = wk.entries;
        let mut entries_fn_id: Option<ObjectId> = None;
        for (name_sid, func) in entries {
            let fn_id = self.install_native_method(proto_id, name_sid, func, PropertyAttrs::METHOD);
            if name_sid == entries_sid {
                entries_fn_id = Some(fn_id);
            }
        }
        let entries_fn_id = entries_fn_id.expect("entries method id not captured during install");

        // `FormData.prototype[Symbol.iterator] === .entries` —
        // WHATWG XHR §4 IDL `iterable<USVString, FormDataEntryValue>`
        // mirrors `Map.prototype` precedent.
        let sym_iter_key = PropertyKey::Symbol(self.well_known_symbols.iterator);
        self.define_shaped_property(
            proto_id,
            sym_iter_key,
            PropertyValue::Data(JsValue::Object(entries_fn_id)),
            PropertyAttrs::METHOD,
        );
    }
}

// ---------------------------------------------------------------------------
// Constructor
// ---------------------------------------------------------------------------

const CONSTRUCTOR: &str = "Failed to construct 'FormData'";

/// `new FormData(form, submitter)` (XHR §4). The entry list is that of HTML §4.10.22.4.
fn native_form_data_constructor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(id) = this else {
        unreachable!("constructor `this` is always an Object after `do_new`");
    };

    // Web IDL converts both arguments before the steps run.
    let form = match args.first().copied().unwrap_or(JsValue::Undefined) {
        JsValue::Undefined => None,
        value => Some(
            html_element_argument(ctx, value)
                .filter(|&e| {
                    ctx.host()
                        .dom()
                        .matches_element_name(e, ElementNameQuery::Html("form"))
                })
                .ok_or_else(|| {
                    VmError::type_error(format!(
                        "{CONSTRUCTOR}: parameter 1 is not of type 'HTMLFormElement'."
                    ))
                })?,
        ),
    };
    let submitter = match args.get(1).copied().unwrap_or(JsValue::Undefined) {
        JsValue::Undefined | JsValue::Null => None,
        value => Some(html_element_argument(ctx, value).ok_or_else(|| {
            VmError::type_error(format!(
                "{CONSTRUCTOR}: parameter 2 is not of type 'HTMLElement'."
            ))
        })?),
    };

    // Step 1.1.
    if let (Some(form), Some(submitter)) = (form, submitter) {
        check_submitter(ctx, form, submitter, CONSTRUCTOR)?;
    }
    let entries = match form {
        // Steps 1.2 to 1.4. The object of the `formdata` event is another one, with
        // another list.
        Some(form) => construct_entry_list(ctx, form, submitter)?.ok_or_else(|| {
            VmError::dom_exception(
                ctx.vm.well_known.dom_exc_invalid_state_error,
                format!("{CONSTRUCTOR}: The form is constructing its entry list."),
            )
        })?,
        None => Vec::new(),
    };
    ctx.vm.get_object_mut(id).kind = ObjectKind::FormData;
    ctx.vm.form_data_states.insert(id, entries);
    Ok(JsValue::Object(id))
}

/// The element of an `HTMLElement` argument, or `None` for every other value.
pub(super) fn html_element_argument(
    ctx: &mut NativeContext<'_>,
    value: JsValue,
) -> Option<elidex_ecs::Entity> {
    let entity = super::event_target::entity_from_this(ctx, value)?;
    ctx.host().dom().is_html_namespace(entity).then_some(entity)
}

/// [`elidex_form::check_submitter`] with the exceptions of the method `failed` names.
pub(super) fn check_submitter(
    ctx: &mut NativeContext<'_>,
    form: elidex_ecs::Entity,
    submitter: elidex_ecs::Entity,
    failed: &str,
) -> Result<(), VmError> {
    elidex_form::check_submitter(ctx.host().dom(), form, submitter).map_err(|error| match error {
        SubmitterError::NotSubmitButton => VmError::type_error(format!(
            "{failed}: The specified element is not a submit button."
        )),
        SubmitterError::NotOwnedByForm => VmError::dom_exception(
            ctx.vm.well_known.dom_exc_not_found_error,
            format!("{failed}: The specified element is not owned by this form element."),
        ),
    })
}

/// *Constructing the entry list* (HTML §4.10.22.4) of `form` and `submitter`. `None` if the
/// form is constructing its entry list.
pub(super) fn construct_entry_list(
    ctx: &mut NativeContext<'_>,
    form: elidex_ecs::Entity,
    submitter: Option<elidex_ecs::Entity>,
) -> Result<Option<Vec<FormDataEntry>>, VmError> {
    elidex_form::construct_entry_list(ctx, form, submitter, DocumentEncoding::default())
}

impl elidex_form::FormEventSink for NativeContext<'_> {
    type EntryList = Vec<FormDataEntry>;
    type Error = VmError;

    fn dom(&mut self) -> &mut elidex_ecs::EcsDom {
        self.host().dom()
    }

    fn fire_formdata(
        &mut self,
        form: elidex_ecs::Entity,
        entries: Vec<elidex_form::FormDataEntry>,
    ) -> Result<Self::EntryList, VmError> {
        let id = alloc_form_data(self, entries);
        // The event holds the object during the walk.
        let _ = super::event_target_dispatch::dispatch_formdata_event(self, form, id);
        // No collection runs inside a native call, so the files of the copy live until
        // the caller stores it.
        let list = self.vm.form_data_states.get(&id);
        Ok(list.cloned().unwrap_or_default())
    }

    fn fire_reset(&mut self, form: elidex_ecs::Entity) -> Result<bool, VmError> {
        let reset = self.vm.well_known.reset_event;
        let outcome = super::event_target_dispatch::dispatch_simple_event(
            self, form, reset, /*bubbles=*/ true, /*cancelable=*/ true,
        );
        Ok(outcome.is_not_canceled())
    }
}

/// A new `FormData` object of `entries`. A file of the list becomes a `File`.
fn alloc_form_data(
    ctx: &mut NativeContext<'_>,
    entries: Vec<elidex_form::FormDataEntry>,
) -> ObjectId {
    // No collection runs inside a native call, so each new `File` lives until the
    // list below holds it.
    let entries: Vec<FormDataEntry> = entries
        .into_iter()
        .map(|entry| {
            let value = match entry.value {
                EntryValue::String(value) => {
                    FormDataValue::String(ctx.vm.strings.intern(&value.to_scalar()))
                }
                EntryValue::File {
                    name,
                    mime_type,
                    bytes,
                } => {
                    let name = ctx.vm.strings.intern(&name);
                    let mime_type = ctx.vm.strings.intern(&mime_type);
                    FormDataValue::File(super::file::create_file_from_bytes(
                        ctx.vm,
                        name,
                        mime_type,
                        bytes,
                        super::super::natives_date::now_epoch_ms(),
                    ))
                }
            };
            FormDataEntry {
                name: ctx.vm.strings.intern(&entry.name.to_scalar()),
                value,
            }
        })
        .collect();
    let proto = ctx.vm.form_data_prototype;
    let id = ctx.vm.alloc_object(Object {
        kind: ObjectKind::FormData,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    ctx.vm.form_data_states.insert(id, entries);
    id
}

// ---------------------------------------------------------------------------
// Methods
// ---------------------------------------------------------------------------

/// `append(name, value, filename?)` — WHATWG XHR §4.  Always
/// appends to the entry list (no replace-and-append semantics, that
/// is `set`'s job).
fn native_fd_append(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_fd_this(ctx, this, "append")?;
    let entry = build_entry(ctx, args, "append")?;
    if let Some(state) = ctx.vm.form_data_states.get_mut(&id) {
        state.push(entry);
    }
    Ok(JsValue::Undefined)
}

fn native_fd_delete(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_fd_this(ctx, this, "delete")?;
    let name_sid = take_name_arg(ctx, args, "delete")?;
    if let Some(state) = ctx.vm.form_data_states.get_mut(&id) {
        state.retain(|e| e.name != name_sid);
    }
    Ok(JsValue::Undefined)
}

fn native_fd_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_fd_this(ctx, this, "get")?;
    let name_sid = take_name_arg(ctx, args, "get")?;
    let found = ctx
        .vm
        .form_data_states
        .get(&id)
        .and_then(|s| s.iter().find(|e| e.name == name_sid).map(|e| e.value));
    Ok(found.map_or(JsValue::Null, value_to_js))
}

fn native_fd_get_all(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_fd_this(ctx, this, "getAll")?;
    let name_sid = take_name_arg(ctx, args, "getAll")?;
    let values: Vec<JsValue> = ctx
        .vm
        .form_data_states
        .get(&id)
        .map(|s| {
            s.iter()
                .filter(|e| e.name == name_sid)
                .map(|e| value_to_js(e.value))
                .collect()
        })
        .unwrap_or_default();
    Ok(JsValue::Object(ctx.vm.create_array_object(values)))
}

fn native_fd_has(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_fd_this(ctx, this, "has")?;
    let name_sid = take_name_arg(ctx, args, "has")?;
    let present = ctx
        .vm
        .form_data_states
        .get(&id)
        .is_some_and(|s| s.iter().any(|e| e.name == name_sid));
    Ok(JsValue::Boolean(present))
}

/// `set(name, value, filename?)` — WHATWG XHR §4 step "set":
/// replace the *first* matching entry's value, drop
/// every subsequent matching entry, append if none matched.
fn native_fd_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_fd_this(ctx, this, "set")?;
    let new_entry = build_entry(ctx, args, "set")?;
    if let Some(state) = ctx.vm.form_data_states.get_mut(&id) {
        let mut replaced = false;
        state.retain_mut(|e| {
            if e.name != new_entry.name {
                return true;
            }
            if replaced {
                false
            } else {
                e.value = new_entry.value;
                replaced = true;
                true
            }
        });
        if !replaced {
            state.push(new_entry);
        }
    }
    Ok(JsValue::Undefined)
}

fn native_fd_for_each(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_fd_this(ctx, this, "forEach")?;
    Source::Form.for_each(ctx, id, args)
}

fn native_fd_keys(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_fd_this(ctx, this, "keys")?;
    Ok(Source::Form.iterator(ctx, id, Kind::Keys))
}

fn native_fd_values(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_fd_this(ctx, this, "values")?;
    Ok(Source::Form.iterator(ctx, id, Kind::Values))
}

fn native_fd_entries(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_fd_this(ctx, this, "entries")?;
    Ok(Source::Form.iterator(ctx, id, Kind::Entries))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn require_fd_this(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<ObjectId, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error(format!(
            "FormData.prototype.{method} called on non-FormData"
        )));
    };
    if matches!(ctx.vm.get_object(id).kind, ObjectKind::FormData) {
        Ok(id)
    } else {
        Err(VmError::type_error(format!(
            "FormData.prototype.{method} called on non-FormData"
        )))
    }
}

fn take_name_arg(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    method: &str,
) -> Result<StringId, VmError> {
    if args.is_empty() {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'FormData': 1 argument required, but only 0 present."
        )));
    }
    to_usv_string(ctx, args[0])
}

/// The entry of `append(name, value)` and `append(name, blobValue, filename)`, and of
/// `set` (XHR §4): the arguments are converted, then *create an entry* runs (HTML
/// §4.10.22.4).
///
/// Three arguments select the overload that takes a `Blob` (Web IDL §3.6 step 4), also
/// if the third is `undefined`. With two, a value that is no `Blob` is a string.
fn build_entry(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    method: &str,
) -> Result<FormDataEntry, VmError> {
    if args.len() < 2 {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'FormData': 2 arguments required, but only {} present.",
            args.len()
        )));
    }
    let name = to_usv_string(ctx, args[0])?;
    let blob = match args[1] {
        JsValue::Object(id)
            if matches!(
                ctx.vm.get_object(id).kind,
                ObjectKind::Blob | ObjectKind::File
            ) =>
        {
            Some(id)
        }
        _ => None,
    };
    let value = match (blob, args.get(2).copied()) {
        (Some(blob), filename) => {
            let filename = match filename {
                None | Some(JsValue::Undefined) => None,
                Some(value) => Some(to_usv_string(ctx, value)?),
            };
            FormDataValue::File(file_of_entry(ctx.vm, blob, filename))
        }
        (None, None) => FormDataValue::String(to_usv_string(ctx, args[1])?),
        (None, Some(_)) => {
            return Err(VmError::type_error(format!(
                "Failed to execute '{method}' on 'FormData': parameter 2 is not of type 'Blob'."
            )));
        }
    };
    Ok(FormDataEntry { name, value })
}

/// HTML §4.10.22.4 *create an entry* step 3: `blob` itself, if it is a `File` and no
/// filename is given, else a new `File` with the same bytes and type. A new one keeps
/// the date of a `File`; that of a `Blob` is not known (File API §4.2).
fn file_of_entry(vm: &mut VmInner, blob: ObjectId, filename: Option<StringId>) -> ObjectId {
    let last_modified = vm.file_data.get(&blob).map(|file| file.last_modified_ms);
    if last_modified.is_some() && filename.is_none() {
        return blob;
    }
    let name = filename.unwrap_or(vm.well_known.blob_default_filename);
    let type_sid = super::blob::blob_type(vm, blob);
    let bytes = super::blob::blob_bytes(vm, blob);
    let last_modified = last_modified.unwrap_or_else(super::super::natives_date::now_epoch_ms);
    super::file::create_file_from_bytes(vm, name, type_sid, bytes, last_modified)
}

#[inline]
fn value_to_js(v: FormDataValue) -> JsValue {
    match v {
        FormDataValue::String(sid) => JsValue::String(sid),
        FormDataValue::File(id) => JsValue::Object(id),
    }
}

pub(super) fn pair(vm: &VmInner, id: ObjectId, index: usize) -> Option<(JsValue, JsValue)> {
    let entry = vm.form_data_states.get(&id)?.get(index)?;
    Some((JsValue::String(entry.name), value_to_js(entry.value)))
}
