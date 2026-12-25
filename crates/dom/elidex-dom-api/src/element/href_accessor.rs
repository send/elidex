//! HTMLHyperlinkElementUtils mixin URL accessor algorithm
//! (slot `#11-tags-T2a-url-bearing`、HTML §4.6.5).
//!
//! `<a>` and `<area>` share an 11-property URL accessor surface
//! plus a `toString()` method.  Each getter reads the `href` content
//! attribute, parses it with `Url::parse` falling back to
//! `Url::parse(base).join(href)` for relative resolution (WHATWG URL
//! §4.4 basic URL parser), and emits one component string.  Setters
//! mutate one URL component, serialise the parsed URL, and write back
//! to the `href` content attribute via `EcsDom::set_attribute`
//! (lesson #181 — canonical write path that bumps `rev_version`).
//!
//! ## Layering
//!
//! Engine-independent.  All URL manipulation is performed against
//! `url::Url`; the VM `host/` side is restricted to handler dispatch
//! per CLAUDE.md "Layering mandate".  Defer slot
//! `#11-base-href-resolution` covers `<base href>` walk + the actual
//! `document.URL` populate; in this PR the base URL is the
//! `"about:blank"` placeholder.

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::JsValue;
use url::Url;

use super::url_components;
use crate::util::{not_found_error, require_string_arg};
use elidex_script_session::{apply_set_attribute, DomApiError, DomApiHandler, SessionCore};

/// Resolve `entity`'s effective base URL for `href` resolution.
///
/// - `<base>` receivers: the node document's FALLBACK base URL (its about
///   base URL, or [`about_blank_url`](elidex_ecs::about_blank_url) in elidex's stub, which becomes
///   the document URL once `#11-document-base-url` lands).  Per WHATWG
///   HTML §4.2.3 IDL `href` getter, `<base>.href` parses the raw href
///   against the document's fallback (NOT the document base URL —
///   that would be recursive — and NOT the element's own
///   [`BaseFrozenUrl`](elidex_ecs::BaseFrozenUrl) — that would double-resolve relative hrefs
///   because the frozen URL is itself already a parse-or-fallback
///   result).  Returning the fallback here lets a single
///   [`parse_with_base`] in [`href_value_or_raw`] handle both the
///   parse-success and parse-failure branches of the spec uniformly
///   (`Some(url)` → serialized URL, `None` → raw href).
/// - All other receivers: the document base URL via
///   [`crate::element::document_base::document_base_url`] (which
///   reflects any installed `<base>` per HTML §2.4.3).
fn effective_base_url(dom: &EcsDom, entity: Entity) -> Url {
    if dom.is_base_element(entity) {
        return dom
            .node_document(entity)
            .map_or_else(elidex_ecs::about_blank_url, |doc| {
                crate::element::document_base::fallback_base_url(dom, doc)
            });
    }
    // HTML §2.4.3: the document base URL of the element's node document.
    crate::element::document_base::node_document_base_url(dom, entity)
}

/// Read the `href` content attribute, resolve against the effective
/// base URL (D-31: `<base>.href` for `<base>` elements, doc base for
/// other URL-bearing elements), parse with `url::Url`, and call the
/// supplied closure with the parsed URL.  Returns the closure's
/// `String` result, or `""` if the `href` attribute is absent /
/// unparseable per WHATWG URL §6.2.
pub fn href_url_component<F>(entity: Entity, dom: &EcsDom, f: F) -> Result<String, DomApiError>
where
    F: FnOnce(&Url) -> String,
{
    let href = read_href_attr(entity, dom)?;
    let base = effective_base_url(dom, entity);
    match parse_with_base(&href, &base) {
        Some(url) => Ok(f(&url)),
        None => Ok(String::new()),
    }
}

/// Read `href`, parse, set one component via the supplied closure,
/// serialise, and write back to the `href` attribute.  No-op if the
/// `href` attribute is unparseable or the closure returns `false` (HTML §4.6.3:
/// each component setter returns when url is null or cannot have the component,
/// and otherwise ends with *update href*, also when the value does not parse).
/// Returns `Err` only for ECS access failures.
pub fn href_url_set_component<F>(
    entity: Entity,
    dom: &mut EcsDom,
    session: &mut SessionCore,
    mutate: F,
) -> Result<(), DomApiError>
where
    F: FnOnce(&mut Url) -> bool,
{
    let href = read_href_attr(entity, dom)?;
    let base = effective_base_url(dom, entity);
    if let Some(mut url) = parse_with_base(&href, &base) {
        if mutate(&mut url) {
            write_href_attr(entity, dom, session, url.as_str())?;
        }
    }
    Ok(())
}

