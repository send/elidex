//! HTMLHyperlinkElementUtils mixin install + native fns
//! (HTML §4.6.5, slot `#11-tags-T2a-url-bearing`).
//!
//! Shared between `<a>` (`html_anchor_proto`) and `<area>`
//! (`html_area_proto`) — both elements expose the same 11 URL accessor
//! IDL attributes plus `toString()`, all backed by their `href`
//! content attribute.
//!
//! ## Layering
//!
//! Per CLAUDE.md, every native body is a thin marshalling shim:
//! brand check → coerce args → `invoke_dom_api(ctx, "hyperlink.<...>", ...)`.
//! All URL parsing, base-URL resolution, and component formatting
//! happens in `elidex_dom_api::element::href_accessor` (engine-indep).
//!
//! Enumerated-reflect canonicalisation (`referrerPolicy` etc.) is
//! likewise a marshalling-side dispatch over the engine-indep
//! [`elidex_dom_api::element::enumerated_reflect`] table.

#![cfg(feature = "engine")]

use elidex_dom_api::element::enumerated_reflect::{
    canonicalize_enumerated_attr, REFERRER_POLICY_INVALID_DEFAULT, REFERRER_POLICY_MISSING_DEFAULT,
    REFERRER_POLICY_VALUES,
};
use elidex_ecs::{ElementNameQuery, Entity};

use super::super::shape;
use super::super::value::{JsValue, NativeContext, ObjectId, VmError};
use super::super::{NativeFn, VmInner};
use super::dom_bridge::{coerce_first_arg_to_string_id, invoke_dom_api};

