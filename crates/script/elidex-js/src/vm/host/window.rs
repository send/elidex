//! `Window.prototype` intrinsic (WHATWG HTML §7.2).
//!
//! The `globalThis` / `window` object is a `HostObject` (backed by a
//! dedicated Window ECS entity), and its prototype chain is:
//!
//! ```text
//! globalThis (HostObject)
//!   → Window.prototype        (this intrinsic)
//!     → EventTarget.prototype (PR3)
//!       → Object.prototype    (bootstrap)
//! ```
//!
//! Inheriting from `EventTarget.prototype` is what makes
//! `window.addEventListener('scroll', …)` resolve the same way as
//! `element.addEventListener(…)` — no per-entity method install, just
//! prototype lookup.  Because the `HostObject` carries the Window
//! entity's `entity_bits`, the shared `addEventListener` native looks
//! up `ctx.host().dom()` and records the listener against the correct
//! ECS entity (distinct from the Document).
//!
//! `Window.prototype` carries the viewport accessors
//! (`innerWidth` / `scrollX` / `devicePixelRatio` / …), the scroll
//! methods (`scrollTo` / `scrollBy`), and the WindowProxy iframe
//! accessors (`self` / `parent` / `frames` / `frameElement` /
//! `opener` / `length` / `closed`, WHATWG HTML §7.2.2), and
//! `isSecureContext` / `crossOriginIsolated` / `originAgentCluster`.
//!
//! `window`, `document`, `location`, `top`, `name`, `origin`, the compat
//! `status` / `clientInformation` pair and the event handler attributes are own
//! accessors of `globalThis`
//! ([`install_window_own_members`](crate::vm::VmInner::install_window_own_members)).
//! `navigator`, `history` and `performance` are own data properties
//! installed by their `register_*_global()` helpers.

#![cfg(feature = "engine")]

// Read only by the compat-webapi-gated installs.
#[cfg(feature = "compat-webapi")]
use elidex_plugin::WebApiSpecLevel;
// Read only by the (compat-webapi-gated) Web Storage accessor install (A2).
#[cfg(feature = "compat-webapi")]
use elidex_script_session::web_storage_spec_level;

use super::super::coerce;
use super::super::shape;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, Property, PropertyKey, PropertyStorage,
    PropertyValue, StringId, VmError,
};
use super::super::VmInner;
use super::window_viewport::{
    native_window_get_device_pixel_ratio, native_window_get_inner_height,
    native_window_get_inner_width, native_window_get_outer_height, native_window_get_outer_width,
    native_window_get_screen, native_window_get_screen_left, native_window_get_screen_top,
    native_window_get_screen_x, native_window_get_screen_y, native_window_get_scroll_x,
    native_window_get_scroll_y, native_window_get_visual_viewport, native_window_move_by,
    native_window_move_to, native_window_resize_by, native_window_resize_to,
    native_window_scroll_by, native_window_scroll_to,
};

/// `window.focus()` — WHATWG HTML §6.6.6 Focus management APIs, the `Window`
/// `focus()` method (`#dom-window-focus`).
///
/// The engine cannot focus the OS window itself, so the native only stages a
/// pending-focus flag on `HostData`; the shell drains it per turn via
/// `HostDriver::take_pending_focus` and applies the actual window focus
/// (flag-relay boa parity — `bridge/viewport.rs`'s `request_focus`).  The
/// §6.6.6 *window focusing steps*' fidelity (focus-stealing gates, system
/// focus events) is the S2 focus program's scope, not this transport's.
/// Distinct from element `.focus()` (`html_element_proto.rs`), which moves
/// the DOCUMENT's focused element.
pub(super) fn native_window_focus(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    if let Some(host) = ctx.vm.host_data.as_deref_mut() {
        host.request_window_focus();
    }
    Ok(JsValue::Undefined)
}

