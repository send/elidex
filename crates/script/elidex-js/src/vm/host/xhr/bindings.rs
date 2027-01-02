//! XHR §3.5. Web IDL conversions run before the machine checks state.
use super::super::{
    event_handler_attrs, headers::to_byte_string, request_response::body_init::BodyInit,
};
use super::{
    coerce, exception, target, Error, Global, GlobalScopeKind, JsValue, NativeContext, ObjectKind,
    Open, VmError,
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
    // Read here, since `open` checks the method before it parses the URL (XHR §3.5.1,
    // step 5). No script runs between the two.
    let environment = ctx.vm.url_environment();
    let parse = || Some(environment.parse(&url).ok()?.into_url());
    let row = ctx.vm.xhr.get(id);
    let step = row
        .machine
        .open(global, &method, parse, options)
        .map_err(|err| exception(ctx.vm, err))?;
    if let ObjectKind::Xhr { response, .. } = &mut ctx.vm.get_object_mut(id).kind {
        *response = None;
    }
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
    let units = ctx.get_u16(value);
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(units.len())
        .map_err(|_| VmError::range_error("Header value exceeds capacity"))?;
    bytes.extend(units.iter().map(|&u| u8::try_from(u).expect("ByteString")));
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
    ctx.vm.xhr.get(id).text = None;
    Ok(JsValue::Undefined)
}

enum SendError {
    Machine(Error),
    Document,
    TooLarge,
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
    let document = if matches!(value, JsValue::Object(_)) {
        super::super::document::document_receiver(ctx, value, "send")
            .ok()
            .flatten()
    } else {
        None
    };
    let converted = if document.is_some() {
        None
    } else {
        BodyInit::convert(ctx, value)?
    };
    // Conversion above may reenter. Extraction below cannot invoke script.
    let mut machine = std::mem::take(&mut ctx.vm.xhr.get(id).machine);
    let result = machine.send_with_upload(|| {
        // XHR §3.5.6 step 4. Capture the document before loadstart.
        let body = if let Some(doc) = document {
            let limit = elidex_net::REQUEST_BODY_BUDGET_BYTES;
            #[cfg(test)]
            let limit = ctx.vm.xhr.document_limit.unwrap_or(limit);
            let host = ctx.host_if_bound().ok_or(SendError::Document)?;
            let dom = host.dom_shared();
            if dom.document_kind(doc) != Some(elidex_ecs::DocumentKind::Html) {
                return Err(SendError::Document);
            }
            let bytes = elidex_dom_api::serialize_html_utf8(
                doc,
                dom,
                &elidex_dom_api::SerializeOptions::new(host.scripting_context()),
                limit,
            )
            .ok_or(SendError::TooLarge)?;
            elidex_api_xhr::Body {
                bytes,
                content_type: Some("text/html;charset=UTF-8".into()),
                text: true,
            }
        } else if let Some(body) = converted {
            let text = matches!(body, BodyInit::Text(_) | BodyInit::Params(_));
            let (bytes, mime) = body.extract(ctx);
            elidex_api_xhr::Body {
                bytes,
                content_type: mime.map(|sid| ctx.get_utf8(sid)),
                text,
            }
        } else {
            return Ok(None);
        };
        // XHR §3.5.6 step 5 includes registrations of any event type.
        let upload = super::upload_id(ctx.vm, id);
        let listening = ctx
            .vm
            .vm_event_listeners
            .get(&upload)
            .is_some_and(|entries| {
                let host = ctx.vm.host_data.as_deref();
                entries
                    .ids()
                    .any(|key| host.is_some_and(|h| h.get_listener(key).is_some()))
            });
        Ok(Some((body, listening)))
    });
    ctx.vm.xhr.get(id).machine = machine;
    let step = result.map_err(|e| match e {
        SendError::Machine(err) => exception(ctx.vm, err),
        SendError::TooLarge => {
            VmError::range_error("Serialized document exceeds the request body budget")
        }
        SendError::Document => VmError::dom_exception(
            ctx.intern("NotSupportedError"),
            "XML Document serialization is unsupported",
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
    let value = args.first().copied().unwrap_or(JsValue::Undefined);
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
            let worker = !matches!(ctx.vm.global_scope_kind, GlobalScopeKind::Window);
            ctx.vm
                .xhr
                .get(id)
                .machine
                .set_response_type(&name, worker)
                .map_err(|e| exception(ctx.vm, e))?;
            ctx.vm.xhr.get(id).text = None;
        }
    }
    Ok(JsValue::Undefined)
}

fn check_handler(ctx: &NativeContext<'_>, this: JsValue) -> Result<(), VmError> {
    if let JsValue::Object(id) = this {
        if ctx.get_object(id).kind.implements_platform_interface(
            elidex_plugin::PlatformInterface::XMLHttpRequestEventTarget,
        ) && ctx.get_utf8(ctx.bound_key().expect("event type")) != "readystatechange"
        {
            return Ok(());
        }
    }
    target(ctx, this).map(|_| ())
}

pub(super) fn handler_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    check_handler(ctx, this)?;
    event_handler_attrs::native_vm_event_handler_get(ctx, this, args)
}
pub(super) fn handler_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    check_handler(ctx, this)?;
    event_handler_attrs::native_vm_event_handler_set(ctx, this, args)
}
