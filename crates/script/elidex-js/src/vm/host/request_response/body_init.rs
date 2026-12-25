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

/// Convert and immediately extract the body and its optional media type
/// for Request and fetch. Response converts the dictionary in between.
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
                // Elidex rejects buffers and views already detached at conversion
                // (#11-bodyinit-rejects-detached-buffer).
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
        match self {
            Self::Text(id) => (
                ctx.vm.strings.get_utf8(id).into_bytes(),
                Some(ctx.vm.well_known.text_plain_charset_utf8),
            ),
            Self::Buffer(id) => (
                super::super::array_buffer::array_buffer_bytes(ctx.vm, id),
                None,
            ),
            Self::View {
                buffer,
                offset,
                length,
            } => (
                super::super::array_buffer::array_buffer_view_bytes(ctx.vm, buffer, offset, length),
                None,
            ),
            Self::Blob(id) => {
                let ty = super::super::blob::blob_type(ctx.vm, id);
                (
                    super::super::blob::blob_bytes(ctx.vm, id).to_vec(),
                    (ty != ctx.vm.well_known.empty).then_some(ty),
                )
            }
            Self::Params(id) => (
                super::super::url_search_params::serialize_for_body(ctx.vm, id).into_bytes(),
                Some(ctx.vm.well_known.application_form_urlencoded),
            ),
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
                (body, Some(ct))
            }
        }
    }
}