/// HyperlinkElementUtils shared between HTML and SVG (HTML §4.6.5).
pub(super) fn install_hyperlink_url_accessors<I: LinkInterface>(
    vm: &mut VmInner,
    proto_id: ObjectId,
) {
    // Read-write accessors.  `origin` is read-only (no setter).
    let rw_pairs: [(&'static str, NativeFn, Option<NativeFn>); 10] = [
        ("origin", hyperlink_get_origin::<I>, None),
        (
            "protocol",
            hyperlink_get_protocol::<I>,
            Some(hyperlink_set_protocol::<I>),
        ),
        (
            "username",
            hyperlink_get_username::<I>,
            Some(hyperlink_set_username::<I>),
        ),
        (
            "password",
            hyperlink_get_password::<I>,
            Some(hyperlink_set_password::<I>),
        ),
        (
            "host",
            hyperlink_get_host::<I>,
            Some(hyperlink_set_host::<I>),
        ),
        (
            "hostname",
            hyperlink_get_hostname::<I>,
            Some(hyperlink_set_hostname::<I>),
        ),
        (
            "port",
            hyperlink_get_port::<I>,
            Some(hyperlink_set_port::<I>),
        ),
        (
            "pathname",
            hyperlink_get_pathname::<I>,
            Some(hyperlink_set_pathname::<I>),
        ),
        (
            "search",
            hyperlink_get_search::<I>,
            Some(hyperlink_set_search::<I>),
        ),
        (
            "hash",
            hyperlink_get_hash::<I>,
            Some(hyperlink_set_hash::<I>),
        ),
    ];
    for (name, getter, setter) in rw_pairs {
        let sid = vm.strings.intern(name);
        vm.install_accessor_pair(
            proto_id,
            sid,
            getter,
            setter,
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
    }
}

/// HTMLHyperlinkElementUtils has a stringifier. SVGURIReference does not.
pub(super) fn install_html_url_string<I: LinkInterface>(vm: &mut VmInner, proto_id: ObjectId) {
    vm.install_accessor_pair(
        proto_id,
        vm.well_known.href,
        hyperlink_get_href::<I>,
        Some(hyperlink_set_href::<I>),
        shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
    );
    let sid = vm.strings.intern("toString");
    vm.install_native_method(
        proto_id,
        sid,
        hyperlink_to_string::<I>,
        shape::PropertyAttrs::METHOD,
    );
}

// ---------------------------------------------------------------------------
// A shared implementation must retain the Web IDL interface that installed it.
// ---------------------------------------------------------------------------

pub(super) trait LinkInterface {
    const INTERFACE: &'static str;
    const NAME: ElementNameQuery<'static>;

    fn receiver(
        ctx: &mut NativeContext<'_>,
        this: JsValue,
        method: &str,
    ) -> Result<Option<Entity>, VmError> {
        super::event_target::require_installed_element(
            ctx,
            this,
            Self::INTERFACE,
            method,
            Self::NAME,
        )
    }
}

pub(super) struct HtmlAnchor;
impl LinkInterface for HtmlAnchor {
    const INTERFACE: &'static str = "HTMLAnchorElement";
    const NAME: ElementNameQuery<'static> = ElementNameQuery::Html("a");
}

pub(super) struct SvgAnchor;
impl LinkInterface for SvgAnchor {
    const INTERFACE: &'static str = "SVGAElement";
    const NAME: ElementNameQuery<'static> = ElementNameQuery::Svg("a");
}

pub(super) struct Area;
impl LinkInterface for Area {
    const INTERFACE: &'static str = "HTMLAreaElement";
    const NAME: ElementNameQuery<'static> = ElementNameQuery::Html("area");
}

pub(super) struct Link;
impl LinkInterface for Link {
    const INTERFACE: &'static str = "HTMLLinkElement";
    const NAME: ElementNameQuery<'static> = ElementNameQuery::Html("link");
}

// ---------------------------------------------------------------------------
// Native fn macro — getter / setter / no-arg dispatchers
// ---------------------------------------------------------------------------

macro_rules! url_getter {
    ($name:ident, $method_name:literal, $idl:literal) => {
        fn $name<I: LinkInterface>(
            ctx: &mut NativeContext<'_>,
            this: JsValue,
            _args: &[JsValue],
        ) -> Result<JsValue, VmError> {
            let Some(entity) = I::receiver(ctx, this, $idl)? else {
                return Ok(JsValue::String(ctx.vm.well_known.empty));
            };
            if ctx.host_if_bound().is_none() {
                return Ok(JsValue::String(ctx.vm.well_known.empty));
            }
            invoke_dom_api(ctx, $method_name, entity, &[])
        }
    };
}

macro_rules! url_setter {
    ($name:ident, $method_name:literal, $idl:literal) => {
        fn $name<I: LinkInterface>(
            ctx: &mut NativeContext<'_>,
            this: JsValue,
            args: &[JsValue],
        ) -> Result<JsValue, VmError> {
            let Some(entity) = I::receiver(ctx, this, $idl)? else {
                return Ok(JsValue::Undefined);
            };
            let value = coerce_first_arg_to_string_id(ctx, args)?;
            if ctx.host_if_bound().is_none() {
                return Ok(JsValue::Undefined);
            }
            invoke_dom_api(ctx, $method_name, entity, &[JsValue::String(value)])
        }
    };
}

url_getter!(hyperlink_get_href, "hyperlink.href.get", "href");
url_setter!(hyperlink_set_href, "hyperlink.href.set", "href");
url_getter!(hyperlink_get_origin, "hyperlink.origin.get", "origin");
url_getter!(hyperlink_get_protocol, "hyperlink.protocol.get", "protocol");
url_setter!(hyperlink_set_protocol, "hyperlink.protocol.set", "protocol");
url_getter!(hyperlink_get_username, "hyperlink.username.get", "username");
url_setter!(hyperlink_set_username, "hyperlink.username.set", "username");
url_getter!(hyperlink_get_password, "hyperlink.password.get", "password");
url_setter!(hyperlink_set_password, "hyperlink.password.set", "password");
url_getter!(hyperlink_get_host, "hyperlink.host.get", "host");
url_setter!(hyperlink_set_host, "hyperlink.host.set", "host");
url_getter!(hyperlink_get_hostname, "hyperlink.hostname.get", "hostname");
url_setter!(hyperlink_set_hostname, "hyperlink.hostname.set", "hostname");
url_getter!(hyperlink_get_port, "hyperlink.port.get", "port");
url_setter!(hyperlink_set_port, "hyperlink.port.set", "port");
url_getter!(hyperlink_get_pathname, "hyperlink.pathname.get", "pathname");
url_setter!(hyperlink_set_pathname, "hyperlink.pathname.set", "pathname");
url_getter!(hyperlink_get_search, "hyperlink.search.get", "search");
url_setter!(hyperlink_set_search, "hyperlink.search.set", "search");
url_getter!(hyperlink_get_hash, "hyperlink.hash.get", "hash");
url_setter!(hyperlink_set_hash, "hyperlink.hash.set", "hash");

fn hyperlink_to_string<I: LinkInterface>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = I::receiver(ctx, this, "toString")? else {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    };
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    }
    invoke_dom_api(ctx, "hyperlink.toString", entity, &[])
}

