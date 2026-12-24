//! Exotic `[[DefineOwnProperty]]` decisions before descriptor defaults are filled.
use super::value::{JsValue, ObjectId, ObjectKind, Property, PropertyKey, PropertyValue, VmError};
use super::VmInner;

/// §6.2.6. An omitted field differs from an explicit undefined accessor.
#[allow(clippy::option_option)]
pub(super) struct Descriptor {
    pub(super) enumerable: Option<bool>,
    pub(super) configurable: Option<bool>,
    pub(super) value: Option<JsValue>,
    pub(super) writable: Option<bool>,
    pub(super) get: Option<Option<ObjectId>>,
    pub(super) set: Option<Option<ObjectId>>,
}

impl From<Property> for Descriptor {
    fn from(p: Property) -> Self {
        let (value, writable, get, set) = match p.slot {
            PropertyValue::Data(v) => (Some(v), Some(p.writable), None, None),
            PropertyValue::Accessor { getter, setter } => (None, None, Some(getter), Some(setter)),
        };
        Self {
            enumerable: Some(p.enumerable),
            configurable: Some(p.configurable),
            value,
            writable,
            get,
            set,
        }
    }
}

/// A refusal is a normal false completion. Only the throwing caller converts it.
pub(super) enum Definition {
    Ordinary,
    Accepted,
    Refused(&'static str),
}

impl Definition {
    pub(super) fn or_throw(self) -> Result<bool, VmError> {
        match self {
            Self::Ordinary => Ok(false),
            Self::Accepted => Ok(true),
            Self::Refused(message) => Err(VmError::type_error(message)),
        }
    }
}

impl VmInner {
    pub(super) fn define_exotic(
        &mut self,
        id: ObjectId,
        key: PropertyKey,
        desc: &Descriptor,
    ) -> Result<Definition, VmError> {
        if matches!(self.get_object(id).kind, ObjectKind::Ordinary) {
            return Ok(Definition::Ordinary);
        }
        #[cfg(feature = "engine")]
        {
            self.check_window_write(id)?;
            if let Some(index) = self.typed_index(id, key) {
                return self.define_typed_index(id, index, desc);
            }
            if super::host::legacy_own::supports(&self.get_object(id).kind) {
                let data = desc.value.is_some() || desc.writable.is_some();
                return super::host::legacy_own::try_define(
                    self,
                    id,
                    key,
                    data.then_some(desc.value.unwrap_or(JsValue::Undefined)),
                );
            }
        }
        // §10.4.3.2 steps 1–3. A virtual UTF-16 index is enumerable,
        // non-configurable and non-writable. Compatible changes are no-ops.
        if let (ObjectKind::StringWrapper(text), PropertyKey::String(name)) =
            (&self.get_object(id).kind, key)
        {
            let text = *text;
            if let Some(unit) = super::coerce_format::parse_array_index_u32(self.strings.get(name))
                .and_then(|i| self.strings.get(text).get(i as usize))
                .copied()
            {
                let compatible = desc.configurable != Some(true)
                    && desc.enumerable != Some(false)
                    && desc.writable != Some(true)
                    && desc.get.is_none()
                    && desc.set.is_none()
                    && desc.value.is_none_or(
                        |v| matches!(v, JsValue::String(s) if self.strings.get(s) == [unit]),
                    );
                return Ok(if compatible {
                    Definition::Accepted
                } else {
                    Definition::Refused("Cannot redefine a String index")
                });
            }
        }
        Ok(Definition::Ordinary)
    }

    /// ECMA-262 §10.4.5.4 step 1.b. Only explicitly false attributes
    /// prevent definition. An absent value leaves the bytes untouched.
    #[cfg(feature = "engine")]
    fn define_typed_index(
        &mut self,
        id: ObjectId,
        index: super::ops_element::TypedIndex,
        desc: &Descriptor,
    ) -> Result<Definition, VmError> {
        let super::ops_element::TypedIndex::Valid(index) = index else {
            return Ok(Definition::Refused("Invalid TypedArray index"));
        };
        if desc.configurable == Some(false)
            || desc.enumerable == Some(false)
            || desc.get.is_some()
            || desc.set.is_some()
            || desc.writable == Some(false)
        {
            return Ok(Definition::Refused(
                "Incompatible TypedArray element descriptor",
            ));
        }
        if let Some(value) = desc.value {
            let ObjectKind::TypedArray {
                buffer_id,
                byte_offset,
                element_kind,
                ..
            } = self.get_object(id).kind
            else {
                unreachable!("typed_index requires a TypedArray");
            };
            // TypedArraySetElement runs user code. Detachment during conversion
            // skips the write but the definition still succeeds (step 1.b.vii).
            let mut roots = self.push_stack_scope();
            roots.stack.extend([JsValue::Object(id), value]);
            super::host::typed_array::write_element_raw(
                &mut super::value::NativeContext::new_call(&mut roots),
                buffer_id,
                byte_offset,
                index,
                element_kind,
                value,
            )?;
        }
        Ok(Definition::Accepted)
    }
}
