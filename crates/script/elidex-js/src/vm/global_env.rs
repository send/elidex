//! Identifier operations on the Global Environment Record (ECMA-262 §9.1.1.4).
//!
//! It has two parts, and every operation on a name asks them in this order
//! (§9.1.1.4.1 HasBinding):
//! - the declarative record ([`GlobalDeclarativeRecord`]) has the top-level
//!   `let`, `const` and `class` of every script;
//! - the object record is the global object. Its own properties are the values
//!   of all other global names, a script's `var` and functions among them.
//!
//! An assignment resolves its name when its left side is evaluated, and keeps
//! the answer, a [`GlobalReference`], until the write. A binding of the
//! declarative record stays where it is. For a name that resolved in the object
//! record the write asks the declarative record again, as the base of the
//! reference is the whole environment (§9.1.1.4.5).

use hashbrown::HashMap;

use super::property_lookup::FoundProperty;
use super::shape::PropertyAttrs;
use super::value::{
    FuncId, JsValue, ObjectId, Property, PropertyKey, PropertyValue, StringId, VmError,
};
use super::VmInner;
use crate::bytecode::compiled::Constant;

/// One binding of a Declarative Environment Record (ECMA-262 §9.1.1.1) and its
/// three concrete methods. Nothing here is about the global environment: the
/// environments of modules keep their bindings in this type too, and those of the
/// closures are to (`#11-vm-declarative-environment-and-capture-representation`),
/// extended where they need more, and not in another one.
pub(super) struct DeclarativeBinding {
    /// `None` until the declaration has run.
    value: Option<JsValue>,
    mutable: bool,
}

/// Why a [`DeclarativeBinding`] does not give or take a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BindingRefusal {
    /// A ReferenceError.
    Uninitialized,
    /// A TypeError.
    Immutable,
}

impl DeclarativeBinding {
    /// CreateMutableBinding and CreateImmutableBinding (ECMA-262 §9.1.1.1.2 and
    /// §9.1.1.1.3).
    pub(super) fn uninitialized(mutable: bool) -> Self {
        Self {
            value: None,
            mutable,
        }
    }

    /// GetBindingValue (ECMA-262 §9.1.1.1.6) steps 2 and 3.
    #[inline]
    pub(super) fn get_value(&self) -> Result<JsValue, BindingRefusal> {
        self.value.ok_or(BindingRefusal::Uninitialized)
    }

    /// SetMutableBinding (ECMA-262 §9.1.1.1.5) steps 3 to 5, in both kinds of
    /// code: a `const` is a strict binding, so step 2 makes step 5 throw.
    #[inline]
    pub(super) fn set_mutable(&mut self, value: JsValue) -> Result<(), BindingRefusal> {
        if self.value.is_none() {
            return Err(BindingRefusal::Uninitialized);
        }
        if !self.mutable {
            return Err(BindingRefusal::Immutable);
        }
        self.value = Some(value);
        Ok(())
    }

    /// `++` or `--` (ECMA-262 §13.4.2.1 to §13.4.5.1) of a writable Number, which runs
    /// no script: the old value and the new one.  Otherwise `None`, and nothing is done.
    #[inline]
    pub(super) fn step_number(&mut self, increment: bool) -> Option<(f64, f64)> {
        let Ok(JsValue::Number(old)) = self.get_value() else {
            return None;
        };
        let new = if increment { old + 1.0 } else { old - 1.0 };
        self.set_mutable(JsValue::Number(new)).ok()?;
        Some((old, new))
    }

    /// InitializeBinding (ECMA-262 §9.1.1.1.4).
    pub(super) fn initialize(&mut self, value: JsValue) {
        debug_assert!(self.value.is_none(), "a declaration runs once");
        self.value = Some(value);
    }
}

/// What a global identifier resolved to (ECMA-262 §9.1.2.1
/// GetIdentifierReference).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GlobalReference {
    /// Neither record had the name.
    Unresolvable,
    /// The object record had it and the declarative record did not. The write
    /// asks the declarative record first all the same, which may have the name
    /// by then (ECMA-262 §9.1.1.4.5 steps 1 and 2).
    Object,
    /// The declarative record had it, at this position.
    Declarative(usize),
}

