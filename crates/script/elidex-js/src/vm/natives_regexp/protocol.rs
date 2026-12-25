//! RegExp symbol methods and their shared execution operations.
use super::{copy_subject, exec_on_subject, ordinary_flags, run_regexp};
use crate::vm::array_like::arg;
use crate::vm::natives_string::{get_regexp_last_index, set_regexp_last_index, stringify_result};
use crate::vm::value::{
    same_value, JsValue, NativeContext, ObjectId, PropertyKey, PropertyValue, StringId, SymbolId,
    VmError,
};
use crate::vm::{coerce, natives_array};

#[derive(Clone, Copy)]
pub(in crate::vm) struct Search {
    pub(in crate::vm) id: ObjectId,
    pub(in crate::vm) string: StringId,
    pub(in crate::vm) global: bool,
    pub(in crate::vm) unicode: bool,
}

/// §22.2.7.3 AdvanceStringIndex, measured in UTF-16 code units.
pub(in crate::vm) fn advance(
    ctx: &mut NativeContext<'_>,
    search: Search,
    subject: &[u16],
) -> Result<(), VmError> {
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    let i = get_regexp_last_index(ctx, search.id)? as usize;
    set_regexp_last_index(ctx, search.id, next_index(subject, i, search.unicode))
}

pub(super) fn next_index(subject: &[u16], i: usize, unicode: bool) -> usize {
    let pair = unicode
        && matches!(
            subject.get(i..),
            Some([0xd800..=0xdbff, 0xdc00..=0xdfff, ..])
        );
    i.saturating_add(if pair { 2 } else { 1 })
}

/// §22.2.7.1 RegExpExec. Resolve exec anew for every match.
pub(in crate::vm) fn exec(
    ctx: &mut NativeContext<'_>,
    search: Search,
    subject: &[u16],
) -> Result<Option<ObjectId>, VmError> {
    let method = ctx.get_property_value(search.id, PropertyKey::String(ctx.vm.well_known.exec))?;
    let args = [JsValue::String(search.string)];
    let this = JsValue::Object(search.id);
    let value = match method {
        JsValue::Object(f)
            if Some(f) != ctx.vm.regexp_exec && ctx.get_object(f).kind.is_callable() =>
        {
            ctx.call_function(f, this, &args)?
        }
        _ => exec_on_subject(ctx, search.id, subject, search.string)?,
    };
    match value {
        JsValue::Null => Ok(None),
        JsValue::Object(result) => Ok(Some(result)),
        _ => Err(VmError::type_error(
            "RegExp exec must return an object or null",
        )),
    }
}

pub(in crate::vm) fn match_string(
    ctx: &mut NativeContext<'_>,
    result: ObjectId,
) -> Result<StringId, VmError> {
    let v = ctx
        .vm
        .get_element(JsValue::Object(result), JsValue::Number(0.0))?;
    stringify_result(ctx, v)
}

// A successful check is good only until the next call into script. Restrict
// direct dispatch to primitive strings so ToString cannot change the methods.
pub(in crate::vm) fn ordinary_protocol(ctx: &NativeContext<'_>, id: ObjectId) -> Option<StringId> {
    let flags = ordinary_flags(ctx, id)?;
    let vm = &ctx.vm;
    let ctor = vm.regexp_constructor?;
    let proto = &ctx.get_object(vm.regexp_prototype?).storage;
    let wk = &vm.well_known_symbols;
    let shapes = &vm.shapes;
    if !matches!(proto.get(PropertyKey::String(vm.well_known.constructor),shapes),
        Some((PropertyValue::Data(JsValue::Object(c)),_)) if *c==ctor)
    {
        return None;
    }
    for (symbol, expected) in [wk.r#match, wk.search, wk.replace, wk.match_all, wk.split]
        .into_iter()
        .zip(vm.regexp_protocols)
    {
        if !matches!(proto.get(PropertyKey::Symbol(symbol), shapes),
            Some((PropertyValue::Data(JsValue::Object(method)),_)) if Some(*method)==expected)
        {
            return None;
        }
    }
    matches!(ctx.get_object(ctor).storage.get(PropertyKey::Symbol(wk.species),shapes),
        Some((PropertyValue::Accessor{getter:Some(g),..},_)) if Some(*g)==vm.regexp_protocols[5])
    .then_some(flags)
}

/// GetMethod and Call on the pattern, preserving the original String receiver.
pub(in crate::vm) fn call_symbol(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    key: SymbolId,
    args: &[JsValue],
) -> Result<Option<JsValue>, VmError> {
    let method = ctx.get_property_value(id, PropertyKey::Symbol(key))?;
    if matches!(method, JsValue::Null | JsValue::Undefined) {
        return Ok(None);
    }
    ctx.call_value(method, JsValue::Object(id), args).map(Some)
}

pub(in crate::vm) fn native_string_match(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    dispatch(ctx, this, arg(args, 0), ctx.vm.well_known_symbols.r#match)
}

pub(in crate::vm) fn native_string_search(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    dispatch(ctx, this, arg(args, 0), ctx.vm.well_known_symbols.search)
}

pub(in crate::vm) fn native_string_match_all(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    dispatch(ctx, this, arg(args, 0), ctx.vm.well_known_symbols.match_all)
}

// §§22.1.3.13–14 and §22.1.3.21. Only objects participate in step 3.
fn dispatch(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    pattern: JsValue,
    key: SymbolId,
) -> Result<JsValue, VmError> {
    coerce::require_object_coercible(this)?;
    let all = key == ctx.vm.well_known_symbols.match_all;
    if let JsValue::Object(id) = pattern {
        if all {
            crate::vm::string_replace::require_global(ctx, id)?;
        } else if let JsValue::String(string) = this {
            if let Some(flags) = ordinary_protocol(ctx, id) {
                return if key == ctx.vm.well_known_symbols.r#match {
                    matches(ctx, id, string, Some(flags))
                } else {
                    search(ctx, id, string, true)
                };
            }
        }
        if let Some(result) = call_symbol(ctx, id, key, &[this])? {
            return Ok(result);
        }
    }
    let string = ctx.to_string_val(this)?;
    // §22.2.3.1 RegExpCreate followed by Invoke, including a modified prototype.
    let pattern = super::constructor::string_or_empty(ctx, pattern)?;
    let flags = if all {
        ctx.intern("g")
    } else {
        ctx.vm.well_known.empty
    };
    let compiled = ctx
        .vm
        .compile_regexp(ctx.get_u16(pattern), ctx.get_u16(flags))?;
    let regexp = ctx
        .vm
        .new_regexp(pattern, flags, compiled, ctx.vm.regexp_prototype);
    let JsValue::Object(id) = regexp else {
        return Err(VmError::internal("Expected RegExp"));
    };
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.push(regexp);
    call_symbol(
        &mut NativeContext::new_call(&mut roots),
        id,
        key,
        &[JsValue::String(string)],
    )?
    .ok_or_else(|| VmError::type_error("Missing RegExp symbol method"))
}

pub(in crate::vm) fn match_method(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error("RegExp match requires an object"));
    };
    let string = ctx.to_string_val(arg(args, 0))?;
    matches(ctx, id, string, None)
}

