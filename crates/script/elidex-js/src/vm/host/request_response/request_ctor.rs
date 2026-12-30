//! Request argument conversion and construction for Fetch §5.4 and #dom-global-fetch.
#![cfg(feature = "engine")]

use super::super::super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, PropertyKey, StringId, VmError,
};
use super::super::super::webidl_string::to_usv_string;
use super::super::headers::{to_byte_string, HeadersGuard, HeadersInit};
use super::body_init::BodyInit;
use super::{
    parse_request_cache, parse_request_credentials, parse_request_mode, parse_request_redirect,
    parse_url, validate_http_method, RedirectMode, RequestCache, RequestCredentials, RequestMode,
    RequestState,
};

#[derive(Default)]
struct RequestInit {
    body: Option<BodyInit>,
    cache: Option<RequestCache>,
    credentials: Option<RequestCredentials>,
    headers: Option<HeadersInit>,
    method: Option<StringId>,
    mode: Option<RequestMode>,
    redirect: Option<RedirectMode>,
    signal: Option<ObjectId>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::vm::host) enum Operation {
    Constructor,
    Fetch,
}

impl Operation {
    fn prefix(self) -> &'static str {
        match self {
            Self::Constructor => "Failed to construct 'Request'",
            Self::Fetch => "Failed to execute 'fetch'",
        }
    }
}

enum RequestInfo {
    Url(StringId),
    Request(ObjectId),
}

/// Web IDL §3.2.17 step 4.1. Convert each member before getting the next.
/// The caller's stack scope holds references across subsequent getters.
fn convert_init(
    ctx: &mut NativeContext<'_>,
    init: JsValue,
    op: Operation,
) -> Result<RequestInit, VmError> {
    let prefix = op.prefix();
    let id = match init {
        JsValue::Null | JsValue::Undefined => return Ok(RequestInit::default()),
        JsValue::Object(id) => id,
        _ => {
            return Err(VmError::type_error(format!(
                "{prefix}: init must be an object"
            )))
        }
    };
    let value = ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.body))?;
    ctx.vm.stack.push(value);
    let body = BodyInit::convert_fetch(ctx, value)?;
    let value = ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.cache))?;
    let cache = parse_request_cache(ctx, value, prefix)?;
    let value = ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.credentials))?;
    let credentials = parse_request_credentials(ctx, value, prefix)?;
    let headers =
        match ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.headers))? {
            JsValue::Undefined => None,
            value => Some(HeadersInit::convert(ctx, value, prefix)?),
        };
    let method = match ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.method))? {
        JsValue::Undefined => None,
        value => Some(to_byte_string(ctx, value)?),
    };
    let value = ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.mode))?;
    let mode = parse_request_mode(ctx, value, prefix)?;
    let value = ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.redirect))?;
    let redirect = parse_request_redirect(ctx, value, prefix)?;
    // Request.signal is tracked separately (#11-request-signal-member-missing).
    let signal = if op == Operation::Fetch {
        match ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.signal))? {
            JsValue::Null | JsValue::Undefined => None,
            JsValue::Object(sid)
                if matches!(ctx.vm.get_object(sid).kind, ObjectKind::AbortSignal) =>
            {
                ctx.vm.stack.push(JsValue::Object(sid));
                Some(sid)
            }
            _ => {
                return Err(VmError::type_error(format!(
                    "{prefix}: member signal is not of type AbortSignal."
                )))
            }
        }
    } else {
        None
    };
    Ok(RequestInit {
        body,
        cache,
        credentials,
        headers,
        method,
        mode,
        redirect,
        signal,
    })
}

/// Fetch §5.4. Keep the header list independent of a JS wrapper for fetch().
pub(in crate::vm::host) struct PreparedRequest {
    pub(in crate::vm::host) url: url::Url,
    pub(in crate::vm::host) method: StringId,
    pub(in crate::vm::host) headers: Vec<(StringId, StringId)>,
    pub(in crate::vm::host) body: Option<Vec<u8>>,
    pub(in crate::vm::host) mode: RequestMode,
    pub(in crate::vm::host) credentials: RequestCredentials,
    pub(in crate::vm::host) redirect: RedirectMode,
    pub(in crate::vm::host) cache: RequestCache,
    pub(in crate::vm::host) signal: Option<ObjectId>,
}

