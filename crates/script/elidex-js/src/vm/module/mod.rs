//! Module records (ECMA-262 §16.2.1.6 Cyclic Module Records, §16.2.1.7 Source
//! Text Module Records).
//!
//! Records are rows of one table, and a [`ModuleId`] names a row.  A record is
//! kept by its owner, the holder of the [`ParsedModule`], and by everything that
//! still leads to it (`vm/gc/modules.rs`).

mod api;
mod graph;
mod loader;
#[cfg(test)]
mod tests_load;
#[cfg(test)]
mod tests_support;

pub use loader::{
    LoadAnswer, LoadErrorKind, LoadFailure, LoadState, LoadToken, ModuleLoader, Referrer,
};

use std::collections::HashMap;
use std::rc::Rc;

use graph::Status;
use loader::{GraphLoad, LoadId, PendingRequest};

use super::value::{VmError, VmErrorKind};
use super::VmInner;
use crate::bytecode::module::ModuleRequest;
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
    /// Mark bits for `records`, kept between collections.
    pub(in crate::vm) marks: Vec<u64>,
}

pub(crate) struct ModuleRecord {
    status: Status,
    /// `[[RequestedModules]]`.  Shared, so that the loader can be given a request
    /// without a borrow of the VM.
    requests: Rc<[ModuleRequest]>,
    /// `[[LoadedModules]]`: the module of each request, by its index.
    pub(in crate::vm) loaded: Box<[Option<ModuleId>]>,
    /// Whether the owner has not released the record yet.
    pub(in crate::vm) held: bool,
}

impl ModuleRecord {
    fn new(requests: Vec<ModuleRequest>) -> Self {
        Self {
            status: Status::new(),
            loaded: vec![None; requests.len()].into(),
            requests: requests.into(),
            held: true,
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
        let records = &mut self.modules.records;
        let id = ModuleId::after(records.len())?;
        let record = ModuleRecord::new(code.declarations.requests);
        records.push(Some(Box::new(record)));
        Ok(ParsedModule(id))
    }

    /// End the ownership of a record.
    #[allow(clippy::needless_pass_by_value)] // taking it is what ends it
    pub(crate) fn release_module(&mut self, module: ParsedModule) {
        self.modules.record_mut(module.0).held = false;
    }
}
