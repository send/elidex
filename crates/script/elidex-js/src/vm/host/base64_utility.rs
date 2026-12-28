//! `btoa` and `atob` (HTML §8.3 Base64 utility methods), for windows and
//! workers. The algorithms are `elidex_plugin`'s forgiving base64.

#![cfg(feature = "engine")]

use elidex_plugin::{forgiving_base64_decode, forgiving_base64_encode};

use super::super::coerce;
use super::super::shape::PropertyAttrs;
use super::super::value::{JsValue, NativeContext, VmError};
use super::super::VmInner;

impl VmInner {
    pub(in crate::vm) fn register_base64_utility_methods(&mut self) {
        self.register_scope_function("btoa", native_btoa, PropertyAttrs::DATA);
        self.register_scope_function("atob", native_atob, PropertyAttrs::DATA);
    }
}

/// The code units of the required `DOMString data` as bytes; `None` when one is
/// above U+00FF.
fn data_bytes(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    method: &str,
) -> Result<Option<Vec<u8>>, VmError> {
    let Some(&data) = args.first() else {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}': 1 argument required, but only 0 present."
        )));
    };
    let data = coerce::to_string(ctx.vm, data)?;
    let units = ctx.vm.strings.get(data).iter();
    Ok(units.map(|&unit| u8::try_from(unit).ok()).collect())
}

fn invalid_character(ctx: &NativeContext<'_>, message: &str) -> VmError {
    let name = ctx.vm.well_known.dom_exc_invalid_character_error;
    VmError::dom_exception(name, message)
}

fn native_btoa(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(bytes) = data_bytes(ctx, args, "btoa")? else {
        return Err(invalid_character(
            ctx,
            "Failed to execute 'btoa': the string contains a character above U+00FF.",
        ));
    };
    let mut encoded = String::new();
    forgiving_base64_encode(&bytes, &mut encoded);
    Ok(JsValue::String(ctx.vm.strings.intern(&encoded)))
}

fn native_atob(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let data = data_bytes(ctx, args, "atob")?;
    let Some(decoded) = data.and_then(|data| forgiving_base64_decode(&data)) else {
        return Err(invalid_character(
            ctx,
            "Failed to execute 'atob': the string is not correctly encoded.",
        ));
    };
    let units: Vec<u16> = decoded.into_iter().map(u16::from).collect();
    Ok(JsValue::String(ctx.vm.strings.intern_utf16(&units)))
}
