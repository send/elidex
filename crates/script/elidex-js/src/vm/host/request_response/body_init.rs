//! Body coercion for `BodyInit` (WHATWG Fetch §5 "extract a body").
//!
//! Split from [`super`] (`request_response/mod.rs`) to keep each
//! file under the project's 1000-line convention.  Both helpers
//! are shared between the Request constructor (`init.body`) and
//! the Response constructor (positional `body` argument), and
//! between those and the `fetch()` host's URL-input init.body
//! parsing path.

#![cfg(feature = "engine")]

use super::super::super::value::{JsValue, NativeContext, ObjectId, ObjectKind, StringId, VmError};

/// Coerce a body init value into raw UTF-8 bytes plus, when
/// applicable, an override Content-Type that supersedes the
/// generic [`content_type_for_body`] mapping (the encoder-derived
/// boundary for `multipart/form-data` is only known after the body
/// is serialised, so it has to be returned together with the
/// bytes).  Accepts `String` / `ArrayBuffer` / `Blob` /
/// `URLSearchParams` / `FormData` / `BufferSource` views (per
/// WHATWG §5 "extract a body"); any other non-null / non-undefined
/// value is `ToString`-coerced, matching browsers' forgiving
/// `new Request(url, {body: 42})` → `"42"` behaviour.
///
/// `ReadableStream` lands with the PR5-streams tranche.
///
/// `pub(in crate::vm::host)` so the `fetch()` host (`vm/host/fetch.rs`)
/// can reuse the exact same coercion path for `init.body` without
/// duplicating the ArrayBuffer / Blob extraction branches — the
/// two code paths would otherwise drift.
#[allow(clippy::type_complexity)] // private return shape, refactor would not improve clarity
pub(in crate::vm::host) fn extract_body_bytes(
    ctx: &mut NativeContext<'_>,
    val: JsValue,
) -> Result<Option<(Vec<u8>, Option<StringId>)>, VmError> {
    Ok(BodyInit::convert(ctx, val)?.map(|body| body.extract(ctx)))
}

/// Web IDL §3.2.25. Convert string inputs during argument conversion.
/// Keep object references until Fetch extracts the body.
pub(super) enum BodyInit {
    Text(StringId),
    Buffer(ObjectId),
    View {
        buffer: ObjectId,
        offset: usize,
        length: usize,
    },
    Blob(ObjectId),
    Params(ObjectId),
    Form(ObjectId),
}

