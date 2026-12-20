//! ECMA-262 §9.9.3. Conditional edges from reachable WeakMaps.
use super::super::natives_collections::weak::{Key, Store};
use super::super::value::{JsValue, Object, ObjectKind};
use super::{bit_get, mark_value};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Ephemerons {
    owners: Vec<u32>,
    waiting: HashMap<u32, Vec<JsValue>>,
}

fn live(key: Key, marks: &[u64]) -> bool {
    match key {
        Key::Object(id) => bit_get(marks, id.0),
        // Revisit when the VM collects its permanent symbol pool.
        Key::Symbol(_) => true,
    }
}

impl Ephemerons {
    // Register only edges owned by reachable maps. A key already marked
    // may have left the work list, so activate its value immediately.
    pub(super) fn visit(
        &mut self,
        owner: u32,
        store: &Store,
        marks: &mut [u64],
        work: &mut Vec<u32>,
    ) {
        self.owners.push(owner);
        if let Store::Map(entries) = store {
            for (&key, &value) in entries {
                if live(key, marks) {
                    mark_value(value, marks, work);
                } else if let Key::Object(id) = key {
                    self.waiting.entry(id.0).or_default().push(value);
                }
            }
        }
    }

    // Each marked key leaves the work list once. Values enqueue more
    // objects on that same list until no strong or conditional edge fires.
    #[inline]
    pub(super) fn activate(&mut self, id: u32, marks: &mut [u64], work: &mut Vec<u32>) {
        if self.waiting.is_empty() {
            return;
        }
        if let Some(values) = self.waiting.remove(&id) {
            for value in values {
                mark_value(value, marks, work);
            }
        }
    }

    pub(super) fn prune(self, objects: &mut [Option<Object>], marks: &[u64]) {
        for owner in self.owners {
            let Some(Object {
                kind: ObjectKind::WeakCollection(store),
                ..
            }) = &mut objects[owner as usize]
            else {
                unreachable!()
            };
            match &mut **store {
                Store::Map(entries) => entries.retain(|k, _| live(*k, marks)),
                Store::Set(entries) => entries.retain(|k| live(*k, marks)),
            }
        }
    }
}
