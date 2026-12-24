//! `location` global — a subset of the `Location` interface
//! (WHATWG HTML §7.2.4 "The Location interface").
//!
//! # Navigation model (S1c — enqueue-only)
//!
//! - All getters (`href`, `protocol`, `host`, `hostname`, `port`,
//!   `pathname`, `search`, `hash`, `origin`) read `current_url` from
//!   [`VmInner::navigation`].
//! - Setters (`href`, `assign`, `replace`) and `reload()` are
//!   **enqueue-only** (WHATWG HTML §7.4.2.2 "Beginning navigation"): they
//!   synchronously parse and validate the URL (throwing `SyntaxError` on a bad
//!   URL) then record a [`NavigationRequest`] for the shell to load.  They do
//!   **not** mutate `current_url` — the navigation commits asynchronously when
//!   the shell calls `set_current_url` after the load, so `location.href =
//!   "/x"; location.href` reads the OLD URL (matching browsers).
//!
//! # URL parsing
//!
//! PR5a wires the [`url`] crate in — every getter reads component
//! slices via [`url::Url`] (`scheme()`, `host_str()`, `port()`,
//! `path()`, `query()`, `fragment()`) and setters resolve relative
//! URLs with [`Url::join`] so `location.href = "foo"` against
//! `https://site/a/` lands at `https://site/a/foo`.
//!
//! Canonicalisation notes (inherited from the `url` crate):
//! - Default ports are stripped (`http://host:80/` → `http://host/`).
//! - Host is lowercased (`http://HOST/` → `http://host/`).
//! - Authority-bearing URLs without a path gain a trailing `/`
//!   (`http://host` → `http://host/`).
//! - Percent-encoding is normalised per WHATWG.
//!
//! # Origin
//!
//! HTML §7.2.4 (`#dom-location-origin`) specifies serialization of the
//! URL's origin. An opaque origin serializes to `"null"`.

#![cfg(feature = "engine")]

use elidex_script_session::{NavigationRequest, NavigationType};
use url::Url;

use super::super::coerce;
use super::super::shape;
use super::super::value::{JsValue, NativeContext, PropertyKey, PropertyValue, VmError};
use super::super::VmInner;

/// Resolve `input` against the current document URL.  `Url::join`
/// accepts both absolute and relative inputs per WHATWG URL §4.4 —
/// an absolute input replaces the base, a relative input composes.
/// Returns `None` on parse failure; the caller translates that to a
/// `DOMException("SyntaxError")`.  Shared with the `window.open` native
/// (`super::window`), whose §7.2.2.1 step 4.1 is the same
/// encoding-parse-relative-to-the-document operation.
pub(super) fn resolve_url(ctx: &NativeContext<'_>, input: &str) -> Option<Url> {
    ctx.vm.navigation.current_url.join(input).ok()
}

/// [`resolve_url`] plus the shared parse-failure translation: a `None`
/// becomes a `DOMException("SyntaxError")` whose message names the failing
/// operation (`context`, e.g. `"set 'href' on 'Location'"`).  Every
/// URL-taking navigation native (`href=`/`assign`/`replace`, `window.open`)
/// throws this same shape on an unparseable input.
pub(super) fn resolve_url_or_syntax_error(
    ctx: &NativeContext<'_>,
    input: &str,
    context: &str,
) -> Result<Url, VmError> {
    resolve_url(ctx, input).ok_or_else(|| {
        VmError::dom_exception(
            ctx.vm.well_known.dom_exc_syntax_error,
            format!("Failed to {context}: invalid URL '{input}'."),
        )
    })
}

// ---------------------------------------------------------------------------
// Accessors
// ---------------------------------------------------------------------------

fn intern_current(ctx: &mut NativeContext<'_>, s: &str) -> JsValue {
    let sid = ctx.vm.strings.intern(s);
    JsValue::String(sid)
}