/// Set the `href` content attribute.  WHATWG HTML §4.6.5
/// (HTMLHyperlinkElementUtils) specifies the setter steps as **plain
/// "set this's href content attribute's value to the given value"** —
/// no parse, no normalise.  Distinct from the `URL` interface's
/// `href` setter (`vm/host/url/setters`) which throws on parse
/// failure; HTMLAnchorElement / HTMLAreaElement do not.
pub fn set_href(
    entity: Entity,
    dom: &mut EcsDom,
    session: &mut SessionCore,
    value: &str,
) -> Result<(), DomApiError> {
    write_href_attr(entity, dom, session, value)
}

/// Read the `href` content attribute and return either the URL
/// serialisation (when the attribute parses) or the raw stored value
/// (when it doesn't).  Implements WHATWG HTML §4.6.5
/// (HTMLHyperlinkElementUtils) `href` getter step 4: "if url is
/// null, return this's href content attribute's value".  This
/// differs from [`href_url_component`], which returns the empty string
/// on parse failure (correct for the per-component getters but wrong for
/// `href` itself).
///
/// For `<base>` receivers this also implements WHATWG HTML §4.2.3
/// IDL `href` getter (parse raw href against the document's fallback
/// base URL, return the serialized URL on success or the raw value
/// on parse failure).  The private `effective_base_url` helper
/// returns the fallback URL for `<base>` receivers specifically so a
/// single `parse_with_base` call handles both branches uniformly.
pub fn href_value_or_raw(entity: Entity, dom: &EcsDom) -> Result<String, DomApiError> {
    let href = read_href_attr(entity, dom)?;
    let base = effective_base_url(dom, entity);
    match parse_with_base(&href, &base) {
        Some(url) => Ok(url.as_str().to_string()),
        None => Ok(href),
    }
}

// ---------------------------------------------------------------------------
// Internals
// ---------------------------------------------------------------------------

fn read_href_attr(entity: Entity, dom: &EcsDom) -> Result<String, DomApiError> {
    let attrs = dom
        .world()
        .get::<&Attributes>(entity)
        .map_err(|_| not_found_error("element not found"))?;
    // URL parsing and the href USVString getter consume scalar values.
    Ok(attrs
        .get("href")
        .map(|v| v.to_scalar().into_owned())
        .unwrap_or_default())
}

fn write_href_attr(
    entity: Entity,
    dom: &mut EcsDom,
    session: &mut SessionCore,
    value: &str,
) -> Result<(), DomApiError> {
    // Lesson #181: `EcsDom::set_attribute` is the canonical write
    // path — it bumps `rev_version` so live-collection caches
    // (`document.links` / `document.images` / etc.) and
    // MutationObserver delivery invalidate.  Direct `attrs.set`
    // bypasses that and silently breaks observer plumbing.
    //
    // B2-Slice-2: the SINGLE write site for the entire hyperlink mixin
    // (`a.href=` via `set_href`, AND every URL-decomposition setter
    // `a.protocol=`/`a.host=`/… via `href_url_set_component`, HTML §4.6.3).
    // Routing through the record-producing `apply_set_attribute` seam emits one
    // §4.9 "attributes" record (attributeName="href" for ALL of them,
    // invariant I5) built from the surfaced pre-write `oldValue`. Push only —
    // `invoke_dom_api` drains (Phase 2.5). `apply_set_attribute` returns `None`
    // when the write does not land (destroyed / non-Element receiver) → keep
    // the prior `not_found_error` contract.
    match apply_set_attribute(dom, entity, "href", value) {
        Some(record) => session.push_notify_record(record),
        None => return Err(not_found_error("element not found")),
    }
    Ok(())
}

fn parse_with_base(href: &str, base: &Url) -> Option<Url> {
    if href.is_empty() {
        return None;
    }
    // Try absolute parse first; if relative, resolve against base.
    Url::parse(href).ok().or_else(|| base.join(href).ok())
}

// ===========================================================================
// DomApiHandler structs — registered as `"hyperlink.<component>.{get,set}"`
// in the dom registry.  VM host calls `invoke_dom_api(ctx, "...", entity, ...)`.
//
// Each getter calls `href_url_component` with the matching component
// function of `url_components`.  Each setter (where allowed by spec) calls
// `href_url_set_component` with the matching setter of that module.
// ===========================================================================

macro_rules! getter_handler {
    ($name:ident, $method_name:literal, $component:path) => {
        pub struct $name;
        impl DomApiHandler for $name {
            fn method_name(&self) -> &str {
                $method_name
            }
            fn invoke(
                &self,
                this: Entity,
                _args: &[JsValue],
                _session: &mut SessionCore,
                dom: &mut EcsDom,
            ) -> Result<JsValue, DomApiError> {
                Ok(JsValue::String(
                    href_url_component(this, dom, $component)?.into(),
                ))
            }
        }
    };
}

