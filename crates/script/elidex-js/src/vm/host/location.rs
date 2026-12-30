//! `location` global — a subset of the `Location` interface
//! (WHATWG HTML §7.2.4 "The Location interface").
//!
//! # Navigation model (S1c — enqueue-only)
//!
//! - All getters (`href`, `protocol`, `host`, `hostname`, `port`,
//!   `pathname`, `search`, `hash`, `origin`) read `current_url` from
//!   [`VmInner::navigation`].
//! - Setters (`href` and the URL components), `assign`, `replace` and
//!   `reload()` are **enqueue-only** (WHATWG HTML §7.4.2.2 "Beginning navigation"): they
//!   synchronously parse and validate the URL (throwing `SyntaxError` on a bad
//!   URL) then record a [`NavigationRequest`] for the shell to load.  They do
//!   **not** mutate `current_url` — the navigation commits asynchronously when
//!   the shell calls `set_current_url` after the load, so `location.href =
//!   "/x"; location.href` reads the OLD URL (matching browsers).
//!
//! # URL parsing
//!
//! The component getters are the functions of
//! [`elidex_dom_api::element::url_components`]; the URL that a component setter
//! navigates to comes from [`elidex_dom_api::location_url`]. `href`, `assign` and
//! `replace` resolve relative URLs with [`Url::join`], so `location.href = "foo"`
//! against `https://site/a/` lands at `https://site/a/foo`.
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

use std::time::Instant;

use elidex_dom_api::element::url_components;
use elidex_dom_api::location_url;
use elidex_script_session::{location_navigation_type, NavigationRequest, NavigationType};
use url::Url;

use super::super::coerce;
use super::super::shape;
use super::super::value::{JsValue, NativeContext, ObjectId, PropertyKey, PropertyValue, VmError};
use super::super::VmInner;
use super::platform_object::generic_interface;

