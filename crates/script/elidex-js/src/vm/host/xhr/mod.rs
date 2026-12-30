//! XMLHttpRequest §3.1–3.6. The VM owns bindings, listener dispatch and routes.
//! The protocol machine owns state transitions and continuations.
mod bindings;
mod delivery;
mod response;
#[cfg(test)]
mod tests;

use super::platform_object::generic_interface;
use crate::vm::{
    coerce,
    shape::{self, PropertyAttrs},
    value::{
        JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
        PropertyValue, VmError,
    },
    GlobalScopeKind, NativeFn, VmInner,
};
use elidex_api_xhr::{
    Action, Error, Event, Failure, Global, Machine, Open, Progress, State, Step, Timer,
};
use std::{collections::HashMap, time::Instant};

pub(crate) use delivery::{Route, Task};

#[derive(Default)]
pub(crate) struct Registry {
    pub(in crate::vm) upload_prototype: Option<ObjectId>,
    #[cfg(test)]
    pub(crate) done_first: bool,
    #[cfg(test)]
    pub(crate) reader_failure: bool,
    rows: HashMap<ObjectId, Instance>,
    serial: u64,
    epoch: Option<Instant>,
    pub(in crate::vm) cancelled: std::collections::HashSet<u64>,
}

#[derive(Default)]
struct Instance {
    serial: u64,
    machine: Machine,
    text: Option<(State, crate::vm::value::StringId)>,
    routes: HashMap<u64, Transfer>,
}

// Fetch completion and reader completion are independent (XHR §3.5.6).
struct Transfer {
    // The machine tracks whether a reply is pending, including network errors.
    reply: Option<Box<super::fetch::FilteredResponse>>,
    // None while a handle replacement error awaits its task.
    key: Option<elidex_net::broker::FetchId>,
    order: Option<u64>,
    reading: bool,
    done: bool,
}

impl Registry {
    // Class 2 document teardown. Keep the serial monotonic across discarded tasks.
    pub(in crate::vm) fn clear_document(&mut self) {
        self.rows.clear();
    }
    #[cfg(test)]
    pub(crate) fn routes_empty(&self) -> bool {
        self.rows.values().all(|row| row.routes.is_empty())
    }
    pub(crate) fn keys(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.rows.keys().copied()
    }
    // XHR §3.2. loadstart by itself does not retain the wrapper.
    pub(crate) fn survivors<'a>(&'a self, vm: &'a VmInner) -> impl Iterator<Item = ObjectId> + 'a {
        self.keys().filter(move |&id| {
            !self.rows[&id].routes.is_empty()
                && self.rows[&id].machine.active_for_gc()
                && [
                    "readystatechange",
                    "progress",
                    "abort",
                    "error",
                    "load",
                    "timeout",
                    "loadend",
                ]
                .iter()
                .any(|ty| super::event_target_dispatch_vm::vm_path_has_listener(vm, id, ty, false))
        })
    }
    fn get(&mut self, id: ObjectId) -> &mut Instance {
        self.rows.get_mut(&id).expect("live XHR wrapper")
    }
    fn now(&mut self) -> u64 {
        u64::try_from(
            self.epoch
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_millis(),
        )
        .unwrap_or(u64::MAX)
    }
}

fn target(ctx: &NativeContext<'_>, this: JsValue) -> Result<ObjectId, VmError> {
    if let JsValue::Object(id) = this {
        if ctx.vm.xhr.rows.contains_key(&id) {
            return Ok(id);
        }
    }
    Err(VmError::type_error("Illegal invocation of XMLHttpRequest"))
}

fn exception(vm: &mut VmInner, err: Error) -> VmError {
    let (name, msg) = match err {
        Error::InvalidState => ("InvalidStateError", "Invalid XMLHttpRequest state"),
        Error::Syntax => ("SyntaxError", "Invalid XMLHttpRequest syntax"),
        Error::InvalidAccess => ("InvalidAccessError", "Invalid XMLHttpRequest access"),
        Error::SynchronousUnsupported => (
            "InvalidAccessError",
            "Synchronous XMLHttpRequest is not supported.",
        ),
        Error::Security => ("SecurityError", "Forbidden XMLHttpRequest method"),
        Error::Capacity => return VmError::range_error("XMLHttpRequest capacity exceeded"),
    };
    VmError::dom_exception(vm.strings.intern(name), msg)
}

