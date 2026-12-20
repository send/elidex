//! Own-property reads for ordinary storage and dense Array elements.
//! ECMA-262 §10.1.5.1 and §10.1.11.1. A stored descriptor takes precedence
//! over an overlapping dense slot until Array writes have a single owner.

use super::coerce_format::parse_array_index_u32;
use super::object_kind::ElementIntegrity;
use super::value::{JsValue, ObjectId, ObjectKind, Property, PropertyKey, VmError};
use super::VmInner;

fn dense(vm: &VmInner, id: ObjectId) -> &[JsValue] {
    match &vm.get_object(id).kind {
        ObjectKind::Array { elements, .. } => elements,
        _ => &[],
    }
}

fn dense_property(vm: &VmInner, id: ObjectId, index: usize) -> Option<Property> {
    let ObjectKind::Array {
        elements,
        element_integrity,
        ..
    } = &vm.get_object(id).kind
    else {
        return None;
    };
    let value = *elements.get(index)?;
    if value.is_empty() {
        return None;
    }
    let mut property = Property::data(value);
    property.configurable = *element_integrity == ElementIntegrity::Ordinary;
    property.writable = *element_integrity != ElementIntegrity::Frozen;
    Some(property)
}

pub(super) fn own_property(vm: &VmInner, id: ObjectId, key: PropertyKey) -> Option<Property> {
    if let Some((slot, attrs)) = vm.get_object(id).storage.get(key, &vm.shapes) {
        return Some(Property::from_attrs(*slot, attrs));
    }
    let PropertyKey::String(sid) = key else {
        return None;
    };
    dense_property(vm, id, parse_array_index_u32(vm.strings.get(sid))? as usize)
}

/// Keep dense indices numeric until a caller needs an observable property name.
#[derive(Clone, Copy)]
pub(super) enum OwnKey {
    Dense(usize),
    Named(PropertyKey),
}

impl OwnKey {
    pub(super) fn as_value(self, vm: &mut VmInner, target: ObjectId) -> JsValue {
        if let Self::Dense(i) = self {
            if matches!(vm.get_object(target).kind, ObjectKind::Array { .. }) {
                return super::natives_array::index_to_number(i);
            }
        }
        match self.materialize(vm) {
            PropertyKey::String(s) => JsValue::String(s),
            PropertyKey::Symbol(s) => JsValue::Symbol(s),
        }
    }

    pub(super) fn materialize(self, vm: &mut VmInner) -> PropertyKey {
        match self {
            Self::Dense(i) => PropertyKey::String(vm.strings.intern(&i.to_string())),
            Self::Named(key) => key,
        }
    }

    pub(super) fn current(self, vm: &VmInner, id: ObjectId) -> Option<Property> {
        match self {
            Self::Named(key) => own_property(vm, id, key),
            Self::Dense(i)
                if matches!(
                    vm.get_object(id).kind,
                    ObjectKind::Array {
                        indexed_descriptors: 0,
                        ..
                    }
                ) =>
            {
                dense_property(vm, id, i)
            }
            Self::Dense(i) => match vm.strings.lookup(&i.to_string()) {
                Some(sid) => own_property(vm, id, PropertyKey::String(sid)),
                None => dense_property(vm, id, i),
            },
        }
    }

    /// Resolve the checked descriptor before any further script can run.
    /// Array Get through get_element still prefers stale dense data for
    /// redefined indices. Other exotic receivers keep their own Get hooks.
    pub(super) fn get(
        self,
        vm: &mut VmInner,
        id: ObjectId,
        prop: Property,
    ) -> Result<JsValue, VmError> {
        let source = JsValue::Object(id);
        match vm.get_object(id).kind {
            ObjectKind::Array { .. } | ObjectKind::Ordinary => vm.resolve_slot(prop.slot, source),
            _ => {
                let raw = self.as_value(vm, id);
                vm.get_element(source, raw)
            }
        }
    }
}

pub(super) struct OwnSnapshot {
    source: ObjectId,
    remaining: std::vec::IntoIter<OwnKey>,
}

impl OwnSnapshot {
    /// Array length is permanently non-enumerable and cannot become visible.
    /// Walk the dictionary once. Sort only stored index names, then merge
    /// with the already ordered vector, including non-enumerable shadows.
    pub(super) fn new(vm: &VmInner, source: ObjectId) -> Self {
        let mut indices = Vec::new();
        let mut names = Vec::new();
        let mut symbols = Vec::new();
        for (key, _) in vm.get_object(source).storage.iter_keys(&vm.shapes) {
            let item = OwnKey::Named(key);
            match key {
                PropertyKey::String(sid) => match parse_array_index_u32(vm.strings.get(sid)) {
                    Some(i) => indices.push((i as usize, item)),
                    None => names.push(item),
                },
                PropertyKey::Symbol(_) => symbols.push(item),
            }
        }
        indices.sort_unstable_by_key(|(i, _)| *i);
        let mut stored = indices.into_iter().peekable();
        let mut items = Vec::new();
        for (i, &value) in dense(vm, source).iter().enumerate() {
            if let Some((_, entry)) = stored.next_if(|(index, _)| *index == i) {
                items.push(entry);
            } else if !value.is_empty() {
                items.push(OwnKey::Dense(i));
            }
        }
        items.extend(stored.map(|(_, entry)| entry));
        items.extend(names);
        items.extend(symbols);
        Self {
            source,
            remaining: items.into_iter(),
        }
    }

    #[cfg(feature = "engine")]
    pub(super) fn into_keys(self) -> impl Iterator<Item = OwnKey> {
        self.remaining
    }

    pub(super) fn enumerable_strings(self, vm: &mut VmInner) -> Vec<super::value::StringId> {
        self.remaining
            .filter_map(|key| {
                let prop = key.current(vm, self.source)?;
                if !prop.enumerable {
                    return None;
                }
                match key.materialize(vm) {
                    PropertyKey::String(sid) => Some(sid),
                    PropertyKey::Symbol(_) => None,
                }
            })
            .collect()
    }

    /// The caller roots the source. Only keys survive across callbacks.
    pub(super) fn next_value(
        &mut self,
        vm: &mut VmInner,
        strings_only: bool,
    ) -> Result<Option<(OwnKey, JsValue)>, VmError> {
        for key in self.remaining.by_ref() {
            if strings_only && matches!(key, OwnKey::Named(PropertyKey::Symbol(_))) {
                continue;
            }
            let Some(prop) = key.current(vm, self.source) else {
                continue;
            };
            if !prop.enumerable {
                continue;
            }
            let value = key.get(vm, self.source, prop)?;
            return Ok(Some((key, value)));
        }
        Ok(None)
    }
}