/// HTML §6.6.6 `window.blur()`: "The blur() method steps are to do nothing."
fn native_window_blur(
    _ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// Iframe-related WindowProxy getters (WHATWG HTML §7.2.2.4 / §7.2.3)
// `#11-windowproxy-browsing-context`
// ---------------------------------------------------------------------------
//
// Deferred stubs for `frameElement`/`length`/`closed`
// — all under `#11-windowproxy-browsing-context`.
//
// `self` and `frames` getter bodies return `ctx.vm.global_object` and are
// spec-correct (§7.2.2: return `this`'s own global object), but only when
// C1+'s WindowProxy [[Get]] forwarding executes them inside the receiver's
// VM.  C1+ need not change the getter bodies, but MUST implement the
// forwarding mechanism; see receiver requirements below.  What C1+ must
// add separately is `frames[i]` indexed access — an exotic property
// operation on the WindowProxy (§7.2.3), not a change to the `frames`
// attribute getter itself.
//
// The `opener` getter is the same null stub, but its correctness is tracked
// under a separate slot:
//   `#11-auxiliary-browsing-context-opener`
//   Why: `window.open()` auxiliary browsing-context creation is not yet
//     implemented; the opener WindowProxy depends on that mechanism.
//   Trigger: window.open() / auxiliary browsing-context program (post-S5).
//   Revisit: when window.open() is tackled.
// C1+ may close `#11-windowproxy-browsing-context` (sub-frame accessors)
// while leaving the `opener` getter a null stub under its own slot.
//
// HTML §7.2.2. self and frames name the current Window. The parent and
// top accessors share a restricted wrapper when they name the same navigable.

pub(super) fn native_window_get_self(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Object(ctx.vm.global_object))
}

pub(super) fn native_window_get_parent(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    #[cfg(feature = "engine")]
    {
        Ok(ctx.vm.ancestor_window(false))
    }
    #[cfg(not(feature = "engine"))]
    Ok(JsValue::Object(ctx.vm.global_object))
}

pub(super) fn native_window_get_top(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    #[cfg(feature = "engine")]
    {
        Ok(ctx.vm.ancestor_window(true))
    }
    #[cfg(not(feature = "engine"))]
    Ok(JsValue::Object(ctx.vm.global_object))
}

pub(super) fn native_window_get_frames(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Object(ctx.vm.global_object))
}

pub(super) fn native_window_get_frame_element(
    _ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Null)
}

pub(super) fn native_window_get_opener(
    _ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Null)
}

pub(super) fn native_window_get_length(
    _ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Number(0.0))
}

pub(super) fn native_window_get_closed(
    _ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Boolean(false))
}

/// An object of the realm that a Window getter answers.
#[derive(Clone, Copy)]
pub(crate) enum RealmObject {
    Global,
    Document,
    Location,
}

impl VmInner {
    #[inline]
    pub(in crate::vm) fn realm_object(&self, which: RealmObject) -> JsValue {
        let id = match which {
            RealmObject::Global => Some(self.global_object),
            // `undefined` before the first bind is VM-defined.
            RealmObject::Document => self.associated_document,
            RealmObject::Location => self.location_instance,
        };
        id.map_or(JsValue::Undefined, JsValue::Object)
    }
}

/// Web IDL §3.7.6, for the getter and the setter of a regular attribute: a null
/// or undefined receiver is the global object, any other non-Window is a
/// TypeError. Some of the Window accessors, here and in
/// `window_viewport.rs`, do not check yet
/// (`#11-vm-host-receiver-brand-check-unification`).
pub(super) fn require_window_receiver(
    ctx: &NativeContext<'_>,
    this: JsValue,
    attribute: &str,
) -> Result<JsValue, VmError> {
    let global = JsValue::Object(ctx.vm.global_object);
    if this.is_nullish() || this == global {
        return Ok(global);
    }
    Err(VmError::type_error(format!(
        "Failed to access '{attribute}' on 'Window': Illegal invocation"
    )))
}

fn native_window_get_document(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "document")?;
    Ok(ctx.vm.realm_object(RealmObject::Document))
}

