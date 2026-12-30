//! `WorkerGlobalScope` surface for dedicated-worker VMs (WHATWG HTML §10.2.1.1
//! / §10.2.1.2 + the §10.3 worker APIs).
//!
//! The worker realm's analog of the Window prototype block in `host/window.rs`:
//! it installs the worker-only globals (`self` / `name` / `postMessage` /
//! `close` / `importScripts` / `WorkerLocation` / `WorkerNavigator` /
//! `isSecureContext`) and the `WorkerGlobalScope.prototype` (chaining to
//! `EventTarget.prototype` so `addEventListener` is inherited). Worker-side
//! `postMessage` enqueues onto `VmInner::worker_outgoing` (drained by the
//! worker thread loop into `WorkerToParent::PostMessage`) rather than the
//! Window `pending_tasks` queue. Listener state lives in the engine-bound
//! `EventListeners` ECS component on the worker-scope entity (see
//! `event_handler_attrs::install_worker_handler_attrs`).

#![cfg(feature = "engine")]

use super::super::shape::{self, PropertyAttrs};
use super::super::value::{
    JsValue, NativeContext, Object, ObjectKind, PropertyKey, PropertyStorage, PropertyValue,
    VmError, VmErrorKind,
};
use super::super::{GlobalScopeKind, NativeFn, VmInner};
use super::event_target_dispatch::dispatch_script_event;
use super::platform_object::generic_interface;
use crate::vm::event_state::EventData;
use crate::vm::event_state::EventInterface;

/// `WorkerGlobalScope` prototype methods shared by every worker `globalThis`
/// (WHATWG HTML §10.2.1.2 + §10.3.1).
const WORKER_SCOPE_METHODS: &[(&str, NativeFn)] = &[
    ("postMessage", native_worker_post_message),
    ("close", native_worker_close),
    ("importScripts", native_import_scripts),
];

