//! Event-handler IDL attribute machinery (WHATWG HTML §8.1.8).
//!
//! Implements `el.onclick = fn` / `el.onclick` getter / inline
//! `<button onclick="...">` / `<body>.onbeforeunload`→Window delegation
//! on top of the engine-independent [`elidex_script_session::EventListeners`] component.
//!
//! ## Design (ECS-native)
//!
//! An event handler is a *special kind of event listener* (§8.1.8.1):
//! it lives as one entry in the target's [`elidex_script_session::EventListeners`] component
//! (`ListenerKind::EventHandler`), so dispatch walks it in registration
//! order alongside `addEventListener` listeners. The single source of
//! truth is that engine-independent component — there is **no** VM-side
//! reverse map. The IDL setter (here), the inline-attribute consumer
//! (`elidex-script-session`), the getter (here), and the dispatch walk
//! (`event_target_dispatch.rs`) all read/write the same component.
//!
//! ## Shared backend, bound key (prereq #211)
//!
//! All ~108 handler attributes install via two backend fn pairs over
//! [`VmInner::install_bound_accessor_pair`], parametrized by the
//! *event type* SID as the bound key (recovered at call time through
//! [`NativeContext::bound_key`]) — not one monomorphized fn per
//! attribute:
//!
//! - **normal pair** ([`native_event_handler_get`] / [`native_event_handler_set`]):
//!   the receiver is a handler-bearing node, and for a WindowEventHandlers name
//!   one whose interface has it. Used for GlobalEventHandlers /
//!   WindowEventHandlers (on Window) / DocumentAndElementEventHandlers /
//!   Document-specific attributes.
//! - **body pair** ([`native_body_weh_get`] / [`native_body_weh_set`]):
//!   the receiver must be an `HTMLBodyElement`. Used
//!   only for the WindowEventHandlers overrides installed on
//!   `HTMLBodyElement.prototype`.
//!
//! The pairs differ in the receiver check only. Both take the target from
//! [`elidex_script_session::determine_event_handler_target`] (WHATWG HTML
//! §8.1.8.1 *determine the target of an event handler*):
//! `<body>.onbeforeunload` and `<body>.onfocus` read and write the Window's
//! handler.
//!
//! ## Lazy compile
//!
//! Inline content-attribute handlers are stored as uncompiled source
//! (`ListenerKind::EventHandler { uncompiled: Some(..) }`) by the
//! engine-independent consumer, which never compiles (layering). The
//! source is compiled lazily — at first read (getter) or first dispatch
//! ([`lazy_compile_handler`](crate::vm::VmInner::lazy_compile_handler)) — and an `uncompiled = Some` source always
//! takes precedence over any stale compiled callable (last-write-wins,
//! §8.1.8.1 "getting the current value of the event handler").

#![cfg(feature = "engine")]

use elidex_ecs::{EcsDom, Entity, NodeKind};
use elidex_script_session::{
    determine_event_handler_target, event_handler_attr_event_type, event_handler_attr_spec_level,
    ActiveDocument, EventListeners, HandlerCompiled, HandlerParameters, HandlerReconcile,
    HandlerScope, ListenerId, ScriptFailure, DEDICATED_WORKER_EVENT_HANDLER_ATTRS,
    EVENT_HANDLER_ATTRS, WORKER_EVENT_HANDLER_ATTRS, WORKER_OBJECT_EVENT_HANDLER_ATTRS,
};

use super::super::script_table::ScriptKind;
use super::super::shape::PropertyAttrs;
use super::super::value::{JsValue, NativeContext, ObjectId, VmError};
use super::super::{NativeFn, VmInner};
use super::dispatch_target::{target_from_this, DispatchTarget};
use super::event_target::require_receiver;
use crate::compiler::{compile_function_expression, CompileError, CompileErrorKind};
use crate::lexer::body_begins_with_close_comment;

// ---------------------------------------------------------------------------
// Install
// ---------------------------------------------------------------------------

impl VmInner {
    /// Install the event-handler IDL attribute accessors whose
    /// [`HandlerScope`] is in `scopes` onto `target` (a prototype, a
    /// per-entity wrapper, or the Window's global object). Each attribute installs one real accessor
    /// over the shared [`native_event_handler_get`] /
    /// [`native_event_handler_set`] backend pair, keyed by its event
    /// type SID (the bound key). WHATWG HTML §8.1.8.2 / §8.1.8.2.1
    /// (GlobalEventHandlers / DocumentAndElementEventHandlers /
    /// WindowEventHandlers).
    pub(in crate::vm) fn install_event_handler_attrs(
        &mut self,
        target: ObjectId,
        scopes: &[HandlerScope],
    ) {
        self.install_handler_attr_family(
            target,
            scopes,
            native_event_handler_get as NativeFn,
            native_event_handler_set as NativeFn,
        );
    }

