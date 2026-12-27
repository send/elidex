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
//! `opener` / `length` / `closed`, WHATWG HTML §7.2.2).
//!
//! `window`, `document`, `location`, `top`, `name` and the event handler
//! attributes are own accessors of `globalThis`
//! ([`install_window_own_members`](crate::vm::VmInner::install_window_own_members)).
//! `navigator`, `history` and `performance` are own data properties
//! installed by their `register_*_global()` helpers.

#![cfg(feature = "engine")]

use elidex_css::media::{ColorScheme, ReducedMotion};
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

/// The single transported device-facts SoT for this window, backing the
/// `innerWidth` / `innerHeight` / `scrollX` / `scrollY` / `devicePixelRatio`
/// window getters, the `screen.*` monitor-dims getters, the `visualViewport`
/// geometry getters, AND the media-query evaluator. It holds viewport geometry
/// (`inner_width` / `inner_height` / `device_pixel_ratio`), live scroll, the
/// monitor dims (`screen_width` / `screen_height` / `avail_width` /
/// `avail_height`), and the user-preference media facts (`color_scheme` /
/// `reduced_motion`).
///
/// It is the **one** struct the shell drives device state through (mirroring
/// the engine-independent [`elidex_css::media::MediaEnvironment`]'s own
/// co-location), so
/// [`VmInner::media_environment`](crate::vm::VmInner::media_environment) derives
/// the evaluator environment from here rather than from a second prefs struct
/// (one-issue-one-way). The name reads "viewport" for history; it is a
/// **superset** of geometry — the prefs + monitor-dims fields are device facts
/// too. The viewport/prefs fields are pushed by `set_media_environment`; the
/// monitor dims by the dedicated `set_screen_dimensions` endpoint (NOT a media
/// input — no `change` event, no media re-eval turn).
///
/// Defaults: 1024×768 CSS px viewport, 1.0 dppx, `Light` / `NoPreference`, and a
/// 1920×1080 monitor (DISTINCT from the viewport default so `screen.width !==
/// innerWidth` out of the box), until the shell pushes real values (`scroll_x` /
/// `scroll_y` are driven by `scrollTo` / `scrollBy`).
#[derive(Debug)]
pub(crate) struct ViewportState {
    pub(crate) inner_width: f64,
    pub(crate) inner_height: f64,
    pub(crate) scroll_x: f64,
    pub(crate) scroll_y: f64,
    pub(crate) device_pixel_ratio: f64,
    /// The **monitor** (display) CSS-px width (CSSOM-View §4.3 `Screen.width`).
    /// A device fact DISTINCT from `inner_width` (the layout viewport): a
    /// non-maximized window has `inner_width < screen_width`. Pushed by the
    /// shell's `set_screen_dimensions` transport (the producer rides the S5-6
    /// flip); a realistic 1920×1080 desktop default until then. Read only by
    /// the `screen.*` getters — NOT a `MediaEnvironment` input (no media
    /// feature reads it, no `change` event for `screen`).
    pub(crate) screen_width: f64,
    /// The monitor CSS-px height (CSSOM-View §4.3 `Screen.height`). Sibling of
    /// [`Self::screen_width`].
    pub(crate) screen_height: f64,
    /// The **available** monitor CSS-px width (CSSOM-View §4.3
    /// `Screen.availWidth`) — the OS-chrome-excluded screen area. winit exposes
    /// no cross-platform work-area API, so the shell pushes the full monitor
    /// dims here (boa parity, common UA fallback; the real work-area source is
    /// `#11-screen-available-area-workarea-source`).
    pub(crate) avail_width: f64,
    /// The available monitor CSS-px height (CSSOM-View §4.3 `Screen.availHeight`).
    /// Sibling of [`Self::avail_width`].
    pub(crate) avail_height: f64,
    /// `prefers-color-scheme` user preference (MQ5 §12.5). Defaults to
    /// `Light` (UA convention, no active preference); the shell's
    /// theme-change producer (carved `#11-media-prefers-features`) will drive
    /// it via `set_media_environment`. VM tests drive it directly.
    pub(crate) color_scheme: ColorScheme,
    /// `prefers-reduced-motion` user preference (MQ5 §12.1). Defaults to
    /// `NoPreference`; producer wiring carved like `color_scheme`.
    pub(crate) reduced_motion: ReducedMotion,
    /// Scroll offset a script requested via `scrollTo` / `scrollBy`
    /// (CSSOM View §4) that the shell has not yet applied + echoed back.
    /// Drained by [`Vm::take_pending_scroll`](crate::vm::Vm::take_pending_scroll);
    /// `scroll_x`/`scroll_y` are updated eagerly alongside it so JS reads
    /// stay self-consistent, while the shell clamps + echoes the applied
    /// value back via [`Vm::set_scroll_offset`](crate::vm::Vm::set_scroll_offset).
    pub(crate) pending_scroll: Option<(f64, f64)>,
}

