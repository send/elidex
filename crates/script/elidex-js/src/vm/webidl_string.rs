//! Web IDL string conversions shared by host bindings.

use super::value::{JsValue, NativeContext, StringId, VmError};

/// Web IDL §3.2.12. Replace unpaired surrogates at the IDL boundary.
pub(super) fn to_usv_string(
    ctx: &mut NativeContext<'_>,
    value: JsValue,
) -> Result<StringId, VmError> {
    let id = super::coerce::to_string(ctx.vm, value)?;
    let units = ctx.vm.strings.get(id);
    if char::decode_utf16(units.iter().copied()).all(|unit| unit.is_ok()) {
        return Ok(id);
    }
    let scalar = ctx.vm.strings.get_utf8(id);
    Ok(ctx.vm.strings.intern(&scalar))
}