impl VmInner {
    /// Allocate the empty prototype object of a worker's scope interface, so
    /// that the scope members registered before the prototype chain exists
    /// have their holder ([`Self::scope_member_holder`]). A Window keeps
    /// those members on the global object and needs none.
    pub(in crate::vm) fn alloc_scope_prototype(&mut self) {
        let is_service_worker = match self.global_scope_kind {
            GlobalScopeKind::Window => return,
            GlobalScopeKind::DedicatedWorker { .. } => false,
            GlobalScopeKind::ServiceWorker { .. } => true,
        };
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: None, // chained once `EventTarget.prototype` exists
            extensible: true,
        });
        if is_service_worker {
            self.service_worker_scope_prototype = Some(proto_id);
        } else {
            self.worker_scope_prototype = Some(proto_id);
        }
    }

    /// Fill in `WorkerGlobalScope.prototype` (WHATWG HTML §10.2.1.1), chaining to
    /// `EventTarget.prototype`; the caller splices it as `globalThis`'s prototype. The
    /// worker analog of [`register_window_prototype`](Self::register_window_prototype).
    pub(in crate::vm) fn register_worker_global_scope_prototype(&mut self) {
        let event_target_proto = self.event_target_prototype.expect(
            "register_worker_global_scope_prototype called before register_event_target_prototype",
        );
        let proto_id = self
            .worker_scope_prototype
            .expect("alloc_scope_prototype ran first");
        self.get_object_mut(proto_id).prototype = Some(event_target_proto);
        self.install_methods(proto_id, WORKER_SCOPE_METHODS);
        // The handler attrs, split between this prototype and the global
        // object by interface — backed by the `EventListeners` component on
        // the worker-scope entity (WHATWG HTML §8.1.8.1).
        self.install_worker_handler_attrs(proto_id);
    }

    /// Install `self.navigator` as a `WorkerNavigator` (WHATWG HTML §10.3.2):
    /// the worker-appropriate subset of the Navigator surface. Per §10.3.2,
    /// `WorkerNavigator` includes **only** `NavigatorID` (§8.10.1.1),
    /// `NavigatorLanguage` (§8.10.1.2), `NavigatorOnLine` (§8.10.1.3), and
    /// `NavigatorConcurrentHardware` (§10.2.7). It deliberately omits the
    /// `Navigator`-only mixins `NavigatorCookies` (`cookieEnabled`) and
    /// `NavigatorPlugins` (`plugins` / `mimeTypes` / `javaEnabled` /
    /// `pdfViewerEnabled`), and the `[Exposed=Window]` `NavigatorID` members
    /// `productSub` / `vendor` / `vendorSub` — none of which appear here. See
    /// `host/navigator.rs::register_navigator_global` for the full `Navigator`.
    pub(in crate::vm) fn register_worker_navigator_global(&mut self) {
        let obj_id =
            self.alloc_platform_object(generic_interface!(WorkerNavigator), self.object_prototype);

        let hw = std::thread::available_parallelism()
            .map_or(1u32, |n| u32::try_from(n.get()).unwrap_or(u32::MAX));
        let string_fields: &[(&str, &str)] = &[
            // `appCodeName` is a NavigatorID spec constant (HTML §8.10.1.1) —
            // shared with the Window `Navigator`. `productSub` / `vendor` /
            // `vendorSub` are `[Exposed=Window]`, so they are intentionally absent.
            ("appCodeName", "Mozilla"),
            ("userAgent", "Mozilla/5.0 (compatible; Elidex/0.1)"),
            ("appName", "Netscape"),
            ("appVersion", "5.0 (compatible; Elidex/0.1)"),
            ("product", "Gecko"),
            ("platform", std::env::consts::OS),
            ("language", "en-US"),
        ];
        for &(name, value) in string_fields {
            let key = PropertyKey::String(self.strings.intern(name));
            let sid = self.strings.intern(value);
            self.define_shaped_property(
                obj_id,
                key,
                PropertyValue::Data(JsValue::String(sid)),
                PropertyAttrs::WEBIDL_RO,
            );
        }

        let key = PropertyKey::String(self.strings.intern("onLine"));
        self.define_shaped_property(
            obj_id,
            key,
            PropertyValue::Data(JsValue::Boolean(true)),
            PropertyAttrs::WEBIDL_RO,
        );

        let key = PropertyKey::String(self.strings.intern("hardwareConcurrency"));
        self.define_shaped_property(
            obj_id,
            key,
            PropertyValue::Data(JsValue::Number(f64::from(hw))),
            PropertyAttrs::WEBIDL_RO,
        );

        let en_us = self.strings.intern("en-US");
        let en = self.strings.intern("en");
        let lang_arr = self.create_array_object(vec![JsValue::String(en_us), JsValue::String(en)]);
        let key = PropertyKey::String(self.strings.intern("languages"));
        self.define_shaped_property(
            obj_id,
            key,
            PropertyValue::Data(JsValue::Object(lang_arr)),
            PropertyAttrs::WEBIDL_RO,
        );

        // Read-only accessor in Web IDL §3.7.6; a writable data property until
        // `#11-webidl-global-interface-members-own`.
        let nav = self.well_known.navigator;
        self.define_scope_member(
            nav,
            PropertyValue::Data(JsValue::Object(obj_id)),
            PropertyAttrs::DATA,
        );
    }

    /// Install `self.location` as a `WorkerLocation` (WHATWG HTML §10.3.3): a
    /// read-only view of the worker script URL.
    pub(in crate::vm) fn register_worker_location_global(&mut self, url: &url::Url) {
        let obj_id =
            self.alloc_platform_object(generic_interface!(WorkerLocation), self.object_prototype);
        self.install_methods(obj_id, &[("toString", native_worker_location_to_string)]);

        let host = url.host_str().map_or_else(String::new, |h| {
            url.port()
                .map_or_else(|| h.to_string(), |port| format!("{h}:{port}"))
        });
        let fields: &[(&str, String)] = &[
            ("href", url.to_string()),
            ("origin", url.origin().ascii_serialization()),
            ("protocol", format!("{}:", url.scheme())),
            ("host", host),
            ("hostname", url.host_str().unwrap_or("").to_string()),
            (
                "port",
                url.port().map_or_else(String::new, |p| p.to_string()),
            ),
            ("pathname", url.path().to_string()),
            (
                "search",
                url.query().map_or_else(String::new, |q| format!("?{q}")),
            ),
            (
                "hash",
                url.fragment().map_or_else(String::new, |f| format!("#{f}")),
            ),
        ];
        for (name, value) in fields {
            let key = PropertyKey::String(self.strings.intern(name));
            let sid = self.strings.intern(value);
            self.define_shaped_property(
                obj_id,
                key,
                PropertyValue::Data(JsValue::String(sid)),
                PropertyAttrs::WEBIDL_RO,
            );
        }

        // Read-only accessor in Web IDL §3.7.6; a writable data property until
        // `#11-webidl-global-interface-members-own`.
        let loc = self.well_known.location;
        self.define_scope_member(
            loc,
            PropertyValue::Data(JsValue::Object(obj_id)),
            PropertyAttrs::DATA,
        );
    }

    /// Install `self` (HTML §10.2.1.1) and `isSecureContext`, `origin` and
    /// `crossOriginIsolated` (HTML §8.2, WindowOrWorkerGlobalScope), the members
    /// both kinds of worker share.
    ///
    /// HTML §8.2 serializes the settings origin for the origin getter.
    /// The engine reads neither COOP nor COEP, so no worker is cross-origin isolated.
    /// `is_secure_context` is inherited from the **creator's** environment —
    /// NOT derived from the worker script URL, so a `data:` / `blob:` worker
    /// spawned by a secure parent is itself secure.
    ///
    /// Read-only accessors in Web IDL §3.7.6; writable data properties until
    /// `#11-webidl-global-interface-members-own`.
    pub(in crate::vm) fn register_worker_shared_members(
        &mut self,
        is_secure_context: bool,
        origin: &elidex_plugin::SecurityOrigin,
    ) {
        let self_sid = self.strings.intern("self");
        self.define_scope_member(
            self_sid,
            PropertyValue::Data(JsValue::Object(self.global_object)),
            PropertyAttrs::DATA,
        );
        let secure_key = self.strings.intern("isSecureContext");
        self.define_scope_member(
            secure_key,
            PropertyValue::Data(JsValue::Boolean(is_secure_context)),
            PropertyAttrs::DATA,
        );
        let origin = origin.serialize();
        let origin_value = JsValue::String(self.strings.intern(&origin));
        for (name, value) in [
            ("origin", origin_value),
            ("crossOriginIsolated", JsValue::Boolean(false)),
        ] {
            let key = self.strings.intern(name);
            self.define_scope_member(key, PropertyValue::Data(value), PropertyAttrs::DATA);
        }
    }

    /// Install the `name` of a dedicated worker (HTML §10.2.1.2), a member of
    /// the `[Global]` interface itself.
    ///
    /// `[Replaceable]` accessor in Web IDL §3.7.6; a data property until
    /// `#11-webidl-global-interface-members-own`.
    pub(in crate::vm) fn register_dedicated_worker_name(&mut self, name: &str) {
        let name_key = self.strings.intern("name");
        let name_val = self.strings.intern(name);
        self.define_global_property(
            name_key,
            PropertyValue::Data(JsValue::String(name_val)),
            PropertyAttrs::DATA,
        );
    }
}

