//! ECMA-262 §§22.2.6.9, 22.2.6.14 and 22.2.9. Species-created matchers.
use super::protocol::{advance, exec, match_string, next_index, ordinary_protocol, Search};
use crate::vm::construct_admission::{species_constructor, ConstructEntry};
use crate::vm::natives_string::{
    get_regexp_last_index, set_regexp_last_index, split_limit, stringify_result,
};
use crate::vm::value::{
    CallMode, JsValue, NativeContext, Object, ObjectKind, PropertyKey, PropertyStorage, VmError,
};
use crate::vm::{array_like, natives_array, regexp_compile, shape};
use std::rc::Rc;

pub struct State {
    pub(in crate::vm) search: Search,
    subject: Vec<u16>,
}

// The caller holds a stack scope through the last use of the matcher.
fn matcher(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    sticky: bool,
) -> Result<Search, VmError> {
    let JsValue::Object(rx) = this else {
        return Err(VmError::type_error("Expected an object"));
    };
    let string = ctx.to_string_val(array_like::arg(args, 0))?;
    let ctor = species_constructor(ctx.vm, rx)?
        .or(ctx.vm.regexp_constructor)
        .ok_or_else(|| VmError::internal("Missing RegExp constructor"))?;
    ctx.vm.stack.push(JsValue::Object(ctor));
    let value = ctx.get_property_value(rx, PropertyKey::String(ctx.vm.well_known.flags))?;
    let flags = stringify_result(ctx, value)?;
    let units = ctx.get_u16(flags);
    let global = units.contains(&u16::from(b'g'));
    let unicode = regexp_compile::code_points(units);
    let flags = if sticky && !units.contains(&u16::from(b'y')) {
        let mut units = units.to_vec();
        units.push(u16::from(b'y'));
        ctx.intern_utf16(&units)
    } else {
        flags
    };
    let result = ctx.vm.construct_synchronous(
        JsValue::Object(ctor),
        ConstructEntry::New,
        JsValue::Undefined,
        &[this, JsValue::String(flags)],
        CallMode::Construct { new_target: ctor },
        None,
    )?;
    let JsValue::Object(id) = result else {
        return Err(VmError::type_error("Expected a matcher object"));
    };
    ctx.vm.stack.push(result);
    if !sticky {
        let index = get_regexp_last_index(ctx, rx)?;
        ctx.vm
            .set_property_val(result, ctx.vm.well_known.last_index, JsValue::Number(index))?;
    }
    Ok(Search {
        id,
        string,
        global,
        unicode,
    })
}

pub(in crate::vm) fn match_all(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let mut scope = ctx.vm.push_stack_scope();
    let ctx = &mut NativeContext::new_call(&mut scope);
    let search = matcher(ctx, this, args, false)?;
    let subject = super::copy_subject(ctx, search.string);
    Ok(JsValue::Object(ctx.alloc_object(Object {
        kind: ObjectKind::RegExpStringIterator(Some(Rc::new(State { search, subject }))),
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: ctx.vm.regexp_iterator_prototype,
        extensible: true,
    })))
}

/// §22.2.9.2.1. Never retain a heap borrow across a reentrant exec or getter.
pub(in crate::vm) fn next(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let invalid = || VmError::type_error("Expected a RegExp String Iterator");
    let JsValue::Object(id) = this else {
        return Err(invalid());
    };
    let ObjectKind::RegExpStringIterator(state) = &ctx.get_object(id).kind else {
        return Err(invalid());
    };
    let Some(state) = state.clone() else {
        return Ok(JsValue::Object(
            ctx.vm.create_iter_result(JsValue::Undefined, true),
        ));
    };
    let mut scope = ctx.vm.push_stack_scope();
    let ctx = &mut NativeContext::new_call(&mut scope);
    let search = state.search;
    // A recursive next can exhaust the iterator and release its reference.
    ctx.vm.stack.push(JsValue::Object(search.id));
    let result = exec(ctx, search, &state.subject)?;
    if let Some(obj) = result.filter(|_| search.global) {
        ctx.vm.stack.push(JsValue::Object(obj));
        let matched = match_string(ctx, obj)?;
        if ctx.get_u16(matched).is_empty() {
            advance(ctx, search, &state.subject)?;
        }
    } else {
        ctx.get_object_mut(id).kind = ObjectKind::RegExpStringIterator(None);
    }
    let value = result.map_or(JsValue::Undefined, JsValue::Object);
    Ok(JsValue::Object(
        ctx.vm.create_iter_result(value, result.is_none()),
    ))
}

enum Captures {
    Builtin(Vec<Option<std::ops::Range<usize>>>),
    Custom(crate::vm::value::ObjectId),
}

