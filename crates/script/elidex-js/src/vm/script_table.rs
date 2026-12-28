//! The scripts that the VM has registered, and the source text of their
//! functions.

use super::value::{FuncId, StringId};
use super::VmInner;
use crate::bytecode::compiled::CompiledScript;

impl VmInner {
    /// Register the code of a script, returning the `FuncId` of its top level.
    /// The source text is kept only if the script has a function of its own.
    pub(crate) fn register_script(&mut self, script: CompiledScript) -> FuncId {
        let top_level = self.register_function(script.top_level);
        if self.compiled_functions.len() > top_level.0 as usize + 1 {
            self.script_sources.push((top_level, script.source));
        }
        top_level
    }

    /// The source text of the function `id`, which is not a script's top level,
    /// as a string value.
    pub(crate) fn intern_source_text(&mut self, id: FuncId) -> StringId {
        let span = self.get_compiled(id).span;
        let after = self
            .script_sources
            .partition_point(|(first, _)| first.0 <= id.0);
        let (_, source) = &self.script_sources[after - 1];
        self.strings
            .intern(&source[span.start as usize..span.end as usize])
    }
}
