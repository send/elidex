//! Native RegExp.prototype methods.
//!
//! All regex matching operates on WTF-16 code unit slices (the VM's native
//! string representation), decoding surrogate pairs only in Unicode mode. This avoids
//! UTF-8 ↔ UTF-16 round-trip conversions and ensures that `lastIndex`,
//! `.index`, and capture ranges are correct UTF-16 code unit indices.

mod accessors;
pub(super) use accessors::ordinary_flags;

use super::value::{JsValue, NativeContext, ObjectKind, PropertyKey, VmError};

/// ECMA-262 §22.2.3.3 steps 14–15 and 22. All VM pattern compilation
/// passes here. The stack guard's nesting limit belongs before parsing.
/// Keep Unicode sets disabled until nested class sets are covered by that
/// guard (#11-vm-regexp-v-flag-dropped).
pub(super) fn compile_regexp(pattern: &[u16], flags: &[u16]) -> Result<regress::Regex, VmError> {
    let mut options = regress::Flags::default();
    for &unit in flags {
        match u8::try_from(unit) {
            Ok(b'i') => options.icase = true,
            Ok(b'm') => options.multiline = true,
            Ok(b's') => options.dot_all = true,
            Ok(b'u') => options.unicode = true,
            _ => {}
        }
    }
    // §22.2.3.3 steps 12–13. Preserve lone surrogates in either mode.
    // Existing v literals retain their decoder without enabling set syntax.
    let result = if code_points(flags) {
        let points = char::decode_utf16(pattern.iter().copied())
            .map(|c| c.map_or_else(|e| u32::from(e.unpaired_surrogate()), u32::from));
        regress::Regex::from_unicode(points, options)
    } else {
        regress::Regex::from_unicode(pattern.iter().copied().map(u32::from), options)
    };
    // Step 15 specifies SyntaxError. The diagnostic text is VM-defined.
    result.map_err(|e| VmError::syntax_error(format!("Invalid RegExp: {e}")))
}

fn code_points(flags: &[u16]) -> bool {
    flags.contains(&u16::from(b'u')) || flags.contains(&u16::from(b'v'))
}

#[cfg(test)]
thread_local! { pub(super) static SUBJECT_COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

pub(super) fn copy_subject(ctx: &NativeContext<'_>, id: super::value::StringId) -> Vec<u16> {
    #[cfg(test)]
    SUBJECT_COPIES.set(SUBJECT_COPIES.get() + 1);
    ctx.get_u16(id).to_vec()
}

/// Helper: intern a WTF-16 sub-slice.
fn intern_u16_range(
    ctx: &mut NativeContext<'_>,
    units: &[u16],
    range: &std::ops::Range<usize>,
) -> super::value::StringId {
    ctx.vm.strings.intern_utf16(&units[range.start..range.end])
}

/// Run a regex match on a WTF-16 subject, handling lastIndex for g/y flags.
pub(super) fn run_regexp(
    ctx: &mut NativeContext<'_>,
    obj_id: super::value::ObjectId,
    subject: &[u16],
) -> Result<Option<regress::Match>, VmError> {
    // Extract flags.
    let (is_global, is_sticky, unicode) = {
        let obj = ctx.get_object(obj_id);
        if let ObjectKind::RegExp { flags, .. } = &obj.kind {
            let f = ctx.get_u16(*flags);
            (
                f.contains(&u16::from(b'g')),
                f.contains(&u16::from(b'y')),
                code_points(f),
            )
        } else {
            return Err(VmError::type_error("not a RegExp"));
        }
    };
    let uses_last_index = is_global || is_sticky;

    // RegExpBuiltinExec step 2: `lastIndex = ToLength(! Get(..))`, NOT
    // clamped to the string length. Step 7: it is 0 for non-g/non-y. Step
    // 13.a.i: for g/y, `lastIndex > length` resets the property to 0, and
    // step 13.a.ii returns null (a clamp would make a zero-width match at
    // the end repeat forever in the global replace/match loops). Known
    // deviation: step 2's `? ToLength` coercion (observable via `valueOf` /
    // a Symbol value) is not performed for non-g/y — owned by umbrella 8's
    // RegExpBuiltinExec child. `subject` is a WTF-16 slice, so `length` and
    // `lastIndex` are both in UTF-16 code units.
    let start = if uses_last_index {
        let raw = super::natives_string::get_regexp_last_index(ctx, obj_id)?;
        #[allow(clippy::cast_precision_loss)]
        if raw > subject.len() as f64 {
            super::natives_string::set_regexp_last_index(ctx, obj_id, 0)?;
            return Ok(None);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            raw as usize
        }
    } else {
        0
    };

    // Run the compiled regex on WTF-16 data.
    let found = {
        let obj = ctx.get_object(obj_id);
        let ObjectKind::RegExp { ref compiled, .. } = obj.kind else {
            return Err(VmError::type_error("not a RegExp"));
        };
        let m = if unicode {
            compiled.find_from_utf16(subject, start).next()
        } else {
            compiled.find_from_ucs2(subject, start).next()
        };
        if is_sticky {
            m.filter(|m| m.start() == start)
        } else {
            m
        }
    };

    // Update lastIndex (UTF-16 code unit index, no conversion needed).
    if uses_last_index {
        let new_idx = found.as_ref().map_or(0, regress::Match::end);
        super::natives_string::set_regexp_last_index(ctx, obj_id, new_idx)?;
    }

    Ok(found)
}

pub(super) fn native_regexp_test(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(obj_id) = this else {
        return Err(VmError::type_error(
            "RegExp.prototype.test called on non-object",
        ));
    };
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = super::coerce::to_string(ctx.vm, arg)?;
    let subject = copy_subject(ctx, sid);

    let found = run_regexp(ctx, obj_id, &subject)?;
    Ok(JsValue::Boolean(found.is_some()))
}

pub(super) fn native_regexp_exec(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(obj_id) = this else {
        return Err(VmError::type_error(
            "RegExp.prototype.exec called on non-object",
        ));
    };
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = super::coerce::to_string(ctx.vm, arg)?;
    let subject = copy_subject(ctx, sid);

    exec_on_subject(ctx, obj_id, &subject, sid)
}

/// The replacement loop already owns a stable copy of the input.
pub(super) fn exec_on_subject(
    ctx: &mut NativeContext<'_>,
    obj_id: super::value::ObjectId,
    subject: &[u16],
    sid: super::value::StringId,
) -> Result<JsValue, VmError> {
    let Some(m) = run_regexp(ctx, obj_id, subject)? else {
        return Ok(JsValue::Null);
    };

    build_match_result(ctx, subject, &m, sid)
}

/// RegExpBuiltinExec (§22.2.7.2 steps 30–34).
pub(super) fn named_groups(
    ctx: &mut NativeContext<'_>,
    subject: &[u16],
    m: &regress::Match,
) -> JsValue {
    use super::value::{Object, PropertyStorage, PropertyValue};
    let mut groups = m.named_groups().peekable();
    if groups.peek().is_none() {
        return JsValue::Undefined;
    }
    let id = ctx.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(super::shape::ROOT_SHAPE),
        prototype: None,
        extensible: true,
    });
    for (name, range) in groups {
        let key = PropertyKey::String(ctx.intern(name));
        let value = range.map_or(JsValue::Undefined, |r| {
            JsValue::String(ctx.intern_utf16(&subject[r]))
        });
        ctx.vm.define_shaped_property(
            id,
            key,
            PropertyValue::Data(value),
            super::shape::PropertyAttrs::DATA,
        );
    }
    JsValue::Object(id)
}