impl VmInner {
    /// Deliver an inbound `postMessage` from the parent to the worker scope
    /// (WHATWG HTML §10.2.1.2 step "fire an event named `message`"). Resolves
    /// the worker-scope entity (the global object's backing entity) and
    /// delegates to the shared [`dispatch_message_event_at`](Self::dispatch_message_event_at)
    /// helper, with the worker's `globalThis` as the event target wrapper.
    /// Passes `origin` straight through — see
    /// [`dispatch_message_event_at`](Self::dispatch_message_event_at) for the
    /// dedicated-worker `""` vs SW-incumbent origin contract.
    /// The delivery is a task: a realm that closes discards it.
    pub(in crate::vm) fn dispatch_worker_message(&mut self, data_json: &str, origin: &str) {
        if self.worker_closing.is_set() {
            return;
        }
        let global_id = self.global_object;
        let ObjectKind::HostObject {
            entity_bits: target_bits,
        } = self.get_object(global_id).kind
        else {
            return;
        };
        let Some(target_entity) = elidex_ecs::Entity::from_bits(target_bits) else {
            return;
        };
        let message_type_sid = self.well_known.message;
        self.dispatch_message_event_at(
            message_type_sid,
            target_entity,
            global_id,
            data_json,
            origin,
        );
    }