fn construct(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error("XMLHttpRequest requires new"));
    };
    let registry = &mut ctx.vm.xhr;
    registry.serial = registry
        .serial
        .checked_add(1)
        .ok_or_else(|| VmError::range_error("XHR registration overflow"))?;
    registry.rows.insert(
        id,
        Instance {
            serial: registry.serial,
            ..Instance::default()
        },
    );
    let proto = registry
        .upload_prototype
        .expect("XMLHttpRequestUpload installed");
    let upload = ctx
        .vm
        .alloc_platform_object(generic_interface!(XMLHttpRequestUpload), Some(proto));
    ctx.vm.get_object_mut(id).kind = ObjectKind::Xhr {
        upload,
        response: None,
    };
    Ok(this)
}

fn upload_id(vm: &VmInner, id: ObjectId) -> ObjectId {
    let ObjectKind::Xhr { upload, .. } = vm.get_object(id).kind else {
        unreachable!("registered XMLHttpRequest")
    };
    upload
}

fn prototype(vm: &mut VmInner, parent: ObjectId) -> ObjectId {
    vm.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: Some(parent),
        extensible: true,
    })
}

impl VmInner {
    pub(in crate::vm) fn register_xhr(&mut self) {
        let parent = self.event_target_prototype.expect("EventTarget installed");
        let base = prototype(self, parent);
        let base_ctor = self.create_illegal_interface("XMLHttpRequestEventTarget", parent);

        let proto = prototype(self, base);
        let ctor = self.create_constructor_only_function_with_arity("XMLHttpRequest", construct, 0);
        self.get_object_mut(ctor).prototype = Some(base_ctor);

        for (owner, events) in [
            (
                base,
                &[
                    "loadstart",
                    "progress",
                    "abort",
                    "error",
                    "load",
                    "timeout",
                    "loadend",
                ][..],
            ),
            (proto, &["readystatechange"][..]),
        ] {
            for event in events {
                let attr = self.strings.intern(&format!("on{event}"));
                let key = self.strings.intern(event);
                self.install_bound_accessor_pair(
                    owner,
                    attr,
                    bindings::handler_get,
                    Some(bindings::handler_set),
                    key,
                    PropertyAttrs::WEBIDL_RO_ACCESSOR,
                );
            }
        }
        for name in [
            "readyState",
            "timeout",
            "withCredentials",
            "upload",
            "responseURL",
            "status",
            "statusText",
            "responseType",
            "response",
            "responseText",
            "responseXML",
        ] {
            if name == "responseXML" && !matches!(self.global_scope_kind, GlobalScopeKind::Window) {
                continue;
            }
            let key = self.strings.intern(name);
            let setter = matches!(name, "timeout" | "withCredentials" | "responseType")
                .then_some(bindings::set as NativeFn);
            self.install_bound_accessor_pair(
                proto,
                key,
                response::get,
                setter,
                key,
                PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
        let methods: [(&str, NativeFn, u8); 7] = [
            ("open", bindings::open, 2),
            ("setRequestHeader", bindings::header, 2),
            ("send", bindings::send, 0),
            ("abort", bindings::abort, 0),
            ("getResponseHeader", response::header, 1),
            ("getAllResponseHeaders", response::headers, 0),
            ("overrideMimeType", bindings::override_mime, 1),
        ];
        for (name, func, arity) in methods {
            let key = PropertyKey::String(self.strings.intern(name));
            let method = self.create_native_with_arity(name, func, arity);
            self.define_shaped_property(
                proto,
                key,
                PropertyValue::Data(JsValue::Object(method)),
                PropertyAttrs::DATA,
            );
        }
        self.install_xhr_constants(proto);
        self.wire_constructor_global("XMLHttpRequestEventTarget", base_ctor, base);
        self.wire_constructor_global("XMLHttpRequest", ctor, proto);
        self.install_xhr_constants(ctor);

        let upload = prototype(self, base);
        let name = "XMLHttpRequestUpload";
        let upload_ctor = self.create_illegal_interface(name, base);
        self.wire_constructor_global(name, upload_ctor, upload);
        let tag = self.strings.intern(name);
        // Web IDL §3.7.3, class string.
        self.define_shaped_property(
            upload,
            PropertyKey::Symbol(self.well_known_symbols.to_string_tag),
            PropertyValue::Data(JsValue::String(tag)),
            PropertyAttrs {
                configurable: true,
                ..PropertyAttrs::BUILTIN
            },
        );
        self.xhr.upload_prototype = Some(upload);
    }
    fn install_xhr_constants(&mut self, owner: ObjectId) {
        for (index, name) in ["UNSENT", "OPENED", "HEADERS_RECEIVED", "LOADING", "DONE"]
            .iter()
            .enumerate()
        {
            let key = PropertyKey::String(self.strings.intern(name));

            self.define_shaped_property(
                owner,
                key,
                PropertyValue::Data(JsValue::Number(f64::from(
                    u8::try_from(index).expect("five states"),
                ))),
                PropertyAttrs::WEBIDL_RO_PERMANENT,
            );
        }
    }
}
