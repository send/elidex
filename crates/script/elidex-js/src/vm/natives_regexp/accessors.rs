//! ECMA-262 §22.2.6. Properties of the RegExp prototype.
use crate::vm::shape::{PropertyAttrs, ROOT_SHAPE};
use crate::vm::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, StringId, VmError,
};
use crate::vm::{NativeFn, VmInner};

// §22.2.6.4 steps 4–19 specify observable Get order.
const FLAGS: [(&str, char, NativeFn); 8] = [
    ("hasIndices", 'd', flag::<b'd'>),
    ("global", 'g', flag::<b'g'>),
    ("ignoreCase", 'i', flag::<b'i'>),
    ("multiline", 'm', flag::<b'm'>),
    ("dotAll", 's', flag::<b's'>),
    ("unicode", 'u', flag::<b'u'>),
    ("unicodeSets", 'v', flag::<b'v'>),
    ("sticky", 'y', flag::<b'y'>),
];

impl VmInner {
    pub(in crate::vm) fn install_regexp_accessors(&mut self, proto: ObjectId) {
        let mut install = |name: &str, function: NativeFn| {
            let getter = self.create_native_with_arity(&format!("get {name}"), function, 0);
            let key = PropertyKey::String(self.strings.intern(name));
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
        install("source", source);
        // Keep the nine getters used by replacement together at the end.
        let mut getters = [None; 9];
        for (slot, (name, _, get)) in getters.iter_mut().zip(FLAGS) {
            *slot = Some(install(name, get));
        }
        getters[8] = Some(install("flags", flags));
        self.regexp_flag_getters = getters;
    }

    // §22.2.3.2 RegExpAlloc and §22.2.8. lastIndex is the only own property.
    pub(in crate::vm) fn new_regexp(
        &mut self,
        pattern: StringId,
        flags: StringId,
        compiled: regress::Regex,
    ) -> JsValue {
        let id = self.alloc_object(Object {
            kind: ObjectKind::RegExp {
                pattern,
                flags,
                compiled: Box::new(compiled),
            },
            storage: PropertyStorage::shaped(ROOT_SHAPE),
            prototype: self.regexp_prototype,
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

fn flags(ctx: &mut NativeContext<'_>, this: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error("RegExp flags requires an object"));
    };
    let mut result = String::with_capacity(8);
    for (name, ch, _) in FLAGS {
        let key = PropertyKey::String(ctx.intern(name));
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
