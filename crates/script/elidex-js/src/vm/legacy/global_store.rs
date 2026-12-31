//! The write of a plain `=` to a global name in code that is not strict.

use super::super::dispatch_helpers::GlobalStore;
use super::super::global_env::GlobalReference;
use super::super::value::{FuncId, JsValue, StringId, VmError};
use super::super::VmInner;

impl VmInner {
    /// `Op::LegacySetGlobalRef` — `[reference value -- value]`: PutValue
    /// (ECMA-262 §6.2.5.6) of a reference that is not strict.
    #[inline]
    pub(in crate::vm) fn legacy_set_global_ref(
        &mut self,
        func_id: FuncId,
        store: GlobalStore,
    ) -> Result<(), VmError> {
        let value = store.value;
        self.legacy_put_global(func_id, store)?;
        self.pop()?;
        self.pop()?;
        self.stack.push(value);
        Ok(())
    }

    /// The cached write, else the write by name.
    fn legacy_put_global(&mut self, func_id: FuncId, store: GlobalStore) -> Result<(), VmError> {
        let GlobalStore {
            name_idx,
            ic_idx,
            reference,
            value,
        } = store;
        if self.write_cached_global(func_id, ic_idx, reference, value) {
            return Ok(());
        }
        let name = self.constant_to_string_id(func_id, name_idx)?;
        self.legacy_set_global_binding(name, reference, value, (func_id, ic_idx))
    }

    /// The counterpart of `set_global_binding`. An unresolvable reference is a
    /// Set on the global object (§6.2.5.6 steps 2.b to 2.d), without a question
    /// to the declarative record. A reference of the object record is written
    /// to the declarative binding of the name if there is one by now (§9.1.1.4.5
    /// step 2), else to the global object whether or not the property is still
    /// there (§9.1.1.2.5). Set has `throw` false, so a refused write is silent.
    fn legacy_set_global_binding(
        &mut self,
        name: StringId,
        reference: GlobalReference,
        value: JsValue,
        cache: (FuncId, usize),
    ) -> Result<(), VmError> {
        let binding = match reference {
            GlobalReference::Declarative(position) => Some(position),
            GlobalReference::Object => {
                let position = self.global_declarative.position(name);
                if position.is_none() {
                    if let Some(found) = self.locate_in_object_record(name) {
                        self.cache_own_global_data(&found.place, cache);
                    }
                }
                position
            }
            GlobalReference::Unresolvable => None,
        };
        match binding {
            Some(position) => self.set_declarative_value(position, name, value),
            None => self.set_named::<false>(JsValue::Object(self.global_object), name, value),
        }
    }
}
