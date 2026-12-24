//! ECMA-262 §22.2.4.1 RegExp(pattern, flags).
use crate::vm::array_like::arg;
use crate::vm::shape::PropertyAttrs;
use crate::vm::value::{
    JsValue, NativeContext, ObjectKind, PropertyKey, PropertyValue, StringId, VmError,
};
use crate::vm::{ObjectId, VmInner};

impl VmInner {
    pub(in crate::vm) fn install_regexp_constructor(&mut self, proto: ObjectId) {
        let ctor = self.create_constructable_function("RegExp", construct);
        self.regexp_constructor = Some(ctor);
        self.wire_constructor_global("RegExp", ctor, proto);
        self.define_shaped_property(
            ctor,
            PropertyKey::String(self.well_known.length),
            PropertyValue::Data(JsValue::Number(2.0)),
            PropertyAttrs {
                writable: false,
                ..PropertyAttrs::METHOD
            },
        );
        // §22.2.5.3. The inherited getter returns its receiver.
        let getter = self.create_native_with_arity(
            "get [Symbol.species]",
            crate::vm::natives_collections::species,
            0,
        );
        self.define_shaped_property(
            ctor,
            PropertyKey::Symbol(self.well_known_symbols.species),
            PropertyValue::Accessor {
                getter: Some(getter),
                setter: None,
            },
            PropertyAttrs::ES_BUILTIN_ACCESSOR,
        );
    }
}

fn construct(
    ctx: &mut NativeContext<'_>,
    _: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let target = ctx.new_target();
    let mut roots = ctx.vm.push_stack_scope();
    let ctx = &mut NativeContext::new_call(&mut roots);
    let mut pattern = arg(args, 0);
    let mut flags = arg(args, 1);
    if let JsValue::Object(id) = pattern {
        // Steps 1–3. IsRegExp can invoke user code even for a branded object.
        let is_regexp = crate::vm::string_replace::is_regexp(ctx, id)?;
        let inherit = matches!(flags, JsValue::Undefined);
        if target.is_none() && is_regexp && inherit {
            let key = PropertyKey::String(ctx.vm.well_known.constructor);
            if let JsValue::Object(ctor) = ctx.get_property_value(id, key)? {
                if Some(ctor) == ctx.vm.regexp_constructor {
                    return Ok(pattern);
                }
            }
        }
        // Steps 4–6. The internal slots take precedence even if @@match is false.
        if let ObjectKind::RegExp {
            pattern: src,
            flags: original,
            ..
        } = &ctx.get_object(id).kind
        {
            pattern = JsValue::String(*src);
            if inherit {
                flags = JsValue::String(*original);
            }
        } else if is_regexp {
            pattern = ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.source))?;
            ctx.vm.stack.push(pattern);
            if inherit {
                flags = ctx.get_property_value(id, PropertyKey::String(ctx.vm.well_known.flags))?;
                ctx.vm.stack.push(flags);
            }
        }
    }
    // Step 7, §22.2.3.2. The intrinsic prototype property is fixed.
    // Observe a derived target before either ToString and keep its result live.
    let mut proto = ctx.vm.regexp_prototype;
    if let Some(nt) = target.filter(|&nt| Some(nt) != ctx.vm.regexp_constructor) {
        let key = PropertyKey::String(ctx.vm.well_known.prototype);
        if let JsValue::Object(id) = ctx.get_property_value(nt, key)? {
            ctx.vm.stack.push(JsValue::Object(id));
            proto = Some(id);
        }
    }
    let pattern = string_or_empty(ctx, pattern)?;
    ctx.vm.stack.push(JsValue::String(pattern));
    let flags = string_or_empty(ctx, flags)?;
    let parsed = validate(ctx.get_u16(flags))?;
    // §22.2.3.3 steps 12–15. Only the non-Unicode matcher admits Annex B.
    if !parsed.unicode {
        crate::regexp::validate_non_unicode(ctx.get_u16(pattern), &parsed).map_err(
            |err| match err {
                crate::regexp::ValidationError::Syntax(e) => VmError::syntax_error(e.message),
                crate::regexp::ValidationError::ResourceLimit => VmError::resource_limit(),
            },
        )?;
    }
    let compiled =
        crate::vm::regexp_compile::compile_regexp(ctx.get_u16(pattern), ctx.get_u16(flags))?;
    Ok(ctx.vm.new_regexp(pattern, flags, compiled, proto))
}

// §22.2.3.3 steps 1–4.
fn string_or_empty(ctx: &mut NativeContext<'_>, value: JsValue) -> Result<StringId, VmError> {
    if matches!(value, JsValue::Undefined) {
        Ok(ctx.intern(""))
    } else {
        ctx.to_string_val(value)
    }
}

fn validate(flags: &[u16]) -> Result<crate::regexp::RegExpFlags, VmError> {
    // At most eight distinct ASCII flags. Diagnostic text is VM-defined.
    let invalid = || VmError::syntax_error("Invalid RegExp flags");
    if flags.len() > 8 {
        return Err(invalid());
    }
    let text = String::from_utf16(flags).map_err(|_| invalid())?;
    let parsed = crate::regexp::parse_flags(&text).map_err(|_| invalid())?;
    // VM-defined deviation from ECMA-262 §22.2.3.3 step 5 until nested
    // Unicode sets have a depth guard (#11-vm-regexp-v-flag-dropped).
    if parsed.unicode_sets {
        return Err(VmError::syntax_error("Unsupported RegExp flag v"));
    }
    Ok(parsed)
}