impl ViewportState {
    pub(crate) fn new() -> Self {
        Self {
            inner_width: 1024.0,
            inner_height: 768.0,
            scroll_x: 0.0,
            scroll_y: 0.0,
            device_pixel_ratio: 1.0,
            // Realistic desktop monitor default (1920×1080), DISTINCT from the
            // 1024×768 viewport default so a test/page can observe `screen.width
            // !== innerWidth` out of the box; overridden by the
            // `set_screen_dimensions` producer at the flip. `avail_* = full`
            // until a work-area source lands (§9).
            screen_width: 1920.0,
            screen_height: 1080.0,
            avail_width: 1920.0,
            avail_height: 1080.0,
            // #360 `MediaEnvironment::default` prefs (MQ5 §12.5 / §12.1) until
            // the shell producer wiring lands (`#11-media-prefers-features`).
            color_scheme: ColorScheme::Light,
            reduced_motion: ReducedMotion::NoPreference,
            pending_scroll: None,
        }
    }
}

// ---------------------------------------------------------------------------
// scrollTo / scrollBy
// ---------------------------------------------------------------------------
//
// Store scroll position on `VmInner::viewport` (added in C8 alongside
// this module).  Phase 2 is purely in-memory — the shell has not yet
// been wired to an actual render surface, so updating these fields
// has no visible effect, but `scrollX` / `scrollY` read them back so
// JS observes self-consistent state.

