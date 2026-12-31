//! The CSSOM View part of `Window`: the device facts the shell pushes
//! ([`ViewportState`]), `scrollTo` / `scrollBy`, and the getters of the viewport,
//! the client window, `screen` and `visualViewport`. The tables in `window.rs`
//! install the natives.

#![cfg(feature = "engine")]

use elidex_css::media::{ColorScheme, ReducedMotion};

use super::super::coerce;
use super::super::value::{JsValue, NativeContext, ObjectId, PropertyKey, VmError};
use super::window::require_window_receiver;

/// The single transported device-facts SoT for this window, backing the
/// `innerWidth` / `innerHeight` / `scrollX` / `scrollY` / `devicePixelRatio`
/// window getters, the client window's `screenX` / `outerWidth` and their
/// siblings, the `screen.*` monitor-dims getters, the `visualViewport`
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
/// client window's and the monitor's by `set_window_geometry` (NOT a media
/// input — no `change` event, no media re-eval turn).
///
/// Defaults: 1024×768 CSS px viewport, 1.0 dppx, `Light` / `NoPreference`, and a
/// 1920×1080 monitor (DISTINCT from the viewport default so `screen.width !==
/// innerWidth` out of the box), until the shell pushes real values (`scroll_x` /
/// `scroll_y` are driven by `scrollTo` / `scrollBy`). The client window is at
/// zero with zero size, the answer of a host without one.
#[derive(Debug)]
pub(crate) struct ViewportState {
    pub(crate) inner_width: f64,
    pub(crate) inner_height: f64,
    pub(crate) scroll_x: f64,
    pub(crate) scroll_y: f64,
    pub(crate) device_pixel_ratio: f64,
    /// The **monitor** (display) CSS-px width (CSSOM-View §4.3 `Screen.width`).
    /// A device fact DISTINCT from `inner_width` (the layout viewport): a
    /// non-maximized window has `inner_width < screen_width`. Pushed by
    /// `set_window_geometry`; a realistic 1920×1080 desktop default until then.
    /// Read only by the `screen.*` getters — NOT a `MediaEnvironment` input (no
    /// media feature reads it, no `change` event for `screen`).
    pub(crate) screen_width: f64,
    /// The monitor CSS-px height (CSSOM-View §4.3 `Screen.height`). Sibling of
    /// [`Self::screen_width`].
    pub(crate) screen_height: f64,
    /// The **available** monitor CSS-px width (CSSOM-View §4.3
    /// `Screen.availWidth`) — the OS-chrome-excluded screen area. winit exposes
    /// no cross-platform work-area API, so this is the full monitor width until
    /// `#11-screen-available-area-workarea-source`.
    pub(crate) avail_width: f64,
    /// The available monitor CSS-px height (CSSOM-View §4.3 `Screen.availHeight`).
    /// Sibling of [`Self::avail_width`].
    pub(crate) avail_height: f64,
    /// The client window's left from the origin of the screen, CSS px.
    pub(crate) window_x: f64,
    /// The client window's top from the origin of the screen, CSS px.
    pub(crate) window_y: f64,
    /// The client window's width, CSS px.
    pub(crate) outer_width: f64,
    /// The client window's height, CSS px.
    pub(crate) outer_height: f64,
    /// `prefers-color-scheme` user preference (MQ5 §12.5). Defaults to
    /// `Light` (UA convention, no active preference); the shell pushes the
    /// window's theme via `set_media_environment`.
    pub(crate) color_scheme: ColorScheme,
    /// `prefers-reduced-motion` user preference (MQ5 §12.1). Defaults to
    /// `NoPreference`, which is all the shell has to push
    /// (`#11-screen-monitor-dimensions-producer`).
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
            // !== innerWidth` out of the box; overridden by
            // `set_window_geometry`.
            screen_width: 1920.0,
            screen_height: 1080.0,
            avail_width: 1920.0,
            avail_height: 1080.0,
            window_x: 0.0,
            window_y: 0.0,
            outer_width: 0.0,
            outer_height: 0.0,
            // #360 `MediaEnvironment::default` prefs (MQ5 §12.5 / §12.1).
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
// `window.rs`).  Phase 2 is purely in-memory — the shell has not yet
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
    request_scroll(ctx, left, top);
    Ok(JsValue::Undefined)
}