// §22.2.6.8. A page exec can replace itself even from a result getter.
fn matches(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    string: StringId,
    original: Option<StringId>,
) -> Result<JsValue, VmError> {
    let flags = if let Some(flags) = original {
        flags
    } else {
        let value = ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.flags))?;
        stringify_result(ctx, value)?
    };
    let units = ctx.get_u16(flags);
    let search = Search {
        id,
        string,
        global: units.contains(&u16::from(b'g')),
        unicode: crate::vm::regexp_compile::code_points(units),
    };
    let subject = copy_subject(ctx, string);
    if !search.global {
        return exec(ctx, search, &subject)
            .map(|result| result.map_or(JsValue::Null, JsValue::Object));
    }
    set_regexp_last_index(ctx, id, 0)?;
    let mut results = Vec::new();
    loop {
        let matched = if original.is_some() {
            let Some(m) = run_regexp(ctx, id, &subject)? else {
                break;
            };
            ctx.intern_utf16(&subject[m.range])
        } else {
            let Some(result) = exec(ctx, search, &subject)? else {
                break;
            };
            let mut roots = ctx.vm.push_stack_scope();
            roots.stack.push(JsValue::Object(result));
            match_string(&mut NativeContext::new_call(&mut roots), result)?
        };
        natives_array::check_len(results.len())?;
        results.push(JsValue::String(matched));
        if ctx.get_u16(matched).is_empty() {
            advance(ctx, search, &subject)?;
        }
    }
    if results.is_empty() {
        Ok(JsValue::Null)
    } else {
        Ok(natives_array::create_array(ctx, results))
    }
}

pub(in crate::vm) fn search_method(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error("RegExp search requires an object"));
    };
    let string = ctx.to_string_val(arg(args, 0))?;
    search(ctx, id, string, false)
}

// §22.2.6.12 steps 4–10. Restore after normal completion, before reading index.
#[allow(clippy::cast_precision_loss)]
fn search(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    string: StringId,
    builtin: bool,
) -> Result<JsValue, VmError> {
    let mut roots = ctx.vm.push_stack_scope();
    let ctx = &mut NativeContext::new_call(&mut roots);
    let key = ctx.vm.well_known.last_index;
    let saved = ctx.get_property_value(id, PropertyKey::String(key))?;
    ctx.vm.stack.push(saved);
    if !same_value(saved, JsValue::Number(0.0)) {
        set_regexp_last_index(ctx, id, 0)?;
    }
    let subject = copy_subject(ctx, string);
    let (result, position) = if builtin {
        (
            None,
            run_regexp(ctx, id, &subject)?.map_or(-1.0, |m| m.start() as f64),
        )
    } else {
        let result = exec(
            ctx,
            Search {
                id,
                string,
                global: false,
                unicode: false,
            },
            &subject,
        )?;
        if let Some(obj) = result {
            ctx.vm.stack.push(JsValue::Object(obj));
        }
        (result, -1.0)
    };
    let current = ctx.get_property_value(id, PropertyKey::String(key))?;
    if !same_value(current, saved) {
        ctx.vm.set_property_val(JsValue::Object(id), key, saved)?;
    }
    match result {
        None => Ok(JsValue::Number(position)),
        Some(obj) => ctx.get_property_value(obj, PropertyKey::String(ctx.vm.well_known.index)),
    }
}
