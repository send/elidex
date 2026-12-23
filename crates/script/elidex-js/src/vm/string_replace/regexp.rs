//! ECMA-262 §22.2.6.11 RegExp.prototype [ %Symbol.replace% ].

use super::{
    append, replacement_for_match, resolve_replacer, stringify_result, MatchRecord, Replacer,
};
use crate::vm::natives_regexp::{named_groups, native_regexp_exec, run_regexp};
use crate::vm::natives_string::{get_regexp_last_index, set_regexp_last_index};
use crate::vm::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, PropertyKey, PropertyValue, StringId, VmError,
};
use crate::vm::{array_like, coerce, shape::PropertyAttrs};

#[derive(Clone, Copy)]
struct Search {
    id: ObjectId,
    string: StringId,
    global: bool,
    unicode: bool,
}

pub(crate) fn replace(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error("RegExp replacement requires an object"));
    };
    let string = ctx.to_string_val(array_like::arg(args, 0))?;
    let replacer = resolve_replacer(ctx, array_like::arg(args, 1))?;
    let value = ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.flags))?;
    let flags = stringify_result(ctx, value)?;
    let units = ctx.get_u16(flags);
    let search = Search {
        id,
        string,
        global: units.contains(&u16::from(b'g')),
        unicode: units.contains(&u16::from(b'u')) || units.contains(&u16::from(b'v')),
    };
    if search.global {
        set_regexp_last_index(ctx, id, 0)?;
    }
    let subject = crate::vm::natives_regexp::copy_subject(ctx, string);
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.push(this);
    if let Replacer::Function(f) = &replacer {
        roots.stack.push(JsValue::Object(*f));
    }
    let ctx = &mut NativeContext::new_call(&mut roots);
    let mut output = Vec::new();
    if ordinary(ctx, id, flags) {
        builtin(ctx, search, &subject, &replacer, &mut output)?;
    } else {
        observable(ctx, search, &subject, &replacer, &mut output)?;
    }
    Ok(JsValue::String(ctx.intern_utf16(&output)))
}

// Recheck after all coercions and the lastIndex reset on every invocation.
// Literals have exactly source, flags (both immutable data) and lastIndex.
// The initial prototype shape excludes any flags/global/unicode getter.
// Also check exec identity because a data write can preserve the shape.
// No code can change these slots between native matches during collection.
fn ordinary(ctx: &NativeContext<'_>, id: ObjectId, flags: StringId) -> bool {
    let obj = ctx.get_object(id);
    let ObjectKind::RegExp {
        flags: original, ..
    } = &obj.kind
    else {
        return false;
    };
    let Some(proto) = ctx.vm.regexp_prototype else {
        return false;
    };
    let Some(shape) = obj.storage.shape_id() else {
        return false;
    };
    let methods = &ctx.get_object(proto).storage;
    let keys = &ctx.vm.well_known;
    let shapes = &ctx.vm.shapes;
    obj.prototype == Some(proto)
        && flags == *original
        && shapes[shape as usize].property_count() == 3
        && methods.shape_id().is_some()
        && methods.shape_id() == ctx.vm.regexp_initial_shape
        && matches!(methods.get(PropertyKey::String(keys.exec), shapes), Some((PropertyValue::Data(JsValue::Object(f)), _)) if Some(*f)==ctx.vm.regexp_exec)
        && matches!(obj.storage.get(PropertyKey::String(keys.flags), shapes), Some((PropertyValue::Data(JsValue::String(s)), PropertyAttrs::BUILTIN)) if *s == flags)
        && matches!(obj.storage.get(PropertyKey::String(keys.last_index), shapes), Some((PropertyValue::Data(JsValue::Number(_)), a)) if a.writable)
}

/// §22.2.7.3 AdvanceStringIndex, measured in UTF-16 code units.
fn advance(ctx: &mut NativeContext<'_>, search: Search, subject: &[u16]) -> Result<(), VmError> {
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    let i = get_regexp_last_index(ctx, search.id)? as usize;
    let pair = search.unicode
        && matches!(
            subject.get(i..),
            Some([0xd800..=0xdbff, 0xdc00..=0xdfff, ..])
        );
    set_regexp_last_index(ctx, search.id, i.saturating_add(if pair { 2 } else { 1 }))
}

