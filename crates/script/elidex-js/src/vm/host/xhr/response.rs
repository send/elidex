//! XHR §3.6. Only the JS representation and response object cache live here.
use super::{
    exception, target, Error, JsValue, NativeContext, ObjectId, ObjectKind, State, VmError,
};

fn bytes(ctx: &mut NativeContext<'_>, value: &[u8]) -> JsValue {
    JsValue::String(ctx.intern(&value.iter().copied().map(char::from).collect::<String>()))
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
    Ok(result.map_or(JsValue::Null, |v| bytes(ctx, &v)))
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
    Ok(bytes(ctx, &result))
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
            Ok(bytes(ctx, &reason))
        }
        "responseURL" => {
            let url = r.map_or("", |res| res.url.as_str());
            Ok(JsValue::String(ctx.vm.strings.intern(url)))
        }
        "responseType" => Ok(JsValue::String(ctx.vm.strings.intern(&row.response_type))),
        // Elidex document construction: #11-xhr-document-and-upload-missing.
        "responseXML" => {
            if matches!(row.response_type.as_str(), "" | "document") {
                Ok(JsValue::Null)
            } else {
                Err(exception(ctx.vm, Error::InvalidState))
            }
        }
        _ if matches!(row.response_type.as_str(), "" | "text") => {
            let text = m.text_response(row.response_type.is_empty());
            Ok(JsValue::String(ctx.vm.strings.intern(&text)))
        }
        "responseText" => Err(exception(ctx.vm, Error::InvalidState)),
        _ if m.state() != State::Done => Ok(JsValue::Null),
        _ => object_response(ctx, id),
    }
}

fn object_response(ctx: &mut NativeContext<'_>, id: ObjectId) -> Result<JsValue, VmError> {
    if let ObjectKind::Xhr(Some(value)) = ctx.get_object(id).kind {
        return Ok(value);
    }
    let row = &ctx.vm.xhr.rows[&id];
    let Some(body) = row.machine.response_bytes() else {
        return Ok(JsValue::Null);
    };
    let value = match row.response_type.as_str() {
        "arraybuffer" => {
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
        "blob" => {
            let data = std::sync::Arc::from(body);
            let mime = row.machine.final_mime().serialize();
            let sid = ctx.intern(&mime);
            JsValue::Object(super::super::blob::create_blob_from_bytes(
                ctx.vm, data, sid,
            ))
        }
        "json" => {
            let (text, _) = encoding_rs::UTF_8.decode_with_bom_removal(body);
            let sid = ctx.vm.strings.intern(&text);
            let Ok(json) = crate::vm::natives_json::native_json_parse(
                ctx,
                JsValue::Undefined,
                &[JsValue::String(sid)],
            ) else {
                return Ok(JsValue::Null);
            };
            json
        }
        _ => return Ok(JsValue::Null),
    };
    ctx.vm.get_object_mut(id).kind = ObjectKind::Xhr(Some(value));
    Ok(value)
}