// ---------------------------------------------------------------------------
// Enumerated-reflect canonicalisation — referrerPolicy
// ---------------------------------------------------------------------------

/// Read a content attribute and look up its keyword or default in the supplied
/// table (HTML §2.3.3). Return the resulting string to the IDL getter.
pub(super) fn get_enumerated_reflect(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    attr_name: &str,
    table: &[&'static str],
    missing_default: &'static str,
    invalid_default: &'static str,
) -> Result<JsValue, VmError> {
    let attr_sid = ctx.vm.strings.intern(attr_name);
    let raw_value = invoke_dom_api(ctx, "getAttribute", entity, &[JsValue::String(attr_sid)])?;
    let raw = match raw_value {
        JsValue::String(sid) => Some(ctx.vm.strings.get_utf8(sid)),
        _ => None,
    };
    let canonical =
        canonicalize_enumerated_attr(raw.as_deref(), table, missing_default, invalid_default);
    let out_sid = ctx.vm.strings.intern(canonical);
    Ok(JsValue::String(out_sid))
}

/// Convenience: `get_enumerated_reflect` specialised for the
/// `referrerpolicy` content attribute.  The most common enumerated
/// reflect across T2a elements (used by 5 of the 5).
pub(super) fn get_enumerated_reflect_referrer_policy(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
) -> Result<JsValue, VmError> {
    get_enumerated_reflect(
        ctx,
        entity,
        "referrerpolicy",
        REFERRER_POLICY_VALUES,
        REFERRER_POLICY_MISSING_DEFAULT,
        REFERRER_POLICY_INVALID_DEFAULT,
    )
}

/// Nullable enumerated-reflect getter — same algorithm as
/// [`get_enumerated_reflect`] but returns `JsValue::Null` when the
/// content attribute is absent, matching IDL `DOMString?` semantics.
/// Used by `crossOrigin` (`<img>` / `<script>` / `<link>`), the only
/// nullable enumerated reflect in the T2a slot — the others
/// (`referrerPolicy` / `decoding` / `loading` / `fetchPriority`) are
/// non-null `DOMString` and use the regular getter.
pub(super) fn get_enumerated_reflect_nullable(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    attr_name: &str,
    table: &[&'static str],
    invalid_default: &'static str,
) -> Result<JsValue, VmError> {
    let attr_sid = ctx.vm.strings.intern(attr_name);
    let raw_value = invoke_dom_api(ctx, "getAttribute", entity, &[JsValue::String(attr_sid)])?;
    let raw = match raw_value {
        JsValue::String(sid) => ctx.vm.strings.get_utf8(sid),
        // Missing attribute → null per WHATWG IDL `DOMString?`.
        _ => return Ok(JsValue::Null),
    };
    // Present-but-invalid maps to invalid_default; present-and-valid
    // returns canonical lowercase form.  `""` (empty default for the
    // missing-side of the table) is unused on the nullable path
    // because `_ => return Null` short-circuits the missing case.
    let canonical = canonicalize_enumerated_attr(Some(raw.as_ref()), table, "", invalid_default);
    let out_sid = ctx.vm.strings.intern(canonical);
    Ok(JsValue::String(out_sid))
}

/// HTML #reflect, nullable DOMString setter. Null removes the attribute.
pub(super) fn set_cross_origin(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let value = super::dom_bridge::nullable_dom_string(ctx, arg)?;
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::Undefined);
    }
    let Some(id) = value else {
        super::element_attrs::attr_remove(ctx, entity, "crossorigin");
        return Ok(JsValue::Undefined);
    };
    let name = JsValue::String(ctx.vm.strings.intern("crossorigin"));
    invoke_dom_api(ctx, "setAttribute", entity, &[name, JsValue::String(id)])
}