fn native_window_get_location(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "location")?;
    Ok(ctx.vm.realm_object(RealmObject::Location))
}

/// `[PutForwards=href]` (HTML §7.2.2 IDL): Web IDL §3.7.6, attribute setter,
/// step 4.5.8 forwards with `Set(Q, "href", V, false)`.
fn native_window_set_location(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let global = require_window_receiver(ctx, this, "location")?;
    super::dom_bridge::put_forwards(ctx, global, args, "location", "href")
}

/// HTML §7.2.2 (`window.name`): the getter reads the navigable's target
/// name. The setter writes it to the active session history entry's
/// document state (§7.3.1, §7.4.1.2). With no navigable, the getter
/// returns the empty string and the setter does nothing.
///
/// These accessors use only `VmInner::window_name`. Rebuilding the VM
/// loses the name even on a same-origin cross-document navigation
/// (#11-browsing-context-model-window-open-postmessage).
pub(super) fn native_window_get_name(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::String(ctx.vm.window_name))
}

pub(super) fn native_window_set_name(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    ctx.vm.window_name = coerce::to_string(ctx.vm, val)?;
    Ok(JsValue::Undefined)
}

/// `origin` (HTML, `WindowOrWorkerGlobalScope`): the settings object's origin,
/// serialized.
fn native_window_get_origin(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "origin")?;
    let origin = ctx.vm.document_origin().serialize();
    Ok(JsValue::String(ctx.vm.strings.intern(&origin)))
}

fn native_window_get_is_secure_context(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "isSecureContext")?;
    Ok(JsValue::Boolean(ctx.vm.window_is_secure_context()))
}

/// The engine reads neither COOP nor COEP, so the cross-origin isolation mode
/// of every browsing context group is "none".
fn native_window_get_cross_origin_isolated(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "crossOriginIsolated")?;
    Ok(JsValue::Boolean(false))
}

fn native_window_get_origin_agent_cluster(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "originAgentCluster")?;
    Ok(JsValue::Boolean(ctx.vm.window_is_origin_keyed()))
}

/// `status` (HTML `#dom-window-status`): the last string it was set to.
#[cfg(feature = "compat-webapi")]
fn native_window_get_status(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "status")?;
    Ok(JsValue::String(ctx.vm.window_status))
}

#[cfg(feature = "compat-webapi")]
fn native_window_set_status(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "status")?;
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    ctx.vm.window_status = coerce::to_string(ctx.vm, val)?;
    Ok(JsValue::Undefined)
}

/// `clientInformation` (HTML, the `Window` IDL): the `Navigator` object,
/// whatever the `navigator` property holds now.
#[cfg(feature = "compat-webapi")]
fn native_window_get_client_information(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "clientInformation")?;
    Ok(ctx
        .vm
        .navigator_instance
        .map_or(JsValue::Undefined, JsValue::Object))
}

/// The setter of every `[Replaceable]` attribute, whose name is the bound key:
/// Web IDL §3.7.6, attribute setter, step 4.5.5 does CreateDataPropertyOrThrow
/// on the Window, without converting the value.
fn native_window_set_replaceable(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let name = ctx
        .bound_key()
        .expect("replaceable setter missing bound_key");
    let attribute = ctx.vm.strings.get_utf8(name);
    require_window_receiver(ctx, this, &attribute)?;
    create_window_data_property(ctx, name, args)
}

/// The `opener` setter steps (HTML `#dom-opener`).
fn native_window_set_opener(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "opener")?;
    if args.first() == Some(&JsValue::Null) {
        // Step 1 sets the opener browsing context to null, and the engine keeps
        // none to clear (`#11-auxiliary-browsing-context-opener`).
        return Ok(JsValue::Undefined);
    }
    let name = ctx.vm.strings.intern("opener");
    create_window_data_property(ctx, name, args)
}

