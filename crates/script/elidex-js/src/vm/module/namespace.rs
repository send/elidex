//! Module namespace exotic objects (ECMA-262 §10.4.6), GetExportedNames
//! (§16.2.1.7.2.1) and GetModuleNamespace (§16.2.1.13).

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use super::super::array_index::OwnKey;
use super::super::coerce_format::write_number_es;
use super::super::exotic_define::{Definition, Descriptor};
use super::super::shape::{PropertyAttrs, ROOT_SHAPE};
use super::super::value::{
    same_value, JsValue, Object, ObjectId, ObjectKind, Property, PropertyKey, PropertyStorage,
    PropertyValue, StringId, VmError,
};
use super::super::VmInner;
use super::exports::Resolution;
use super::{broken, ModuleId, Modules};

/// The slots of a module namespace exotic object.  The names and what they
/// mean do not change; a value is read from its binding each time.
pub struct ModuleNamespace {
    /// The `[[Module]]` slot.
    pub(in crate::vm) module: ModuleId,
    /// The `[[Exports]]` slot, in code unit order.
    names: Box<[StringId]>,
    /// What each name means, in the order of the string ids.
    targets: Box<[(StringId, NamespaceTarget)]>,
}

/// What an export name of a namespace means (§10.4.6.8 steps 5 to 9).
#[derive(Clone, Copy)]
pub(in crate::vm) enum NamespaceTarget {
    Binding { module: ModuleId, slot: u16 },
    Namespace(ModuleId),
}

impl ModuleNamespace {
    /// A namespace without exports, for a test that asks only about the kind.
    #[cfg(all(test, feature = "engine"))]
    pub(in crate::vm) fn without_exports(module: ModuleId) -> Self {
        Self {
            module,
            names: Box::new([]),
            targets: Box::new([]),
        }
    }

    /// What `name` means, if it is an export.
    pub(in crate::vm) fn export(&self, name: StringId) -> Option<NamespaceTarget> {
        let at = self.targets.binary_search_by_key(&name.0, |(id, _)| id.0);
        at.ok().map(|at| self.targets[at].1)
    }
}

// ── GetExportedNames, GetModuleNamespace ───────────────────────────

/// Who says an export name itself.
enum Exporter {
    One(ModuleId),
    Several,
}

impl Modules {
    /// ECMA-262 §16.2.1.7.2.1 GetExportedNames as a loop, with the module that
    /// says each name itself.  An own name of `root` wins over a star's.
    fn exported_names(
        &self,
        root: ModuleId,
        default: StringId,
    ) -> Result<HashMap<StringId, Exporter>, VmError> {
        let mut names = HashMap::new();
        // The export star set.  `root` is visited first.
        let mut visited = HashSet::from([root]);
        let mut waiting = vec![root];
        while let Some(module) = waiting.pop() {
            let record = self.record(module);
            for &name in record.exports.keys() {
                // Step 8.d.i: a star does not give `default`.
                if module != root && name == default {
                    continue;
                }
                match names.entry(name) {
                    Entry::Vacant(entry) => {
                        entry.insert(Exporter::One(module));
                    }
                    Entry::Occupied(mut entry) => {
                        if !matches!(*entry.get(), Exporter::One(first) if first == root) {
                            entry.insert(Exporter::Several);
                        }
                    }
                }
            }
            for &request in &record.stars {
                let imported = self.imported_module(module, request)?;
                if visited.insert(imported) {
                    waiting.push(imported);
                }
            }
        }
        Ok(names)
    }
}

impl VmInner {
    /// ECMA-262 §16.2.1.13 GetModuleNamespace.
    ///
    /// The namespaces that the new one leads to are made with it, so a read of
    /// one inside another makes nothing.
    pub(in crate::vm) fn get_module_namespace(
        &mut self,
        module: ModuleId,
    ) -> Result<ObjectId, VmError> {
        if let Some(namespace) = self.modules.record(module).namespace {
            return Ok(namespace);
        }
        let namespaces = self.namespace_exports(module)?;
        let tag = PropertyKey::Symbol(self.well_known_symbols.to_string_tag);
        let tag_value = PropertyValue::Data(JsValue::String(self.well_known.module_tag));
        let fixed = PropertyAttrs {
            writable: false,
            enumerable: false,
            configurable: false,
            is_accessor: false,
        };
        let mut scope = self.push_stack_scope();
        let mut made = Vec::with_capacity(namespaces.len());
        for namespace in namespaces {
            let module = namespace.module;
            let bytes = namespace.names.len() * std::mem::size_of::<StringId>()
                + namespace.targets.len() * std::mem::size_of::<(StringId, NamespaceTarget)>();
            let id = scope.alloc_object(Object {
                kind: ObjectKind::ModuleNamespace(Box::new(namespace)),
                storage: PropertyStorage::shaped(ROOT_SHAPE),
                prototype: None,
                extensible: false,
            });
            scope.stack.push(JsValue::Object(id));
            scope.define_shaped_property(id, tag, tag_value, fixed);
            scope.gc_bytes_since_last = scope.gc_bytes_since_last.saturating_add(bytes);
            made.push((module, id));
        }
        // The records mark the objects from here on.
        for &(module, id) in &made {
            scope.modules.record_mut(module).namespace = Some(id);
        }
        Ok(made[0].1)
    }