/// Parse the CSSOM-View `scroll()` / `scrollBy()` argument overloads: the
/// two-argument positional form `(x, y)` or a single `ScrollToOptions`
/// dictionary `{ left, top }` (CSSOM-View §4 "Extensions to the Window
/// Interface"). Returns `(left, top)` where an absent dictionary member is
/// `None` so the caller substitutes the per-method default — the current offset
/// for `scrollTo` (absolute), `0` for `scrollBy` (delta). The `behavior` member
/// (`auto` / `instant` / `smooth`) is a UA hint this engine does not honour — it
/// always scrolls instantly, which is conforming (the spec lets a UA realize the
/// requested scroll behaviour at its own discretion); it is not a pending
/// feature. It is still **validated** as a `ScrollBehavior` enum
/// ([`validate_scroll_behavior`]) — Web IDL rejects an invalid value with a
/// TypeError even when the value is unused.
///
/// Restores the options-object overload the boa→VM scroll cutover dropped: the
/// replaced boa path parsed `{ left, top }`, so without this
/// `window.scrollTo({ top: 100 })` would coerce the object to `NaN`→0 and
/// silently scroll to the origin.
fn parse_scroll_args(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
) -> Result<(Option<f64>, Option<f64>), VmError> {
    // Two-argument positional overload: `x` and `y` are the arguments.
    if args.len() >= 2 {
        let x = coerce::to_number(ctx.vm, args[0])?;
        let y = coerce::to_number(ctx.vm, args[1])?;
        return Ok((Some(x), Some(y)));
    }
    // One-argument options overload.
    if let Some(&first) = args.first() {
        match first {
            // `null` / `undefined` convert to an EMPTY `ScrollToOptions`
            // dictionary (Web IDL §3.2.17), so `scrollTo(null)` holds the
            // current offset (both members absent — a no-op) rather than
            // scrolling to the origin.
            JsValue::Null | JsValue::Undefined => Ok((None, None)),
            // A `{ left, top }` dictionary. Web IDL converts dictionary members
            // in lexicographic order — `behavior` before `left`/`top` — and
            // `behavior` is a `ScrollBehavior` enum, so an invalid value must
            // throw HERE, before any offset is queued (validated even though the
            // hint is not honoured — see `validate_scroll_behavior`).
            JsValue::Object(id) => {
                validate_scroll_behavior(ctx, id)?;
                let left = read_optional_scroll_member(ctx, id, "left")?;
                let top = read_optional_scroll_member(ctx, id, "top")?;
                Ok((left, top))
            }
            // A lone NON-object primitive (number / string / boolean) still
            // resolves to the one-argument options overload — Web IDL §3.2.17
            // converts it to a `ScrollToOptions` dictionary, which throws a
            // TypeError because it is not an object. Matches browsers
            // (`scrollTo(40)` is a TypeError, not a positional `x`); the
            // two-argument positional overload requires BOTH `x` and `y`.
            _ => Err(VmError::type_error(
                "Failed to execute 'scrollTo'/'scrollBy': the provided value is not of type 'ScrollToOptions'.",
            )),
        }
    } else {
        // No arguments: an empty options dictionary — both members absent, so
        // each method holds its current offset (a no-op scroll).
        Ok((None, None))
    }
}

/// Validate the `ScrollToOptions` `behavior` member as a `ScrollBehavior` enum
/// (CSSOM-View §4 — `enum ScrollBehavior { "auto", "instant", "smooth" }`). Read
/// via `[[Get]]`; an absent / `undefined` member is the `"auto"` default (a
/// no-op), any other value is `ToString`-coerced and must match an enum member
/// or Web IDL throws a TypeError before the scroll runs. The value is not
/// otherwise used (this engine scrolls instantly regardless, see
/// [`parse_scroll_args`]), but the conversion's rejection of an invalid value is
/// script-observable, so it cannot be skipped (Codex S2 final pass).
fn validate_scroll_behavior(ctx: &mut NativeContext<'_>, obj_id: ObjectId) -> Result<(), VmError> {
    let key = PropertyKey::String(ctx.vm.strings.intern("behavior"));
    let raw = ctx.get_property_value(obj_id, key)?;
    if matches!(raw, JsValue::Undefined) {
        return Ok(());
    }
    let sid = ctx.to_string_val(raw)?;
    let s = ctx.get_utf8(sid);
    if matches!(s.as_str(), "auto" | "instant" | "smooth") {
        Ok(())
    } else {
        Err(VmError::type_error(format!(
            "Failed to read the 'behavior' property from 'ScrollToOptions': the provided value \
             '{s}' is not a valid enum value of type ScrollBehavior."
        )))
    }
}

/// Read a `ScrollToOptions` numeric member via `[[Get]]`, returning `None` when
/// the member is absent / `undefined` so the caller applies the per-method
/// default rather than `0`.
fn read_optional_scroll_member(
    ctx: &mut NativeContext<'_>,
    obj_id: ObjectId,
    name: &str,
) -> Result<Option<f64>, VmError> {
    let key = PropertyKey::String(ctx.vm.strings.intern(name));
    match ctx.get_property_value(obj_id, key)? {
        JsValue::Undefined => Ok(None),
        v => Ok(Some(coerce::to_number(ctx.vm, v)?)),
    }
}