/// Shared body for every URL-component getter: borrow
/// `current_url`, apply `extract` to assemble the output string,
/// intern the result.  Native fn wrappers below differ only in
/// which slice of the [`Url`] they pluck.
fn url_component(
    ctx: &mut NativeContext<'_>,
    extract: impl FnOnce(&Url) -> String,
) -> Result<JsValue, VmError> {
    // Extract produces an owned `String`, so the borrow on
    // `current_url` ends before `intern_current` takes `&mut`.
    // Cloning the URL would cost a full heap allocation (WHATWG
    // `url::Url` is not Arc-backed — the stored serialization is a
    // plain String).
    let s = extract(&ctx.vm.navigation.current_url);
    Ok(intern_current(ctx, &s))
}

pub(super) fn native_location_get_href(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    url_component(ctx, |u| u.as_str().to_string())
}

/// *Location-object navigate* (HTML §7.2.4) — used by `href = …`, `assign(url)`, and
/// `replace(url)`. `nav_type` is [`NavigationType::Replace`] for `replace`
/// (overwrite the current session-history entry), [`NavigationType::Push`] for
/// `href=`/`assign` (push a new one). `new_url` is the already-parsed + validated
/// absolute target.
///
/// Step 3: while the document is not completely loaded, every one of them replaces
/// the entry. The step's other condition, transient activation, is not tracked
/// (`#11-transient-activation-tracking`); no input is handled before the document is
/// completely loaded.
///
/// Enqueue-only (WHATWG HTML §7.4.2.2 "Beginning navigation"): records a
/// [`NavigationRequest`] for the shell to load, leaving `current_url` unchanged
/// until the shell commits it via `set_current_url`.  The shell's
/// `NavigationController` owns the session-history stack, so the VM does not
/// push/replace an entry here.
fn set_location(ctx: &mut NativeContext<'_>, new_url: &Url, nav_type: NavigationType) {
    let loading = ctx
        .host_if_bound()
        .is_some_and(|host| !host.dom_shared().is_completely_loaded(host.document()));
    let nav_type = if loading {
        NavigationType::Replace
    } else {
        nav_type
    };
    ctx.vm.navigation.enqueue_navigation(NavigationRequest {
        url: new_url.to_string(),
        nav_type,
    });
}

pub(super) fn native_location_set_href(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = coerce::to_string(ctx.vm, arg)?;
    let input = ctx.vm.strings.get_utf8(sid);
    let parsed = resolve_url_or_syntax_error(ctx, &input, "set 'href' on 'Location'")?;
    set_location(ctx, &parsed, NavigationType::Push);
    Ok(JsValue::Undefined)
}

pub(super) fn native_location_get_protocol(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    // `scheme()` returns the scheme without the trailing `:` — spec
    // `location.protocol` includes it (`"http:"`).
    url_component(ctx, |u| format!("{}:", u.scheme()))
}

pub(super) fn native_location_get_host(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    url_component(ctx, |u| match (u.host_str(), u.port()) {
        (Some(h), Some(p)) => format!("{h}:{p}"),
        (Some(h), None) => h.to_string(),
        (None, _) => String::new(),
    })
}

pub(super) fn native_location_get_hostname(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    url_component(ctx, |u| u.host_str().unwrap_or("").to_string())
}

pub(super) fn native_location_get_port(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    // Default ports are stripped by the `url` crate (`port()`
    // returns None for `http://host/` even though the semantic port
    // is 80) — the URL port state stores null for the default port.
    url_component(ctx, |u| match u.port() {
        Some(p) => p.to_string(),
        None => String::new(),
    })
}

pub(super) fn native_location_get_pathname(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    url_component(ctx, |u| u.path().to_string())
}

pub(super) fn native_location_get_search(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    // `query()` strips the leading `?` — spec `location.search`
    // includes it for non-empty queries, and is the empty string
    // for a missing/empty query.
    url_component(ctx, |u| match u.query() {
        Some(q) if !q.is_empty() => format!("?{q}"),
        _ => String::new(),
    })
}

pub(super) fn native_location_get_hash(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    // `fragment()` strips the leading `#` — spec `location.hash`
    // includes it for non-empty fragments, empty string for
    // missing/empty.
    url_component(ctx, |u| match u.fragment() {
        Some(f) if !f.is_empty() => format!("#{f}"),
        _ => String::new(),
    })
}

pub(super) fn native_location_get_origin(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    url_component(ctx, |u| u.origin().unicode_serialization())
}