impl Captures {
    fn append(
        self,
        ctx: &mut NativeContext<'_>,
        subject: &[u16],
        parts: &mut Vec<JsValue>,
        limit: usize,
    ) -> Result<(), VmError> {
        match self {
            Self::Builtin(ranges) => {
                for range in ranges.into_iter().take(limit - parts.len()) {
                    natives_array::check_len(parts.len() + 1)?;
                    parts.push(range.map_or(JsValue::Undefined, |r| {
                        JsValue::String(ctx.intern_utf16(&subject[r]))
                    }));
                }
            }
            Self::Custom(result) => {
                let slot = ctx.vm.stack.len() - 1;
                let count = array_like::length(ctx.vm, result)?;
                for i in 1..count {
                    natives_array::check_len(parts.len() + 1)?;
                    let value = ctx
                        .vm
                        .get_element(JsValue::Object(result), array_like::number(i))?;
                    if matches!(value, JsValue::Object(_)) {
                        ctx.vm.stack.push(value);
                    }
                    parts.push(value);
                    if parts.len() == limit {
                        break;
                    }
                }
                ctx.vm.stack.swap_remove(slot);
            }
        }
        Ok(())
    }
}

// A nonempty sequence of case-sensitive, non-surrogate PatternCharacters
// matches exactly the same code units as StringIndexOf, even in Unicode mode.
fn literal_separator(
    ctx: &NativeContext<'_>,
    search: Search,
) -> Option<crate::vm::value::StringId> {
    let ObjectKind::RegExp { pattern, flags, .. } = &ctx.get_object(search.id).kind else {
        return None;
    };
    let units = ctx.get_u16(*pattern);
    if units.is_empty() || ctx.get_u16(*flags).contains(&u16::from(b'i')) {
        return None;
    }
    units
        .iter()
        .all(|&unit| {
            char::from_u32(u32::from(unit))
                .is_some_and(|ch| !crate::regexp::is_regexp_syntax_char(ch))
        })
        .then_some(*pattern)
}

pub(in crate::vm) fn split(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let mut scope = ctx.vm.push_stack_scope();
    let ctx = &mut NativeContext::new_call(&mut scope);
    let bound = array_like::arg(args, 1);
    // Only elide the unobservable sticky copy when no conversion can
    // invoke script. A limit getter can replace exec after construction.
    let direct = match (this, array_like::arg(args, 0), bound) {
        (JsValue::Object(id), JsValue::String(string), JsValue::Undefined | JsValue::Number(_)) => {
            ordinary_protocol(ctx, id).map(|flags| Search {
                id,
                string,
                global: false,
                unicode: regexp_compile::code_points(ctx.get_u16(flags)),
            })
        }
        _ => None,
    };
    let search = if let Some(search) = direct {
        search
    } else {
        matcher(ctx, this, args, true)?
    };
    let limit = split_limit(ctx, bound)?;
    let mut parts = Vec::new();
    if limit == 0 {
        return Ok(natives_array::create_array(ctx, parts));
    }
    if let Some(separator) = direct.and_then(|s| literal_separator(ctx, s)) {
        return crate::vm::natives_string::split_string(ctx, search.string, separator, limit);
    }
    let subject = super::copy_subject(ctx, search.string);
    if subject.is_empty() {
        let unmatched = if direct.is_some() {
            super::find_from(ctx, search.id, &subject, 0, search.unicode)?.is_none()
        } else {
            exec(ctx, search, &subject)?.is_none()
        };
        if unmatched {
            parts.push(JsValue::String(search.string));
        }
        return Ok(natives_array::create_array(ctx, parts));
    }
    let mut end = 0;
    let mut pos = 0;
    while pos < subject.len() {
        // For the intrinsic matcher a single search skips exactly the
        // unsuccessful sticky attempts. Never split on a match at size.
        let (next, captures) = if direct.is_some() {
            let Some(m) = super::find_from(ctx, search.id, &subject, pos, search.unicode)? else {
                break;
            };
            pos = m.start();
            if pos == subject.len() {
                break;
            }
            (m.end(), Captures::Builtin(m.captures))
        } else {
            set_regexp_last_index(ctx, search.id, pos)?;
            let Some(result) = exec(ctx, search, &subject)? else {
                pos = next_index(&subject, pos, search.unicode);
                continue;
            };
            ctx.vm.stack.push(JsValue::Object(result));
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
            let next = (get_regexp_last_index(ctx, search.id)? as usize).min(subject.len());
            (next, Captures::Custom(result))
        };
        if next == end {
            if matches!(captures, Captures::Custom(_)) {
                ctx.vm.stack.pop();
            }
            pos = next_index(&subject, pos, search.unicode);
            continue;
        }
        natives_array::check_len(parts.len() + 1)?;
        parts.push(JsValue::String(ctx.intern_utf16(&subject[end..pos])));
        if parts.len() == limit {
            break;
        }
        end = next;
        pos = end;
        captures.append(ctx, &subject, &mut parts, limit)?;
        if parts.len() == limit {
            break;
        }
    }
    if parts.len() < limit {
        natives_array::check_len(parts.len() + 1)?;
        parts.push(JsValue::String(ctx.intern_utf16(&subject[end..])));
    }
    Ok(natives_array::create_array(ctx, parts))
}