pub(super) fn native_window_scroll_to(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    // CSSOM-View §4 `scrollTo(x, y)` / `scrollTo({ left, top })`. An absent
    // dictionary member holds the current offset on that axis (step 1.2/1.3),
    // not 0 — so `scrollTo({ top: 100 })` keeps `scrollX`.
    let (left, top) = parse_scroll_args(ctx, args)?;
    let x = left.unwrap_or(ctx.vm.viewport.scroll_x);
    let y = top.unwrap_or(ctx.vm.viewport.scroll_y);
    // Normalize non-finite values to 0 (CSSOM-View step 3).
    ctx.vm.viewport.scroll_x = if x.is_finite() { x } else { 0.0 };
    ctx.vm.viewport.scroll_y = if y.is_finite() { y } else { 0.0 };
    // Record the request so the shell can apply it to the real viewport
    // (drained via `Vm::take_pending_scroll`); the eager `scroll_x/y`
    // update above keeps `scrollX`/`scrollY` self-consistent for JS reads
    // until the shell clamps + echoes the applied value back.
    ctx.vm.viewport.pending_scroll = Some((ctx.vm.viewport.scroll_x, ctx.vm.viewport.scroll_y));
    Ok(JsValue::Undefined)
}

pub(super) fn native_window_scroll_by(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    // CSSOM-View §4 `scrollBy(dx, dy)` / `scrollBy({ left, top })` — an absent
    // dictionary member is a 0 delta on that axis.
    let (left, top) = parse_scroll_args(ctx, args)?;
    let dx = left.unwrap_or(0.0);
    let dy = top.unwrap_or(0.0);
    if dx.is_finite() {
        ctx.vm.viewport.scroll_x += dx;
    }
    if dy.is_finite() {
        ctx.vm.viewport.scroll_y += dy;
    }
    ctx.vm.viewport.pending_scroll = Some((ctx.vm.viewport.scroll_x, ctx.vm.viewport.scroll_y));
    Ok(JsValue::Undefined)
}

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

// ---------------------------------------------------------------------------
// Viewport / scroll getters
// ---------------------------------------------------------------------------

pub(super) fn native_window_get_inner_width(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Number(ctx.vm.viewport.inner_width))
}

pub(super) fn native_window_get_inner_height(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Number(ctx.vm.viewport.inner_height))
}

pub(super) fn native_window_get_scroll_x(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Number(ctx.vm.viewport.scroll_x))
}

pub(super) fn native_window_get_scroll_y(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Number(ctx.vm.viewport.scroll_y))
}