    /// Fire a trusted `MessageEvent` of type `type_sid` carrying the JSON
    /// `data_json` payload at `target_entity`, with `target` / `srcElement` set
    /// to `target_wrapper` (WHATWG HTML §9.1 MessageEvent + the dedicated-worker
    /// §10.2.1.2 / AbstractWorker §10.2.6.1 delivery steps). `type_sid` is
    /// `message` for normal delivery or `messageerror` for a payload that failed
    /// to deserialize (§10.2.1.2 / §10.2.6.1 — both are MessageEvents). Shared
    /// by the worker-side inbound delivery
    /// ([`dispatch_worker_message`](Self::dispatch_worker_message), target = the
    /// worker's `globalThis`) and the main-side per-tick drain
    /// ([`drain_worker_messages`](Self::drain_worker_messages), target = the
    /// `Worker` object). `origin` is caller-supplied: `""` on the
    /// dedicated-worker port surface (§9.4.4 *message port post message steps*
    /// step 7.7 initialize only `data` + `ports`), the sender's incumbent
    /// origin on the Service Worker path (SW §3.1.5). `source` is always
    /// `null` — neither realm exposes the
    /// peer as a worker-visible object. Dispatched through the shared
    /// `dispatch_script_event` walker so the matching `on*` handler and every
    /// `addEventListener` listener fire with correct `{once}` / `{signal}`
    /// handling.
    pub(in crate::vm) fn dispatch_message_event_at(
        &mut self,
        type_sid: super::super::value::StringId,
        target_entity: elidex_ecs::Entity,
        target_wrapper: super::super::value::ObjectId,
        data_json: &str,
        origin: &str,
    ) {
        // JSON.parse the payload via the non-interning `&str` entry — these
        // transient cross-thread blobs must not accrete in the permanent
        // `StringPool`. A parse failure (e.g. the `undefined`→`null` shortcut)
        // degrades to `undefined`, matching the structured-clone-via-JSON
        // approximation.
        let data = super::super::natives_json::parse_json_str(self, data_json)
            .unwrap_or(JsValue::Undefined);

        let message_type_sid = type_sid;
        let origin_sid = self.strings.intern(origin);
        let last_event_id_sid = self.well_known.empty;

        // Root `data` before allocating the event (GC is enabled in the worker
        // loop, unlike inside native dispatch) — mirrors `dispatch_post_message`.
        let mut g = self.push_temp_root(data);
        let interface = EventInterface::Message;
        let ports = g.create_array_object(Vec::new());
        let event_id = g.typed_event(
            None,
            message_type_sid,
            super::events::EventInit::default(),
            interface,
            EventData::Message {
                fields: elidex_plugin::MessageEventData {
                    data,
                    origin: origin_sid,
                    last_event_id: last_event_id_sid,
                },
                source: JsValue::Null,
                ports: JsValue::Object(ports),
            },
        );

        g.set_dispatch_target(event_id, Some(target_wrapper));
        g.dispatched_events.insert(event_id);
        let mut ctx = NativeContext::new_call(&mut g);
        let _ = dispatch_script_event(&mut ctx, event_id, target_entity);
        g.dispatched_events.remove(&event_id);
    }
}

/// `self.postMessage(data)` (WHATWG HTML §10.2.1.2): JSON-serialize `data` and
/// enqueue it for the worker thread loop to forward to the parent. Error
/// mapping is documented on `serialize_message` (#11-worker-structured-serialize).
fn native_worker_post_message(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let data = args.first().copied().unwrap_or(JsValue::Undefined);
    let serialized = serialize_message(ctx, data)?;
    ctx.vm.worker_outgoing.push(serialized);
    Ok(JsValue::Undefined)
}

/// Serialize a `postMessage` argument to an owned JSON `String` for cross-thread
/// IPC (shared by main-side `Worker.postMessage` and worker-scope
/// `self.postMessage`). The JSON shortcut stands in for full StructuredSerialize
/// (defer slot `#11-worker-structured-serialize`). A top-level value that
/// `JSON.stringify` would drop (function / symbol / `undefined`) is encoded as
/// JSON `null` so it round-trips through the peer's `JSON.parse`.
///
/// HTML's message-port post message steps use StructuredSerializeWithTransfer.
/// The interim JSON encoder propagates user exceptions from getters and
/// `toJSON` calls. HTML reads an ordinary object's enumerable string properties:
/// a getter can throw, but a callable value is rejected without invoking it.
/// Codec representation failures, including cycles, become `DataCloneError`;
/// running out of stack stays the `RangeError` it is.
///
/// The guarded encoder rejects Date objects during the walk before calling
/// their JSON hook. Other values can still lose information: for example,
/// an ordinary object's own `undefined` property disappears from JSON.
///
/// [`stringify_for_structured_shortcut`](super::super::natives_json::stringify_for_structured_shortcut)
/// returns an owned string for the channel without interning it in the VM.
pub(in crate::vm) fn serialize_message(
    ctx: &mut NativeContext<'_>,
    data: JsValue,
) -> Result<String, VmError> {
    match super::super::natives_json::stringify_for_structured_shortcut(ctx, data) {
        Ok(Some(json)) => Ok(json),
        Ok(None) => Ok("null".to_string()),
        Err(e) if matches!(e.kind, VmErrorKind::ThrowValue(_)) || e.is_resource_limit() => Err(e),
        Err(_) => Err(VmError::dom_exception(
            ctx.vm.well_known.dom_exc_data_clone_error,
            "Failed to serialize message",
        )),
    }
}