    /// Install a dedicated worker's event-handler IDL attributes:
    /// `WorkerGlobalScope`'s ([`WORKER_EVENT_HANDLER_ATTRS`]) onto the scope
    /// prototype and `DedicatedWorkerGlobalScope`'s own
    /// ([`DEDICATED_WORKER_EVENT_HANDLER_ATTRS`]) onto the global object, over
    /// the same shared backend pair as the Window/Element handlers. The
    /// receiver brand check ([`require_handler_receiver`]) accepts
    /// [`NodeKind::Worker`], so `self.onmessage = fn` records the handler in
    /// the `EventListeners` component on the worker-scope entity (WHATWG HTML
    /// §10.2.1.1 / §8.1.8.1).
    pub(in crate::vm) fn install_worker_handler_attrs(&mut self, scope_prototype: ObjectId) {
        self.install_handler_attrs_from_list(scope_prototype, WORKER_EVENT_HANDLER_ATTRS);
        self.install_handler_attrs_from_list(
            self.global_object,
            DEDICATED_WORKER_EVENT_HANDLER_ATTRS,
        );
    }

    /// Install the main-side `Worker` object's event-handler IDL attributes
    /// ([`WORKER_OBJECT_EVENT_HANDLER_ATTRS`] = `onmessage` / `onmessageerror`
    /// from the dedicated `Worker` interface + `onerror` from the AbstractWorker
    /// mixin) on `Worker.prototype`, over the same shared backend pair. The
    /// receiver brand check ([`require_handler_receiver`]) accepts
    /// [`NodeKind::Worker`], so `worker.onmessage = fn` records the handler in
    /// the `EventListeners` component on the `Worker` entity (WHATWG HTML
    /// §10.2.6.1 / §10.2.6.3 / §8.1.8.1).
    pub(in crate::vm) fn install_worker_object_handler_attrs(&mut self, target: ObjectId) {
        self.install_handler_attrs_from_list(target, WORKER_OBJECT_EVENT_HANDLER_ATTRS);
    }

