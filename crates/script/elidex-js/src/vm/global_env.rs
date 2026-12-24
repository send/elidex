//! Identifier operations on the Global Environment Record (ECMA-262 §9.1.1.4).
//!
//! The global object's own properties are the only place for the values of
//! global names; these three functions are what `GetGlobal`, `SetGlobal` and
//! `TypeOfGlobal` do. No declarative record exists yet: script-level `let`,
//! `const` and `class` are frame locals
//! (`#11-vm-script-global-declaration-instantiation`).

use super::coerce;
use super::value::{JsValue, PropertyKey, PropertyValue, StringId, VmError};
use super::VmInner;

impl VmInner {
    /// The value of an own data property of the global object. `None` for an
    /// accessor, an inherited name and an absent one; runs no script.
    #[inline]
    pub(super) fn own_global_data(&self, name: StringId) -> Option<JsValue> {
        let object = self.objects[self.global_object.0 as usize].as_ref()?;
        match object
            .storage
            .get(PropertyKey::String(name), &self.shapes)?
            .0
        {
            PropertyValue::Data(value) => Some(*value),
            PropertyValue::Accessor { .. } => None,
        }
    }

    /// GetValue (ECMA-262 §6.2.5.5) of a global identifier. Step 2 throws a
    /// ReferenceError when no binding was found; otherwise step 6 is
    /// GetBindingValue (§9.1.1.2.6). Its step 2 looks for the property again,
    /// which here is the same lookup: no script runs in between.
    #[inline]
    pub(super) fn get_global_binding(&mut self, name: StringId) -> Result<JsValue, VmError> {
        if let Some(value) = self.own_global_data(name) {
            return Ok(value);
        }
        match self.find_global_binding(name)? {
            Some(value) => Ok(value),
            None => Err(self.global_not_defined(name)),
        }
    }

    /// `typeof` of a global identifier (ECMA-262 §13.5.3.1): step 2.a answers
    /// `"undefined"` for a name that does not resolve, so that case is
    /// `undefined` here; step 3 is GetValue, which runs a getter and passes on
    /// what it throws.
    #[inline]
    pub(super) fn typeof_global_binding(&mut self, name: StringId) -> Result<JsValue, VmError> {
        if let Some(value) = self.own_global_data(name) {
            return Ok(value);
        }
        Ok(self
            .find_global_binding(name)?
            .unwrap_or(JsValue::Undefined))
    }

    /// PutValue (ECMA-262 §6.2.5.6) to a global identifier. Step 2.a throws a
    /// ReferenceError when no binding was found (strict code); step 6 is
    /// SetMutableBinding (§9.1.1.2.5), whose step 4 is Set with `throw` true.
    pub(super) fn set_global_binding(
        &mut self,
        name: StringId,
        value: JsValue,
    ) -> Result<(), VmError> {
        let global = self.global_object;
        if coerce::get_property(self, global, PropertyKey::String(name)).is_none() {
            return Err(self.global_not_defined(name));
        }
        self.set_property_val(JsValue::Object(global), name, value)
    }

    /// The names the fast path leaves: an own accessor, an inherited property
    /// (HasBinding, §9.1.1.2.1 step 2, asks the prototype chain too), or
    /// `None`. The lookup result is copied out before a getter runs, so the
    /// getter may change or delete the property.
    #[inline(never)]
    fn find_global_binding(&mut self, name: StringId) -> Result<Option<JsValue>, VmError> {
        let global = self.global_object;
        match coerce::get_property(self, global, PropertyKey::String(name)) {
            Some(found) => self
                .resolve_property(found, JsValue::Object(global))
                .map(Some),
            None => Ok(None),
        }
    }

    #[cold]
    #[inline(never)]
    fn global_not_defined(&self, name: StringId) -> VmError {
        VmError::reference_error(format!("{} is not defined", self.strings.get_utf8(name)))
    }
}