/// CSSOM View §4 absolute scrolling, including requests from the root element.
pub(super) fn request_scroll(ctx: &mut NativeContext<'_>, left: Option<f64>, top: Option<f64>) {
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

// ---------------------------------------------------------------------------
// Viewport / scroll getters
// ---------------------------------------------------------------------------

/// `innerWidth` is a WebIDL `long`, rounded as `clientWidth` of the root element is.
pub(super) fn native_window_get_inner_width(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Number(ctx.vm.viewport.inner_width.round()))
}

pub(super) fn native_window_get_inner_height(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Number(ctx.vm.viewport.inner_height.round()))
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

/// A client window attribute as its WebIDL `long`. Adding `0.0` turns the `-0`
/// that truncating `-0.4` gives into the integer's zero.
fn window_long(value: f64) -> JsValue {
    JsValue::Number(value.trunc() + 0.0)
}

/// `screenX` (CSSOM View "Extensions to the Window Interface").
pub(super) fn native_window_get_screen_x(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "screenX")?;
    Ok(window_long(ctx.vm.viewport.window_x))
}

/// `screenLeft`: the same value as `screenX`.
pub(super) fn native_window_get_screen_left(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "screenLeft")?;
    Ok(window_long(ctx.vm.viewport.window_x))
}

/// `screenY`.
pub(super) fn native_window_get_screen_y(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "screenY")?;
    Ok(window_long(ctx.vm.viewport.window_y))
}

/// `screenTop`: the same value as `screenY`.
pub(super) fn native_window_get_screen_top(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "screenTop")?;
    Ok(window_long(ctx.vm.viewport.window_y))
}

/// `outerWidth`.
pub(super) fn native_window_get_outer_width(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "outerWidth")?;
    Ok(window_long(ctx.vm.viewport.outer_width))
}

/// `outerHeight`.
pub(super) fn native_window_get_outer_height(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_window_receiver(ctx, this, "outerHeight")?;
    Ok(window_long(ctx.vm.viewport.outer_height))
}

/// `window.screen` getter (CSSOM-View §4) — `[SameObject]`: returns the same
/// `Screen` singleton across reads, allocated lazily on the first access via
/// [`crate::vm::VmInner::alloc_or_cached_screen`]. The cache **survives
/// `Vm::unbind`** (the BATCH-BIND model — `unbind` closes every batch, not only a
/// navigation), so `screen === screen` holds across batches: the document
/// continues, and a new document in another World has a new `Vm` (the
/// wrapper-lifetime taxonomy in `vm/lifecycle.rs`). `Screen` is non-nullable
/// (no §4 null branch — unlike `visualViewport`).
pub(super) fn native_window_get_screen(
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
pub(super) fn native_window_get_visual_viewport(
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

/// CSSOM View "Extensions to the Window Interface": `moveTo`, `moveBy`,
/// `resizeTo` and `resizeBy` start with "Optionally, return." elidex returns
/// there: a page does not move or resize the user's window. Web IDL converts the
/// two required `long` arguments before the steps.
fn return_at_step_1(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    method: &str,
) -> Result<JsValue, VmError> {
    let &[first, second, ..] = args else {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'Window': 2 arguments required, but only {} present.",
            args.len()
        )));
    };
    coerce::to_int32(ctx.vm, first)?;
    coerce::to_int32(ctx.vm, second)?;
    Ok(JsValue::Undefined)
}

pub(super) fn native_window_move_to(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    return_at_step_1(ctx, args, "moveTo")
}

pub(super) fn native_window_move_by(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    return_at_step_1(ctx, args, "moveBy")
}

pub(super) fn native_window_resize_to(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    return_at_step_1(ctx, args, "resizeTo")
}

pub(super) fn native_window_resize_by(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    return_at_step_1(ctx, args, "resizeBy")
}
