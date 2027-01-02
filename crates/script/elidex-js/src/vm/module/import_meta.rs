//! `import.meta` (ECMA-262 §13.3.12.1): one object for each module, made at the
//! first evaluation.
//!
//! HostFinalizeImportMeta (§13.3.12.1.2) does nothing by default, and the loader
//! has no method for it.

use super::super::shape;
use super::super::value::{JsValue, Object, ObjectKind, PropertyKey, PropertyStorage, VmError};
use super::super::VmInner;
use super::{ImportMetaValue, ModuleId};

impl VmInner {
    // Not inlined, as the bodies of the instructions on a slot.
    #[inline(never)]
    pub(in crate::vm) fn op_import_meta(&mut self, entry_depth: usize) -> Result<(), VmError> {
        match self.push_import_meta(self.running_module()?) {
            Ok(()) => Ok(()),
            Err(error) => self.throw_error(error, entry_depth),
        }
    }

    /// Push the `import.meta` of a module (ECMA-262 §13.3.12.1 steps 2 to 6).
    ///
    /// The host is asked (step 4.b) before the object is made (step 4.a): nothing
    /// sees the object between the two, so it needs no root over the call.
    fn push_import_meta(&mut self, module: ModuleId) -> Result<(), VmError> {
        if let Some(object) = self.modules.record(module).import_meta {
            self.stack.push(JsValue::Object(object));
            return Ok(());
        }
        // Nothing borrows from the VM while the loader runs.
        let properties = self
            .modules
            .loader
            .clone()
            .map_or_else(Vec::new, |loader| loader.import_meta_properties(module));
        let mut entries = Vec::with_capacity(properties.len());
        for property in properties {
            let key = self.intern_name(&utf16(&property.key))?;
            let value = match property.value {
                ImportMetaValue::String(text) => JsValue::String(self.intern_name(&utf16(&text))?),
                ImportMetaValue::Value(value) => value,
            };
            entries.push((PropertyKey::String(key), value));
        }
        let object = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: None,
            extensible: true,
        });
        // The result, and the root of the object until the record has it.
        self.stack.push(JsValue::Object(object));
        for (key, value) in entries {
            // Step 4.c.  The object is ordinary and extensible.
            let created = self.create_data_property(object, key, value)?;
            debug_assert!(created, "a new object refuses no property");
        }
        self.modules.record_mut(module).import_meta = Some(object);
        Ok(())
    }
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}