pub(in crate::vm::host) fn prepare_request(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    op: Operation,
) -> Result<PreparedRequest, VmError> {
    let prefix = op.prefix();
    let Some(&input) = args.first() else {
        return Err(VmError::type_error(format!(
            "{prefix}: 1 argument required, but only 0 present."
        )));
    };
    // Web IDL #dfn-overload-resolution-algorithm converts arguments left to right.
    let mut scope = ctx.vm.push_stack_scope();
    let ctx = &mut NativeContext::new_call(&mut scope);
    let input = match input {
        JsValue::Object(id) if matches!(ctx.vm.get_object(id).kind, ObjectKind::Request) => {
            RequestInfo::Request(id)
        }
        other => RequestInfo::Url(to_usv_string(ctx, other)?),
    };
    let init = convert_init(ctx, args.get(1).copied().unwrap_or(JsValue::Undefined), op)?;

    // Fetch §5.4 steps 5–6. Observe the source after all dictionary getters.
    let (url, source) = match input {
        RequestInfo::Url(sid) => (parse_url(ctx.vm, &ctx.vm.strings.get_utf8(sid))?, None),
        RequestInfo::Request(id) => {
            let state = &ctx.vm.request_states[&id];
            (
                parse_url(ctx.vm, &ctx.vm.strings.get_utf8(state.url_sid))?,
                Some((id, state)),
            )
        }
    };
    let base = source.map(|(_, s)| s);
    let mode = init
        .mode
        .or_else(|| base.map(|s| s.mode))
        .unwrap_or(RequestMode::Cors);
    let credentials = init
        .credentials
        .or_else(|| base.map(|s| s.credentials))
        .unwrap_or(RequestCredentials::SameOrigin);
    let redirect = init
        .redirect
        .or_else(|| base.map(|s| s.redirect))
        .unwrap_or(RedirectMode::Follow);
    let cache = init
        .cache
        .or_else(|| base.map(|s| s.cache))
        .unwrap_or(RequestCache::Default);
    let method = base.map_or(ctx.vm.well_known.http_get, |s| s.method_sid);
    let source_headers = base.map(|s| s.headers_id);
    let source_body = source.map(|(id, _)| id);

    // Steps 17, 25 and 33. Fetch validation follows IDL conversion.
    if init.mode == Some(RequestMode::Navigate) {
        return Err(VmError::type_error(format!(
            "{prefix}: 'navigate' is not a valid request mode"
        )));
    }
    let method = match init.method {
        Some(sid) => normalise_method(ctx, sid, prefix)?,
        None => method,
    };
    // Fetch §5.4 step 32.1.
    if mode == RequestMode::NoCors
        && !elidex_net::preflight::is_cors_safelisted_method(&ctx.vm.strings.get_utf8(method))
    {
        return Err(VmError::type_error(format!(
            "{prefix}: invalid method for no-cors mode"
        )));
    }
    let mut headers = if let Some(h) = init.headers {
        let mut entries = h.into_entries(ctx, prefix)?;
        entries.retain(|&(n, v)| {
            !elidex_api_fetch::is_forbidden_request_header(&ctx.vm.strings.get_utf8(n), || {
                ctx.vm.strings.get_utf8(v)
            })
        });
        entries
    } else {
        source_headers
            .and_then(|id| ctx.vm.headers_states.get(&id))
            .map(|s| s.list().to_vec())
            .unwrap_or_default()
    };
    let body = request_body(ctx, method, init.body, source_body, &mut headers, prefix)?;
    Ok(PreparedRequest {
        url,
        method,
        headers,
        body,
        mode,
        credentials,
        redirect,
        cache,
        signal: init.signal,
    })
}

fn normalise_method(
    ctx: &mut NativeContext<'_>,
    sid: StringId,
    prefix: &str,
) -> Result<StringId, VmError> {
    let raw = ctx.vm.strings.get_utf8(sid);
    let canonical = validate_http_method(&raw, prefix)?;
    let wk = &ctx.vm.well_known;
    Ok(match canonical {
        "GET" => wk.http_get,
        "HEAD" => wk.http_head,
        "POST" => wk.http_post,
        "PUT" => wk.http_put,
        "DELETE" => wk.http_delete,
        "OPTIONS" => wk.http_options,
        "PATCH" => wk.http_patch,
        _ => sid,
    })
}

/// Fetch §5.4 steps 34–41. A present, zero-length body still counts.
fn request_body(
    ctx: &mut NativeContext<'_>,
    method: StringId,
    init_body: Option<BodyInit>,
    source_body: Option<ObjectId>,
    headers: &mut Vec<(StringId, StringId)>,
    prefix: &str,
) -> Result<Option<Vec<u8>>, VmError> {
    let input_body = source_body.filter(|&id| super::super::body_mixin::has_body(ctx.vm, id));
    if init_body.is_some() || input_body.is_some() {
        let name = ctx.vm.strings.get_utf8(method);
        if matches!(name.as_str(), "GET" | "HEAD") {
            return Err(VmError::type_error(format!(
                "{prefix}: Request with {name} method cannot have body"
            )));
        }
    }
    let body = if let Some(body) = init_body {
        let (bytes, ty) = body.extract(ctx);
        if let Some(ty) = ty {
            let name = ctx.vm.well_known.content_type;
            if !headers.iter().any(|(n, _)| *n == name) {
                headers.push((name, ty));
            }
        }
        Some(bytes)
    } else {
        input_body
            .map(|id| super::super::body_mixin::take_bytes(ctx.vm, id))
            .transpose()?
    };
    Ok(body)
}

pub(super) fn native_request_constructor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(inst_id) = this else {
        unreachable!("constructor instance")
    };
    let request = prepare_request(ctx, args, Operation::Constructor)?;
    let headers_id = ctx.vm.create_headers(HeadersGuard::Request);
    ctx.vm
        .headers_states
        .get_mut(&headers_id)
        .expect("fresh Headers")
        .list_mut()
        .extend(request.headers);
    if let Some(body) = request.body {
        ctx.vm.body_data.insert(inst_id, body);
    }
    let url_sid = ctx.vm.strings.intern(request.url.as_str());
    ctx.vm.get_object_mut(inst_id).kind = ObjectKind::Request;
    ctx.vm.request_states.insert(
        inst_id,
        RequestState {
            method_sid: request.method,
            url_sid,
            headers_id,
            redirect: request.redirect,
            mode: request.mode,
            credentials: request.credentials,
            cache: request.cache,
        },
    );
    Ok(this)
}