pub(super) fn build_match_result(
    ctx: &mut NativeContext<'_>,
    subject: &[u16],
    m: &regress::Match,
    sid: super::value::StringId,
) -> Result<JsValue, VmError> {
    // Build result array: [full_match, ...groups]
    let mut elements = vec![JsValue::String(intern_u16_range(ctx, subject, &m.range))];
    for group in &m.captures {
        match group {
            Some(range) => elements.push(JsValue::String(intern_u16_range(ctx, subject, range))),
            None => elements.push(JsValue::Undefined),
        }
    }

    let arr_id = ctx.vm.create_array_object(elements);

    // .index is already a UTF-16 code unit index (no conversion).
    let index_key = PropertyKey::String(ctx.vm.well_known.index);
    #[allow(clippy::cast_precision_loss)]
    ctx.vm.define_shaped_property(
        arr_id,
        index_key,
        super::value::PropertyValue::Data(JsValue::Number(m.start() as f64)),
        super::shape::PropertyAttrs::DATA,
    );
    let input_key = PropertyKey::String(ctx.vm.well_known.input);
    ctx.vm.define_shaped_property(
        arr_id,
        input_key,
        super::value::PropertyValue::Data(JsValue::String(sid)),
        super::shape::PropertyAttrs::DATA,
    );

    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.push(JsValue::Object(arr_id));
    let groups = named_groups(&mut NativeContext::new_call(&mut roots), subject, m);
    let key = PropertyKey::String(roots.well_known.groups);
    roots.define_shaped_property(
        arr_id,
        key,
        super::value::PropertyValue::Data(groups),
        super::shape::PropertyAttrs::DATA,
    );
    Ok(JsValue::Object(arr_id))
}

pub(super) fn native_regexp_to_string(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(obj_id) = this else {
        return Err(VmError::type_error(
            "RegExp.prototype.toString called on non-object",
        ));
    };
    // ECMA-262 §22.2.6.17. Read and convert source before reading flags.
    let source = ctx.get_property_value(obj_id, PropertyKey::String(ctx.vm.well_known.source))?;
    let pattern_sid = ctx.to_string_val(source)?;
    let flags = ctx.get_property_value(obj_id, PropertyKey::String(ctx.vm.well_known.flags))?;
    let flags_sid = ctx.to_string_val(flags)?;
    // Build `/<pattern>/<flags>` in WTF-16 so the pattern source's lone
    // surrogates are preserved.
    let mut units: Vec<u16> = Vec::new();
    units.push(u16::from(b'/'));
    units.extend_from_slice(ctx.vm.strings.get(pattern_sid));
    units.push(u16::from(b'/'));
    units.extend_from_slice(ctx.vm.strings.get(flags_sid));
    let id = ctx.vm.strings.intern_utf16(&units);
    Ok(JsValue::String(id))
}