pub(super) fn native_window_get_device_pixel_ratio(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Number(ctx.vm.viewport.device_pixel_ratio))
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
/// TypeError. The other Window accessors of this file do not check yet
/// (`#11-vm-host-receiver-brand-check-unification`).
fn require_window_receiver(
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
            let set_name = format!("set {name}");
            let setter = match *setter {
                WindowSetter::NoSetter => None,
                WindowSetter::Replaceable => Some(self.create_native_function_bound(
                    &set_name,
                    native_window_set_replaceable,
                    name_sid,
                )),
                WindowSetter::Native(f) => Some(self.create_native_function(&set_name, f)),
            };
            if let Some(setter) = setter {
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
            }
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

    /// Define the own accessor properties of a Window's global object:
    /// `window`, `document`, `location` and `top`, which are
    /// `[LegacyUnforgeable]` in the HTML §7.2.2 IDL, then `name` and the event
    /// handler attributes. Web IDL §3.8 puts the regular members of a
    /// `[Global]` interface on the object itself; these are own so that a
    /// script's global declaration meets the real descriptor.
    pub(in crate::vm) fn install_window_own_members(&mut self) {
        type Unforgeable = (
            &'static str,
            super::super::NativeFn,
            Option<super::super::NativeFn>,
            Option<RealmObject>,
        );
        let unforgeable: [Unforgeable; 4] = [
            (
                "window",
                native_window_get_self,
                None,
                Some(RealmObject::Global),
            ),
            (
                "document",
                native_window_get_document,
                None,
                Some(RealmObject::Document),
            ),
            (
                "location",
                native_window_get_location,
                Some(native_window_set_location),
                Some(RealmObject::Location),
            ),
            // Its answer depends on the embedding, not on one field.
            ("top", native_window_get_top, None, None),
        ];
        for (name, getter, setter, answer) in unforgeable {
            let getter = self.define_window_accessor(
                name,
                getter,
                setter,
                shape::PropertyAttrs::WEBIDL_UNFORGEABLE_ACCESSOR,
            );
            if let ObjectKind::NativeFunction(native) = &mut self.get_object_mut(getter).kind {
                native.realm_object = answer;
            }
        }
        self.define_window_accessor(
            "name",
            native_window_get_name,
            Some(native_window_set_name),
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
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
        setter: Option<super::super::NativeFn>,
        attrs: shape::PropertyAttrs,
    ) -> ObjectId {
        let getter = self.create_native_function(&format!("get {name}"), getter);
        let setter = setter.map(|f| self.create_native_function(&format!("set {name}"), f));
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

// The accessors on `Window.prototype`, apart from Web Storage's gated pair.
// `pageXOffset` / `pageYOffset` are spec aliases for `scrollX` / `scrollY`;
// they share the same getter.  `screen` / `visualViewport` answer a cached
// `[SameObject]` singleton.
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

/// `window.screen` getter (CSSOM-View §4) — `[SameObject]`: returns the same
/// `Screen` singleton across reads, allocated lazily on the first access via
/// [`crate::vm::VmInner::alloc_or_cached_screen`]. The cache **survives
/// `Vm::unbind`** (the BATCH-BIND model — `unbind` closes every batch, not only a
/// navigation), so `screen === screen` holds across batches: the document
/// continues, and a new document in another World has a new `Vm` (the
/// wrapper-lifetime taxonomy in `vm/lifecycle.rs`). `Screen` is non-nullable
/// (no §4 null branch — unlike `visualViewport`).
fn native_window_get_screen(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = ctx.vm.alloc_or_cached_screen();
    Ok(JsValue::Object(id))
}

/// `window.visualViewport` getter (CSSOM-View §4) — type `VisualViewport?`
/// (nullable). §4: "If the associated document is fully active, … return the
/// VisualViewport object …; **Otherwise, it must return null**." In elidex's
/// single-document VM the window's associated document is unconditionally fully
/// active (the geometry reads VM-global `ViewportState`, present from VM
/// construction), so the null branch is currently unreachable; it is implemented
/// (not asserted-away) for spec-faithfulness so a future multi-document model
/// wires a genuine check here. `[SameObject]`: returns the cached singleton via
/// [`crate::vm::VmInner::alloc_or_cached_visual_viewport`]. The event-producer
/// diff prior is seeded separately at `Vm::bind` (the load-time baseline).
fn native_window_get_visual_viewport(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    if !window_has_fully_active_document(ctx) {
        // §4 attribute-level null branch (distinct from the §12.1 geometry
        // getter → 0 branch). Unreachable in the single-document model today.
        return Ok(JsValue::Null);
    }
    let id = ctx.vm.alloc_or_cached_visual_viewport();
    Ok(JsValue::Object(id))
}

/// Whether the window's associated document is fully active (CSSOM-View §4 /
/// WHATWG HTML "fully active"). The **single** fully-active predicate, shared by
/// the §4 `window.visualViewport → null` branch (above) and the §12.1
/// VisualViewport geometry getters' "not fully active → 0" branch (consumed by
/// `visual_viewport::vv_geometry_read`). In elidex's single-document model this is
/// unconditionally `true` (the `html_dialog_proto.rs` precedent — folded into
/// `#11-browsing-context-state-ecs-components`); the predicate exists so both
/// branches are real code a future multi-document model wires at one site, not
/// removed steps.
/// ⚠ SUPERSEDED 2026-06-30: this slot is FOLDED into the agent-scoped World
/// decision (PR #434 §5 req 5 / §6.1).
pub(super) fn window_has_fully_active_document(_ctx: &NativeContext<'_>) -> bool {
    true
}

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
