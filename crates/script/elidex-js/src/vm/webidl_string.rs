//! Web IDL string conversions shared by host bindings.

use super::value::{JsValue, NativeContext, StringId, VmError};

/// Web IDL §3.2.12. Replace unpaired surrogates at the IDL boundary.
pub(super) fn to_usv_string(
    ctx: &mut NativeContext<'_>,
    value: JsValue,
) -> Result<StringId, VmError> {
    let id = super::coerce::to_string(ctx.vm, value)?;
    Ok(ctx.vm.strings.intern_well_formed(id))
}