fn builtin(
    ctx: &mut NativeContext<'_>,
    search: Search,
    subject: &[u16],
    replacer: &Replacer,
    out: &mut Vec<u16>,
) -> Result<(), VmError> {
    let literal = match replacer {
        Replacer::Template(t) if !ctx.get_u16(*t).contains(&u16::from(b'$')) => Some(*t),
        _ => None,
    };
    let mut matches = Vec::new();
    let mut end = 0;
    while let Some(m) = run_regexp(ctx, search.id, subject)? {
        let empty = m.range.is_empty();
        if let Some(t) = literal {
            // No captures, result objects or callbacks can be observed.
            append(out, &subject[end..m.start()])?;
            append(out, ctx.get_u16(t))?;
            end = m.end();
        } else {
            matches
                .try_reserve(1)
                .map_err(|_| VmError::range_error("Too many matches"))?;
            matches.push(m);
        }
        if !search.global {
            break;
        }
        if empty {
            advance(ctx, search, subject)?;
        }
    }
    // All writes to lastIndex are complete before a callback can re-enter.
    for m in matches {
        append(out, &subject[end..m.start()])?;
        let record = MatchRecord {
            matched: ctx.intern_utf16(&subject[m.range.clone()]),
            position: m.start(),
            captures: m
                .captures
                .iter()
                .map(|r| {
                    r.as_ref()
                        .map(|range| ctx.intern_utf16(&subject[range.clone()]))
                })
                .collect(),
            named_captures: named_groups(ctx, subject, &m),
        };
        replacement_for_match(ctx, replacer, &record, search.string, out)?;
        end = m.end();
    }
    append(out, &subject[end..])
}

/// §22.2.7.1 RegExpExec. Resolve exec anew for every match.
fn exec(ctx: &mut NativeContext<'_>, search: Search) -> Result<Option<ObjectId>, VmError> {
    let method = ctx.get_property_value(search.id, PropertyKey::String(ctx.vm.well_known.exec))?;
    let args = [JsValue::String(search.string)];
    let this = JsValue::Object(search.id);
    let value = match method {
        JsValue::Object(f) if ctx.get_object(f).kind.is_callable() => {
            ctx.call_function(f, this, &args)?
        }
        _ => native_regexp_exec(ctx, this, &args)?,
    };
    match value {
        JsValue::Null => Ok(None),
        JsValue::Object(result) => Ok(Some(result)),
        _ => Err(VmError::type_error(
            "RegExp exec must return an object or null",
        )),
    }
}

fn match_string(ctx: &mut NativeContext<'_>, result: ObjectId) -> Result<StringId, VmError> {
    let v = ctx
        .vm
        .get_element(JsValue::Object(result), JsValue::Number(0.0))?;
    stringify_result(ctx, v)
}

fn read_record(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    len: usize,
) -> Result<MatchRecord, VmError> {
    let count = array_like::length(ctx.vm, id)?.saturating_sub(1);
    if count >= crate::vm::ops::DENSE_ARRAY_LEN_LIMIT as u64 {
        return Err(VmError::range_error("Too many captures"));
    }
    let matched = match_string(ctx, id)?;
    let index = ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.index))?;
    let position = {
        let mut roots = ctx.vm.push_stack_scope();
        roots.stack.push(index);
        let n = coerce::to_integer_or_infinity(coerce::to_number(&mut roots, index)?);
        usize::try_from(array_like::nonnegative(n))
            .unwrap_or(usize::MAX)
            .min(len)
    };
    let mut captures = Vec::new();
    for i in 1..=count {
        let v = ctx
            .vm
            .get_element(JsValue::Object(id), array_like::number(i))?;
        let capture = if matches!(v, JsValue::Undefined) {
            None
        } else {
            Some(stringify_result(ctx, v)?)
        };
        captures
            .try_reserve(1)
            .map_err(|_| VmError::range_error("Too many captures"))?;
        captures.push(capture);
    }
    let named_captures =
        ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.groups))?;
    Ok(MatchRecord {
        matched,
        position,
        captures,
        named_captures,
    })
}

fn observable(
    ctx: &mut NativeContext<'_>,
    search: Search,
    subject: &[u16],
    replacer: &Replacer,
    out: &mut Vec<u16>,
) -> Result<(), VmError> {
    // The caller's stack scope owns the results until all callbacks finish.
    let start = ctx.vm.stack.len();
    while let Some(result) = exec(ctx, search)? {
        if ctx.vm.stack.len() - start >= crate::vm::ops::DENSE_ARRAY_LEN_LIMIT {
            return Err(VmError::range_error("Too many match results"));
        }
        ctx.vm.stack.push(JsValue::Object(result));
        if !search.global {
            break;
        }
        let matched = match_string(ctx, result)?;
        if ctx.get_u16(matched).is_empty() {
            advance(ctx, search, subject)?;
        }
    }
    let mut end = 0;
    for i in start..ctx.vm.stack.len() {
        let JsValue::Object(result) = ctx.vm.stack[i] else {
            return Err(VmError::internal("Lost RegExp result"));
        };
        let record = read_record(ctx, result, subject.len())?;
        let mut replacement = Vec::new();
        replacement_for_match(ctx, replacer, &record, search.string, &mut replacement)?;
        if record.position >= end {
            append(out, &subject[end..record.position])?;
            append(out, &replacement)?;
            end = record
                .position
                .saturating_add(ctx.get_u16(record.matched).len());
        }
    }
    append(out, subject.get(end..).unwrap_or_default())
}
