//! Which module records a collection keeps.

use super::super::module::{ModuleId, ModuleSlot, Modules};
use super::super::value::FuncId;
use super::{bit_get, bit_set, clear_marks, mark_object, mark_value, resize_marks};
use crate::bytecode::compiled::CompiledFunction;

/// Marks module records.  A marked record waits in a list until its own edges
/// are followed, so the depth of a graph is not on the native stack.
pub(super) struct ModuleMarker<'a> {
    modules: &'a Modules,
    functions: &'a [CompiledFunction],
    marks: &'a mut [u64],
    waiting: Vec<ModuleId>,
}

impl<'a> ModuleMarker<'a> {
    pub(super) fn new(
        modules: &'a Modules,
        functions: &'a [CompiledFunction],
        marks: &'a mut [u64],
    ) -> Self {
        Self {
            modules,
            functions,
            marks,
            waiting: Vec::new(),
        }
    }

    pub(super) fn mark(&mut self, id: ModuleId) {
        if !bit_get(self.marks, id.0) {
            bit_set(self.marks, id.0);
            self.waiting.push(id);
        }
    }

    /// Mark the module whose code the function `id` is.
    pub(super) fn mark_function(&mut self, id: FuncId) {
        if let Some(module) = self.functions[id.0 as usize].module {
            self.mark(module);
        }
    }

    /// Mark the records that have an owner, the module that a walk started from,
    /// and what the loads under way hold: the modules and the promise of a load,
    /// and the referrer of a request.
    pub(super) fn mark_roots(&mut self, obj_marks: &mut [u64], work: &mut Vec<u32>) {
        let modules = self.modules;
        for (index, record) in modules.records.iter().enumerate() {
            if record.as_ref().is_some_and(|record| record.held) {
                self.mark(ModuleId(index as u32));
            }
        }
        if let Some(module) = modules.walk {
            self.mark(module);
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

    /// Take the next object to trace.  When none is left, a marked record is
    /// followed, which can give more.
    #[inline]
    pub(super) fn next_object(
        &mut self,
        obj_marks: &mut [u64],
        work: &mut Vec<u32>,
    ) -> Option<u32> {
        loop {
            if let Some(object) = work.pop() {
                return Some(object);
            }
            let record = self.waiting.pop()?;
            self.trace_record(record, obj_marks, work);
        }
    }

    /// Mark what a record leads to: the modules it has loaded, those it imports a
    /// binding from, the values of its own bindings, the error that it failed with,
    /// its namespace, the promise of its evaluation, and its `import.meta`.
    fn trace_record(&mut self, id: ModuleId, obj_marks: &mut [u64], work: &mut Vec<u32>) {
        let record = self.modules.record(id);
        for &loaded in record.loaded.iter().flatten() {
            self.mark(loaded);
        }
        if let Some(error) = record.status.kept_error() {
            mark_value(error, obj_marks, work);
        }
        for object in [
            record.namespace,
            record.evaluation_promise,
            record.import_meta,
        ]
        .into_iter()
        .flatten()
        {
            mark_object(object, obj_marks, work);
        }
        for slot in record.environment.iter().flat_map(|env| &env.slots) {
            match slot {
                ModuleSlot::Own(binding) => {
                    if let Ok(value) = binding.get_value() {
                        mark_value(value, obj_marks, work);
                    }
                }
                ModuleSlot::Indirect { module, .. } => self.mark(*module),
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