impl GlobalReference {
    /// The reference as the value that the operand stack holds between the two
    /// ends of an assignment. No script can read it.
    #[inline]
    #[allow(clippy::cast_precision_loss)] // a position is far below 2^53
    pub(super) fn to_stack_value(self) -> JsValue {
        JsValue::Number(match self {
            Self::Unresolvable => 0.0,
            Self::Object => 1.0,
            Self::Declarative(position) => position as f64 + 2.0,
        })
    }

    /// The reference that [`Self::to_stack_value`] made `value` from.
    #[inline]
    pub(super) fn from_stack_value(value: JsValue) -> Option<Self> {
        let JsValue::Number(number) = value else {
            return None;
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = number as usize;
        #[allow(clippy::cast_precision_loss, clippy::float_cmp)]
        let exact = whole as f64 == number;
        exact.then(|| match whole {
            0 => Self::Unresolvable,
            1 => Self::Object,
            _ => Self::Declarative(whole - 2),
        })
    }
}

/// The declarative record of the global environment. Bindings are never removed
/// and the `Vec` never shrinks, so a position, once given, names the same
/// binding for the life of the VM; the inline caches keep positions.
#[derive(Default)]
pub(super) struct GlobalDeclarativeRecord {
    /// Hashes the number of an interned name, as `PropertyDictionary` does.
    positions: HashMap<StringId, usize>,
    bindings: Vec<DeclarativeBinding>,
}

impl GlobalDeclarativeRecord {
    /// HasBinding (ECMA-262 §9.1.1.1.1), answered with the place.
    #[inline]
    pub(super) fn position(&self, name: StringId) -> Option<usize> {
        self.positions.get(&name).copied()
    }

    fn at(&self, position: usize) -> &DeclarativeBinding {
        &self.bindings[position]
    }

    #[inline]
    pub(super) fn at_mut(&mut self, position: usize) -> &mut DeclarativeBinding {
        &mut self.bindings[position]
    }

    /// CreateMutableBinding and CreateImmutableBinding (ECMA-262 §9.1.1.1.2 and
    /// §9.1.1.1.3) of a name that the record does not have.
    fn create(&mut self, name: StringId, mutable: bool) {
        let previous = self.positions.insert(name, self.bindings.len());
        debug_assert!(previous.is_none(), "step 3.a refuses a second one");
        self.bindings
            .push(DeclarativeBinding::uninitialized(mutable));
    }

    /// The value of an initialized binding.
    pub(super) fn initialized(&self, name: StringId) -> Option<JsValue> {
        self.at(self.position(name)?).value
    }

    /// The values of the initialized bindings, for the collector.
    pub(super) fn values(&self) -> impl Iterator<Item = JsValue> + '_ {
        self.bindings.iter().filter_map(|binding| binding.value)
    }
}

impl VmInner {
    /// The value of an own data property of the global object. `None` for an
    /// accessor, an inherited name and an absent one; runs no script.
    #[inline]
    pub(super) fn own_global_data(&self, name: StringId) -> Option<JsValue> {
        self.own_data(self.global_object, name)
    }