/// `self.close()` (WHATWG HTML §10.2.1.2): request worker shutdown. The worker
/// thread loop observes the flag after the current tick and exits.
fn native_worker_close(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    // HTML “close a worker” step 1 discards local tasks. Messages already
    // sent to the parent belong to its queue.
    ctx.vm.discard_tasks();
    ctx.vm.worker_closing.set();
    Ok(JsValue::Undefined)
}

/// `self.importScripts(...urls)` (WHATWG HTML §10.3.1): synchronously fetch,
/// validate, and evaluate each classic script in order, resolved against the
/// worker script URL.  Shared by the dedicated-worker and Service Worker
/// realms (both are `WorkerGlobalScope`s; SW §4.1 inherits `importScripts`),
/// so it is `pub(in crate::vm)` for the SW scope prototype to install.
pub(in crate::vm) fn native_import_scripts(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (base, credentials) = match &ctx.vm.global_scope_kind {
        GlobalScopeKind::DedicatedWorker {
            script_url,
            credentials,
            ..
        }
        | GlobalScopeKind::ServiceWorker {
            script_url,
            credentials,
            ..
        } => (script_url.clone(), *credentials),
        GlobalScopeKind::Window => {
            return Err(VmError::type_error(
                "importScripts is only available in workers",
            ))
        }
    };
    // Elidex restricts importScripts to same-origin URLs throughout.
    // HTML, fetch a classic worker-imported script, permits no-cors.
    let worker_origin = if matches!(
        ctx.vm.global_scope_kind,
        GlobalScopeKind::DedicatedWorker { .. }
    ) {
        ctx.vm.document_origin()
    } else {
        elidex_plugin::SecurityOrigin::from_url(&base)
    };
    // HTML, fetch a classic worker-imported script, step 7. Keep transport
    // details and the final URL out of the exception visible to script.
    let network_error = ctx.vm.well_known.dom_exc_network_error;
    let failed = || VmError::dom_exception(network_error, "Failed to load imported script");
    let handle = ctx.vm.network_handle.clone().ok_or_else(failed)?;

    // WebIDL converts every argument, then §10.3.1 step 5 parses every URL, before step 6
    // fetches the first one.
    let mut urls = Vec::with_capacity(args.len());
    for arg in args {
        let url = super::super::coerce::to_string(ctx.vm, *arg)?;
        urls.push(ctx.vm.strings.get_utf8(url));
    }
    let syntax_error = ctx.vm.well_known.dom_exc_syntax_error;
    let parse = |url: &String| {
        let invalid = |e| format!("importScripts: invalid URL '{url}': {e}");
        let parsed = base.join(url);
        parsed.map_err(|e| VmError::dom_exception(syntax_error, invalid(e)))
    };
    let urls = urls.iter().map(parse).collect::<Result<Vec<_>, _>>()?;

    for resolved in urls {
        let request = elidex_net::Request {
            method: "GET".to_string(),
            url: resolved.clone(),
            origin: Some(worker_origin.clone()),
            credentials,
            mode: elidex_net::RequestMode::SameOrigin,
            ..Default::default()
        };
        let mode = request.mode;
        let response = handle.fetch_blocking(request).map_err(|_| failed())?;
        let source = elidex_api_workers::validate_fetched_script(
            elidex_api_workers::ScriptKind::Imported,
            &response.headers,
            response.status,
            &response.body,
            &response.url,
        )
        .map_err(|_| failed())?;

        let muted_errors = response.is_cors_cross_origin(&worker_origin, &resolved, mode);
        ctx.vm
            .run_imported_script(elidex_script_element::ClassicScript {
                source: &source,
                muted_errors,
            })?;
    }

    Ok(JsValue::Undefined)
}

impl VmInner {
    /// HTML §8.1.4.4, run a classic script, steps 8.1–8.2. Only
    /// importScripts requests rethrowing here.
    pub(in crate::vm) fn run_imported_script(
        &mut self,
        script: elidex_script_element::ClassicScript<'_>,
    ) -> Result<(), VmError> {
        match self.evaluate_classic_script(script.source, script.muted_errors) {
            Ok(_) => Ok(()),
            Err(_) if script.muted_errors => Err(VmError::dom_exception(
                self.well_known.dom_exc_network_error,
                "Imported script failed",
            )),
            Err(error) => Err(error),
        }
    }
}

/// `WorkerLocation.prototype.toString()` / stringifier (WHATWG HTML §10.3.3):
/// returns `href`, read from the receiver's own data property.
fn native_worker_location_to_string(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    if let JsValue::Object(id) = this {
        let key = PropertyKey::String(ctx.vm.strings.intern("href"));
        return ctx.vm.get_property_value(id, key);
    }
    Ok(JsValue::Undefined)
}
