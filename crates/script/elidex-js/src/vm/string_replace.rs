//! ECMA-262 §§22.1.3.19–20. Positions and template tokens use UTF-16 code units.

use super::coerce::to_object;
use super::ops::STRING_LEN_LIMIT;
use super::value::{JsValue, NativeContext, ObjectId, PropertyKey, StringId, VmError};
use crate::wtf16::find_u16;

pub(super) mod regexp;

// ECMA-262 §7.2.6 IsRegExp. An explicit Symbol.match overrides the brand.
fn is_regexp(ctx: &mut NativeContext<'_>, id: ObjectId) -> Result<bool, VmError> {
    let key = PropertyKey::Symbol(ctx.vm.well_known_symbols.r#match);
    let m = ctx.get_property_value(id, key)?;
    Ok(if matches!(m, JsValue::Undefined) {
        matches!(
            ctx.get_object(id).kind,
            super::value::ObjectKind::RegExp { .. }
        )
    } else {
        ctx.to_boolean(m)
    })
}

pub(super) fn plain_search(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
) -> Result<StringId, VmError> {
    let search = super::array_like::arg(args, 0);
    if let JsValue::Object(id) = search {
        if is_regexp(ctx, id)? {
            return Err(VmError::type_error(
                "Regular expression is not a string search",
            ));
        }
    }
    ctx.to_string_val(search)
}

// §§22.1.3.19–20 steps 1–4. A custom method sees the original receiver.
pub(super) fn dispatch(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    all: bool,
) -> Result<JsValue, VmError> {
    if matches!(this, JsValue::Null | JsValue::Undefined) {
        return Err(VmError::type_error("Nullish String receiver"));
    }
    let search = super::array_like::arg(args, 0);
    let replacement = super::array_like::arg(args, 1);
    if let JsValue::Object(id) = search {
        if all && is_regexp(ctx, id)? {
            let flags = ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.flags))?;
            if matches!(flags, JsValue::Null | JsValue::Undefined) {
                return Err(VmError::type_error("Missing RegExp flags"));
            }
            let flags = stringify_result(ctx, flags)?;
            if !ctx.get_u16(flags).contains(&u16::from(b'g')) {
                return Err(VmError::type_error("replaceAll requires a global RegExp"));
            }
        }
        let method =
            ctx.get_property_value(id, PropertyKey::Symbol(ctx.vm.well_known_symbols.replace))?;
        if !matches!(method, JsValue::Undefined | JsValue::Null) {
            return ctx.call_value(method, search, &[this, replacement]);
        }
    }
    let string = ctx.to_string_val(this)?;
    replace_string(ctx, string, search, replacement, all)
}

