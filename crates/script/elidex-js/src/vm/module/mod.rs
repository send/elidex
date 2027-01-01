//! Module records (ECMA-262 §16.2.1.6 Cyclic Module Records, §16.2.1.7 Source
//! Text Module Records).
//!
//! Records are rows of one table, and a [`ModuleId`] names a row.  A record is
//! kept by its owner, the holder of the [`ParsedModule`], and by everything that
//! still leads to it (`vm/gc/modules.rs`).

mod api;
mod environment;
mod exports;
mod graph;
mod import_meta;
mod loader;
mod namespace;
#[cfg(test)]
mod tests_evaluate;
#[cfg(test)]
mod tests_gc;
#[cfg(test)]
mod tests_import_meta;
#[cfg(test)]
mod tests_link;
#[cfg(test)]
mod tests_load;
#[cfg(test)]
mod tests_namespace;
#[cfg(all(test, feature = "engine"))]
mod tests_namespace_engine;
#[cfg(test)]
mod tests_support;

pub use namespace::ModuleNamespace;

pub use loader::{
    ImportMetaProperty, ImportMetaValue, LoadAnswer, LoadErrorKind, LoadFailure, LoadState,
    LoadToken, ModuleLoader, Referrer,
};

use std::collections::HashMap;
use std::rc::Rc;

use environment::ModuleEnvironment;
pub(in crate::vm) use environment::ModuleSlot;
use exports::{ExportTarget, Resolution};
use graph::Status;
use loader::{GraphLoad, LoadId, PendingRequest};

use super::script_table::ScriptId;
use super::value::{FuncId, ObjectId, StringId, VmError, VmErrorKind};
use super::VmInner;
use crate::bytecode::module::{
    CompiledModule, ImportEntry, IndirectExport, ModuleDeclarations, ModuleRequest, SlotDeclaration,
};
use crate::compiler::compile_module;

/// The name of a module record.  It keeps nothing alive.  An id is not given
/// again after its record has been collected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModuleId(pub(in crate::vm) u32);

impl ModuleId {
    /// The name of the record that is made after `count` others.  The rows of
    /// collected records count too, so a VM can run out of names.
    fn after(count: usize) -> Result<Self, VmError> {
        u32::try_from(count).map(Self).map_err(|_| {
            VmError::new(
                VmErrorKind::ResourceLimit,
                "too many modules have been parsed",
            )
        })
    }
}

/// The ownership of a module record: the record stays until
/// [`Vm::release_module`](super::Vm::release_module) takes this value.  Dropping
/// it instead keeps the record for as long as the VM lives.
#[derive(Debug)]
#[must_use = "the record is kept until this is given to `release_module`"]
pub struct ParsedModule(ModuleId);

impl ParsedModule {
    #[must_use]
    pub fn id(&self) -> ModuleId {
        self.0
    }
}

/// The module records of a VM.
#[derive(Default)]
pub(crate) struct Modules {
    /// Indexed by [`ModuleId`].  `None` after the collector took the record.
    pub(in crate::vm) records: Vec<Option<Box<ModuleRecord>>>,
    loader: Option<Rc<dyn ModuleLoader>>,
    /// The loads that have not ended.
    pub(in crate::vm) loads: HashMap<LoadId, GraphLoad>,
    /// The requests that the loader has not answered.
    pub(in crate::vm) requests: HashMap<LoadToken, PendingRequest>,
    next_load: u64,
    next_token: u64,
    /// The module that the Link or the Evaluate under way started from.  It leads to
    /// every module that the walk visits.
    pub(in crate::vm) walk: Option<ModuleId>,
    /// How many pairs of a module and a name ResolveExport has looked at.
    #[cfg(test)]
    export_visits: usize,
    /// Mark bits for `records`, kept between collections.
    pub(in crate::vm) marks: Vec<u64>,
}

pub(crate) struct ModuleRecord {
    pub(in crate::vm) status: Status,
    /// `[[RequestedModules]]`.  Shared, so that the loader can be given a request
    /// without a borrow of the VM.
    requests: Rc<[ModuleRequest]>,
    /// `[[LoadedModules]]`: the module of each request, by its index.
    pub(in crate::vm) loaded: Box<[Option<ModuleId>]>,
    /// Whether the owner has not released the record yet.
    pub(in crate::vm) held: bool,
    /// Each name of the declarations below, which hold its index.
    names: Box<[StringId]>,
    slots: Box<[SlotDeclaration]>,
    /// `[[ImportEntries]]`.
    imports: Box<[ImportEntry]>,
    /// `[[IndirectExportEntries]]`.
    indirect_exports: Box<[IndirectExport]>,
    /// `[[StarExportEntries]]`: the request of each.
    stars: Box<[u32]>,
    /// `[[LocalExportEntries]]` and `[[IndirectExportEntries]]`, by the export name.
    exports: HashMap<StringId, ExportTarget>,
    /// The answers that ResolveExport gave for this module.
    resolved: HashMap<StringId, Resolution>,
    /// `[[Environment]]`, empty until Link has made it.
    pub(in crate::vm) environment: Option<ModuleEnvironment>,
    /// `[[Namespace]]`, once GetModuleNamespace has made it.
    pub(in crate::vm) namespace: Option<ObjectId>,
    /// Makes the function objects of the top-level function declarations.
    instantiation: FuncId,
    /// What the module evaluates.
    body: FuncId,
    /// The row of the module in the script table.
    script: ScriptId,
    /// `[[HasTLA]]`.
    has_top_level_await: bool,
    /// The promise of `[[TopLevelCapability]]`, once Evaluate has made it.
    pub(in crate::vm) evaluation_promise: Option<ObjectId>,
    /// `[[ImportMeta]]`, once `import.meta` has been evaluated.
    pub(in crate::vm) import_meta: Option<ObjectId>,
}

