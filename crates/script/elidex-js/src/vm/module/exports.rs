//! Which binding an export name of a module means (ECMA-262 §16.2.1.7.2.2
//! ResolveExport), for the imports and re-exports of Link and for each name
//! of a module namespace (`namespace.rs`).

use std::collections::HashSet;

use super::super::value::{StringId, VmError};
use super::super::VmInner;
use super::{ModuleId, Modules};
use crate::bytecode::module::ImportName;

/// What a module says itself about one of its export names.
#[derive(Clone, Copy)]
pub(super) enum ExportTarget {
    /// The slot of its own binding.
    Local(u16),
    /// An index into the indirect exports.
    Indirect(u32),
}

/// The answer of ResolveExport.  A name of a module has one slot, so two equal
/// answers are the same binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Resolution {
    Binding {
        module: ModuleId,
        slot: u16,
    },
    /// The namespace object of the module.
    Namespace(ModuleId),
    Null,
    Ambiguous,
}

/// A module whose `export * from` are being tried for `name`.
struct StarCursor {
    module: ModuleId,
    name: StringId,
    next: usize,
    /// `starResolution` of the algorithm.
    found: Resolution,
}

/// Where the search goes on after a look at one module and name.
enum Step {
    Answer(Resolution),
    /// The answer is that of another module and name.
    Follow(ModuleId, StringId),
    /// Try the `export * from` of the module.
    Stars,
}

impl VmInner {
    /// ECMA-262 §16.2.1.7.2.2 ResolveExport, called with an empty resolve set.
    ///
    /// The answer is kept in the record of `module`.  Only the answer to the call
    /// itself is: one that was made on the way can lack a binding, where the
    /// resolve set cut a circle.
    pub(super) fn resolve_export(
        &mut self,
        module: ModuleId,
        name: StringId,
    ) -> Result<Resolution, VmError> {
        let default = self.well_known.default_str;
        let answer = self.modules.search_export(module, name, default)?;
        let record = self.modules.record_mut(module);
        if !matches!(record.exports.get(&name), Some(ExportTarget::Local(_))) {
            record.resolved.insert(name, answer);
        }
        Ok(answer)
    }
}

impl Modules {
    /// The recursion of ResolveExport as a loop, whose depth is in `cursors`.
    fn search_export(
        &mut self,
        mut module: ModuleId,
        mut name: StringId,
        default: StringId,
    ) -> Result<Resolution, VmError> {
        let mut resolve_set = HashSet::new();
        let mut cursors: Vec<StarCursor> = Vec::new();
        loop {
            let mut answer = match self.look_up_export(module, name, default, &mut resolve_set)? {
                Step::Answer(answer) => answer,
                Step::Follow(next_module, next_name) => {
                    (module, name) = (next_module, next_name);
                    continue;
                }
                Step::Stars => {
                    cursors.push(StarCursor {
                        module,
                        name,
                        next: 0,
                        found: Resolution::Null,
                    });
                    Resolution::Null
                }
            };
            // Step 9: hand the answer to the module that asked, up to one that has
            // another `export * from` to try.
            loop {
                let Some(cursor) = cursors.last_mut() else {
                    return Ok(answer);
                };
                if cursor.found == Resolution::Null {
                    cursor.found = answer;
                } else if answer != Resolution::Null && answer != cursor.found {
                    answer = Resolution::Ambiguous;
                }
                if answer == Resolution::Ambiguous {
                    return Ok(answer);
                }
                if let Some(&request) = self.record(cursor.module).stars.get(cursor.next) {
                    cursor.next += 1;
                    module = self.imported_module(cursor.module, request)?;
                    name = cursor.name;
                    break;
                }
                answer = cursor.found;
                cursors.pop();
            }
        }
    }

    /// Steps 3 to 8 of ResolveExport, after a look at the answers that are kept.
    fn look_up_export(
        &mut self,
        module: ModuleId,
        name: StringId,
        default: StringId,
        resolve_set: &mut HashSet<(ModuleId, StringId)>,
    ) -> Result<Step, VmError> {
        #[cfg(test)]
        {
            self.export_visits += 1;
        }
        let record = self.record(module);
        if let Some(&answer) = record.resolved.get(&name) {
            return Ok(Step::Answer(answer));
        }
        if !resolve_set.insert((module, name)) {
            return Ok(Step::Answer(Resolution::Null));
        }
        Ok(match record.exports.get(&name) {
            Some(&ExportTarget::Local(slot)) => Step::Answer(Resolution::Binding { module, slot }),
            Some(&ExportTarget::Indirect(index)) => {
                let export = record.indirect_exports[index as usize];
                let imported = self.imported_module(module, export.request)?;
                match export.import_name {
                    ImportName::Namespace => Step::Answer(Resolution::Namespace(imported)),
                    ImportName::Name(name) => Step::Follow(imported, record.names[name as usize]),
                }
            }
            None if name == default => Step::Answer(Resolution::Null),
            None => Step::Stars,
        })
    }
}
