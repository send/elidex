//! XHR §3.6. Only the JS representation and response object cache live here.
use super::{exception, target, JsValue, NativeContext, ObjectKind, VmError};

use super::super::request_response::intern_response_string;
use elidex_api_xhr::ResponseValue;
const CAPACITY: &str = "XMLHttpRequest response exceeds string pool capacity";

fn bytes(ctx: &mut NativeContext<'_>, value: &[u8]) -> Result<JsValue, VmError> {
    let units: Vec<_> = value.iter().copied().map(u16::from).collect();
    intern_response_string(ctx.vm, &units, CAPACITY).map(JsValue::String)
}

pub(super) fn header(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = target(ctx, this)?;
    let name = super::super::headers::to_byte_string(
        ctx,
        *args
            .first()
            .ok_or_else(|| VmError::type_error("Missing header name"))?,
    )?;
    let name = ctx.get_utf8(name);
    let result = ctx.vm.xhr.rows[&id]
        .machine
        .response()
        .and_then(|r| r.header(name.as_bytes()));
    result.map_or(Ok(JsValue::Null), |v| bytes(ctx, &v))
}
pub(super) fn headers(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = target(ctx, this)?;
    let result = ctx.vm.xhr.rows[&id]
        .machine
        .response()
        .map(elidex_api_xhr::Response::all_headers)
        .unwrap_or_default();
    bytes(ctx, &result)
}
pub(super) fn get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = target(ctx, this)?;
    let name = ctx.get_utf8(ctx.bound_key().expect("XHR attribute"));
    let row = &ctx.vm.xhr.rows[&id];
    let m = &row.machine;
    let r = m.response();
    match name.as_str() {
        "timeout" => Ok(JsValue::Number(f64::from(m.timeout()))),
        "withCredentials" => Ok(JsValue::Boolean(m.with_credentials())),
        "readyState" => Ok(JsValue::Number(f64::from(m.state() as u8))),
        "status" => Ok(JsValue::Number(f64::from(r.map_or(0, |res| res.status)))),
        "statusText" => {
            let reason = r.map(|res| res.reason.clone()).unwrap_or_default();
            bytes(ctx, &reason)
        }
        "responseURL" => {
            let units: Vec<_> = r
                .map_or("", |res| res.url.as_str())
                .encode_utf16()
                .collect();
            intern_response_string(ctx.vm, &units, CAPACITY).map(JsValue::String)
        }
        "responseType" => Ok(JsValue::String(ctx.vm.strings.intern(m.response_type()))),
        attr => {
            if attr == "response" && m.can_use_object_cache() {
                if let ObjectKind::Xhr(Some(value)) = ctx.get_object(id).kind {
                    return Ok(value);
                }
            }
            if matches!(attr, "response" | "responseText") {
                if let Some((state, sid)) = row.text {
                    if state == m.state() {
                        return Ok(JsValue::String(sid));
                    }
                }
            }
            let response = match m.read_response(attr) {
                Ok(value) => value,
                Err(e) => return Err(exception(ctx.vm, e)),
            };
            let value = match response {
                ResponseValue::Null => return Ok(JsValue::Null),
                ResponseValue::Text(text) => {
                    let state = m.state();
                    let units: Vec<_> = text.encode_utf16().collect();
                    let sid = intern_response_string(ctx.vm, &units, CAPACITY)?;
                    ctx.vm.xhr.get(id).text = Some((state, sid));
                    return Ok(JsValue::String(sid));
                }
                ResponseValue::Buffer(body) => {
                    let mut copy = Vec::new();
                    if copy.try_reserve_exact(body.len()).is_err() {
                        JsValue::Null
                    } else {
                        copy.extend_from_slice(body);
                        JsValue::Object(super::super::array_buffer::create_array_buffer_from_bytes(
                            ctx.vm, copy,
                        ))
                    }
                }
                ResponseValue::Blob(body, mime) => {
                    let data = std::sync::Arc::from(body);
                    let sid = intern_response_string(
                        ctx.vm,
                        &mime.encode_utf16().collect::<Vec<_>>(),
                        CAPACITY,
                    )?;
                    JsValue::Object(super::super::blob::create_blob_from_bytes(
                        ctx.vm, data, sid,
                    ))
                }
                ResponseValue::Json(text) => {
                    let units: Vec<_> = text.encode_utf16().collect();
                    let sid = intern_response_string(ctx.vm, &units, CAPACITY)?;
                    let Ok(json) = crate::vm::natives_json::native_json_parse(
                        ctx,
                        JsValue::Undefined,
                        &[JsValue::String(sid)],
                    ) else {
                        return Ok(JsValue::Null);
                    };
                    if matches!(json, JsValue::Null) {
                        return Ok(json);
                    }
                    json
                }
            };
            ctx.vm.get_object_mut(id).kind = ObjectKind::Xhr(Some(value));
            Ok(value)
        }
    }
}