impl ModuleRecord {
    fn new(
        declarations: ModuleDeclarations,
        names: Box<[StringId]>,
        (script, instantiation, body): (ScriptId, FuncId, FuncId),
    ) -> Self {
        let requests = declarations.requests;
        let local = declarations.local_exports.iter();
        let local = local.map(|export| (export.export_name, ExportTarget::Local(export.slot)));
        let indirect = (0..).zip(&declarations.indirect_exports);
        let indirect =
            indirect.map(|(index, export)| (export.export_name, ExportTarget::Indirect(index)));
        let exports = local
            .chain(indirect)
            .map(|(name, target)| (names[name as usize], target))
            .collect();
        Self {
            status: Status::new(),
            loaded: vec![None; requests.len()].into(),
            requests: requests.into(),
            held: true,
            names,
            slots: declarations.slots.into(),
            imports: declarations.imports.into(),
            indirect_exports: declarations.indirect_exports.into(),
            stars: declarations.star_exports.into(),
            exports,
            resolved: HashMap::new(),
            environment: None,
            namespace: None,
            instantiation,
            body,
            script,
            has_top_level_await: declarations.has_top_level_await,
            evaluation_promise: None,
            import_meta: None,
        }
    }
}

const COLLECTED: &str = "the module record has been collected";

impl Modules {
    /// The record of `id`.  Panics if it has been collected: the embedder used
    /// an id that nothing kept.
    pub(in crate::vm) fn record(&self, id: ModuleId) -> &ModuleRecord {
        self.records[id.0 as usize].as_deref().expect(COLLECTED)
    }

    /// [`Self::record`], to change it.
    fn record_mut(&mut self, id: ModuleId) -> &mut ModuleRecord {
        self.records[id.0 as usize].as_deref_mut().expect(COLLECTED)
    }

    /// ECMA-262 §16.2.1.9 GetImportedModule.
    fn imported_module(&self, referrer: ModuleId, request: u32) -> Result<ModuleId, VmError> {
        self.record(referrer).loaded[request as usize]
            .ok_or_else(|| broken("a module is linked before its graph is loaded"))
    }
}

/// The error for a state that an assertion of the specification excludes.
#[cold]
fn broken(assertion: &str) -> VmError {
    debug_assert!(false, "{assertion}");
    VmError::internal(assertion)
}

impl VmInner {
    /// ECMA-262 §16.2.1.7.1 ParseModule.  What is wrong with the source (step 2)
    /// comes back as one SyntaxError object, thrown.  A resource limit is no
    /// verdict about the source and stays one.
    pub(crate) fn parse_module(&mut self, source: &str) -> Result<ParsedModule, VmError> {
        let code = match compile_module(source).map_err(VmError::from) {
            Ok(code) => code,
            Err(error) if error.is_resource_limit() => return Err(error),
            Err(error) => return Err(VmError::throw(self.vm_error_to_thrown(&error))),
        };
        let CompiledModule {
            body,
            instantiation,
            source,
            declarations,
        } = code;
        let names = self.intern_names(&declarations.names)?;
        let id = ModuleId::after(self.modules.records.len())?;
        let code = self.register_module_code(id, instantiation, body, source);
        let record = ModuleRecord::new(declarations, names, code);
        self.modules.records.push(Some(Box::new(record)));
        Ok(ParsedModule(id))
    }

    /// The names of a module as strings of the VM.
    fn intern_names(&mut self, names: &[Vec<u16>]) -> Result<Box<[StringId]>, VmError> {
        names.iter().map(|name| self.intern_name(name)).collect()
    }

    /// One name of a module as a string of the VM.  A full pool gives the empty
    /// string for a name that it does not have, and two names would then be one.
    fn intern_name(&mut self, name: &[u16]) -> Result<StringId, VmError> {
        match self.strings.intern_utf16(name) {
            id if id == self.well_known.empty && !name.is_empty() => Err(VmError::new(
                VmErrorKind::ResourceLimit,
                "there is no room for the names of the module",
            )),
            id => Ok(id),
        }
    }

    /// End the ownership of a record.
    #[allow(clippy::needless_pass_by_value)] // taking it is what ends it
    pub(crate) fn release_module(&mut self, module: ParsedModule) {
        self.modules.record_mut(module.0).held = false;
    }
}
