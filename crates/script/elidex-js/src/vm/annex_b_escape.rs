//! ECMA-262 §B.2.1 global functions operate on individual UTF-16 code units.

use elidex_plugin::EsSpecLevel;

use super::natives::decode_hex_u16;
use super::natives_string::append_units;
use super::shape::PropertyAttrs;
use super::value::{JsValue, NativeContext, PropertyValue, VmError};
use super::{NativeFn, VmInner};

impl VmInner {
    pub(super) fn install_annex_b_escape(&mut self) {
        if !self.spec_level_policy.installs_es(EsSpecLevel::AnnexB) {
            return;
        }
        for (name, function) in [("escape", escape as NativeFn), ("unescape", unescape)] {
            let id = self.create_native_with_arity(name, function, 1);
            let key = self.strings.intern(name);
            self.define_global_property(
                key,
                PropertyValue::Data(JsValue::Object(id)),
                PropertyAttrs::METHOD,
            );
        }
    }
}

fn transform(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    convert: fn(&[u16]) -> Result<Vec<u16>, VmError>,
) -> Result<JsValue, VmError> {
    let input = ctx.to_string_val(args.first().copied().unwrap_or(JsValue::Undefined))?;
    let output = convert(ctx.get_u16(input))?;
    let id = ctx.intern_utf16(&output);
    if !output.is_empty() && ctx.get_u16(id).is_empty() {
        return Err(VmError::range_error("String allocation failed"));
    }
    Ok(JsValue::String(id))
}

fn escape(ctx: &mut NativeContext<'_>, _: JsValue, args: &[JsValue]) -> Result<JsValue, VmError> {
    transform(ctx, args, encode)
}

// ECMA-262 §B.2.1.1 steps 2–7.
fn encode(input: &[u16]) -> Result<Vec<u16>, VmError> {
    let mut output = Vec::new();
    let hex = |n: u16| u16::from(b"0123456789ABCDEF"[usize::from(n & 15)]);
    for &unit in input {
        if let Ok(byte) = u8::try_from(unit) {
            if byte.is_ascii_alphanumeric() || b"_@*+-./".contains(&byte) {
                append_units(&mut output, &[unit])?;
                continue;
            }
            append_units(&mut output, &[0x25, hex(unit >> 4), hex(unit)])?;
        } else {
            append_units(
                &mut output,
                &[
                    0x25,
                    0x75,
                    hex(unit >> 12),
                    hex(unit >> 8),
                    hex(unit >> 4),
                    hex(unit),
                ],
            )?;
        }
    }
    Ok(output)
}

fn unescape(ctx: &mut NativeContext<'_>, _: JsValue, args: &[JsValue]) -> Result<JsValue, VmError> {
    transform(ctx, args, decode)
}

// ECMA-262 §B.2.1.2 step 5.b. Consume the suffix only if every digit matched.
fn suffix(tail: &[u16]) -> Option<(u16, usize)> {
    let (digits, advance) = if tail.len() >= 5 && tail[0] == 0x75 {
        (&tail[1..5], 5)
    } else {
        (tail.get(..2)?, 2)
    };
    let mut value = 0;
    for &digit in digits {
        value = (value << 4) | u16::from(decode_hex_u16(digit)?);
    }
    Some((value, advance))
}

fn decode(mut input: &[u16]) -> Result<Vec<u16>, VmError> {
    let mut output = Vec::new();
    while let Some((&unit, tail)) = input.split_first() {
        input = tail;
        if unit == 0x25 {
            if let Some((value, advance)) = suffix(tail) {
                append_units(&mut output, &[value])?;
                input = &tail[advance..];
                continue;
            }
        }
        append_units(&mut output, &[unit])?;
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::{decode, encode};

    #[test]
    fn every_code_unit_round_trips() {
        let units: Vec<_> = (0..=u16::MAX).collect();
        let escaped = encode(&units).unwrap();
        assert_eq!(decode(&escaped).unwrap(), units);
        for byte in 0..=127u8 {
            let expected = if byte.is_ascii_alphanumeric() || b"@*_+-./".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            };
            assert_eq!(
                encode(&[u16::from(byte)]).unwrap(),
                expected.encode_utf16().collect::<Vec<_>>()
            );
        }
    }
}
