//! XHR §3.5. Web IDL conversions run before the machine checks state.
use super::super::{
    event_handler_attrs, headers::to_byte_string, request_response::body_init::BodyInit,
};
use super::{
    coerce, exception, target, Error, Global, GlobalScopeKind, JsValue, NativeContext, ObjectKind,
    Open, State, VmError,
};

fn arg(args: &[JsValue], i: usize) -> Result<JsValue, VmError> {
    args.get(i)
        .copied()
        .ok_or_else(|| VmError::type_error("Missing XMLHttpRequest argument"))
}
fn usv(ctx: &mut NativeContext<'_>, v: JsValue) -> Result<String, VmError> {
    let sid = crate::vm::webidl_string::to_usv_string(ctx, v)?;
    Ok(ctx.get_utf8(sid))
}
fn optional(ctx: &mut NativeContext<'_>, v: Option<&JsValue>) -> Result<Option<String>, VmError> {
    match v {
        None | Some(JsValue::Null | JsValue::Undefined) => Ok(None),
        Some(&value) => usv(ctx, value).map(Some),
    }
}
pub(super) fn open(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = target(ctx, this)?;
    let url_arg = arg(args, 1)?;
    let method = to_byte_string(ctx, args[0])?;
    let method = ctx.get_utf8(method);
    let url = usv(ctx, url_arg)?;
    let user = optional(ctx, args.get(3))?;
    let password = optional(ctx, args.get(4))?;
    let options = if args.len() == 2 {
        Open::TwoArguments
    } else {
        Open::Explicit {
            asynchronous: ctx.to_boolean(args[2]),
            username: user.as_deref(),
            password: password.as_deref(),
        }
    };
    let global = if matches!(ctx.vm.global_scope_kind, GlobalScopeKind::Window) {
        if super::super::window_viewport::window_has_fully_active_document(ctx) {
            Global::ActiveWindow
        } else {
            Global::InactiveWindow
        }
    } else {
        Global::Worker
    };
    let base = ctx.vm.api_base_url();
    let row = ctx.vm.xhr.get(id);
    let step = row
        .machine
        .open(
            global,
            &method,
            || base.join(&url).ok(),
            options,
            row.response_type.is_empty(),
        )
        .map_err(|err| exception(ctx.vm, err))?;
    ctx.vm.get_object_mut(id).kind = ObjectKind::Xhr(None);
    ctx.vm.drive_xhr(id, step, None)?;
    Ok(JsValue::Undefined)
}

pub(super) fn header(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = target(ctx, this)?;
    let value = arg(args, 1)?;
    let name = to_byte_string(ctx, args[0])?;
    let name = ctx.get_utf8(name);
    let value = to_byte_string(ctx, value)?;
    let bytes = ctx
        .get_u16(value)
        .iter()
        .map(|&u| u8::try_from(u).expect("ByteString"))
        .collect::<Vec<_>>();
    ctx.vm
        .xhr
        .get(id)
        .machine
        .set_request_header(&name, &bytes, usize::MAX, usize::MAX)
        .map_err(|e| exception(ctx.vm, e))?;
    Ok(JsValue::Undefined)
}

pub(super) fn override_mime(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = target(ctx, this)?;
    let value = coerce::to_string(ctx.vm, arg(args, 0)?)?;
    let mime = ctx.get_utf8(value);
    ctx.vm
        .xhr
        .get(id)
        .machine
        .override_mime_type(&mime)
        .map_err(|e| exception(ctx.vm, e))?;
    Ok(JsValue::Undefined)
}

enum SendError {
    Machine(Error),
    Document,
}
impl From<Error> for SendError {
    fn from(e: Error) -> Self {
        Self::Machine(e)
    }
}
pub(super) fn send(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = target(ctx, this)?;
    let value = args.first().copied().unwrap_or(JsValue::Null);
    let document = matches!(value, JsValue::Object(_))
        && super::super::document::document_receiver(ctx, value, "send")
            .is_ok_and(|doc| doc.is_some());
    let converted = if document {
        None
    } else {
        BodyInit::convert(ctx, value)?
    };
    // Conversion above may reenter. Extraction below cannot invoke script.
    let mut machine = std::mem::take(&mut ctx.vm.xhr.get(id).machine);
    let result = machine.send_body(|| {
        if document {
            return Err(SendError::Document);
        }
        Ok(converted.map(|body| {
            let text = matches!(body, BodyInit::Text(_));
            let (bytes, mime) = body.extract(ctx);
            elidex_api_xhr::Body {
                bytes,
                content_type: mime.map(|sid| ctx.get_utf8(sid)),
                text,
            }
        }))
    });
    ctx.vm.xhr.get(id).machine = machine;
    let step = result.map_err(|e| match e {
        SendError::Machine(err) => exception(ctx.vm, err),
        SendError::Document => VmError::dom_exception(
            ctx.intern("NotSupportedError"),
            "Elidex: Document serialization is pending (#11-xhr-document-and-upload-missing)",
        ),
    })?;
    ctx.vm.drive_xhr(id, step, None)?;
    Ok(JsValue::Undefined)
}

pub(super) fn abort(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = target(ctx, this)?;
    let step = ctx.vm.xhr.get(id).machine.abort();
    ctx.vm.drive_xhr(id, step, None)?;
    Ok(JsValue::Undefined)
}

pub(super) fn set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = target(ctx, this)?;
    let value = arg(args, 0)?;
    match ctx.get_utf8(ctx.bound_key().expect("attribute")).as_str() {
        "timeout" => {
            let ms = coerce::to_uint32(ctx.vm, value)?;
            let step = ctx.vm.xhr.get(id).machine.set_timeout(ms);
            ctx.vm.drive_xhr(id, step, None)?;
        }
        "withCredentials" => {
            let flag = ctx.to_boolean(value);
            ctx.vm
                .xhr
                .get(id)
                .machine
                .set_with_credentials(flag)
                .map_err(|e| exception(ctx.vm, e))?;
        }
        _ => {
            let sid = coerce::to_string(ctx.vm, value)?;
            let name = ctx.get_utf8(sid);
            if !matches!(
                name.as_str(),
                "" | "text" | "blob" | "json" | "arraybuffer" | "document"
            ) || (name == "document"
                && !matches!(ctx.vm.global_scope_kind, GlobalScopeKind::Window))
            {
                return Ok(JsValue::Undefined);
            }
            let row = ctx.vm.xhr.get(id);
            if matches!(row.machine.state(), State::Loading | State::Done) {
                return Err(exception(ctx.vm, Error::InvalidState));
            }
            row.response_type = name;
        }
    }
    Ok(JsValue::Undefined)
}

pub(super) fn handler_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    target(ctx, this)?;
    event_handler_attrs::native_vm_event_handler_get(ctx, this, args)
}
pub(super) fn handler_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    target(ctx, this)?;
    event_handler_attrs::native_vm_event_handler_set(ctx, this, args)
}
