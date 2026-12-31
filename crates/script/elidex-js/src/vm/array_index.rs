//! ECMA-262 §§10.1.5.1, 10.1.11.1. Descriptor lookup and key snapshots.
use super::coerce_format::parse_array_index_u32;

use super::value::{JsValue, ObjectId, ObjectKind, Property, PropertyKey, VmError};
use super::VmInner;

impl ObjectKind {
    fn dense_slots(&self) -> Option<&[JsValue]> {
        match self {
            Self::Array { store } => Some(&store.elements),
            _ => None,
        }
    }

    pub(super) fn has_dense_element(&self, index: usize) -> bool {
        matches!(self,Self::Array{store} if store.property(index).is_some())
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

    pub(super) fn unrestricted_indices(&self, frozen: bool) -> bool {
        matches!(self,Self::Array{store} if store.occupied!=0 || store.sparse.as_ref().is_some_and(|t|t.values().any(|p|p.configurable || (frozen && p.writable && matches!(p.slot,super::value::PropertyValue::Data(_))))))
    }
}

fn dense(vm: &VmInner, id: ObjectId) -> &[JsValue] {
    vm.get_object(id).kind.dense_slots().unwrap_or_default()
}

impl VmInner {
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
        ObjectKind::Array { store } => return store.property(index),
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
    if vm.is_array_length(id, key) {
        return vm.array_property(id, key);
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
    #[cfg(feature = "engine")]
    let host = |vm: &mut VmInner, id| super::host::legacy_own::index_for_set(vm, id, index);
    #[cfg(not(feature = "engine"))]
    let host = |_: &mut VmInner, _| Ok(None);
    walk(vm, current, index, key, host)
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
        vm.try_host_property(id, raw)
            .transpose()
            .map(|v| v.map(Property::data))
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
    mut host: impl FnMut(&mut VmInner, ObjectId) -> Result<Option<Property>, VmError>,
) -> Result<Lookup, VmError> {
    for _ in 0..super::property_lookup::PROTO_CHAIN_LIMIT {
        let Some(id) = current else { break };
        // HTML §7.2.3. Restricted windows expose no indexed keys.
        #[cfg(feature = "engine")]
        if vm.remote_window(id).is_some() {
            return Err(vm.deny_window_access());
        }
        if let Some(property) = host(vm, id)? {
            return Ok(Lookup::Found(property));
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
    if current.is_some() {
        return Err(super::property_lookup::prototype_chain_too_deep());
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
            Self::Dense(i) if matches!(vm.get_object(id).kind, ObjectKind::Array { .. }) => {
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
            ref kind
                if matches!(kind, ObjectKind::Array { .. })
                    || kind.has_plain_own_properties()
                    || kind.has_virtual_names() =>
            {
                vm.resolve_slot(prop.slot, source)
            }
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
    pub(super) fn new(vm: &VmInner, source: ObjectId) -> Result<Self, VmError> {
        if let ObjectKind::Array { store } = &vm.get_object(source).kind {
            let mut items = Vec::new();
            let mut sparse = store.sparse_keys(0)?.into_iter().peekable();
            let names = &vm.get_object(source).storage;
            let n = names.iter_keys(&vm.shapes).count();
            items
                .try_reserve_exact(store.occupied as usize + sparse.len() + 1 + n)
                .map_err(|_| VmError::range_error("Array key allocation failed"))?;
            for (i, v) in store.elements.iter().enumerate() {
                if !v.is_empty() {
                    while let Some(k) = sparse.next_if(|&k| (k as usize) < i) {
                        items.push(OwnKey::Dense(k as usize));
                    }
                    items.push(OwnKey::Dense(i));
                }
            }
            items.extend(sparse.map(|k| OwnKey::Dense(k as usize)));
            items.push(OwnKey::Named(PropertyKey::String(vm.well_known.length)));
            for symbols in [false, true] {
                items.extend(names.iter_keys(&vm.shapes).filter_map(|(k, _)| {
                    (matches!(k, PropertyKey::Symbol(_)) == symbols).then_some(OwnKey::Named(k))
                }));
            }
            return Ok(Self {
                source,
                strategy: KeySource::Ordinary,
                position: 0,
                remaining: items.into_iter(),
            });
        }
        Ok(Self::ordered(vm, source, dense(vm, source), 0))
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
            _ => return Self::new(vm, source),
        };
        Ok(Self::ordered(vm, source, slots, virtual_len))
    }

    fn ordered(vm: &VmInner, source: ObjectId, slots: &[JsValue], virtual_len: usize) -> Self {
        let kind = &vm.get_object(source).kind;
        let strategy =
            if kind.has_plain_own_properties() || matches!(kind, ObjectKind::Array { .. }) {
                KeySource::Ordinary
            } else {
                KeySource::Exotic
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
        // Ordinary named keys need no descriptor copy. Enumeration
        // observes attributes only, with no Get between these checks.
        if vm.get_object(self.source).kind.has_plain_own_properties() {
            let obj = vm.get_object(self.source);
            let mut result = Vec::with_capacity(self.remaining.len());
            for (pos, key) in self.remaining.enumerate() {
                let OwnKey::Named(PropertyKey::String(s)) = key else {
                    continue;
                };
                let k = PropertyKey::String(s);
                let attrs = match &obj.storage {
                    super::value::PropertyStorage::Shaped { shape, .. } => {
                        let shape = &vm.shapes[*shape as usize];
                        shape
                            .ordered_entries
                            .get(pos)
                            .filter(|(name, _)| *name == k)
                            .map(|(_, a)| *a)
                            .or_else(|| shape.lookup(k).map(|(_, a)| a))
                    }
                    super::value::PropertyStorage::Dictionary(_) => {
                        obj.storage.get(k, &vm.shapes).map(|(_, a)| a)
                    }
                };
                if attrs.is_some_and(|a| a.enumerable) {
                    result.push(s);
                }
            }
            return Ok(result);
        }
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
            // §7.3.25 and §20.1.2.1. Only a live default slot can skip Get.
            if let OwnKey::Dense(i) = key {
                if let Some(value) = vm.dense_index(self.source, i) {
                    return Ok(Some((key, value)));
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
