//! `URL.prototype` IDL accessor setters (WHATWG URL §6.1).
//!
//! Each function is the write half of an IDL accessor pair installed by
//! [`super::VmInner::install_url_members`]; the matching read halves live in
//! [`super::accessors`]. The component setters check the receiver, convert the
//! argument and call [`elidex_dom_api::element::url_components`], which has the
//! algorithms. A value that does not parse leaves the URL as the algorithm left it;
//! only `href` throws.
//!
//! The `href` and `search` setters also refresh the entry list of the linked
//! `URLSearchParams` ([`super::rebuild_linked_search_params`]).

use elidex_dom_api::element::url_components;

use super::super::super::value::{JsValue, NativeContext, ObjectId, VmError};
use super::{rebuild_linked_search_params, require_url_state_mut, require_url_this};

/// `url.href = …` — full re-parse.  Throws `TypeError` when the
/// new value does not parse as an absolute URL (URL `href` setter
/// step 2).  Re-parse refreshes the linked `URLSearchParams` entry list.
pub(super) fn native_url_set_href(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_url_this(ctx, this, "href")?;
    let val = take_url_setter_arg(ctx, args)?;
    let parsed = url::Url::parse(&val)
        .map_err(|_| VmError::type_error(format!("URL: invalid URL: {val}")))?;
    require_url_state_mut(ctx.vm, id)?.url = parsed;
    rebuild_linked_search_params(ctx.vm, id);
    Ok(JsValue::Undefined)
}

/// Shared body of the component setters. Returns the receiver.
fn set_component<R>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    attribute: &str,
    set: fn(&mut url::Url, &str) -> R,
) -> Result<ObjectId, VmError> {
    let id = require_url_this(ctx, this, attribute)?;
    let val = take_url_setter_arg(ctx, args)?;
    set(&mut require_url_state_mut(ctx.vm, id)?.url, &val);
    Ok(id)
}

macro_rules! component_setter {
    ($name:ident, $attribute:literal, $set:path) => {
        pub(super) fn $name(
            ctx: &mut NativeContext<'_>,
            this: JsValue,
            args: &[JsValue],
        ) -> Result<JsValue, VmError> {
            set_component(ctx, this, args, $attribute, $set)?;
            Ok(JsValue::Undefined)
        }
    };
}

component_setter!(
    native_url_set_protocol,
    "protocol",
    url_components::set_protocol
);
component_setter!(
    native_url_set_username,
    "username",
    url_components::set_username
);
component_setter!(
    native_url_set_password,
    "password",
    url_components::set_password
);
component_setter!(native_url_set_host, "host", url_components::set_host);
component_setter!(
    native_url_set_hostname,
    "hostname",
    url_components::set_hostname
);
component_setter!(native_url_set_port, "port", url_components::set_port);
component_setter!(
    native_url_set_pathname,
    "pathname",
    url_components::set_pathname
);
component_setter!(native_url_set_hash, "hash", url_components::set_hash);

/// `url.search = …` — also refreshes the linked `URLSearchParams` entry list, so
/// that `url.search = "x=1"; url.searchParams.get("x")` returns `"1"`.
pub(super) fn native_url_set_search(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = set_component(ctx, this, args, "search", url_components::set_search)?;
    rebuild_linked_search_params(ctx.vm, id);
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// Helpers (private to this module)
// ---------------------------------------------------------------------------

/// Coerce the first positional argument to a `String` via
/// [`super::super::super::coerce::to_string`].  Used by every URL
/// setter (the WHATWG IDL declares all these IDL attrs `attribute
/// USVString …` so the receiver-side coercion shape matches
/// `to_string`'s abstract semantics).  An owned `String` is
/// returned because each setter then drops the `&strings` borrow
/// before calling `url_states.get_mut` — overlap on `vm.strings`
/// and `vm.url_states` would conflict with the simultaneous `&mut
/// state.url` operation otherwise.
fn take_url_setter_arg(ctx: &mut NativeContext<'_>, args: &[JsValue]) -> Result<String, VmError> {
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = super::super::super::coerce::to_string(ctx.vm, val)?;
    Ok(ctx.vm.strings.get_utf8(sid))
}
