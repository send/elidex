//! How core asks the host for a module (ECMA-262 §16.2.1.10
//! HostLoadImportedModule) and for the properties of an `import.meta`
//! (§13.3.12.1.1), and the tables of what it still waits for.

use std::collections::HashSet;

use super::super::value::{JsValue, ObjectId};
use super::{ModuleId, Modules};
use crate::bytecode::module::ModuleRequest;

/// The host's part of loading.
pub trait ModuleLoader {
    /// ECMA-262 §16.2.1.10 HostLoadImportedModule.
    ///
    /// The answer is the return value, or, after [`LoadAnswer::Later`], one call of
    /// [`Vm::finish_loading_imported_module`](super::super::Vm::finish_loading_imported_module)
    /// with `token`.  Two calls with the same referrer and the same request that
    /// are answered with a module must be answered with the same one.
    ///
    /// `load_state` is what the caller of
    /// [`Vm::load_requested_modules`](super::super::Vm::load_requested_modules)
    /// gave for this load.
    ///
    /// Every name and value here is of one VM, the one that asks: the ids and the
    /// value of an answer must be its own, and `token` goes back to it only.  Two
    /// VMs can give equal ids and equal tokens, so a loader that serves several
    /// keeps what it stores apart for each VM, and forgets it when the VM ends.
    fn load_imported_module(
        &self,
        referrer: Referrer,
        request: &ModuleRequest,
        load_state: Option<LoadState>,
        token: LoadToken,
    ) -> LoadAnswer;

    /// ECMA-262 §13.3.12.1.1 HostGetImportMetaProperties.  Asked at the first
    /// evaluation of `import.meta` in a module, and not again once the module
    /// has its object.  The default names no property.
    fn import_meta_properties(&self, module: ModuleId) -> Vec<ImportMetaProperty> {
        let _ = module;
        Vec::new()
    }
}

/// A property of an `import.meta`.
#[derive(Clone, Debug)]
pub struct ImportMetaProperty {
    pub key: String,
    pub value: ImportMetaValue,
}

/// The value of a property of an `import.meta`.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum ImportMetaValue {
    String(String),
    /// A value that the loader keeps as a root until the call of the VM that
    /// asked has ended.
    Value(JsValue),
}

/// What asks for a module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Referrer {
    Module(ModuleId),
}

/// The `hostDefined` of a load: a number of the host, which core only hands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadState(pub u64);

/// Names one request to the loader.  A VM never gives the same token twice.  It
/// means nothing to another VM, and ends with its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LoadToken(u64);

/// What the loader says to a request.
#[derive(Debug)]
pub enum LoadAnswer {
    Now(Result<ModuleId, LoadFailure>),
    Later,
}

/// Why a module could not be loaded.
#[derive(Debug)]
pub enum LoadFailure {
    /// A new error.  Core makes the object where it settles the answer.
    New {
        kind: LoadErrorKind,
        message: String,
    },
    /// A value that the caller already keeps as a root.
    Value(JsValue),
}

/// The class of a new error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LoadErrorKind {
    TypeError,
}

/// Names one graph load.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::vm) struct LoadId(u64);

/// A GraphLoadingState Record (ECMA-262 §16.2.1.6).  It is loading for as long
/// as it has its row.
pub(in crate::vm) struct GraphLoad {
    /// Of the promise capability, whose functions are those of a promise of the VM.
    pub(in crate::vm) promise: ObjectId,
    pub(super) pending_modules: usize,
    pub(in crate::vm) visited: HashSet<ModuleId>,
    pub(super) load_state: Option<LoadState>,
}

/// A request that the loader has not answered yet.
pub(in crate::vm) struct PendingRequest {
    pub(in crate::vm) referrer: ModuleId,
    /// The index of the request in the list of the referrer.
    pub(super) request: usize,
    pub(super) payload: Payload,
}

/// What goes on when the request is answered.
pub(super) enum Payload {
    Graph(LoadId),
}

impl Modules {
    /// Open the row of a load that starts, with its root module pending.
    pub(super) fn open_load(&mut self, promise: ObjectId, load_state: Option<LoadState>) -> LoadId {
        let id = LoadId(self.next_load);
        self.next_load += 1;
        let load = GraphLoad {
            promise,
            pending_modules: 1,
            visited: HashSet::new(),
            load_state,
        };
        self.loads.insert(id, load);
        id
    }

    /// Open the row of a request that goes to the loader next.
    pub(super) fn open_request(&mut self, request: PendingRequest) -> LoadToken {
        let token = LoadToken(self.next_token);
        self.next_token += 1;
        self.requests.insert(token, request);
        token
    }

    /// The row of a load that has not ended.
    pub(super) fn load_mut(&mut self, id: LoadId) -> &mut GraphLoad {
        self.loads.get_mut(&id).expect("the load has not ended")
    }

    /// Take the row of a load that ends.
    pub(super) fn close_load(&mut self, id: LoadId) -> GraphLoad {
        self.loads.remove(&id).expect("the load has not ended")
    }

    /// Forget every load and every request.
    pub(super) fn drop_pending(&mut self) {
        self.loads.clear();
        self.requests.clear();
    }
}
