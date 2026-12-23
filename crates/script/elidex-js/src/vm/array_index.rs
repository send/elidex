//! Own-property reads for ordinary storage and dense Array elements.
//! ECMA-262 §10.1.5.1 and §10.1.11.1. A stored descriptor takes precedence
//! over an overlapping dense slot until Array writes have a single owner.

use super::coerce_format::parse_array_index_u32;
use super::object_kind::ElementIntegrity;
use super::value::{JsValue, ObjectId, ObjectKind, Property, PropertyKey, VmError};
use super::VmInner;

impl ObjectKind {
    pub(super) fn restrict_array_elements(&mut self, integrity: ElementIntegrity) {
        if let Self::Array {
            element_integrity, ..
        } = self
        {
            if *element_integrity != ElementIntegrity::Frozen {
                *element_integrity = integrity;
            }
        }
    }

    fn dense_slots(&self) -> Option<&[JsValue]> {
        match self {
            Self::Array { elements, .. } => Some(elements),
            _ => None,
        }
    }

    pub(super) fn has_dense_element(&self, index: usize) -> bool {
        self.dense_slots()
            .and_then(|slots| slots.get(index))
            .is_some_and(|v| !v.is_empty())
    }

    pub(super) fn dense_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.dense_slots()
            .unwrap_or_default()
            .iter()
            .enumerate()
            .filter_map(|(i, v)| (!v.is_empty()).then_some(i))
    }

    // Only internal argument arrays take this path. Transfer holes as undefined.
    pub(super) fn packed_arguments(&self) -> Option<impl ExactSizeIterator<Item = JsValue> + '_> {
        Some(
            self.dense_slots()?
                .iter()
                .copied()
                .map(JsValue::or_undefined),
        )
    }

    pub(super) fn has_configurable_elements(&self) -> bool {
        matches!(
            self,
            Self::Array {
                element_integrity: ElementIntegrity::Ordinary,
                ..
            }
        ) && self.dense_indices().next().is_some()
    }
}

fn dense(vm: &VmInner, id: ObjectId) -> &[JsValue] {
    vm.get_object(id).kind.dense_slots().unwrap_or_default()
}

impl VmInner {
    pub(super) fn note_index_descriptor(&mut self, obj_id: ObjectId, key: PropertyKey) {
        if self.array_index_key(obj_id, key).is_some() {
            if let ObjectKind::Array {
                indexed_descriptors,
                ..
            } = &mut self.get_object_mut(obj_id).kind
            {
                *indexed_descriptors += 1;
            }
        }
    }

    // An argument stays in its original slot until deletion or successful
    // promotion to a named descriptor. Empty slots never shadow that descriptor.
    pub(super) fn argument_slot_mut(
        &mut self,
        id: ObjectId,
        key: PropertyKey,
    ) -> Option<&mut JsValue> {
        let (ObjectKind::Arguments { .. }, PropertyKey::String(sid)) =
            (&self.get_object(id).kind, key)
        else {
            return None;
        };
        let i = parse_array_index_u32(self.strings.get(sid))? as usize;
        let ObjectKind::Arguments { values } = &mut self.get_object_mut(id).kind else {
            unreachable!()
        };
        values.get_mut(i).filter(|v| !v.is_empty())
    }
}

fn dense_property(vm: &mut VmInner, id: ObjectId, index: usize) -> Option<Property> {
    let property = match &vm.get_object(id).kind {
        ObjectKind::Array {
            elements,
            element_integrity,
            ..
        } => {
            let value = *elements.get(index)?;
            if value.is_empty() {
                return None;
            }
            let mut p = Property::data(value);
            p.configurable = *element_integrity == ElementIntegrity::Ordinary;
            p.writable = *element_integrity != ElementIntegrity::Frozen;
            p
        }
        ObjectKind::StringWrapper(s) => {
            let unit = *vm.strings.get(*s).get(index)?;
            let mut p = Property::data(JsValue::String(vm.strings.intern_utf16(&[unit])));
            p.configurable = false;
            p.writable = false;
            p
        }
        ObjectKind::Arguments { values } => {
            Property::data(*values.get(index).filter(|v| !v.is_empty())?)
        }
        #[cfg(feature = "engine")]
        ObjectKind::TypedArray {
            buffer_id,
            byte_offset,
            byte_length,
            element_kind,
        } => {
            let i = u32::try_from(index).ok()?;
            if i >= byte_length / u32::from(element_kind.bytes_per_element())
                || super::host::array_buffer::is_detached_buffer(vm, *buffer_id)
            {
                return None;
            }
            Property::data(super::host::typed_array::read_element_raw(
                vm,
                *buffer_id,
                *byte_offset,
                i,
                *element_kind,
            ))
        }
        _ => return None,
    };
    Some(property)
}