impl BodyInit {
    pub(super) fn convert(
        ctx: &mut NativeContext<'_>,
        val: JsValue,
    ) -> Result<Option<Self>, VmError> {
        if matches!(val, JsValue::Null | JsValue::Undefined) {
            return Ok(None);
        }
        let text = |ctx: &mut NativeContext<'_>| {
            super::super::super::coerce::to_string(ctx.vm, val).map(Self::Text)
        };
        let JsValue::Object(id) = val else {
            return text(ctx).map(Some);
        };
        Ok(Some(match ctx.vm.get_object(id).kind {
            ObjectKind::ArrayBuffer => {
                // Elidex rejects buffers already detached at conversion.
                if super::super::array_buffer::is_detached_buffer(ctx.vm, id) {
                    return Err(VmError::type_error(
                        "Failed to extract body: body is a detached ArrayBuffer",
                    ));
                }
                Self::Buffer(id)
            }
            ObjectKind::TypedArray {
                buffer_id,
                byte_offset,
                byte_length,
                ..
            }
            | ObjectKind::DataView {
                buffer_id,
                byte_offset,
                byte_length,
            } => {
                if super::super::array_buffer::is_detached_buffer(ctx.vm, buffer_id) {
                    return Err(VmError::type_error(
                        "Failed to extract body: body is a view onto a detached ArrayBuffer",
                    ));
                }
                Self::View {
                    buffer: buffer_id,
                    offset: byte_offset as usize,
                    length: byte_length as usize,
                }
            }
            ObjectKind::Blob => Self::Blob(id),
            ObjectKind::URLSearchParams => Self::Params(id),
            ObjectKind::FormData => Self::Form(id),
            // Stream input is tracked by #11-vm-fetch-bodyinit-readable-stream.
            ObjectKind::ReadableStream => {
                return Err(VmError::type_error(
                    "ReadableStream bodies are not yet supported",
                ))
            }
            _ => text(ctx)?,
        }))
    }

    /// Fetch §5.2, extract a body. Web IDL §3.2.26, get a copy of the
    /// bytes, step 7 gives an empty sequence if detached since conversion.
    pub(super) fn extract(self, ctx: &mut NativeContext<'_>) -> (Vec<u8>, Option<StringId>) {
        let bytes = match self {
            Self::Text(id) => ctx.vm.strings.get_utf8(id).into_bytes(),
            Self::Buffer(id) => super::super::array_buffer::array_buffer_bytes(ctx.vm, id),
            Self::View {
                buffer,
                offset,
                length,
            } => {
                super::super::array_buffer::array_buffer_view_bytes(ctx.vm, buffer, offset, length)
            }
            Self::Blob(id) => super::super::blob::blob_bytes(ctx.vm, id).to_vec(),
            Self::Params(id) => {
                super::super::url_search_params::serialize_for_body(ctx.vm, id).into_bytes()
            }
            Self::Form(id) => {
                let entries = ctx
                    .vm
                    .form_data_states
                    .get(&id)
                    .cloned()
                    .unwrap_or_default();
                let (body, boundary) = super::super::multipart::encode(ctx.vm, &entries);
                let prefix = ctx
                    .vm
                    .strings
                    .get_utf8(ctx.vm.well_known.multipart_form_data_prefix);
                let ct = ctx.vm.strings.intern(&format!("{prefix}{boundary}"));
                return (body, Some(ct));
            }
        };
        (bytes, None)
    }
}

/// Default `Content-Type` for a body argument (WHATWG §5 "extract
/// a body").  `String` bodies default to
/// `"text/plain;charset=UTF-8"`; `Blob` bodies carry their own
/// `type` (or nothing if the Blob's type is empty);
/// `URLSearchParams` bodies default to
/// `"application/x-www-form-urlencoded;charset=UTF-8"`.
/// `ArrayBuffer` has no default CT — matches spec (§5 step 4.7
/// "If object is a BufferSource, ... set Content-Type to null").
///
/// `FormData` is **not** handled here — its boundary-bearing
/// `Content-Type` is computed inline by [`extract_body_bytes`]
/// because the boundary is only known after serialisation.  Builds
/// that consult `content_type_for_body` for a FormData body
/// receive `None`; the [`super::response_ctor::build_response_instance`]
/// / [`super::request_ctor`] paths thread the override returned
/// by `extract_body_bytes` ahead of this fallback.
pub(in crate::vm::host) fn content_type_for_body(
    ctx: &NativeContext<'_>,
    body: JsValue,
) -> Option<StringId> {
    match body {
        JsValue::String(_) => Some(ctx.vm.well_known.text_plain_charset_utf8),
        JsValue::Object(obj_id) => match ctx.vm.get_object(obj_id).kind {
            ObjectKind::Blob => {
                let ty = super::super::blob::blob_type(ctx.vm, obj_id);
                // An empty type means "don't expose a Content-Type"
                // per WHATWG §5 step 4.4.3 "If object's type
                // attribute is not the empty string, set
                // Content-Type to its value".
                if ty == ctx.vm.well_known.empty {
                    None
                } else {
                    Some(ty)
                }
            }
            ObjectKind::URLSearchParams => Some(ctx.vm.well_known.application_form_urlencoded),
            // `ArrayBuffer` / `FormData` / others fall through to
            // `None` — see fn doc.
            _ => None,
        },
        _ => None,
    }
}