// ---------------------------------------------------------------------------
// Methods
// ---------------------------------------------------------------------------

pub(super) fn native_location_assign(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = coerce::to_string(ctx.vm, arg)?;
    let input = ctx.vm.strings.get_utf8(sid);
    let parsed = resolve_url_or_syntax_error(ctx, &input, "execute 'assign' on 'Location'")?;
    set_location(ctx, &parsed, NavigationType::Push);
    Ok(JsValue::Undefined)
}

pub(super) fn native_location_replace(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = coerce::to_string(ctx.vm, arg)?;
    let input = ctx.vm.strings.get_utf8(sid);
    let parsed = resolve_url_or_syntax_error(ctx, &input, "execute 'replace' on 'Location'")?;
    set_location(ctx, &parsed, NavigationType::Replace);
    Ok(JsValue::Undefined)
}

pub(super) fn native_location_reload(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    // `location.reload()` (WHATWG HTML §7.4.3 Reloading and traversing) is a DISTINCT nav-type,
    // not a fragment/replace navigation — `isSameDocument=false`, so the shell
    // rebuilds even for a fragment-URL page (the drain maps `Reload` → no cursor
    // advance). Enqueue-only: the shell performs the actual reload.
    let url = ctx.vm.navigation.current_url.to_string();
    ctx.vm.navigation.enqueue_navigation(NavigationRequest {
        url,
        nav_type: NavigationType::Reload,
    });
    Ok(JsValue::Undefined)
}

pub(super) fn native_location_to_string(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    // Spec: `Location.prototype.toString` returns the URL (same as
    // `href`'s getter).
    native_location_get_href(ctx, JsValue::Undefined, &[])
}

// ---------------------------------------------------------------------------
// Installation
// ---------------------------------------------------------------------------

impl VmInner {
    /// Install `globalThis.location` (HTML §7.2.2, `Window.location` IDL).
    ///
    /// The object is an ordinary plain object with accessors + methods;
    /// it does **not** live on an ECS entity because Location is not
    /// an EventTarget in Phase 2 scope.  (The spec defines `Location`
    /// as a distinct non-EventTarget interface; a future change that
    /// adds events on Location would upgrade this to a `HostObject`.)
    pub(in crate::vm) fn register_location_global(&mut self) {
        let obj_id = self.create_object_with_methods(LOCATION_METHODS);

        // `href` — RW accessor.  `writable` is irrelevant for accessors
        // but the structure requires a value; WebIDL defaults to
        // `{enumerable, configurable}`.
        let rw_attrs = shape::PropertyAttrs {
            writable: false,
            enumerable: true,
            configurable: true,
            is_accessor: true,
        };
        let gid_href = self.create_native_function("get href", native_location_get_href);
        let sid_href = self.create_native_function("set href", native_location_set_href);
        let href_key = PropertyKey::String(self.strings.intern("href"));
        self.define_shaped_property(
            obj_id,
            href_key,
            PropertyValue::Accessor {
                getter: Some(gid_href),
                setter: Some(sid_href),
            },
            rw_attrs,
        );

        self.install_ro_accessors(obj_id, LOCATION_RO_ACCESSORS);

        let name = self.well_known.location;
        // `[LegacyUnforgeable]` in HTML §7.2.2, so an accessor that cannot be
        // redefined; a writable data property until the Window part of
        // `#11-vm-script-global-declaration-instantiation`.
        self.define_global_property(
            name,
            PropertyValue::Data(JsValue::Object(obj_id)),
            shape::PropertyAttrs::DATA,
        );
    }
}

const LOCATION_METHODS: &[(&str, super::super::NativeFn)] = &[
    ("assign", native_location_assign),
    ("replace", native_location_replace),
    ("reload", native_location_reload),
    ("toString", native_location_to_string),
];

const LOCATION_RO_ACCESSORS: &[(&str, super::super::NativeFn)] = &[
    ("protocol", native_location_get_protocol),
    ("host", native_location_get_host),
    ("hostname", native_location_get_hostname),
    ("port", native_location_get_port),
    ("pathname", native_location_get_pathname),
    ("search", native_location_get_search),
    ("hash", native_location_get_hash),
    ("origin", native_location_get_origin),
];
