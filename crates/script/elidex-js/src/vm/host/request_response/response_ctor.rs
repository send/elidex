//! `new Response(body?, init?)` constructor + the shared
//! `build_response_instance` / `parse_response_init` helpers used
//! by both the constructor and the static factories
//! ([`super::response_statics`]).
//!
//! Split from [`super`] (`request_response/mod.rs`) to keep each
//! file under the project's 1000-line convention.

#![cfg(feature = "engine")]

use super::super::super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, PropertyKey, StringId, VmError,
};
use super::super::headers::HeadersGuard;
use super::{
    content_type_for_body, ensure_content_type, extract_body_bytes, ResponseState, ResponseType,
};

/// `new Response(body?, init?)` (WHATWG §5.5).
pub(super) fn native_response_constructor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(inst_id) = this else {
        unreachable!("constructor `this` is always an Object after `do_new`");
    };
    let body_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let init_arg = args.get(1).copied().unwrap_or(JsValue::Undefined);
    let extracted = extract_body_bytes(ctx, body_arg)?;
    let body_default_content_type = match &extracted {
        // FormData returns a boundary-bearing override that
        // supersedes the static `content_type_for_body` mapping
        // (the boundary is only known after serialisation).  For
        // every other body kind the helper agrees with
        // `content_type_for_body`, so falling back to the latter
        // keeps the wiring deterministic.
        Some((_, Some(ct))) => Some(*ct),
        _ => content_type_for_body(ctx, body_arg),
    };
    let body_bytes = extracted.map(|(b, _)| b);
    let init = parse_response_init(ctx, init_arg, |vm, status| {
        let number = super::super::super::coerce::to_number(vm, status)?;
        super::super::super::coerce::enforce_range_unsigned_short(
            number,
            "Failed to construct 'Response'",
        )
    })?;
    build_response_instance(
        ctx,
        inst_id,
        body_bytes,
        body_default_content_type,
        init,
        ResponseType::Default,
        0,
        false,
    )?;
    Ok(JsValue::Object(inst_id))
}

/// Build a Response on `inst_id` from parsed body bytes + init
/// dict.  Shared between the public `new Response(...)` path and
/// the `Response.json(...)` static factory.  `Response.redirect`
/// constructs its instance directly in
/// [`super::response_statics::native_response_static_redirect`]
/// because it needs special handling (manual `Location` header
/// splice + a fixed `OpaqueRedirect` response type) that doesn't
/// match the init-dict shape this helper expects.
///
/// `redirected` / `synthetic_status` are kept as parameters for
/// future call sites that need an override (e.g. broker-delivered
/// redirected responses); the in-tree callers always pass `0` /
/// `false`.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_response_instance(
    ctx: &mut NativeContext<'_>,
    inst_id: ObjectId,
    body_bytes: Option<Vec<u8>>,
    body_default_content_type: Option<StringId>,
    init: ResponseInit,
    response_type: ResponseType,
    synthetic_status: u16,
    redirected: bool,
) -> Result<(), VmError> {
    let status = if synthetic_status != 0 {
        synthetic_status
    } else {
        init.status
    };
    if !(200..=599).contains(&status) {
        return Err(VmError::range_error(format!(
            "Failed to construct 'Response': The status provided ({status}) is outside the range [200, 599]."
        )));
    }
    let status_text_sid = init.status_text;
    if ctx
        .vm
        .strings
        .get(status_text_sid)
        .iter()
        .any(|unit| matches!(unit, 0 | 10 | 13))
    {
        return Err(VmError::type_error(
            "Failed to construct 'Response': Invalid statusText",
        ));
    }

    // WHATWG §5.5 step "initialize a response" → reject null body
    // statuses (204 / 205 / 304) with an attached body (spec
    // prescribes `TypeError`).
    if matches!(status, 204 | 205 | 304) && body_bytes.is_some() {
        return Err(VmError::type_error(
            "Failed to construct 'Response': Response with null body status cannot have body",
        ));
    }

    // Allocate the companion Headers as `None` (mutable) so the
    // subsequent `init.headers` copy and default `Content-Type`
    // splice can succeed, then flip the guard to `Immutable` in
    // the block below — WHATWG Fetch §5.5 step 11 demands the
    // post-ctor surface be immutable so `resp.headers.append(...)`
    // throws TypeError.
    let mut entries = Vec::with_capacity(init.headers.len());
    for entry in init.headers {
        let [name, value] = entry.as_slice() else {
            return Err(VmError::type_error(
                "ResponseInit.headers: expected two items per entry",
            ));
        };
        entries.push(super::super::headers::validate_and_normalise(
            ctx.vm,
            *name,
            *value,
            "Failed to construct 'Response'",
        )?);
    }
    let headers_id = ctx.vm.create_headers(HeadersGuard::None);
    if let Some(state) = ctx.vm.headers_states.get_mut(&headers_id) {
        state.list = entries;
    }
    // If the caller supplied a default `Content-Type` and the user
    // didn't already set one via `init.headers`, populate it —
    // mirrors §5.5 "initialize a response" extract-body step 2.
    if let Some(ct_sid) = body_default_content_type {
        ensure_content_type(ctx, headers_id, ct_sid);
    }
    // Promote the guard to immutable only after we're done
    // mutating — the public Headers handle will refuse further
    // mutation from script.
    if let Some(state) = ctx.vm.headers_states.get_mut(&headers_id) {
        state.guard = HeadersGuard::Immutable;
    }

    if let Some(bytes) = body_bytes {
        ctx.vm.body_data.insert(inst_id, bytes);
    }

    ctx.vm.get_object_mut(inst_id).kind = ObjectKind::Response;
    let url_sid = ctx.vm.well_known.empty;
    ctx.vm.response_states.insert(
        inst_id,
        ResponseState {
            status,
            status_text_sid,
            url_sid,
            headers_id,
            response_type,
            redirected,
        },
    );
    Ok(())
}

pub(super) struct ResponseInit {
    status: u16,
    status_text: StringId,
    headers: Vec<Vec<StringId>>,
}

/// Web IDL §3.2.17 converts dictionary members in lexicographic order.
pub(super) fn parse_response_init(
    ctx: &mut NativeContext<'_>,
    init: JsValue,
    convert_status: impl FnOnce(&mut crate::vm::VmInner, JsValue) -> Result<u16, VmError>,
) -> Result<ResponseInit, VmError> {
    let mut result = ResponseInit {
        status: 200,
        status_text: ctx.vm.well_known.empty,
        headers: Vec::new(),
    };
    let id = match init {
        JsValue::Null | JsValue::Undefined => return Ok(result),
        JsValue::Object(id) => id,
        _ => {
            return Err(VmError::type_error(
                "Failed to construct 'Response': init must be an object",
            ))
        }
    };
    let wk = &ctx.vm.well_known;
    let (headers_key, status_key, text_key) = (
        PropertyKey::String(wk.headers),
        PropertyKey::String(wk.status),
        PropertyKey::String(wk.status_text),
    );
    let headers = ctx.get_property_value(id, headers_key)?;
    if !matches!(headers, JsValue::Undefined) {
        result.headers = super::super::headers::convert_response_headers(ctx, headers)?;
    }
    let status = ctx.get_property_value(id, status_key)?;
    if !matches!(status, JsValue::Undefined) {
        result.status = convert_status(ctx.vm, status)?;
    }
    let text = ctx.get_property_value(id, text_key)?;
    if !matches!(text, JsValue::Undefined) {
        result.status_text = super::super::headers::to_byte_string(ctx, text)?;
    }
    Ok(result)
}