    /// The value of an own data property of `id`. `None` for an accessor, an
    /// inherited name and an absent one; runs no script.
    #[inline]
    pub(super) fn own_data(&self, id: ObjectId, name: StringId) -> Option<JsValue> {
        let object = self.objects[id.0 as usize].as_ref()?;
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
    /// GetBindingValue (§9.1.1.4.6). For the object record that is
    /// §9.1.1.2.6, whose step 2 looks for the property again; here it is the
    /// same lookup, as no script runs in between.
    ///
    /// `cache` is the inline cache of the place in the code. It records where
    /// the binding is, before a getter can run.
    pub(super) fn get_global_binding(
        &mut self,
        name: StringId,
        cache: (FuncId, usize),
    ) -> Result<JsValue, VmError> {
        if let Some(position) = self.global_declarative.position(name) {
            self.fill_declarative_ic(position, cache.0, cache.1);
            return self.declarative_value(position, name);
        }
        let global = self.global_object;
        let found = self
            .locate_property(global, PropertyKey::String(name))?
            .ok_or_else(|| self.global_not_defined(name))?;
        self.ic_get_found(cache.0, cache.1, global, &found)
    }

    /// HasProperty of the object record: where the property that `name` refers
    /// to is, own or inherited. It reads no value.
    pub(super) fn locate_in_object_record(
        &mut self,
        name: StringId,
    ) -> Result<Option<FoundProperty<()>>, VmError> {
        self.locate_present(self.global_object, PropertyKey::String(name))
    }

    /// GetBindingValue of the declarative record.
    fn declarative_value(&self, position: usize, name: StringId) -> Result<JsValue, VmError> {
        let value = self.global_declarative.at(position).get_value();
        value.map_err(|refusal| self.binding_refused(refusal, name))
    }

    /// SetMutableBinding of the declarative record.
    pub(super) fn set_declarative_value(
        &mut self,
        position: usize,
        name: StringId,
        value: JsValue,
    ) -> Result<(), VmError> {
        let written = self.global_declarative.at_mut(position).set_mutable(value);
        written.map_err(|refusal| self.binding_refused(refusal, name))
    }

    /// The value of a global identifier at a place without a cache to fill, or
    /// `None` if nothing binds it.
    #[inline]
    fn global_value(&mut self, name: StringId) -> Result<Option<JsValue>, VmError> {
        if let Some(position) = self.global_declarative.position(name) {
            return self.declarative_value(position, name).map(Some);
        }
        match self.own_global_data(name) {
            Some(value) => Ok(Some(value)),
            None => self.find_global_binding(name),
        }
    }

    /// `typeof` of a global identifier (ECMA-262 §13.5.3.1): step 2.a answers
    /// `"undefined"` for a name that does not resolve, so that case is
    /// `undefined` here; step 3 is GetValue, which runs a getter and passes on
    /// what it throws, and throws for an uninitialized binding.
    #[inline]
    pub(super) fn typeof_global_binding(&mut self, name: StringId) -> Result<JsValue, VmError> {
        Ok(self.global_value(name)?.unwrap_or(JsValue::Undefined))
    }

    /// ResolveBinding (ECMA-262 §9.4.2) of a global identifier: the
    /// declarative record, then HasProperty of the global object. A name that
    /// nothing binds is not an error here. Runs no script.
    ///
    /// The second value is the place of the property that the object record
    /// answered with, for a caller that caches it.
    pub(super) fn resolve_global_binding(
        &mut self,
        name: StringId,
    ) -> Result<(GlobalReference, Option<FoundProperty<()>>), VmError> {
        if let Some(position) = self.global_declarative.position(name) {
            return Ok((GlobalReference::Declarative(position), None));
        }
        Ok(match self.locate_in_object_record(name)? {
            Some(place) => (GlobalReference::Object, Some(place)),
            None => (GlobalReference::Unresolvable, None),
        })
    }

    /// PutValue (ECMA-262 §6.2.5.6) through a reference to a global identifier.
    /// Step 2.a throws a ReferenceError when no binding was found (strict
    /// code); step 6 is SetMutableBinding of the Global Environment Record
    /// (§9.1.1.4.5): the declarative record's if that has the name now (steps 1
    /// and 2), else the object record's (steps 3 and 4). The latter is
    /// §9.1.1.2.5, which asks for the property again (steps 2 and 3) and then
    /// does Set with `throw` true.
    ///
    /// `cache` is the inline cache of the place in the code. Here it records
    /// only an own data property of the global object whose name the
    /// declarative record does not have, before a setter can run.
    pub(super) fn set_global_binding(
        &mut self,
        name: StringId,
        reference: GlobalReference,
        value: JsValue,
        cache: (FuncId, usize),
    ) -> Result<(), VmError> {
        match reference {
            GlobalReference::Unresolvable => Err(self.global_not_assignable(name)),
            GlobalReference::Declarative(position) => {
                self.set_declarative_value(position, name, value)
            }
            GlobalReference::Object => {
                if let Some(position) = self.global_declarative.position(name) {
                    return self.set_declarative_value(position, name, value);
                }
                let global = self.global_object;
                let place = self
                    .locate_in_object_record(name)?
                    .ok_or_else(|| self.global_not_assignable(name))?;
                self.cache_own_global_data(&place, cache);
                self.set_property_val(JsValue::Object(global), name, value)
            }
        }
    }

    /// Record in the inline cache the place of a property of the global object
    /// that was found, if it is an own data property. The descriptor that is
    /// stored there is asked, not the result of the walk:
    /// `PropertyResult::Data` stands for an accessor without a getter too.
    pub(super) fn cache_own_global_data(
        &mut self,
        found: &FoundProperty<()>,
        cache: (FuncId, usize),
    ) {
        let (0, Some(Ok(slot))) = (found.hops, found.position.map(u16::try_from)) else {
            return;
        };
        let global = self.global_object;
        let stored = self.get_object(global).storage.value_at(slot);
        if matches!(stored, PropertyValue::Data(_)) {
            self.fill_get_prop_ic(global, found, cache.0, cache.1);
        }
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
        let (reference, _) = self.resolve_global_binding(name)?;
        let value = match reference {
            GlobalReference::Declarative(position) => self.declarative_value(position, name)?,
            _ => self
                .global_value(name)?
                .ok_or_else(|| self.global_not_defined(name))?,
        };
        let (old, new) = self.update_numeric(value, increment)?;
        if let GlobalReference::Declarative(position) = reference {
            self.fill_declarative_ic(position, cache.0, cache.1);
        }
        self.set_global_binding(name, reference, new, cache)?;
        Ok(if prefix { new } else { old })
    }

    /// InitializeBinding (ECMA-262 §9.1.1.4.4) step 2: the declaration of a
    /// top-level `let`, `const` or `class` has its value. Steps 3 to 5 are for a
    /// binding of the object record, which no declaration initializes here.
    pub(super) fn initialize_global_binding(
        &mut self,
        name: StringId,
        value: JsValue,
    ) -> Result<(), VmError> {
        let position = self.global_declarative.position(name);
        let position = position.ok_or_else(|| VmError::internal("no binding to initialize"))?;
        self.global_declarative.at_mut(position).initialize(value);
        Ok(())
    }

    /// GlobalDeclarationInstantiation (ECMA-262 §16.1.7) for the names of the
    /// constant `table`, whose function objects are the top of the stack; pops
    /// them. Every check comes before the first binding, so a script that is
    /// refused leaves nothing behind.
    ///
    /// Step 12 is for code that is not strict:
    /// `#11-vm-legacy-web-compat-forms`.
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
        let lexical: Vec<(StringId, bool)> = declarations
            .lexical
            .iter()
            .map(|(name, constant)| (strings.intern_utf16(name), *constant))
            .collect();

        // Step 3.
        for &(name, _) in &lexical {
            if self.has_lexical_declaration(name) || self.has_restricted_global_property(name) {
                return Err(self.already_declared(name));
            }
        }
        // Step 4.
        for &name in functions.iter().chain(&vars) {
            if self.has_lexical_declaration(name) {
                return Err(self.already_declared(name));
            }
        }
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

        let first = self
            .stack
            .len()
            .checked_sub(functions.len())
            .ok_or_else(|| VmError::internal("global function objects missing"))?;
        // Step 15.
        if !lexical.is_empty() {
            for (name, constant) in lexical {
                self.global_declarative.create(name, !constant);
            }
            self.forget_cached_global_properties();
        }
        // Step 16.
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

    /// Make every place in the code that has cached a property of the global
    /// object look its name up again.
    ///
    /// A new binding of the declarative record hides the property of its name,
    /// and moves no property, so the caches would go on answering with it.
    /// Taking the layout number away here costs the caches one miss per script
    /// that declares such a name, and leaves nothing to compare at each hit.
    fn forget_cached_global_properties(&mut self) {
        self.convert_to_dictionary(self.global_object)
            .forget_layout();
    }

    /// HasLexicalDeclaration (ECMA-262 §9.1.1.4.12).
    fn has_lexical_declaration(&self, name: StringId) -> bool {
        self.global_declarative.position(name).is_some()
    }

    /// HasRestrictedGlobalProperty (ECMA-262 §9.1.1.4.13).
    fn has_restricted_global_property(&self, name: StringId) -> bool {
        self.own_global_attrs(name)
            .is_some_and(|attrs| !attrs.configurable)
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
    /// decide strictEval and the variable environment). The bindings of an eval
    /// that is not strict are `#11-vm-legacy-sloppy-eval-declarations`, so
    /// neither this nor the function form below takes the argument.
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

    /// The names of the object record that the fast path leaves: an own
    /// accessor, an inherited property (HasBinding, §9.1.1.2.1 step 2, asks the
    /// prototype chain too), or `None`. The lookup result is copied out before a
    /// getter runs, so the getter may change or delete the property.
    #[inline(never)]
    fn find_global_binding(&mut self, name: StringId) -> Result<Option<JsValue>, VmError> {
        let global = self.global_object;
        match self.lookup_property(global, PropertyKey::String(name))? {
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

    /// The message is VM-defined.
    #[cold]
    #[inline(never)]
    fn already_declared(&self, name: StringId) -> VmError {
        let name = self.strings.get_utf8(name);
        VmError::syntax_error(format!("'{name}' has already been declared"))
    }

    /// The messages are VM-defined.
    #[cold]
    #[inline(never)]
    pub(super) fn binding_refused(&self, refusal: BindingRefusal, name: StringId) -> VmError {
        let name = self.strings.get_utf8(name);
        match refusal {
            BindingRefusal::Uninitialized => {
                VmError::reference_error(format!("Cannot access '{name}' before initialization"))
            }
            BindingRefusal::Immutable => {
                VmError::type_error(format!("Assignment to constant variable '{name}'"))
            }
        }
    }

    /// A read of a name that nothing binds. The message is VM-defined.
    #[cold]
    #[inline(never)]
    fn global_not_defined(&self, name: StringId) -> VmError {
        VmError::reference_error(format!("{} is not defined", self.strings.get_utf8(name)))
    }

    /// A write to a name that nothing binds. The message is VM-defined, and
    /// differs from that of a read so that the two can be told apart in a log.
    #[cold]
    #[inline(never)]
    fn global_not_assignable(&self, name: StringId) -> VmError {
        let name = self.strings.get_utf8(name);
        VmError::reference_error(format!("Assignment to undeclared variable '{name}'"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_names_the_same_binding_for_good() {
        let mut record = GlobalDeclarativeRecord::default();
        for i in 0..3000 {
            record.create(StringId(i), i % 2 == 0);
            let position = record.position(StringId(i)).unwrap();
            record
                .at_mut(position)
                .initialize(JsValue::Number(f64::from(i)));
            if i % 100 == 99 {
                for j in 0..=i {
                    assert_eq!(record.position(StringId(j)), Some(j as usize));
                    let value = JsValue::Number(f64::from(j));
                    assert_eq!(record.at(j as usize).get_value(), Ok(value));
                }
            }
        }
        assert_eq!(record.position(StringId(3000)), None);
        assert_eq!(record.values().count(), 3000);
    }

    #[test]
    fn a_reference_survives_the_stack() {
        for reference in [
            GlobalReference::Unresolvable,
            GlobalReference::Object,
            GlobalReference::Declarative(0),
            GlobalReference::Declarative(1),
            GlobalReference::Declarative(usize::from(u16::MAX) + 1),
            GlobalReference::Declarative(u32::MAX as usize + 1),
        ] {
            let value = reference.to_stack_value();
            assert_eq!(GlobalReference::from_stack_value(value), Some(reference));
        }
        for value in [
            JsValue::Undefined,
            JsValue::Number(-1.0),
            JsValue::Number(0.5),
            JsValue::Number(f64::NAN),
        ] {
            assert_eq!(GlobalReference::from_stack_value(value), None, "{value:?}");
        }
    }

    /// The uninitialized check of SetMutableBinding comes before the other.
    #[test]
    fn a_binding_refuses_in_the_order_of_the_steps() {
        let value = JsValue::Number(1.0);
        for mutable in [true, false] {
            let mut binding = DeclarativeBinding {
                value: None,
                mutable,
            };
            assert_eq!(binding.get_value(), Err(BindingRefusal::Uninitialized));
            assert_eq!(
                binding.set_mutable(value),
                Err(BindingRefusal::Uninitialized)
            );
            binding.initialize(JsValue::Undefined);
            assert_eq!(binding.get_value(), Ok(JsValue::Undefined));
            let expected = if mutable {
                Ok(())
            } else {
                Err(BindingRefusal::Immutable)
            };
            assert_eq!(binding.set_mutable(value), expected);
            let kept = if mutable { value } else { JsValue::Undefined };
            assert_eq!(binding.get_value(), Ok(kept));
        }
    }
}
