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

/// Web IDL §3.2.25. Convert string inputs during argument conversion.
/// Keep object references until Fetch extracts the body.
pub(in crate::vm::host) enum BodyInit {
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
    /// Fetch §5.2 BodyInit also admits ReadableStream. Check that arm
    /// before the XMLHttpRequestBodyInit string fallback can run script.
    pub(super) fn convert_fetch(
        ctx: &mut NativeContext<'_>,
        val: JsValue,
    ) -> Result<Option<Self>, VmError> {
        // Stream input is tracked by #11-vm-fetch-bodyinit-readable-stream.
        if matches!(val, JsValue::Object(id) if matches!(ctx.vm.get_object(id).kind, ObjectKind::ReadableStream))
        {
            return Err(VmError::type_error(
                "ReadableStream bodies are not yet supported",
            ));
        }
        Self::convert(ctx, val)
    }

    /// Web IDL §3.2.25, XMLHttpRequestBodyInit. Only conversion happens
    /// here. The caller keeps the input rooted until extraction.
    pub(in crate::vm::host) fn convert(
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
            ObjectKind::ArrayBuffer => Self::Buffer(id),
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
            } => Self::View {
                buffer: buffer_id,
                offset: byte_offset as usize,
                length: byte_length as usize,
            },
            ObjectKind::Blob | ObjectKind::File => Self::Blob(id),
            ObjectKind::URLSearchParams => Self::Params(id),
            ObjectKind::FormData => Self::Form(id),
            _ => text(ctx)?,
        }))
    }

    /// Fetch §5.2, extract a body. Web IDL §3.2.26, get a copy of the
    /// bytes, step 7 gives an empty sequence for a detached buffer.
    pub(in crate::vm::host) fn extract(
        self,
        ctx: &mut NativeContext<'_>,
    ) -> (Vec<u8>, Option<StringId>) {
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

#[test]
fn non_fetch_body_init_converts_a_stream_to_text_once() {
    let mut vm = crate::vm::Vm::new();
    vm.eval(
        r"
        globalThis.stream = new ReadableStream();
        globalThis.reads = 0;
        stream.toString = () => { reads++; return 'stream body'; };
        ",
    )
    .unwrap();
    let stream = vm.get_global("stream").unwrap();
    let mut ctx = NativeContext::new_call(&mut vm.inner);
    let Some(BodyInit::Text(text)) = BodyInit::convert(&mut ctx, stream).unwrap() else {
        panic!("expected the USVString arm");
    };
    assert_eq!(ctx.vm.strings.get_utf8(text), "stream body");
    assert_eq!(vm.get_global("reads"), Some(JsValue::Number(1.0)));
}
