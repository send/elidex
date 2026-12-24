//! Identifier operations on the Global Environment Record (ECMA-262 §9.1.1.4).
//!
//! The global object's own properties are the only place for the values of
//! global names. The opcodes on global names do what the operations here do,
//! and a script's `var` and function declarations create properties. No
//! declarative record exists yet: script-level `let`, `const` and `class` are
//! frame locals (`#11-vm-script-global-declaration-instantiation`).

use super::coerce::{self, FoundProperty, PropertyResult};
use super::shape::PropertyAttrs;
use super::value::{FuncId, JsValue, Property, PropertyKey, PropertyValue, StringId, VmError};
use super::VmInner;
use crate::bytecode::compiled::Constant;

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

    /// The property that GetValue (ECMA-262 §6.2.5.5) of a global identifier
    /// reads. Step 2 throws a ReferenceError when no binding was found;
    /// otherwise step 6 is GetBindingValue (§9.1.1.2.6). Its step 2 looks for
    /// the property again, which here is the same lookup: no script runs in
    /// between.
    pub(super) fn get_global_binding(&self, name: StringId) -> Result<FoundProperty, VmError> {
        coerce::locate_property(self, self.global_object, PropertyKey::String(name))
            .ok_or_else(|| self.global_not_defined(name))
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
    ///
    /// `cache` is the inline cache of the place in the code. It records an own
    /// data property, before a setter can run.
    pub(super) fn set_global_binding(
        &mut self,
        name: StringId,
        value: JsValue,
        cache: (FuncId, usize),
    ) -> Result<(), VmError> {
        let global = self.global_object;
        let found = self.get_global_binding(name)?;
        if found.hops == 0 && matches!(found.result, PropertyResult::Data(_)) {
            self.fill_get_prop_ic(global, &found, cache.0, cache.1);
        }
        self.set_property_val(JsValue::Object(global), name, value)
    }

    /// `++` and `--` of a global identifier (ECMA-262 §13.4.2.1 to §13.4.5.1):
    /// GetValue, ToNumeric and the step, PutValue. The result is the new value
    /// for a prefix operator, the converted old one for a postfix operator.
    pub(super) fn update_global_binding(
        &mut self,
        name: StringId,
        increment: bool,
        prefix: bool,
        cache: (FuncId, usize),
    ) -> Result<JsValue, VmError> {
        let value = match self.own_global_data(name) {
            Some(value) => value,
            None => self
                .find_global_binding(name)?
                .ok_or_else(|| self.global_not_defined(name))?,
        };
        let (old, new) = self.update_numeric(value, increment)?;
        self.set_global_binding(name, new, cache)?;
        Ok(if prefix { new } else { old })
    }

    /// GlobalDeclarationInstantiation (ECMA-262 §16.1.7) for the names of the
    /// constant `table`, whose function objects are the top of the stack; pops
    /// them. Every check comes before the first binding, so a script that is
    /// refused leaves nothing behind.
    ///
    /// Steps 3, 4 and 15 are for lexical names, which are not global yet (see
    /// the module). Step 12 is for sloppy code, which core does not have.
    pub(super) fn global_declaration_instantiation(
        &mut self,
        func_id: FuncId,
        table: u32,
    ) -> Result<(), VmError> {
        let constants = &self.compiled_functions[func_id.0 as usize].constants;
        let Some(Constant::GlobalDeclarations(declarations)) = constants.get(table as usize) else {
            return Err(VmError::internal("expected global declarations"));
        };
        let strings = &mut self.strings;
        let mut intern = |names: &[Vec<u16>]| -> Vec<StringId> {
            names.iter().map(|n| strings.intern_utf16(n)).collect()
        };
        let functions = intern(&declarations.functions);
        let vars = intern(&declarations.vars);

        // Step 8.a.iv, in reverse order.
        for &name in functions.iter().rev() {
            if !self.can_declare_global_function(name) {
                return Err(self.cannot_declare("function", name));
            }
        }
        // Step 10.a.i.1.
        for &name in &vars {
            if !self.can_declare_global_var(name) {
                return Err(self.cannot_declare("variable", name));
            }
        }

        // Step 16.
        let first = self
            .stack
            .len()
            .checked_sub(functions.len())
            .ok_or_else(|| VmError::internal("global function objects missing"))?;
        for (offset, &name) in functions.iter().enumerate() {
            let function = self.stack[first + offset];
            self.create_global_function_binding(name, function)?;
        }
        self.stack.truncate(first);
        // Step 17.
        for name in vars {
            self.create_global_var_binding(name);
        }
        Ok(())
    }

    /// The attributes of an own property of the global object.
    fn own_global_attrs(&self, name: StringId) -> Option<PropertyAttrs> {
        self.get_object(self.global_object)
            .storage
            .get(PropertyKey::String(name), &self.shapes)
            .map(|(_, attrs)| attrs)
    }

    /// CanDeclareGlobalVar (ECMA-262 §9.1.1.4.14).
    fn can_declare_global_var(&self, name: StringId) -> bool {
        self.own_global_attrs(name).is_some() || self.get_object(self.global_object).extensible
    }

    /// CanDeclareGlobalFunction (ECMA-262 §9.1.1.4.15).
    fn can_declare_global_function(&self, name: StringId) -> bool {
        match self.own_global_attrs(name) {
            None => self.get_object(self.global_object).extensible,
            Some(attrs) => {
                attrs.configurable || (!attrs.is_accessor && attrs.writable && attrs.enumerable)
            }
        }
    }

    /// CreateGlobalVarBinding (ECMA-262 §9.1.1.4.16). Its `deletable` argument
    /// is true for the `var`s and functions of any eval whose code is not
    /// strict, direct or indirect (§19.2.1.4; §19.2.1.1 steps 13, 14 and 19
    /// decide strictEval and the variable environment). Core code is always
    /// strict, so its evals create no global bindings, and neither this nor the
    /// function form below takes the argument.
    fn create_global_var_binding(&mut self, name: StringId) {
        if self.own_global_attrs(name).is_none() {
            // Does nothing if the object is not extensible: step 5 asks for it.
            let value = PropertyValue::Data(JsValue::Undefined);
            self.define_global_property(name, value, PropertyAttrs::GLOBAL_BINDING);
        }
    }

    /// CreateGlobalFunctionBinding (ECMA-262 §9.1.1.4.17), after
    /// [`Self::can_declare_global_function`] answered true. The property of
    /// step 5, which keeps its attributes, then has the ones that step 4 gives,
    /// so both write one complete property. It holds the value then, and the
    /// Set of step 7 could not be observed.
    fn create_global_function_binding(
        &mut self,
        name: StringId,
        function: JsValue,
    ) -> Result<(), VmError> {
        let value = PropertyValue::Data(function);
        self.define_own_property_or_throw(
            self.global_object,
            PropertyKey::String(name),
            Property::from_attrs(value, PropertyAttrs::GLOBAL_BINDING),
        )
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

    /// The message is VM-defined.
    #[cold]
    #[inline(never)]
    fn cannot_declare(&self, kind: &str, name: StringId) -> VmError {
        let name = self.strings.get_utf8(name);
        VmError::type_error(format!("Cannot declare global {kind} '{name}'"))
    }

    #[cold]
    #[inline(never)]
    fn global_not_defined(&self, name: StringId) -> VmError {
        VmError::reference_error(format!("{} is not defined", self.strings.get_utf8(name)))
    }
}