/// Define `name` on the global object as a writable, enumerable, configurable
/// data property holding the setter's value, or throw.
fn create_window_data_property(
    ctx: &mut NativeContext<'_>,
    name: StringId,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let value = args.first().copied().unwrap_or(JsValue::Undefined);
    let global = ctx.vm.global_object;
    ctx.vm.define_own_property_or_throw(
        global,
        PropertyKey::String(name),
        Property::data(value),
    )?;
    Ok(JsValue::Undefined)
}

impl VmInner {
    /// Populate `self.window_prototype` with the window-specific
    /// own-property suite (viewport accessors + scrollTo/scrollBy)
    /// whose prototype chain terminates at `EventTarget.prototype`.
    ///
    /// Called from `register_globals()` **after**
    /// `register_event_target_prototype()` — the latter's result is
    /// what this method chains to.
    ///
    /// # Panics
    ///
    /// Panics if `event_target_prototype` has not been populated
    /// (would mean `register_event_target_prototype` was skipped or
    /// called in the wrong order).
    pub(in crate::vm) fn register_window_prototype(&mut self) {
        let event_target_proto = self
            .event_target_prototype
            .expect("register_window_prototype called before register_event_target_prototype");
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(event_target_proto),
            extensible: true,
        });

        // `globalThis` shares this prototype's methods, matching the
        // browser pattern where `Window` methods live on the prototype
        // rather than each instance.
        self.install_methods(proto_id, WINDOW_METHODS);
        self.install_window_accessors(proto_id);
        // `localStorage` / `sessionStorage` accessor pair (WHATWG HTML
        // §12.2.3 localStorage getter / §12.2.2 sessionStorage getter).
        // The getter caches are documented at `VmInner::storage_local_instance`.
        //
        // Seam-1a of the A1 Web-API core/compat gate: the Web Storage family's
        // Window-accessor surface, gated by the family-neutral `installs(level)`
        // predicate reading the family's SINGLE classification source
        // `web_storage_spec_level()` (Codex R7) — shared with the
        // `Storage`/`StorageEvent` globals (seam-2) and `window.onstorage` (seam-3),
        // so A2 demotes the whole family by flipping that one source — present
        // only under `BrowserCompat`. The accessors + their natives are
        // `compat-webapi`-gated (A2) so `App` builds drop them entirely.
        #[cfg(feature = "compat-webapi")]
        if self.installs(web_storage_spec_level()) {
            self.install_ro_accessors(proto_id, WINDOW_STORAGE_ACCESSORS);
        }
        self.window_prototype = Some(proto_id);
    }

    /// Install [`WINDOW_ACCESSORS`] on `Window.prototype`.
    fn install_window_accessors(&mut self, proto_id: ObjectId) {
        for &(name, getter, ref setter) in WINDOW_ACCESSORS {
            let name_sid = self.strings.intern(name);
            let getter = self.create_native_function(&format!("get {name}"), getter);
            let setter = self.create_window_setter(name, setter);
            self.define_shaped_property(
                proto_id,
                PropertyKey::String(name_sid),
                PropertyValue::Accessor {
                    getter: Some(getter),
                    setter,
                },
                shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
    }

    /// The setter function of the attribute `name`, whose `length` is 1.
    fn create_window_setter(&mut self, name: &str, setter: &WindowSetter) -> Option<ObjectId> {
        let set_name = format!("set {name}");
        let setter = match *setter {
            WindowSetter::NoSetter => return None,
            WindowSetter::Replaceable => {
                let name_sid = self.strings.intern(name);
                return Some(self.bound_accessor(
                    &set_name,
                    native_window_set_replaceable,
                    name_sid,
                    1,
                ));
            }
            WindowSetter::Native(f) => self.create_native_function(&set_name, f),
        };
        self.define_shaped_property(
            setter,
            PropertyKey::String(self.well_known.length),
            PropertyValue::Data(JsValue::Number(1.0)),
            shape::PropertyAttrs {
                writable: false,
                enumerable: false,
                configurable: true,
                is_accessor: false,
            },
        );
        Some(setter)
    }

    /// Define the own accessor properties of a Window's global object:
    /// `window`, `document`, `location` and `top`, which are
    /// `[LegacyUnforgeable]` in the HTML §7.2.2 IDL, then `name`, the
    /// `[Replaceable]` `origin` and client window attributes, with
    /// compat the attributes of `WINDOW_COMPAT_OWN_ACCESSORS`, and the event
    /// handler attributes.
    /// Web IDL §3.8 puts the regular members of a `[Global]` interface on the
    /// object itself; these are own so that a script's global declaration
    /// meets the real descriptor.
    pub(in crate::vm) fn install_window_own_members(&mut self) {
        type Unforgeable = (
            &'static str,
            super::super::NativeFn,
            WindowSetter,
            Option<RealmObject>,
        );
        let unforgeable: [Unforgeable; 4] = [
            (
                "window",
                native_window_get_self,
                WindowSetter::NoSetter,
                Some(RealmObject::Global),
            ),
            (
                "document",
                native_window_get_document,
                WindowSetter::NoSetter,
                Some(RealmObject::Document),
            ),
            (
                "location",
                native_window_get_location,
                WindowSetter::Native(native_window_set_location),
                Some(RealmObject::Location),
            ),
            // Its answer depends on the embedding, not on one field.
            ("top", native_window_get_top, WindowSetter::NoSetter, None),
        ];
        for (name, getter, setter, answer) in unforgeable {
            let getter = self.define_window_accessor(
                name,
                getter,
                &setter,
                shape::PropertyAttrs::WEBIDL_UNFORGEABLE_ACCESSOR,
            );
            if let ObjectKind::NativeFunction(native) = &mut self.get_object_mut(getter).kind {
                native.realm_object = answer;
            }
        }
        self.define_window_accessor(
            "name",
            native_window_get_name,
            &WindowSetter::Native(native_window_set_name),
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        let replaceable: [(&str, super::super::NativeFn); 7] = [
            ("origin", native_window_get_origin),
            ("screenX", native_window_get_screen_x),
            ("screenLeft", native_window_get_screen_left),
            ("screenY", native_window_get_screen_y),
            ("screenTop", native_window_get_screen_top),
            ("outerWidth", native_window_get_outer_width),
            ("outerHeight", native_window_get_outer_height),
        ];
        for (name, getter) in replaceable {
            self.define_window_accessor(
                name,
                getter,
                &WindowSetter::Replaceable,
                shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
        #[cfg(feature = "compat-webapi")]
        if self.installs(WebApiSpecLevel::Legacy) {
            for &(name, getter, ref setter) in WINDOW_COMPAT_OWN_ACCESSORS {
                self.define_window_accessor(
                    name,
                    getter,
                    setter,
                    shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
                );
            }
        }
        // Event-handler IDL attributes (WHATWG HTML §8.1.8.2.1): Window
        // mixes in GlobalEventHandlers + WindowEventHandlers.  Both
        // target the Window entity directly (`entity_from_this(window)`),
        // so the normal (non-delegating) backend pair is used; the body
        // proto installs the WindowEventHandlers delegation overrides
        // separately.
        self.install_event_handler_attrs(
            self.global_object,
            &[
                elidex_script_session::HandlerScope::Global,
                elidex_script_session::HandlerScope::Window,
            ],
        );
    }

    fn define_window_accessor(
        &mut self,
        name: &str,
        getter: super::super::NativeFn,
        setter: &WindowSetter,
        attrs: shape::PropertyAttrs,
    ) -> ObjectId {
        let getter = self.create_native_function(&format!("get {name}"), getter);
        let setter = self.create_window_setter(name, setter);
        let key = self.strings.intern(name);
        self.define_global_property(
            key,
            PropertyValue::Accessor {
                getter: Some(getter),
                setter,
            },
            attrs,
        );
        getter
    }
}

const WINDOW_METHODS: &[(&str, super::super::NativeFn)] = &[
    ("scrollTo", native_window_scroll_to),
    // CSSOM View "Extensions to the Window Interface": `scroll(x, y)` /
    // `scroll(options)` is defined to run the exact same steps as `scrollTo`,
    // so it shares the native fn (without the alias, `window.scroll(...)` is a
    // `TypeError`).
    ("scroll", native_window_scroll_to),
    ("scrollBy", native_window_scroll_by),
    // HTML §6.6.6 `window.focus()` (`#dom-window-focus`) — stages the
    // pending-focus flag the shell drains (`take_pending_focus`).
    ("focus", native_window_focus),
    ("blur", native_window_blur),
    ("moveTo", native_window_move_to),
    ("moveBy", native_window_move_by),
    ("resizeTo", native_window_resize_to),
    ("resizeBy", native_window_resize_by),
    (
        "postMessage",
        super::pending_tasks::native_window_post_message,
    ),
    (
        "getComputedStyle",
        super::css_style_declaration::native_window_get_computed_style,
    ),
    // Selection API §4.2 defines this method in terms of
    // Window.document.getSelection() (§4.1).
    ("getSelection", native_window_get_selection),
    // CSSOM-View §4 "Extensions to the Window Interface": `matchMedia(query)`
    // returns a live `MediaQueryList` (CSSOM-View §4.2).
    ("matchMedia", super::media_query::native_window_match_media),
    // WHATWG HTML §8.9.1 simple dialogs + §7.2.2.1 window.open — the
    // sandbox-gated method group (S5-4c); marshal-only natives live in the
    // sibling `window_dialogs` module.
    ("alert", super::window_dialogs::native_window_alert),
    ("print", super::window_dialogs::native_window_print),
    ("confirm", super::window_dialogs::native_window_confirm),
    ("prompt", super::window_dialogs::native_window_prompt),
    ("open", super::window_dialogs::native_window_open),
];

/// What a Window accessor's setter is.
enum WindowSetter {
    NoSetter,
    /// `[Replaceable]`: the assigned value becomes an own property of the
    /// global object ([`native_window_set_replaceable`]).
    Replaceable,
    /// Setter steps of the attribute's own.
    Native(super::super::NativeFn),
}

/// The `Legacy` attributes: own accessors of the global object, so that a
/// script's global declaration of one of the names reaches its setter.
#[cfg(feature = "compat-webapi")]
const WINDOW_COMPAT_OWN_ACCESSORS: &[(&str, super::super::NativeFn, WindowSetter)] = &[
    (
        "status",
        native_window_get_status,
        WindowSetter::Native(native_window_set_status),
    ),
    (
        "clientInformation",
        native_window_get_client_information,
        WindowSetter::Replaceable,
    ),
];

// The accessors on `Window.prototype`, apart from Web Storage's gated pair.
// `pageXOffset` / `pageYOffset` are spec aliases for `scrollX` / `scrollY`;
// they share the same getter.  `screen` / `visualViewport` answer a cached
// `[SameObject]` singleton.
//
// The attributes without a setter are here and not on the global object, where
// Web IDL §3.8 puts them: a `var` initializer writes with the strict
// instructions, so on the object it would throw and stop a script that is not
// strict. Until `#11-webidl-global-interface-members-own`, a `var` of one of
// these names makes a property of its own, which hides the attribute.
//
// The WindowProxy accessors of WHATWG HTML §7.2.2 are here except `top`,
// which is an own accessor of the global object.  Slot ownership per getter:
//   `parent`/`top`/`frameElement`/`length`/`closed` — deferred stubs,
//     `#11-windowproxy-browsing-context` (see comment block above
//     `native_window_get_self` for why/trigger/date).
//   `self`/`frames` — getter bodies already spec-correct (return `this`);
//     only `frames[i]` exotic indexed access is deferred under the same slot.
//   `opener` — the getter is a deferred stub,
//     `#11-auxiliary-browsing-context-opener` (window.open() scope; see
//     comment block above for why/trigger/date).
const WINDOW_ACCESSORS: &[(&str, super::super::NativeFn, WindowSetter)] = {
    use WindowSetter::{Native, NoSetter, Replaceable};
    &[
        ("innerWidth", native_window_get_inner_width, Replaceable),
        ("innerHeight", native_window_get_inner_height, Replaceable),
        ("scrollX", native_window_get_scroll_x, Replaceable),
        ("scrollY", native_window_get_scroll_y, Replaceable),
        ("pageXOffset", native_window_get_scroll_x, Replaceable),
        ("pageYOffset", native_window_get_scroll_y, Replaceable),
        (
            "devicePixelRatio",
            native_window_get_device_pixel_ratio,
            Replaceable,
        ),
        ("self", native_window_get_self, Replaceable),
        ("parent", native_window_get_parent, Replaceable),
        ("frames", native_window_get_frames, Replaceable),
        ("frameElement", native_window_get_frame_element, NoSetter),
        (
            "opener",
            native_window_get_opener,
            Native(native_window_set_opener),
        ),
        ("length", native_window_get_length, Replaceable),
        ("closed", native_window_get_closed, NoSetter),
        (
            "isSecureContext",
            native_window_get_is_secure_context,
            NoSetter,
        ),
        (
            "crossOriginIsolated",
            native_window_get_cross_origin_isolated,
            NoSetter,
        ),
        (
            "originAgentCluster",
            native_window_get_origin_agent_cluster,
            NoSetter,
        ),
        ("screen", native_window_get_screen, Replaceable),
        (
            "visualViewport",
            native_window_get_visual_viewport,
            Replaceable,
        ),
    ]
};

#[cfg(feature = "compat-webapi")]
const WINDOW_STORAGE_ACCESSORS: &[(&str, super::super::NativeFn)] = &[
    ("localStorage", native_window_get_local_storage),
    ("sessionStorage", native_window_get_session_storage),
];

/// `window.localStorage` getter (WHATWG HTML §12.2.3). For the wrapper's
/// cache lifetime, see `VmInner::storage_local_instance`. Bottle-map failure
/// handling is tracked by `#11-storage-opaque-origin-securityerror`.
/// `compat-webapi`-gated (A2): the `Storage` glue is `Legacy`.
#[cfg(feature = "compat-webapi")]
fn native_window_get_local_storage(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = ctx.vm.alloc_or_cached_storage(true);
    Ok(JsValue::Object(id))
}

/// `window.sessionStorage` getter — sibling of
/// [`native_window_get_local_storage`] for the per-VM in-memory area.
#[cfg(feature = "compat-webapi")]
fn native_window_get_session_storage(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = ctx.vm.alloc_or_cached_storage(false);
    Ok(JsValue::Object(id))
}

/// Selection API §4.2 calls `getSelection()` on the receiver's document and
/// returns its result. Under §4.1, a document with a browsing context returns
/// its selection; a document without one returns `null`.
///
/// Two observable defects are tracked by `#11-vm-host-receiver-brand-check-unification`:
/// - The VM skips the Window receiver check. With a bound host,
///   `window.getSelection.call({})` returns the VM's selection wrapper.
///   Web IDL §3.7.7 requires a `TypeError` for that receiver.
/// - After host unbind, script calling `window.getSelection()` gets a VM-defined
///   `InvalidStateError`. Calling `getSelection()` on the retained document
///   returns `null`, which §4.2 requires the Window method to return as well.
pub(super) fn native_window_get_selection(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    if ctx.host_if_bound().is_none() {
        return Err(VmError::dom_exception(
            ctx.vm.well_known.dom_exc_invalid_state_error,
            "Failed to execute 'getSelection' on 'Window': host environment is not initialised",
        ));
    }
    let id = ctx.vm.alloc_or_cached_selection();
    Ok(JsValue::Object(id))
}