#[cfg(test)]
thread_local! { pub(super) static NAME_SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

enum Replacer {
    Function(ObjectId),
    Template(StringId),
}

struct MatchRecord {
    matched: StringId,
    position: usize,
    captures: Vec<Option<StringId>>,
    // Keep the raw groups value for a functional replacement (§22.2.6.11 step 15.k).
    named_captures: JsValue,
}

fn resolve_replacer(ctx: &mut NativeContext<'_>, value: JsValue) -> Result<Replacer, VmError> {
    match value {
        JsValue::Object(id) if ctx.get_object(id).kind.is_callable() => Ok(Replacer::Function(id)),
        _ => Ok(Replacer::Template(ctx.to_string_val(value)?)),
    }
}

/// StringIndexOf (§6.1.4.1), including the last empty match and the step past it.
fn string_index_of(s: &[u16], search: &[u16], from: usize) -> Option<usize> {
    find_u16(s.get(from..)?, search).map(|i| from + i)
}

pub(super) fn replace_string(
    ctx: &mut NativeContext<'_>,
    string: StringId,
    search: JsValue,
    replacement: JsValue,
    all: bool,
) -> Result<JsValue, VmError> {
    let matched = ctx.to_string_val(search)?;
    let replacer = resolve_replacer(ctx, replacement)?;
    let s = ctx.get_u16(string);
    let needle = ctx.get_u16(matched);
    let Some(first) = string_index_of(s, needle, 0) else {
        return Ok(JsValue::String(string));
    };
    // A one-unit template is literal even for a lone '$'. With one-unit
    // matches, positions cannot overlap or move. No user code can observe
    // enumeration, so write directly into a copy without a position list.
    if let (Replacer::Template(id), [unit]) = (&replacer, needle) {
        if let [replacement] = ctx.get_u16(*id) {
            let mut result = s.to_vec();
            result[first] = *replacement;
            if all {
                for item in &mut result[first + 1..] {
                    if item == unit {
                        *item = *replacement;
                    }
                }
            }
            return Ok(JsValue::String(ctx.intern_utf16(&result)));
        }
    }
    let length = needle.len();
    // §22.1.3.20 steps 9–12. Collect before calling user code. Keep the
    // first match separately so replace needs no list allocation.
    let mut rest = Vec::new();
    if all {
        let advance = length.max(1);
        let mut from = first + advance;
        while let Some(position) = string_index_of(s, needle, from) {
            rest.try_reserve(1)
                .map_err(|_| VmError::range_error("Too many matches"))?;
            rest.push(position);
            from = position + advance;
        }
    }

    let mut output = Vec::new();
    let mut end = 0;
    for position in std::iter::once(first).chain(rest) {
        append(&mut output, &ctx.get_u16(string)[end..position])?;
        let record = MatchRecord {
            matched,
            position,
            captures: Vec::new(),
            named_captures: JsValue::Undefined,
        };
        replacement_for_match(ctx, &replacer, &record, string, &mut output)?;
        end = position + length;
    }
    append(&mut output, &ctx.get_u16(string)[end..])?;
    Ok(JsValue::String(ctx.intern_utf16(&output)))
}

// Prefix and suffix substitutions can grow the output quadratically.
fn append(output: &mut Vec<u16>, units: &[u16]) -> Result<(), VmError> {
    if units.len() > STRING_LEN_LIMIT - output.len() {
        return Err(VmError::range_error("Invalid string length"));
    }
    output
        .try_reserve(units.len())
        .map_err(|_| VmError::range_error("String allocation failed"))?;
    output.extend_from_slice(units);
    Ok(())
}

// A callback or groups getter can return an otherwise unreachable object.
// Keep it live through ToString, which can call back into script.
fn stringify_result(ctx: &mut NativeContext<'_>, value: JsValue) -> Result<StringId, VmError> {
    if matches!(value, JsValue::Object(_)) {
        let mut roots = ctx.vm.push_stack_scope();
        roots.stack.push(value);
        return NativeContext::new_call(&mut roots).to_string_val(value);
    }
    ctx.to_string_val(value)
}

fn replacement_for_match(
    ctx: &mut NativeContext<'_>,
    replacer: &Replacer,
    record: &MatchRecord,
    string: StringId,
    output: &mut Vec<u16>,
) -> Result<(), VmError> {
    match *replacer {
        Replacer::Function(f) => {
            let count = super::ops::checked_arg_count(
                record.captures.len(),
                3 + usize::from(!matches!(record.named_captures, JsValue::Undefined)),
            )?;
            let mut args = Vec::with_capacity(count);
            args.push(JsValue::String(record.matched));
            args.extend(
                record
                    .captures
                    .iter()
                    .map(|c| c.map_or(JsValue::Undefined, JsValue::String)),
            );
            // The VM string limit keeps every UTF-16 position exact.
            #[allow(clippy::cast_precision_loss)]
            args.push(JsValue::Number(record.position as f64));
            args.push(JsValue::String(string));
            if !matches!(record.named_captures, JsValue::Undefined) {
                args.push(record.named_captures);
            }
            let value = ctx.call_function(f, JsValue::Undefined, &args)?;
            let id = stringify_result(ctx, value)?;
            append(output, ctx.get_u16(id))
        }
        Replacer::Template(template) => {
            if matches!(record.named_captures, JsValue::Undefined) {
                return get_substitution(ctx, record, string, None, template, output);
            }
            // ToObject may create a fresh wrapper. Root it across every Get
            // and conversion in the template, including abrupt completions.
            let groups = to_object(ctx.vm, record.named_captures)?;
            let mut roots = ctx.vm.push_stack_scope();
            roots.stack.push(JsValue::Object(groups));
            get_substitution(
                &mut NativeContext::new_call(&mut roots),
                record,
                string,
                Some(groups),
                template,
                output,
            )
        }
    }
}

/// §22.1.3.19.1 step 5.f. Retry a two-digit index with its first digit
/// when the entire index exceeds the capture count.
fn capture_index(token: &[u16], count: usize) -> Option<(usize, usize)> {
    fn decimal(unit: u16) -> Option<usize> {
        let n = unit.checked_sub(u16::from(b'0'))?;
        (n < 10).then_some(usize::from(n))
    }
    let first = decimal(token[0])?;
    if let Some(second) = token.get(1).copied().and_then(decimal) {
        let both = 10 * first + second;
        if (1..=count).contains(&both) {
            return Some((both - 1, 2));
        }
    }
    (1..=count).contains(&first).then(|| (first - 1, 1))
}

/// GetSubstitution (§22.1.3.19.1). Reborrow the template after every
/// named capture lookup because Get and ToString can re-enter the VM.
fn get_substitution(
    ctx: &mut NativeContext<'_>,
    record: &MatchRecord,
    string: StringId,
    groups: Option<ObjectId>,
    template: StringId,
    output: &mut Vec<u16>,
) -> Result<(), VmError> {
    let mut i = 0;
    // A failed search rules out every later closing bracket in this template.
    let mut no_more_closers = false;
    loop {
        let units = ctx.get_u16(template);
        let Some(offset) = units[i..].iter().position(|&u| u == u16::from(b'$')) else {
            return append(output, &units[i..]);
        };
        append(output, &units[i..i + offset])?;
        i += offset + 1;
        let token = &units[i..];
        match token.first().copied().and_then(|u| u8::try_from(u).ok()) {
            Some(b'$') => append(output, &token[..1])?,
            Some(b'&') => append(output, ctx.get_u16(record.matched))?,
            Some(b'`') => append(output, &ctx.get_u16(string)[..record.position])?,
            Some(b'\'') => {
                let s = ctx.get_u16(string);
                let end = record
                    .position
                    .saturating_add(ctx.get_u16(record.matched).len());
                append(output, &s[end.min(s.len())..])?;
            }
            Some(b'0'..=b'9') => {
                if let Some((index, digits)) = capture_index(token, record.captures.len()) {
                    if let Some(id) = record.captures[index] {
                        append(output, ctx.get_u16(id))?;
                    }
                    i += digits;
                } else {
                    append(output, &[u16::from(b'$')])?;
                }
                continue;
            }
            Some(b'<') if !no_more_closers => {
                let Some(groups) = groups else {
                    append(output, &[u16::from(b'$')])?;
                    continue;
                };
                #[cfg(test)]
                NAME_SCANS.set(NAME_SCANS.get() + 1);
                let Some(close) = token.iter().position(|&u| u == u16::from(b'>')) else {
                    no_more_closers = true;
                    append(output, &[u16::from(b'$')])?;
                    continue;
                };
                let name = token[1..close].to_vec();
                let key = JsValue::String(ctx.intern_utf16(&name));
                let value = ctx.vm.get_element(JsValue::Object(groups), key)?;
                if !matches!(value, JsValue::Undefined) {
                    let id = stringify_result(ctx, value)?;
                    append(output, ctx.get_u16(id))?;
                }
                i += close;
            }
            _ => {
                append(output, &[u16::from(b'$')])?;
                continue;
            }
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::Vm;

    fn replace(template_or_fn: &str, groups: &str, captured: bool) -> Result<String, VmError> {
        let mut vm = Vm::new();
        let value = vm.eval(template_or_fn)?;
        let named_captures = vm.eval(groups)?;
        let mut ctx = NativeContext::new_call(&mut vm.inner);
        let replacer = resolve_replacer(&mut ctx, value)?;
        let string = ctx.intern("ab");
        let record = MatchRecord {
            matched: ctx.intern("bc"),
            position: 1,
            captures: if captured {
                vec![Some(ctx.intern("b")), None]
            } else {
                vec![]
            },
            named_captures,
        };
        let mut out = Vec::new();
        replacement_for_match(&mut ctx, &replacer, &record, string, &mut out)?;
        Ok(String::from_utf16(&out).unwrap())
    }

    #[test]
    fn numbered_captures_and_clamped_suffix() {
        assert_eq!(
            replace(r#""$1:$01:$10:$2:$3:$0:$'""#, "undefined", true).unwrap(),
            "b:b:b0::$3:$0:"
        );
    }

    #[test]
    fn named_captures_get_and_convert() {
        assert_eq!(
            replace("'$<n>:$<m>:$<n'", "({n:'N'})", false).unwrap(),
            "N::$<n"
        );
        assert!(replace("'$<n>'", "({get n(){throw 1}})", false).is_err());
        assert_eq!(replace("'[$<length>]'", "'str'", false).unwrap(), "[3]");
        assert!(replace("'literal'", "null", false).is_err());
    }

    #[test]
    fn callbacks_receive_raw_groups_and_undefined_captures() {
        let f = "(function(){return arguments.length+':'+String(arguments[arguments.length-1])})";
        assert_eq!(replace(f, "null", false).unwrap(), "4:null");
        assert_eq!(replace(f, "undefined", false).unwrap(), "3:ab");
        assert_eq!(
            replace(
                "((m,a,b,p,s,g)=>m+':'+a+':'+b+':'+p+':'+s+':'+g)",
                "42",
                true
            )
            .unwrap(),
            "bc:b:undefined:1:ab:42"
        );
    }
}