/// Resolve `input` against the API base URL (HTML §7.2.4, the `href` setter
/// step 2).  `Url::join` accepts both absolute and relative inputs per WHATWG
/// URL §4.4 —
/// an absolute input replaces the base, a relative input composes.
/// Returns `None` on parse failure; the caller translates that to a
/// `DOMException("SyntaxError")`.  Shared with the `window.open` native
/// (`super::window`), whose §7.2.2.1 step 4.1 parses against the same base.
pub(super) fn resolve_url(ctx: &NativeContext<'_>, input: &str) -> Option<Url> {
    ctx.vm.api_base_url().join(input).ok()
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

impl VmInner {
    /// Whether `id` is the `Location` object.
    pub(crate) fn is_location(&self, id: ObjectId) -> bool {
        self.location_instance == Some(id)
    }
}

/// Web IDL §3.7.6 and §3.7.7: a member runs only on the Location object, also
/// before its arguments are converted. A null or undefined receiver is the global
/// object, which is not a Location.
fn require_location_receiver(
    ctx: &NativeContext<'_>,
    this: JsValue,
    member: &str,
) -> Result<(), VmError> {
    match this {
        JsValue::Object(id) if ctx.vm.is_location(id) => Ok(()),
        _ => Err(VmError::type_error(format!(
            "Failed to access '{member}' on 'Location': Illegal invocation"
        ))),
    }
}

/// The first argument, converted to a string.
fn string_arg(ctx: &mut NativeContext<'_>, args: &[JsValue]) -> Result<String, VmError> {
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = coerce::to_string(ctx.vm, arg)?;
    Ok(ctx.vm.strings.get_utf8(sid))
}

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

fn native_location_get_href(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_location_receiver(ctx, this, "href")?;
    url_component(ctx, |u| u.as_str().to_string())
}

/// Whether the `beforeunload` or `unload` event of the VM's document runs.
pub(super) fn is_unloading(ctx: &mut NativeContext<'_>) -> bool {
    ctx.host_if_bound()
        .is_some_and(|host| host.dom_shared().is_unloading(host.document()))
}

/// *Location-object navigate* (HTML §7.2.4) — used by `href = …`, `assign(url)`,
/// `replace(url)` and the component setters. `nav_type` is
/// [`NavigationType::Replace`] for `replace` (overwrite the current session-history
/// entry), [`NavigationType::Push`] for the others (push a new one). `new_url` is
/// the already-parsed + validated absolute target.
///
/// Step 3 is [`location_navigation_type`]. While the document's `beforeunload` or
/// `unload` runs, nothing is queued (*navigate* step 10).
///
/// Enqueue-only (WHATWG HTML §7.4.2.2 "Beginning navigation"): records a
/// [`NavigationRequest`] for the shell to load, leaving `current_url` unchanged
/// until the shell commits it via `set_current_url`.  The shell's
/// `NavigationController` owns the session-history stack, so the VM does not
/// push/replace an entry here.
fn set_location(ctx: &mut NativeContext<'_>, new_url: &Url, nav_type: NavigationType) {
    // HTML §7.4.2.2 *navigate* step 10: the document's unload counter is greater
    // than 0, so return. It is before the fragment step (16).
    if is_unloading(ctx) {
        return;
    }
    let now = Instant::now();
    let (completely_loaded, active) = ctx.host_if_bound().map_or((true, false), |host| {
        let dom = host.dom_shared();
        let active = host
            .window_entity()
            .is_some_and(|window| dom.has_transient_activation(window, now));
        (dom.is_completely_loaded(host.document()), active)
    });
    ctx.vm.navigation.enqueue_navigation(NavigationRequest {
        url: new_url.to_string(),
        nav_type: location_navigation_type(nav_type, completely_loaded, active),
    });
}

fn native_location_set_href(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_location_receiver(ctx, this, "href")?;
    let input = string_arg(ctx, args)?;
    let parsed = resolve_url_or_syntax_error(ctx, &input, "set 'href' on 'Location'")?;
    set_location(ctx, &parsed, NavigationType::Push);
    Ok(JsValue::Undefined)
}

macro_rules! component_getter {
    ($name:ident, $member:literal, $get:path) => {
        fn $name(
            ctx: &mut NativeContext<'_>,
            this: JsValue,
            _args: &[JsValue],
        ) -> Result<JsValue, VmError> {
            require_location_receiver(ctx, this, $member)?;
            url_component(ctx, $get)
        }
    };
}

component_getter!(
    native_location_get_protocol,
    "protocol",
    url_components::protocol
);
component_getter!(native_location_get_host, "host", url_components::host);
component_getter!(
    native_location_get_hostname,
    "hostname",
    url_components::hostname
);
component_getter!(native_location_get_port, "port", url_components::port);
component_getter!(
    native_location_get_pathname,
    "pathname",
    url_components::pathname
);
component_getter!(native_location_get_search, "search", url_components::search);
component_getter!(native_location_get_hash, "hash", url_components::hash);
component_getter!(native_location_get_origin, "origin", url_components::origin);

/// `protocol` setter (HTML §7.2.4). Step 5: a value that is not a scheme throws.
fn native_location_set_protocol(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_location_receiver(ctx, this, "protocol")?;
    let input = string_arg(ctx, args)?;
    let url = location_url::with_protocol(&ctx.vm.navigation.current_url, &input).map_err(
        |location_url::InvalidScheme| {
            VmError::dom_exception(
                ctx.vm.well_known.dom_exc_syntax_error,
                format!("Failed to set 'protocol' on 'Location': '{input}' is not a scheme."),
            )
        },
    )?;
    if let Some(url) = url {
        set_location(ctx, &url, NavigationType::Push);
    }
    Ok(JsValue::Undefined)
}

macro_rules! component_setter {
    ($name:ident, $member:literal, $with:path) => {
        fn $name(
            ctx: &mut NativeContext<'_>,
            this: JsValue,
            args: &[JsValue],
        ) -> Result<JsValue, VmError> {
            require_location_receiver(ctx, this, $member)?;
            let input = string_arg(ctx, args)?;
            if let Some(url) = $with(&ctx.vm.navigation.current_url, &input) {
                set_location(ctx, &url, NavigationType::Push);
            }
            Ok(JsValue::Undefined)
        }
    };
}

component_setter!(native_location_set_host, "host", location_url::with_host);
component_setter!(
    native_location_set_hostname,
    "hostname",
    location_url::with_hostname
);
component_setter!(native_location_set_port, "port", location_url::with_port);
component_setter!(
    native_location_set_pathname,
    "pathname",
    location_url::with_pathname
);
component_setter!(
    native_location_set_search,
    "search",
    location_url::with_search
);
component_setter!(native_location_set_hash, "hash", location_url::with_hash);

// ---------------------------------------------------------------------------
// Methods
// ---------------------------------------------------------------------------

fn native_location_assign(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_location_receiver(ctx, this, "assign")?;
    let input = string_arg(ctx, args)?;
    let parsed = resolve_url_or_syntax_error(ctx, &input, "execute 'assign' on 'Location'")?;
    set_location(ctx, &parsed, NavigationType::Push);
    Ok(JsValue::Undefined)
}

fn native_location_replace(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_location_receiver(ctx, this, "replace")?;
    let input = string_arg(ctx, args)?;
    let parsed = resolve_url_or_syntax_error(ctx, &input, "execute 'replace' on 'Location'")?;
    set_location(ctx, &parsed, NavigationType::Replace);
    Ok(JsValue::Undefined)
}

fn native_location_reload(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_location_receiver(ctx, this, "reload")?;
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

fn native_location_to_string(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_location_receiver(ctx, this, "toString")?;
    // The stringifier is on `href` (HTML §7.2.4 IDL).
    native_location_get_href(ctx, this, &[])
}

// ---------------------------------------------------------------------------
// Installation
// ---------------------------------------------------------------------------

impl VmInner {
    /// Make the Window's `Location` object (HTML §7.2.2, `Window.location` IDL).
    ///
    /// The object is a platform object with accessors + methods, all of
    /// them `[LegacyUnforgeable]` (HTML §7.2.4): own and non-configurable.
    /// Its internal methods are the ordinary ones, not those of HTML §7.2.4
    /// (`#11-location-exotic-internal-methods`).
    /// It does **not** live on an ECS entity because Location is not
    /// an EventTarget in Phase 2 scope.  (The spec defines `Location`
    /// as a distinct non-EventTarget interface; a future change that
    /// adds events on Location would upgrade this to a `HostObject`.)
    pub(in crate::vm) fn register_location_global(&mut self) {
        let obj_id =
            self.alloc_platform_object(generic_interface!(Location), self.object_prototype);
        for &(name, method) in LOCATION_METHODS {
            let function = self.create_native_function(name, method);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                obj_id,
                key,
                PropertyValue::Data(JsValue::Object(function)),
                shape::PropertyAttrs::WEBIDL_RO_PERMANENT,
            );
        }
        for &(name, getter, setter) in LOCATION_ATTRIBUTES {
            let getter = self.create_native_function(&format!("get {name}"), getter);
            let setter =
                setter.map(|setter| self.create_native_function(&format!("set {name}"), setter));
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                obj_id,
                key,
                PropertyValue::Accessor {
                    getter: Some(getter),
                    setter,
                },
                shape::PropertyAttrs::WEBIDL_UNFORGEABLE_ACCESSOR,
            );
        }
        self.define_location_conversion_properties(obj_id);

        self.location_instance = Some(obj_id);
    }

    /// *Create a `Location` object* steps 2–4 (HTML §7.2.4): with these own
    /// properties, a conversion of the object to a primitive always gives `href`.
    fn define_location_conversion_properties(&mut self, location: ObjectId) {
        let value_of = PropertyKey::String(self.strings.intern("valueOf"));
        let intrinsic = self
            .object_prototype
            .and_then(|proto| {
                self.get_object(proto)
                    .storage
                    .get(value_of, &self.shapes)
                    .map(|(slot, _)| *slot)
            })
            .expect("Object.prototype.valueOf exists before the globals of the host");
        self.define_shaped_property(location, value_of, intrinsic, shape::PropertyAttrs::BUILTIN);
        self.define_shaped_property(
            location,
            PropertyKey::Symbol(self.well_known_symbols.to_primitive),
            PropertyValue::Data(JsValue::Undefined),
            shape::PropertyAttrs::BUILTIN,
        );
    }
}

const LOCATION_METHODS: &[(&str, super::super::NativeFn)] = &[
    ("assign", native_location_assign),
    ("replace", native_location_replace),
    ("reload", native_location_reload),
    ("toString", native_location_to_string),
];

/// `(name, getter, setter)`.
type Attribute = (
    &'static str,
    super::super::NativeFn,
    Option<super::super::NativeFn>,
);

const LOCATION_ATTRIBUTES: &[Attribute] = &[
    (
        "href",
        native_location_get_href,
        Some(native_location_set_href),
    ),
    (
        "protocol",
        native_location_get_protocol,
        Some(native_location_set_protocol),
    ),
    (
        "host",
        native_location_get_host,
        Some(native_location_set_host),
    ),
    (
        "hostname",
        native_location_get_hostname,
        Some(native_location_set_hostname),
    ),
    (
        "port",
        native_location_get_port,
        Some(native_location_set_port),
    ),
    (
        "pathname",
        native_location_get_pathname,
        Some(native_location_set_pathname),
    ),
    (
        "search",
        native_location_get_search,
        Some(native_location_set_search),
    ),
    (
        "hash",
        native_location_get_hash,
        Some(native_location_set_hash),
    ),
    ("origin", native_location_get_origin, None),
];