pub(super) fn own_property(vm: &mut VmInner, id: ObjectId, key: PropertyKey) -> Option<Property> {
    #[cfg(feature = "engine")]
    if vm.remote_window(id).is_some() {
        // Snapshot keys are drawn from window_keys, all non-enumerable.
        let value = vm.window_property(id, key).ok()??;
        return Some(Property {
            configurable: true,
            ..Property::builtin(value)
        });
    }
    if let Some((slot, attrs)) = vm.get_object(id).storage.get(key, &vm.shapes) {
        return Some(Property::from_attrs(*slot, attrs));
    }
    let PropertyKey::String(sid) = key else {
        return None;
    };
    dense_property(vm, id, parse_array_index_u32(vm.strings.get(sid))? as usize)
}

pub(super) enum Lookup {
    Found(Property),
    Missing,
    #[cfg(feature = "engine")]
    InvalidTypedIndex,
}

impl Lookup {
    pub(super) fn property(self) -> Option<Property> {
        if let Self::Found(p) = self {
            Some(p)
        } else {
            None
        }
    }
}

// §10.1.8.1 and §10.1.9.2 share the descriptor walk. Even if an
// index has never been interned, a prototype can supply a virtual slot.
pub(super) fn lookup(
    vm: &mut VmInner,
    current: Option<ObjectId>,
    index: usize,
    key: Option<PropertyKey>,
) -> Result<Lookup, VmError> {
    // Set must never invoke an indexed getter.
    walk(vm, current, index, key, |_, _| Ok(None))
}

pub(super) fn lookup_for_get(
    vm: &mut VmInner,
    receiver: ObjectId,
    index: usize,
    key: Option<PropertyKey>,
) -> Result<Option<Property>, VmError> {
    #[cfg(feature = "engine")]
    let host = |vm: &mut VmInner, id| {
        // lookup_element already checked the receiver itself.
        if id == receiver {
            return Ok(None);
        }
        let raw = match key {
            Some(PropertyKey::String(s)) => JsValue::String(s),
            _ => super::natives_array::index_to_number(index),
        };
        vm.try_host_property(id, raw).transpose()
    };
    #[cfg(not(feature = "engine"))]
    let host = |_: &mut VmInner, _| Ok::<_, VmError>(None);
    Ok(walk(vm, Some(receiver), index, key, host)?.property())
}

