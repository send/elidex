//! Which module records a collection keeps.

use super::super::module::{ModuleId, Modules};
use super::{bit_get, bit_set, clear_marks, mark_object, resize_marks};

/// Marks module records.  A marked record waits in a list until its own edges
/// are followed, so the depth of a graph is not on the native stack.
pub(super) struct ModuleMarker<'a> {
    modules: &'a Modules,
    marks: &'a mut [u64],
    waiting: Vec<ModuleId>,
}

impl<'a> ModuleMarker<'a> {
    pub(super) fn new(modules: &'a Modules, marks: &'a mut [u64]) -> Self {
        Self {
            modules,
            marks,
            waiting: Vec::new(),
        }
    }

    fn mark(&mut self, id: ModuleId) {
        if !bit_get(self.marks, id.0) {
            bit_set(self.marks, id.0);
            self.waiting.push(id);
        }
    }

    /// Mark the records that have an owner and what the loads under way hold: the
    /// modules and the promise of a load, and the referrer of a request.
    pub(super) fn mark_roots(&mut self, obj_marks: &mut [u64], work: &mut Vec<u32>) {
        let modules = self.modules;
        for (index, record) in modules.records.iter().enumerate() {
            if record.as_ref().is_some_and(|record| record.held) {
                self.mark(ModuleId(index as u32));
            }
        }
        for load in modules.loads.values() {
            mark_object(load.promise, obj_marks, work);
            for &module in &load.visited {
                self.mark(module);
            }
        }
        for request in modules.requests.values() {
            self.mark(request.referrer);
        }
    }

    /// Mark what the marked records lead to: the modules they have loaded.
    pub(super) fn trace(&mut self) {
        let modules = self.modules;
        while let Some(id) = self.waiting.pop() {
            for &loaded in modules.record(id).loaded.iter().flatten() {
                self.mark(loaded);
            }
        }
    }
}

impl Modules {
    /// The mark bits, cleared, for one collection.  [`Self::sweep`] takes them
    /// back.
    pub(super) fn take_marks(&mut self) -> Vec<u64> {
        let mut marks = std::mem::take(&mut self.marks);
        resize_marks(&mut marks, self.records.len());
        clear_marks(&mut marks);
        marks
    }

    /// Drop every record without a mark.
    pub(super) fn sweep(&mut self, marks: Vec<u64>) {
        for (index, record) in self.records.iter_mut().enumerate() {
            if !bit_get(&marks, index as u32) {
                *record = None;
            }
        }
        self.marks = marks;
    }
}
