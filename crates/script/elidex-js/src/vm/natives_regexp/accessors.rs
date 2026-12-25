//! ECMA-262 §22.2.6. Properties of the RegExp prototype.
use crate::vm::shape::{PropertyAttrs, ROOT_SHAPE};
use crate::vm::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, StringId, VmError,
};
use crate::vm::{NativeFn, VmInner};

// §22.2.6.4 steps 4–19 specify observable Get order.
fn flag_table(keys: &crate::vm::WellKnownStrings) -> [(StringId, char, NativeFn); 8] {
    [
        (keys.has_indices, 'd', flag::<b'd'>),
        (keys.global, 'g', flag::<b'g'>),
        (keys.ignore_case, 'i', flag::<b'i'>),
        (keys.multiline, 'm', flag::<b'm'>),
        (keys.dot_all, 's', flag::<b's'>),
        (keys.unicode, 'u', flag::<b'u'>),
        (keys.unicode_sets, 'v', flag::<b'v'>),
        (keys.sticky, 'y', flag::<b'y'>),
    ]
}

impl VmInner {
    pub(in crate::vm) fn install_regexp_accessors(&mut self, proto: ObjectId) {
        let (source_key, flags_key) = (self.well_known.source, self.well_known.flags);
        let table = flag_table(&self.well_known);
        let mut install = |id: StringId, function: NativeFn| {
            let name = self.strings.get_utf8(id);
            let getter = self.create_native_with_arity(&format!("get {name}"), function, 0);
            let key = PropertyKey::String(id);
            self.define_shaped_property(
                proto,
                key,
                PropertyValue::Accessor {
                    getter: Some(getter),
                    setter: None,
                },
                PropertyAttrs::ES_BUILTIN_ACCESSOR,
            );
            getter
        };
        install(source_key, source);
        // Keep the nine getters used by replacement together at the end.
        let mut getters = [None; 9];
        for (slot, (name, _, get)) in getters.iter_mut().zip(table) {
            *slot = Some(install(name, get));
        }
        getters[8] = Some(install(flags_key, flags));
        self.regexp_flag_getters = getters;
    }

    // §22.2.3.2 RegExpAlloc and §22.2.8. lastIndex is the only own property.
    pub(in crate::vm) fn new_regexp(
        &mut self,
        pattern: StringId,
        flags: StringId,
        compiled: regress::Regex,
        prototype: Option<ObjectId>,
    ) -> JsValue {
        // The eight valid flag letters in §22.2.6.4 are in ASCII order.
        // Keep the canonical spelling for repeated reads of the intrinsic getter.
        let units = self.strings.get(flags);
        let flags = if units.is_sorted() {
            flags
        } else {
            let mut sorted = units.to_vec();
            sorted.sort_unstable();
            self.strings.intern_utf16(&sorted)
        };
        let id = self.alloc_object(Object {
            kind: ObjectKind::RegExp {
                pattern,
                flags,
                compiled: Box::new(compiled),
            },
            storage: PropertyStorage::shaped(ROOT_SHAPE),
            prototype,
            extensible: true,
        });
        self.define_shaped_property(
            id,
            PropertyKey::String(self.well_known.last_index),
            PropertyValue::Data(JsValue::Number(0.0)),
            PropertyAttrs::WRITABLE_HIDDEN,
        );
        JsValue::Object(id)
    }
}

fn slots(ctx: &NativeContext<'_>, this: JsValue) -> Result<Option<(StringId, StringId)>, VmError> {
    if let JsValue::Object(id) = this {
        if let ObjectKind::RegExp { pattern, flags, .. } = &ctx.get_object(id).kind {
            return Ok(Some((*pattern, *flags)));
        }
        if Some(id) == ctx.vm.regexp_prototype {
            return Ok(None);
        }
    }
    Err(VmError::type_error("RegExp getter requires a RegExp"))
}

// §22.2.6.4.1 RegExpHasFlag. The intrinsic prototype has no matcher.
fn flag<const F: u8>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(slots(ctx, this)?.map_or(JsValue::Undefined, |(_, f)| {
        JsValue::Boolean(ctx.get_u16(f).contains(&u16::from(F)))
    }))
}

// Check independently in flags, replaceAll and @@replace after coercions.
// The intrinsic getters have no observable effects. With a writable numeric lastIndex, resetting it cannot
// run JS between the check and collection. A shape alone misses slot rewrites.
pub(in crate::vm) fn ordinary_flags(ctx: &NativeContext<'_>, id: ObjectId) -> Option<StringId> {
    let obj = ctx.get_object(id);
    let ObjectKind::RegExp { flags, .. } = &obj.kind else {
        return None;
    };
    let proto = ctx.vm.regexp_prototype?;
    let shapes = &ctx.vm.shapes;
    let keys = &ctx.vm.well_known;
    if obj.prototype != Some(proto)
        || shapes[obj.storage.shape_id()? as usize].property_count() != 1
        || !matches!(obj.storage.get(PropertyKey::String(keys.last_index), shapes), Some((PropertyValue::Data(JsValue::Number(_)), a)) if a.writable)
    {
        return None;
    }
    let methods = &ctx.get_object(proto).storage;
    let PropertyStorage::Shaped { shape, slots, .. } = methods else {
        return None;
    };
    if Some(*shape) != ctx.vm.regexp_initial_shape
        || !matches!(methods.get(PropertyKey::String(keys.exec), shapes), Some((PropertyValue::Data(JsValue::Object(f)), _)) if Some(*f)==ctx.vm.regexp_exec)
    {
        return None;
    }
    let expected = &ctx.vm.regexp_flag_getters;
    let getters = slots.get(slots.len().checked_sub(expected.len())?..)?;
    getters.iter().zip(expected).all(|(slot, original)| {
        matches!(slot, PropertyValue::Accessor { getter: Some(g), .. } if Some(*g) == *original)
    }).then_some(*flags)
}

fn flags(ctx: &mut NativeContext<'_>, this: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error("RegExp flags requires an object"));
    };
    if let Some(f) = ordinary_flags(ctx, id) {
        return Ok(JsValue::String(f));
    }
    let mut result = String::with_capacity(8);
    for (name, ch, _) in flag_table(&ctx.vm.well_known) {
        let key = PropertyKey::String(name);
        let value = ctx.get_property_value(id, key)?;
        if ctx.to_boolean(value) {
            result.push(ch);
        }
    }
    Ok(JsValue::String(ctx.intern(&result)))
}

fn source(ctx: &mut NativeContext<'_>, this: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    let Some((pattern, _)) = slots(ctx, this)? else {
        return Ok(JsValue::String(ctx.intern("(?:)")));
    };
    let text = ctx.get_u16(pattern);
    if text.is_empty() {
        return Ok(JsValue::String(ctx.intern("(?:)")));
    }
    // §22.2.6.13.1 EscapeRegExpPattern. Preserve existing escapes and class slashes.
    let mut out = Vec::with_capacity(text.len());
    let mut escaped = false;
    let mut class = false;
    for &c in text {
        let escape = match c {
            10 => Some("n"),
            13 => Some("r"),
            0x2028 => Some("u2028"),
            0x2029 => Some("u2029"),
            47 if !class && !escaped => Some("/"),
            _ => None,
        };
        if let Some(s) = escape {
            if !escaped {
                out.push(92);
            }
            out.extend(s.encode_utf16());
        } else {
            if !escaped && (c == 91 || c == 93) {
                class = c == 91;
            }
            out.push(c);
        }
        escaped = !escaped && c == 92;
    }
    Ok(JsValue::String(ctx.intern_utf16(&out)))
}