    /// The slots of the namespace of `root`, first, and of each namespace that
    /// it leads to and that is not made yet (§16.2.1.13 step 3).
    fn namespace_exports(&mut self, root: ModuleId) -> Result<Vec<ModuleNamespace>, VmError> {
        let default = self.well_known.default_str;
        let mut modules = vec![root];
        let mut listed = HashSet::from([root]);
        let mut namespaces = Vec::new();
        while let Some(&module) = modules.get(namespaces.len()) {
            let exported = self.modules.exported_names(module, default)?;
            let mut targets = Vec::with_capacity(exported.len());
            for (name, exporter) in exported {
                let from = match exporter {
                    Exporter::One(one) => one,
                    Exporter::Several => module,
                };
                let target = match self.resolve_export(from, name)? {
                    Resolution::Binding { module, slot } => {
                        NamespaceTarget::Binding { module, slot }
                    }
                    Resolution::Namespace(inner) => {
                        if self.modules.record(inner).namespace.is_none() && listed.insert(inner) {
                            modules.push(inner);
                        }
                        NamespaceTarget::Namespace(inner)
                    }
                    // Step 3.c.ii.
                    Resolution::Null | Resolution::Ambiguous => continue,
                };
                targets.push((name, target));
            }
            targets.sort_unstable_by_key(|(name, _)| name.0);
            let mut names: Box<[StringId]> = targets.iter().map(|&(name, _)| name).collect();
            // §10.4.6.12 step 6.
            names.sort_unstable_by(|&a, &b| self.strings.get(a).cmp(self.strings.get(b)));
            namespaces.push(ModuleNamespace {
                module,
                names,
                targets: targets.into(),
            });
        }
        Ok(namespaces)
    }
}

// ── The internal methods ───────────────────────────────────────────
// Each answers for a string; a Symbol is an ordinary property of the storage.

impl VmInner {
    /// What `name` means in the namespace `id`, if it is an export.
    pub(in crate::vm) fn namespace_export(
        &self,
        id: ObjectId,
        name: StringId,
    ) -> Option<NamespaceTarget> {
        match &self.get_object(id).kind {
            ObjectKind::ModuleNamespace(namespace) => namespace.export(name),
            _ => None,
        }
    }

    /// §10.4.6.8 steps 9 to 12.
    fn export_value(&self, target: NamespaceTarget) -> Result<JsValue, VmError> {
        match target {
            NamespaceTarget::Binding { module, slot } => self.module_binding(module, slot),
            NamespaceTarget::Namespace(module) => {
                let namespace = self.modules.record(module).namespace;
                let namespace = namespace.ok_or_else(|| broken("an inner namespace is made"))?;
                Ok(JsValue::Object(namespace))
            }
        }
    }

    /// §10.4.6.8 `[[Get]]` of a string.  `None` for a name that is no export.
    pub(in crate::vm) fn namespace_get(
        &self,
        id: ObjectId,
        name: StringId,
    ) -> Result<Option<JsValue>, VmError> {
        let target = self.namespace_export(id, name);
        target.map(|target| self.export_value(target)).transpose()
    }

    /// [`Self::namespace_get`] for a key that is not converted.  A Number that
    /// is no export leaves the string pool as it is.
    pub(in crate::vm) fn namespace_get_element(
        &mut self,
        id: ObjectId,
        key: JsValue,
    ) -> Result<Option<JsValue>, VmError> {
        let name = match key {
            JsValue::String(name) => Some(name),
            JsValue::Number(n) if n.is_finite() => {
                let mut text = String::with_capacity(24);
                write_number_es(n, &mut text);
                self.strings.lookup(&text)
            }
            JsValue::Number(_) => match self.to_property_key(key)? {
                PropertyKey::String(name) => Some(name),
                PropertyKey::Symbol(_) => None,
            },
            _ => None,
        };
        match name {
            Some(name) => self.namespace_get(id, name),
            None => Ok(None),
        }
    }

    /// §10.4.6.5 `[[GetOwnProperty]]` of a string.
    pub(in crate::vm) fn namespace_own_property(
        &self,
        id: ObjectId,
        name: StringId,
    ) -> Result<Option<Property>, VmError> {
        let value = self.namespace_get(id, name)?;
        Ok(value.map(|value| Property {
            configurable: false,
            ..Property::data(value)
        }))
    }

    /// §10.4.6.11 `[[OwnPropertyKeys]]`.
    pub(in crate::vm) fn namespace_keys(&self, id: ObjectId) -> Vec<OwnKey> {
        let object = self.get_object(id);
        let ObjectKind::ModuleNamespace(namespace) = &object.kind else {
            return Vec::new();
        };
        let names = namespace
            .names
            .iter()
            .map(|&name| PropertyKey::String(name));
        let symbols = object.storage.iter_keys(&self.shapes).map(|(key, _)| key);
        names.chain(symbols).map(OwnKey::Named).collect()
    }

    /// §10.4.6.6 `[[DefineOwnProperty]]` of a string.  The value is read first
    /// (step 2), so a binding without one throws whatever the descriptor is.
    pub(in crate::vm) fn namespace_define(
        &self,
        id: ObjectId,
        name: StringId,
        desc: &Descriptor,
    ) -> Result<Definition, VmError> {
        let current = self.namespace_get(id, name)?;
        let accepted = current.is_some_and(|current| {
            desc.configurable != Some(true)
                && desc.enumerable != Some(false)
                && desc.get.is_none()
                && desc.set.is_none()
                && desc.writable != Some(false)
                && desc.value.is_none_or(|value| same_value(value, current))
        });
        Ok(if accepted {
            Definition::Accepted
        } else {
            Definition::Refused("Cannot redefine a property of a module namespace")
        })
    }
}