/// `href` getter — WHATWG HTML §4.6.5 (HTMLHyperlinkElementUtils)
/// `href` getter step 4 requires returning the raw `href` content
/// attribute when the URL
/// fails to parse (rather than the empty string the per-component
/// getters use).  Uses the spec-faithful [`href_value_or_raw`] helper.
pub struct HyperlinkHrefGet;
impl DomApiHandler for HyperlinkHrefGet {
    fn method_name(&self) -> &str {
        "hyperlink.href.get"
    }
    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Ok(JsValue::String(href_value_or_raw(this, dom)?.into()))
    }
}
getter_handler!(
    HyperlinkOriginGet,
    "hyperlink.origin.get",
    url_components::origin
);
getter_handler!(
    HyperlinkProtocolGet,
    "hyperlink.protocol.get",
    url_components::protocol
);
getter_handler!(
    HyperlinkUsernameGet,
    "hyperlink.username.get",
    url_components::username
);
getter_handler!(
    HyperlinkPasswordGet,
    "hyperlink.password.get",
    url_components::password
);
getter_handler!(HyperlinkHostGet, "hyperlink.host.get", url_components::host);
getter_handler!(
    HyperlinkHostnameGet,
    "hyperlink.hostname.get",
    url_components::hostname
);
getter_handler!(HyperlinkPortGet, "hyperlink.port.get", url_components::port);
getter_handler!(
    HyperlinkPathnameGet,
    "hyperlink.pathname.get",
    url_components::pathname
);
getter_handler!(
    HyperlinkSearchGet,
    "hyperlink.search.get",
    url_components::search
);
getter_handler!(HyperlinkHashGet, "hyperlink.hash.get", url_components::hash);

/// `href` setter — replaces the entire URL via `EcsDom::set_attribute`
/// canonical write path (lesson #181).  `[ReflectSetter]` (HTML §2.6.2): invalid
/// URL strings are still stored as-is (no parse-time TypeError).
pub struct HyperlinkHrefSet;
impl DomApiHandler for HyperlinkHrefSet {
    fn method_name(&self) -> &str {
        "hyperlink.href.set"
    }
    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let value = require_string_arg(args, 0)?;
        set_href(this, dom, session, &value)?;
        Ok(JsValue::Undefined)
    }
}

macro_rules! setter_handler {
    ($name:ident, $method_name:literal, $set:expr) => {
        pub struct $name;
        impl DomApiHandler for $name {
            fn method_name(&self) -> &str {
                $method_name
            }
            fn invoke(
                &self,
                this: Entity,
                args: &[JsValue],
                session: &mut SessionCore,
                dom: &mut EcsDom,
            ) -> Result<JsValue, DomApiError> {
                let value = require_string_arg(args, 0)?;
                href_url_set_component(this, dom, session, |url| $set(url, &value))?;
                Ok(JsValue::Undefined)
            }
        }
    };
}

setter_handler!(
    HyperlinkProtocolSet,
    "hyperlink.protocol.set",
    |url: &mut Url, value: &str| {
        // Step 3 ignores a failure; step 4 updates the attribute in any case.
        let _ = url_components::set_protocol(url, value);
        true
    }
);
setter_handler!(
    HyperlinkUsernameSet,
    "hyperlink.username.set",
    url_components::set_username
);
setter_handler!(
    HyperlinkPasswordSet,
    "hyperlink.password.set",
    url_components::set_password
);
setter_handler!(
    HyperlinkHostSet,
    "hyperlink.host.set",
    url_components::set_host
);
setter_handler!(
    HyperlinkHostnameSet,
    "hyperlink.hostname.set",
    url_components::set_hostname
);
setter_handler!(
    HyperlinkPortSet,
    "hyperlink.port.set",
    url_components::set_port
);
setter_handler!(
    HyperlinkPathnameSet,
    "hyperlink.pathname.set",
    url_components::set_pathname
);
setter_handler!(
    HyperlinkSearchSet,
    "hyperlink.search.set",
    |url: &mut Url, value: &str| {
        url_components::set_search(url, value);
        true
    }
);
setter_handler!(
    HyperlinkHashSet,
    "hyperlink.hash.set",
    |url: &mut Url, value: &str| {
        url_components::set_hash(url, value);
        true
    }
);

/// `toString()` — alias for `href` getter (HTMLHyperlinkElementUtils §4.6.5).
/// Uses [`href_value_or_raw`] (same as [`HyperlinkHrefGet`]) so the two
/// always agree on parse failure: `a.toString() === a.href` even when the
/// `href` content attribute fails URL parsing.
pub struct HyperlinkToString;
impl DomApiHandler for HyperlinkToString {
    fn method_name(&self) -> &str {
        "hyperlink.toString"
    }
    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Ok(JsValue::String(href_value_or_raw(this, dom)?.into()))
    }
}