    /// Install the `ServiceWorkerGlobalScope` event-handler IDL attributes
    /// (`oninstall` / `onactivate` / `onfetch` / `onmessage`, WHATWG SW
    /// §4.1.5) onto the global object (`ServiceWorkerGlobalScope` is
    /// `[Global]`), over the same Node-backed
    /// [`native_event_handler_get`] / [`native_event_handler_set`] pair as
    /// the worker handlers (the SW scope entity is a [`NodeKind::Worker`], so
    /// `self.onfetch = fn` records into its `EventListeners` component and
    /// the shared `dispatch_script_event` fires it).
    ///
    /// The SW event names are not in the `GlobalEventHandlers` source-of-
    /// truth, so — like the VmObject installer — the event type is derived
    /// by stripping the `on` prefix rather than consulting
    /// `event_handler_attr_event_type`.
    pub(in crate::vm) fn install_sw_handler_attrs(&mut self, target: ObjectId) {
        const SW_EVENT_HANDLER_ATTRS: &[&str] =
            &["oninstall", "onactivate", "onfetch", "onmessage"];
        for on_name in SW_EVENT_HANDLER_ATTRS {
            let event_type = on_name.strip_prefix("on").unwrap_or(on_name);
            let attr_name_sid = self.strings.intern(on_name);
            let event_type_sid = self.strings.intern(event_type);
            self.install_bound_accessor_pair(
                target,
                attr_name_sid,
                native_event_handler_get as NativeFn,
                Some(native_event_handler_set as NativeFn),
                event_type_sid,
                PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
    }

    /// Install a fixed list of event-handler IDL attributes (by attribute
    /// name) on `target` over the shared
    /// [`native_event_handler_get`] / [`native_event_handler_set`] backend,
    /// keyed by each attribute's event-type SID (bound key). Shared by the
    /// `WorkerGlobalScope` and `Worker` surfaces, whose attribute sets are
    /// hand-picked subsets rather than [`HandlerScope`]-tagged rows.
    ///
    /// Intentionally **not** seam-3-gated: these lists hold permanently-`Modern`
    /// worker/SW messaging handlers with no demotable member (the only demotable
    /// handler attr, `onstorage`, is Window-only and lives in
    /// `install_handler_attr_family`, which carries the gate). See that loop for
    /// the §3.3 seam-2 "don't gate permanently-Modern sites" rationale.
    fn install_handler_attrs_from_list(&mut self, target: ObjectId, attrs: &[&str]) {
        for attr_name in attrs {
            let event_type = event_handler_attr_event_type(attr_name)
                .expect("handler-attr list row must be a known event-handler attribute");
            let attr_name_sid = self.strings.intern(attr_name);
            let event_type_sid = self.strings.intern(event_type);
            self.install_bound_accessor_pair(
                target,
                attr_name_sid,
                native_event_handler_get as NativeFn,
                Some(native_event_handler_set as NativeFn),
                event_type_sid,
                PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
    }

    /// Install a list of `on<type>` event-handler IDL attributes on a
    /// **VmObject** EventTarget prototype (IndexedDB / `WebSocket` /
    /// `EventSource`), over the shared
    /// [`native_vm_event_handler_get`] / [`native_vm_event_handler_set`]
    /// backend keyed by each attribute's event type (the name minus
    /// `on`).  The VmObject sibling of [`Self::install_handler_attrs_from_list`]:
    /// that helper is Node/entity-backed and restricted to the
    /// `GlobalEventHandlers` SoT, but VmObject `on*` names
    /// (`onsuccess` / `onopen` / `onclose` / …) are not in that SoT, so
    /// the event type is derived by stripping the `on` prefix. The single
    /// shared VmObject handler-attr installer per plan-memo F3/DR-4a:
    /// IndexedDB's request / database / transaction prototypes call it too
    /// (`onsuccess` / `onversionchange` / `oncomplete` / …).
    pub(in crate::vm) fn install_vm_object_handler_attrs(
        &mut self,
        target: ObjectId,
        attrs: &[&str],
    ) {
        for on_name in attrs {
            let event_type = on_name.strip_prefix("on").unwrap_or(on_name);
            let attr_name_sid = self.strings.intern(on_name);
            let event_type_sid = self.strings.intern(event_type);
            self.install_bound_accessor_pair(
                target,
                attr_name_sid,
                native_vm_event_handler_get as NativeFn,
                Some(native_vm_event_handler_set as NativeFn),
                event_type_sid,
                PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
    }

    /// Install the WindowEventHandlers (18 attrs) onto
    /// `HTMLBodyElement.prototype` as **delegation** accessors: their
    /// getter/setter redirect to the Window object rather than the body
    /// element (WHATWG HTML §8.1.8.1 *determine the target of an event
    /// handler* — body/frameset delegate WindowEventHandlers to the Window). GlobalEventHandlers are
    /// inherited from `HTMLElement.prototype` and not re-installed here.
    pub(in crate::vm) fn install_body_weh_delegation(&mut self, target: ObjectId) {
        self.install_handler_attr_family(
            target,
            &[HandlerScope::Window],
            native_body_weh_get as NativeFn,
            native_body_weh_set as NativeFn,
        );
    }

    /// Shared install loop: for every [`EVENT_HANDLER_ATTRS`] row whose
    /// scope is in `scopes`, intern the attribute-name SID (property key)
    /// and the event-type SID (bound key — derived through the single
    /// SoT helper [`event_handler_attr_event_type`], never an inline
    /// slice), then install the `get`/`set` accessor pair.
    fn install_handler_attr_family(
        &mut self,
        target: ObjectId,
        scopes: &[HandlerScope],
        get: NativeFn,
        set: NativeFn,
    ) {
        for (attr_name, scope) in EVENT_HANDLER_ATTRS {
            if !scopes.contains(scope) {
                continue;
            }
            // Seam-3 of the A1 Web-API core/compat gate: each handler attr routes
            // through the family-neutral `installs(level)` predicate. A1 returns
            // `Modern` for every attr (no API moves); A2 returns `Legacy` for
            // `onstorage` so it is hidden together with the Web Storage surface.
            //
            // This is the ONLY handler-attr install loop that carries the seam-3
            // gate, because `EVENT_HANDLER_ATTRS` is the only list holding a
            // demotable member (`onstorage`). The sibling installers
            // (`install_handler_attrs_from_list` for worker scopes,
            // `install_sw_handler_attrs`, `install_vm_object_handler_attrs`)
            // install permanently-`Modern` handler attrs only (worker/SW messaging
            // + IndexedDB/WebSocket events — never Web-Storage-bound), so they are
            // intentionally ungated: gating a list with no demotable member is the
            // churn the §3.3 seam-2 "don't gate permanently-Modern sites" principle
            // rejects (the anti-pattern is *two ways to gate Legacy*, not gating
            // Modern). If a worker/SW/VmObject handler attr ever becomes demotable,
            // its loop adopts this same one-line guard.
            if !self.installs(event_handler_attr_spec_level(attr_name)) {
                continue;
            }
            let event_type = event_handler_attr_event_type(attr_name)
                .expect("EVENT_HANDLER_ATTRS row must be a known event-handler attribute");
            let attr_name_sid = self.strings.intern(attr_name);
            let event_type_sid = self.strings.intern(event_type);
            self.install_bound_accessor_pair(
                target,
                attr_name_sid,
                get,
                Some(set),
                event_type_sid,
                PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }

        // Seam-3 A1 gate proof (test-only): a `Legacy`-classified handler attr
        // installed through the **same** `install_bound_accessor_pair` primitive +
        // `installs(level)` gate the real loop above uses, co-located in this
        // production family fn so the proof rides the seam-3 install path (the A0
        // acceptance row requires Legacy exclusion via an `install_event_handler_attrs`
        // handler attr). Withheld under `BrowserCore`/`App`, present under
        // `BrowserCompat` (+`compat-webapi`). Real handler attrs stay `Modern` in A1
        // (`onstorage` flips at A2); this is the only `Legacy` one and exists ONLY
        // under `cfg(test)`.
        #[cfg(all(test, feature = "engine"))]
        if self.installs(elidex_plugin::WebApiSpecLevel::Legacy) {
            let attr = self.strings.intern("__a1LegacyHandlerProbe");
            let key = self.strings.intern("__a1legacyhandlerprobe");
            self.install_bound_accessor_pair(
                target,
                attr,
                get,
                Some(set),
                key,
                PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Shared backend (normal): receiver = a handler-bearing node
// ---------------------------------------------------------------------------

/// Brand check for the normal (non-delegating) handler accessors. The
/// GlobalEventHandlers / DocumentAndElementEventHandlers / Document /
/// WindowEventHandlers IDL surfaces live on `Element`, `Document`, and
/// `Window` (WHATWG HTML §8.1.8.2.1) — restrict the receiver to those
/// node kinds so the accessor cannot be borrowed onto a `Text` / `Attr`
/// node via `.call()`. Mirrors the sibling host accessors' use of
/// [`require_receiver`]: `Ok(None)` for an unbound / non-wrapper receiver
/// (detach-tolerant silent no-op), `Err` ("Illegal invocation") for a
/// bound wrapper of the wrong kind.
///
/// A WindowEventHandlers name takes only a Window, a worker's node (its global
/// scope and the `Worker` object have some of the names) or an `SVGSVGElement`
/// (Web IDL §3.7.6 Attributes: a receiver that does not implement the interface
/// is a `TypeError`). `HTMLBodyElement` has the body pair. So a borrowed
/// accessor cannot reach the Window's handlers through a `body` or a `frameset`.
fn require_handler_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<Option<elidex_ecs::Entity>, VmError> {
    let window_name = EVENT_HANDLER_ATTRS.contains(&(method, HandlerScope::Window));
    let mut element = false;
    let entity = require_receiver(ctx, this, "EventTarget", method, |kind| {
        element = kind == NodeKind::Element;
        match kind {
            NodeKind::Window | NodeKind::Worker | NodeKind::Element => true,
            NodeKind::Document => !window_name,
            _ => false,
        }
    })?;
    if window_name
        && element
        && entity.is_some_and(|entity| !super::elements::is_svg_svg_element(ctx.host(), entity))
    {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'WindowEventHandlers': Illegal invocation"
        )));
    }
    Ok(entity)
}

/// Shared getter for every event-handler IDL attribute (WHATWG HTML
/// §8.1.8.1 Event handlers, the getter of an event handler IDL attribute,
/// steps 1–3: determine the target, null if it is null, get the current value
/// of the event handler; WebIDL §3.7.6). Recovers its
/// event type from `ctx.bound_key()`. Returns the current callable, or
/// `null` (never `undefined` — an unset handler attribute reads as
/// `null` per the WebIDL `EventHandler?` nullable type).
fn native_event_handler_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let event_type = bound_event_type(ctx);
    let name = format!("on{event_type}");
    let Some(entity) = require_handler_receiver(ctx, this, &name)? else {
        return Ok(JsValue::Null);
    };
    let Some(target) = dom_and_active_document(ctx)
        .and_then(|(dom, active)| determine_event_handler_target(dom, entity, &name, active))
    else {
        return Ok(JsValue::Null);
    };
    read_event_handler(ctx, DispatchTarget::Node(target), &event_type)
}

/// Shared setter for every event-handler IDL attribute (WHATWG HTML
/// §8.1.8.1 Event handlers, the setter of an event handler IDL attribute,
/// steps 1–4: determine the target, return if it is null, then deactivate or
/// activate the event handler; WebIDL §3.7.6). A
/// JS object activates the handler; any non-object value
/// (including `null`/`undefined`) clears it to `null` silently (the
/// WebIDL `EventHandler?` conversion does not throw).
fn native_event_handler_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let event_type = bound_event_type(ctx);
    let name = format!("on{event_type}");
    let Some(entity) = require_handler_receiver(ctx, this, &name)? else {
        return Ok(JsValue::Undefined);
    };
    let Some(target) = dom_and_active_document(ctx)
        .and_then(|(dom, active)| determine_event_handler_target(dom, entity, &name, active))
    else {
        return Ok(JsValue::Undefined);
    };
    marshal_before_handler_write(ctx, entity, &name);
    let value = handler_value(args);
    activate_event_handler(ctx, DispatchTarget::Node(target), &event_type, value);
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// VmObject backend: target = a non-entity EventTarget (AbortSignal / IDB),
// listeners in `vm_event_listeners` (WHATWG HTML §8.1.8.1)
// ---------------------------------------------------------------------------

/// Resolve `this` to a `VmObject` [`DispatchTarget`] for the VmObject
/// event-handler accessors — `None` (silent no-op: `null` getter / no-op
/// setter) for any non-`VmObject` receiver, matching the node backend's
/// detach-tolerant `require_handler_receiver` policy.
fn vm_handler_target(ctx: &NativeContext<'_>, this: JsValue) -> Option<DispatchTarget> {
    match target_from_this(ctx, this) {
        Some(target @ DispatchTarget::VmObject(_)) => Some(target),
        _ => None,
    }
}

/// Shared getter for a non-entity EventTarget's event-handler IDL
/// attribute (`signal.onabort`, `req.onsuccess`, …).  Recovers its event
/// type from `ctx.bound_key()`; returns the current callable or `null`.
/// The target is the receiver: a VmObject is never a `body` or `frameset`
/// element (WHATWG HTML §8.1.8.1 *determine the target of an event handler*
/// step 1).
pub(super) fn native_vm_event_handler_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let event_type = bound_event_type(ctx);
    let Some(target) = vm_handler_target(ctx, this) else {
        return Ok(JsValue::Null);
    };
    read_event_handler(ctx, target, &event_type)
}

/// Shared setter for a non-entity EventTarget's event-handler IDL
/// attribute.  An object activates the handler; any non-object
/// (incl. `null`/`undefined`) clears it (WebIDL `EventHandler?`).
/// The target is the receiver, as for [`native_vm_event_handler_get`].
pub(super) fn native_vm_event_handler_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let event_type = bound_event_type(ctx);
    let Some(target) = vm_handler_target(ctx, this) else {
        return Ok(JsValue::Undefined);
    };
    let value = handler_value(args);
    activate_event_handler(ctx, target, &event_type, value);
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// Body backend: receiver = an `HTMLBodyElement`
// ---------------------------------------------------------------------------

/// Brand check for the body accessors: the receiver must be an
/// `HTMLBodyElement` (WHATWG HTML §4.3.1 The body element:
/// `HTMLBodyElement includes WindowEventHandlers`).
/// A wrapper that is not an HTML `body` (`is_html_body_element`) is a
/// `TypeError` ("Illegal invocation"; Web IDL §3.7.6 Attributes). A
/// non-wrapper receiver returns `Ok(None)` (getter `null`, setter no-op) — a
/// pre-existing deviation from §3.7.6, unchanged by T3-b
/// (`#11-vm-host-receiver-brand-check-unification`).
fn require_body_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<Option<elidex_ecs::Entity>, VmError> {
    let entity = require_receiver(ctx, this, "HTMLBodyElement", method, |kind| {
        matches!(kind, NodeKind::Element)
    })?;
    if let Some(entity) = entity {
        if !super::elements::is_html_body_element(ctx.host(), entity) {
            return Err(VmError::type_error(format!(
                "Failed to execute '{method}' on 'HTMLBodyElement': Illegal invocation"
            )));
        }
    }
    Ok(entity)
}

/// The shared core of the body pair: the receiver check, then WHATWG HTML
/// §8.1.8.1 *determine the target of an event handler* for the `body` element
/// and `name`. `(body, target)`, or `None` for a non-wrapper receiver and for a
/// null target.
fn body_handler_target(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    name: &str,
) -> Result<Option<(Entity, Entity)>, VmError> {
    let Some(body) = require_body_receiver(ctx, this, name)? else {
        return Ok(None);
    };
    Ok(dom_and_active_document(ctx)
        .and_then(|(dom, active)| determine_event_handler_target(dom, body, name, active))
        .map(|target| (body, target)))
}

/// `HTMLBodyElement.prototype` WindowEventHandlers getter (WHATWG HTML §8.1.8.1
/// Event handlers, the getter steps 1–3): `null` if the target is null.
fn native_body_weh_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let event_type = bound_event_type(ctx);
    let Some((_, target)) = body_handler_target(ctx, this, &format!("on{event_type}"))? else {
        return Ok(JsValue::Null);
    };
    read_event_handler(ctx, DispatchTarget::Node(target), &event_type)
}

/// `HTMLBodyElement.prototype` WindowEventHandlers setter (WHATWG HTML §8.1.8.1
/// Event handlers, the setter steps 1–4): no-op if the target is null.
fn native_body_weh_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let event_type = bound_event_type(ctx);
    let name = format!("on{event_type}");
    let Some((body, target)) = body_handler_target(ctx, this, &name)? else {
        return Ok(JsValue::Undefined);
    };
    marshal_before_handler_write(ctx, body, &name);
    let value = handler_value(args);
    activate_event_handler(ctx, DispatchTarget::Node(target), &event_type, value);
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// Shared core
// ---------------------------------------------------------------------------

/// The event type this accessor serves, materialized from the bound key
/// (`ctx.bound_key()` = event-type SID, installed by
/// `install_bound_accessor_pair`) to an owned `String` for the
/// engine-independent `&str`-keyed [`elidex_script_session::EventListeners`] lookups.
fn bound_event_type(ctx: &NativeContext<'_>) -> String {
    let sid = ctx
        .bound_key()
        .expect("event-handler accessor missing bound_key");
    ctx.get_utf8(sid)
}

/// The bound DOM and the active document, read per call: `None` when unbound.
/// The pair's second half is `None` on a worker VM, whose global is its own
/// target all the same.
fn dom_and_active_document<'a>(
    ctx: &'a mut NativeContext<'_>,
) -> Option<(&'a mut EcsDom, Option<ActiveDocument>)> {
    let host = ctx.host_if_bound()?;
    let active = host.active_document();
    Some((host.dom(), active))
}

impl VmInner {
    /// Store `value` as the current object for handler listener `id`,
    /// replacing any previous one. Event-handler reassignment intentionally
    /// overwrites the slot (unlike `addEventListener`, whose `store_listener`
    /// asserts uniqueness): remove the old entry first so the insert does
    /// not trip that guard. The replacement follows the same GC path
    /// as the original registration.
    pub(in crate::vm) fn set_handler_value(
        &mut self,
        target: DispatchTarget,
        id: ListenerId,
        value: ObjectId,
    ) {
        if let Some(host) = self.host_data.as_deref_mut() {
            let _ = host.remove_listener(id);
            host.store_target_listener(target, id, value);
        }
    }

    /// Bring listener `id` (an event-handler IDL attribute backing) up to
    /// date before its callable is resolved, on **any** dispatch path
    /// (WHATWG HTML §8.1.8.1 *get the current value of the event handler*).
    /// Marshalling only (Layering mandate): the arm order — cleared, then a
    /// callback value untouched, then the compile gate for a raw value — is
    /// decided by [`elidex_script_session::reconcile_event_handler`]; this
    /// executes the returned [`HandlerReconcile`] on the VM's listener store.
    /// The gate closure is HTML §8.1.3.4 *scripting is disabled for a
    /// platform object* through the session composition (settings clause
    /// first, then the node document), given the handler's target
    /// `entity` and this realm's document and sandbox flags. A no-op for
    /// `Normal` (addEventListener) listeners.
    ///
    /// A body that is not parsable is reported here and reads as null (steps
    /// 3.7.1-3.7.4). `Err` is a compile that stopped for another reason, the
    /// resource limit: the value is still the raw source
    /// ([`elidex_script_session::complete_event_handler_compile`]), and the
    /// caller surfaces the error (a throw from the IDL getter, a report from a
    /// dispatch).
    ///
    /// With no `HostData` this returns; with `HostData` present but unbound
    /// `HostData::document()` / `HostData::dom()` assert (unreachable: every
    /// caller runs on a bound VM).
    pub(crate) fn ensure_event_handler_current(
        &mut self,
        entity: elidex_ecs::Entity,
        id: ListenerId,
    ) -> Result<(), VmError> {
        let Some(host) = self.host_data.as_deref_mut() else {
            return Ok(());
        };
        let document = host.document();
        let flags = host.sandbox_flags();
        let action =
            elidex_script_session::reconcile_event_handler(host.dom(), entity, id, |dom| {
                elidex_script_session::scripting_disabled_for_platform_object(
                    dom, entity, document, flags,
                )
            });
        match action {
            HandlerReconcile::Compile { source, parameters } => {
                let name = self.host_data.as_deref_mut().and_then(|host| {
                    let listeners = host.dom().world().get::<&EventListeners>(entity).ok()?;
                    Some(format!("on{}", listeners.find_entry(id)?.event_type))
                });
                let Some(name) = name else {
                    return Err(VmError::internal("a raw handler has no listener entry"));
                };
                let compiled = self.lazy_compile_handler(
                    &name,
                    &event_handler_source_for_vm(&source),
                    parameters,
                );
                // A callable stored for an earlier value is stale whatever the
                // outcome is: the value is raw.
                self.remove_listener_and_prune_back_ref(id);
                let (outcome, result) = match compiled {
                    Ok(Some(callable)) => {
                        self.set_handler_value(DispatchTarget::Node(entity), id, callable);
                        (Ok(HandlerCompiled::Compiled), Ok(()))
                    }
                    Ok(None) => (Ok(HandlerCompiled::NotParsable), Ok(())),
                    Err(error) => (Err(ScriptFailure), Err(error)),
                };
                if let Some(host) = self.host_data.as_deref_mut() {
                    elidex_script_session::complete_event_handler_compile(
                        host.dom(),
                        entity,
                        id,
                        outcome,
                    );
                }
                return result;
            }
            // `Suppressed`: a stored callable is stale (the value is raw), so
            // drop it; the source stays pending in the entry.
            HandlerReconcile::Deactivated | HandlerReconcile::Suppressed => {
                self.remove_listener_and_prune_back_ref(id);
            }
            HandlerReconcile::Unchanged => {}
        }
        Ok(())
    }
}

/// Web IDL §3.4.8 `[LegacyTreatNonObjectAsNull]`. Keep even a
/// non-callable object so the IDL getter returns that same object.
fn handler_value(args: &[JsValue]) -> Option<ObjectId> {
    match args.first() {
        Some(JsValue::Object(obj)) => Some(*obj),
        _ => None,
    }
}

/// Read the current value of the `(target, event_type)` handler (WHATWG
/// HTML §8.1.8.1 "getting the current value of the event handler") from
/// the target's listener home (via the [`DispatchTarget`] adapter). Brings
/// the handler up to date via the adapter's [`DispatchTarget::reconcile_handler`]
/// (Node-only lazy compile / drop on clear; a no-op for VmObject), then
/// returns the stored object or `null`.
fn read_event_handler(
    ctx: &mut NativeContext<'_>,
    target: DispatchTarget,
    event_type: &str,
) -> Result<JsValue, VmError> {
    let Some(id) = target
        .with_listeners(ctx, |listeners| listeners.find_event_handler(event_type))
        .flatten()
    else {
        return Ok(JsValue::Null);
    };
    target.reconcile_handler(ctx, id)?;
    Ok(ctx
        .vm
        .host_data
        .as_deref()
        .and_then(|h| h.get_listener(id))
        .map_or(JsValue::Null, JsValue::Object))
}

/// Marshal a handler IDL write on `element` into
/// [`elidex_script_session::process_before_handler_write`] (umbrella D-6),
/// with the policy the session's consumer is built with. Called after
/// target determination and before activation.
fn marshal_before_handler_write(
    ctx: &mut NativeContext<'_>,
    element: elidex_ecs::Entity,
    name: &str,
) {
    let policy = ctx.vm.spec_level_policy;
    if let Some((dom, active)) = dom_and_active_document(ctx) {
        elidex_script_session::process_before_handler_write(dom, element, name, policy, active);
    }
}

/// Activate (`Some`) or clear (`None`) the `(target, event_type)` event
/// handler (WHATWG HTML §8.1.8.1 "activate an event handler" / setter) in
/// the target's listener home (via the [`DispatchTarget`] adapter). The
/// listener entry is added at most once per `(target, event type)` and
/// reused for non-null replacements. Deactivation removes it so that
/// reactivation appends a fresh listener (HTML §8.1.8.1).
fn activate_event_handler(
    ctx: &mut NativeContext<'_>,
    target: DispatchTarget,
    event_type: &str,
    value: Option<ObjectId>,
) {
    if let Some(obj) = value {
        let id = target.with_listeners_mut_or_insert(ctx, |listeners| {
            let id = listeners
                .find_event_handler(event_type)
                .unwrap_or_else(|| listeners.add_event_handler(event_type.to_string()));
            // IDL write is the last write: any stale inline source is
            // superseded by the new callback object.
            listeners.clear_uncompiled(id);
            id
        });
        if let Some(id) = id {
            ctx.vm.set_handler_value(target, id, obj);
        }
    } else {
        let id = target
            .with_listeners_mut(ctx, |listeners| listeners.deactivate_handler(event_type))
            .flatten();
        if let Some(id) = id {
            ctx.vm.remove_listener_and_prune_back_ref(id);
        }
    }
}

/// What the options of an event handler take
/// ([`for_event_handler`](super::super::CompileOptions::for_event_handler)). Only
/// this file can make one, and [`VmInner::lazy_compile_handler`] does.
pub(in crate::vm) struct HandlerGate(());

impl VmInner {
    /// Compile an inline handler body as `function name(event) { <body> }`, or
    /// with the five parameters of the Window's `onerror`, as `parameters` says
    /// ([`handler_script`]) and return the callable's `ObjectId` (WHATWG HTML
    /// §8.1.8.1 "getting the current value of the event handler" — compile
    /// step). Returns `Ok(None)` if the body is not parsable, after reporting
    /// the SyntaxError (steps
    /// 3.7.2-3.7.3), and `Err` if the compile stopped for another reason.
    /// Shared by [`Self::ensure_event_handler_current`] across all
    /// dispatch paths and the getter.
    ///
    /// The body is wrapped in a function expression so a top-level `return`
    /// inside the inline handler (`onsubmit="return false"`) is valid.
    /// It is run directly (not by `Vm::eval`) deliberately: `eval`
    /// drains the microtask + same-window task queues, which could re-enter
    /// event dispatch while this runs mid-dispatch; evaluating the function
    /// expression only allocates the closure and never runs user code
    /// ([`compile_function_expression`] rejects a body that closes the
    /// function), so no queues need draining.
    ///
    /// The options are those of the realm, through the gate
    /// ([`for_event_handler`](super::super::CompileOptions::for_event_handler)):
    /// LegacySemantics is not installed, whatever the realm's policy is
    /// (VM-defined). Without the object environments below, a free name that one
    /// of them binds would be taken for unresolvable. The facet that makes them
    /// removes the gate.
    ///
    /// The special inline-handler scope chain (`with(document)
    /// with(form-owner) with(element)`) is deferred
    /// (`#11-event-handler-attribute-edge-cases`, facet 1); `event` + `this` = currentTarget
    /// cover the common case.
    pub(in crate::vm) fn lazy_compile_handler(
        &mut self,
        name: &str,
        body: &str,
        parameters: HandlerParameters,
    ) -> Result<Option<ObjectId>, VmError> {
        let options = self.compile_options().for_event_handler(HandlerGate(()));
        // The body has to be a FunctionBody by itself (HTML §8.1.8.1 *get the
        // current value of the event handler* step 3.7), without the line
        // terminator that the function's text has before it.
        let compiled = if body_begins_with_close_comment(body) {
            Err(CompileError {
                kind: CompileErrorKind::Syntax,
                message: "the body begins with '-->'".to_string(),
            })
        } else {
            compile_function_expression(&handler_script(name, body, parameters), options)
        };
        let script = match compiled {
            Ok(script) => script,
            Err(e) if e.is_resource_limit() => return Err(e.into()),
            Err(e) => {
                let error = VmError::syntax_error(e.message);
                self.report_exception("JS Event Handler Error", &error);
                return Ok(None);
            }
        };
        let top_level = self.register_script(script, ScriptKind::NoScript);
        match self.run_top_level(top_level)? {
            JsValue::Object(id) if self.get_object(id).kind.is_callable() => Ok(Some(id)),
            other => Err(VmError::internal(format!(
                "a handler's function expression evaluated to {other:?}"
            ))),
        }
    }
}

/// The script whose value is an inline handler's function: in parentheses, the
/// `sourceText` of HTML §8.1.8.1 *get the current value of the event handler*
/// step 3.9, which is then the function's own text. Which of the step's two
/// branches applies is `parameters`
/// ([`elidex_script_session::reconcile_event_handler`] decides it).
fn handler_script(name: &str, body: &str, parameters: HandlerParameters) -> String {
    let parameters = match parameters {
        HandlerParameters::Event => "event",
        HandlerParameters::WindowError => "event, source, lineno, colno, error",
    };
    format!("(function {name}({parameters}) {{\n{body}\n}})")
}

#[test]
fn handler_script_keeps_the_body_on_its_lines() {
    let script = handler_script("onclick", "1;\n)", HandlerParameters::Event);
    let errors = crate::parse_script(&script).errors;
    let starts = crate::bytecode::compiled::CompiledScript::compute_line_starts(&script);
    // The body's second line, after the line of the function's head.
    let location = crate::span::SourceLocation::from_offset(errors[0].span.start, &starts);
    assert_eq!(location.line, 3);
}

#[test]
fn a_handler_is_strict_by_the_directive_of_its_body() {
    // The wrapper script, then the handler.
    let strictness = |body: &str| -> Vec<bool> {
        let out = crate::parse_script(&handler_script("onclick", body, HandlerParameters::Event));
        assert!(out.errors.is_empty(), "{body:?}: {:?}", out.errors);
        let analysis = crate::analyze_scopes(&out.program);
        analysis
            .function_roots
            .iter()
            .map(|&scope| analysis.scopes[scope].is_strict)
            .collect()
    };
    assert_eq!(strictness("'use strict'; x"), [false, true]);
    assert_eq!(strictness("x; 'use strict'"), [false, false]);
}

/// The VM compiler currently accepts scalar source. The final X37 PR
/// (#11-vm-source-text-code-points) removes this lossy boundary alongside
/// the inline script conversion in elidex-navigation.
fn event_handler_source_for_vm(source: &elidex_plugin::DomString) -> std::borrow::Cow<'_, str> {
    source.to_scalar()
}

#[test]
fn attribute_handler_source_projects_only_at_vm_input() {
    let units = vec![39, 0xd800, 0xd83d, 0xde00, 39];
    let source = elidex_plugin::DomString::from_units(units.clone());
    assert_eq!(event_handler_source_for_vm(&source), "'\u{fffd}\u{1f600}'");
    assert!(source.units().eq(units));
}