fn walk(
    vm: &mut VmInner,
    mut current: Option<ObjectId>,
    index: usize,
    key: Option<PropertyKey>,
    mut host: impl FnMut(&mut VmInner, ObjectId) -> Result<Option<JsValue>, VmError>,
) -> Result<Lookup, VmError> {
    for _ in 0..super::coerce::PROTO_CHAIN_LIMIT {
        let Some(id) = current else { break };
        // HTML §7.2.3. Restricted windows expose no indexed keys.
        #[cfg(feature = "engine")]
        if vm.remote_window(id).is_some() {
            return Err(vm.deny_window_access());
        }
        if let Some(value) = host(vm, id)? {
            return Ok(Lookup::Found(Property::data(value)));
        }
        let own = match key {
            Some(k) => own_property(vm, id, k),
            None => dense_property(vm, id, index),
        };
        if let Some(p) = own {
            return Ok(Lookup::Found(p));
        }
        #[cfg(feature = "engine")]
        if matches!(vm.get_object(id).kind, ObjectKind::TypedArray { .. }) {
            return Ok(Lookup::InvalidTypedIndex);
        }
        current = vm.get_object(id).prototype;
    }
    Ok(Lookup::Missing)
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

    /// Recheck support and visibility after any preceding callback (Web IDL §3.9.1).
    pub(super) fn current(
        self,
        vm: &mut VmInner,
        id: ObjectId,
    ) -> Result<Option<Property>, VmError> {
        #[cfg(feature = "engine")]
        if super::host::legacy_own::supports(&vm.get_object(id).kind) {
            if let Some(prop) = super::host::legacy_own::descriptor(vm, id, self)? {
                return Ok(Some(prop));
            }
        }
        Ok(self.ordinary(vm, id))
    }

    /// A snapshot position is only a hint. Key reordering, deletion or
    /// a different shape after a callback must fall back to a fresh lookup.
    #[inline]
    pub(super) fn shaped_at(self, vm: &VmInner, id: ObjectId, pos: usize) -> Option<Property> {
        let Self::Named(key) = self else { return None };
        let super::value::PropertyStorage::Shaped { shape, slots, .. } = &vm.get_object(id).storage
        else {
            return None;
        };
        let (stored, attrs) = vm.shapes[*shape as usize].ordered_entries.get(pos)?;
        (*stored == key).then(|| Property::from_attrs(slots[pos], *attrs))
    }

    #[inline]
    pub(super) fn ordinary(self, vm: &mut VmInner, id: ObjectId) -> Option<Property> {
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
    /// Other exotic receivers keep their own Get hooks.
    pub(super) fn get(
        self,
        vm: &mut VmInner,
        id: ObjectId,
        prop: Property,
    ) -> Result<JsValue, VmError> {
        let source = JsValue::Object(id);
        match vm.get_object(id).kind {
            ObjectKind::Array { .. } | ObjectKind::Ordinary => vm.resolve_slot(prop.slot, source),
            ref kind if kind.has_virtual_names() => vm.resolve_slot(prop.slot, source),
            _ => {
                let raw = self.as_value(vm, id);
                vm.get_element(source, raw)
            }
        }
    }
}

// The source kind is stable across script callbacks. Cache only the
// lookup strategy, never the result of a property read.
#[derive(Clone, Copy)]
enum KeySource {
    Ordinary,
    #[cfg(feature = "engine")]
    Legacy,
    Exotic,
}
impl KeySource {
    #[inline]
    fn descriptor(
        self,
        vm: &mut VmInner,
        id: ObjectId,
        key: OwnKey,
        pos: usize,
    ) -> Result<Option<Property>, VmError> {
        match self {
            #[cfg(feature = "engine")]
            Self::Legacy => key.current(vm, id),
            _ => Ok(key.shaped_at(vm, id, pos).or_else(|| key.ordinary(vm, id))),
        }
    }
}

pub(super) struct OwnSnapshot {
    strategy: KeySource,
    position: usize,
    source: ObjectId,
    remaining: std::vec::IntoIter<OwnKey>,
}

impl OwnSnapshot {
    /// Array length is permanently non-enumerable and cannot become visible.
    /// Walk the dictionary once. Sort only stored index names, then merge
    /// with the already ordered vector, including non-enumerable shadows.
    pub(super) fn new(vm: &VmInner, source: ObjectId) -> Self {
        Self::ordered(vm, source, dense(vm, source), 0)
    }

    /// Web IDL §3.9.6 and ECMA-262 §10.1.11.1. Retain keys across
    /// callbacks, never a borrowed collection or a stale descriptor.
    pub(super) fn capture(vm: &mut VmInner, source: ObjectId) -> Result<Self, VmError> {
        #[cfg(feature = "engine")]
        if super::host::legacy_own::supports(&vm.get_object(source).kind) {
            return Ok(Self {
                source,
                strategy: KeySource::Legacy,
                position: 0,
                remaining: super::host::legacy_own::keys(vm, source)?.into_iter(),
            });
        }
        let (slots, virtual_len) = match &vm.get_object(source).kind {
            ObjectKind::Arguments { values } => (values.as_slice(), 0),
            ObjectKind::StringWrapper(s) => (&[][..], vm.strings.get(*s).len()),
            #[cfg(feature = "engine")]
            ObjectKind::TypedArray {
                byte_length,
                element_kind,
                buffer_id,
                ..
            } if !super::host::array_buffer::is_detached_buffer(vm, *buffer_id) => (
                &[][..],
                (*byte_length / u32::from(element_kind.bytes_per_element())) as usize,
            ),
            _ => return Ok(Self::new(vm, source)),
        };
        Ok(Self::ordered(vm, source, slots, virtual_len))
    }

    fn ordered(vm: &VmInner, source: ObjectId, slots: &[JsValue], virtual_len: usize) -> Self {
        let strategy = match vm.get_object(source).kind {
            ObjectKind::Ordinary | ObjectKind::Array { .. } => KeySource::Ordinary,
            _ => KeySource::Exotic,
        };
        #[cfg(feature = "engine")]
        if vm.remote_window(source).is_some() {
            return Self {
                source,
                strategy,
                position: 0,
                remaining: vm
                    .window_keys()
                    .into_iter()
                    .map(OwnKey::Named)
                    .collect::<Vec<_>>()
                    .into_iter(),
            };
        }
        let mut indices = Vec::new();
        let keys = vm.get_object(source).storage.iter_keys(&vm.shapes);
        let mut names = Vec::with_capacity(keys.size_hint().0);
        let mut symbols = Vec::new();
        for (key, _) in keys {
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
        if slots.is_empty() && virtual_len == 0 && stored.len() == 0 {
            names.extend(symbols);
            return Self {
                source,
                strategy,
                position: 0,
                remaining: names.into_iter(),
            };
        }
        let mut items = Vec::with_capacity(slots.len().min(1024) + names.len());
        let present = slots
            .iter()
            .map(|v| !v.is_empty())
            .chain(std::iter::repeat_n(true, virtual_len));
        for (i, exists) in present.enumerate() {
            if let Some((_, entry)) = stored.next_if(|(index, _)| *index == i) {
                items.push(entry);
            } else if exists {
                items.push(OwnKey::Dense(i));
            }
        }
        items.extend(stored.map(|(_, entry)| entry));
        items.extend(names);
        items.extend(symbols);
        Self {
            source,
            strategy,
            position: 0,
            remaining: items.into_iter(),
        }
    }

    pub(super) fn into_keys(self) -> std::vec::IntoIter<OwnKey> {
        self.remaining
    }

    pub(super) fn enumerable_strings(
        self,
        vm: &mut VmInner,
    ) -> Result<Vec<super::value::StringId>, VmError> {
        let mut result = Vec::with_capacity(self.remaining.len());
        for (pos, key) in self.remaining.enumerate() {
            if self
                .strategy
                .descriptor(vm, self.source, key, pos)?
                .is_some_and(|p| p.enumerable)
            {
                if let PropertyKey::String(sid) = key.materialize(vm) {
                    result.push(sid);
                }
            }
        }
        Ok(result)
    }

    /// The caller roots the source. Only keys survive across callbacks.
    pub(super) fn next_value(
        &mut self,
        vm: &mut VmInner,
        strings_only: bool,
    ) -> Result<Option<(OwnKey, JsValue)>, VmError> {
        self.next_value_excluding(vm, strings_only, None)
    }

    #[inline]
    pub(super) fn next_value_excluding(
        &mut self,
        vm: &mut VmInner,
        strings_only: bool,
        excluded: Option<&std::collections::HashSet<PropertyKey>>,
    ) -> Result<Option<(OwnKey, JsValue)>, VmError> {
        for key in self.remaining.by_ref() {
            let pos = self.position;
            self.position += 1;
            // §7.3.25 CopyDataProperties checks excludedItems before Get.
            if excluded.is_some_and(|keys| keys.contains(&key.materialize(vm))) {
                continue;
            }
            if strings_only && matches!(key, OwnKey::Named(PropertyKey::Symbol(_))) {
                continue;
            }
            // ECMA-262 §7.3.25 and §20.1.2.1. A present dense array
            // slot without indexed descriptors is enumerable data. Recheck
            // the live storage on every step since a setter may redefine it.
            if let OwnKey::Dense(i) = key {
                if let ObjectKind::Array {
                    elements,
                    indexed_descriptors: 0,
                    ..
                } = &vm.get_object(self.source).kind
                {
                    if let Some(&value) = elements.get(i).filter(|v| !v.is_empty()) {
                        return Ok(Some((key, value)));
                    }
                    continue;
                }
            }
            let Some(prop) = self.strategy.descriptor(vm, self.source, key, pos)? else {
                continue;
            };
            if !prop.enumerable {
                continue;
            }
            let value = if matches!(self.strategy, KeySource::Exotic) {
                key.get(vm, self.source, prop)?
            } else {
                vm.resolve_slot(prop.slot, JsValue::Object(self.source))?
            };
            return Ok(Some((key, value)));
        }
        Ok(None)
    }
}
