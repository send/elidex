//! The status of a module record, and the walks over a graph of records that
//! change it.

use std::rc::Rc;

use super::super::natives_promise::{create_promise, reject_with_error, settle_promise_gated};
use super::super::value::{JsValue, ObjectId, VmError};
use super::super::VmInner;
use super::loader::{
    LoadAnswer, LoadErrorKind, LoadFailure, LoadId, LoadState, LoadToken, Payload, PendingRequest,
    Referrer,
};
use super::{ModuleId, Modules};

/// `[[Status]]` of a Cyclic Module Record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModuleStatus {
    New,
    /// Every module of its graph is loaded.
    Unlinked,
}

/// The status of one record.  Only this file can change it.
pub(crate) struct Status(ModuleStatus);

impl Status {
    /// The status of a record that was just made.
    pub(super) fn new() -> Self {
        Self(ModuleStatus::New)
    }

    pub(crate) fn get(&self) -> ModuleStatus {
        self.0
    }

    fn set(&mut self, status: ModuleStatus) {
        self.0 = status;
    }
}

// ── Loading ────────────────────────────────────────────────────────

/// A module whose requests are being looked at, and the next of them.
struct Cursor {
    module: ModuleId,
    next: usize,
}

impl VmInner {
    /// ECMA-262 §16.2.1.6.1.1 LoadRequestedModules.
    pub(crate) fn load_requested_modules(
        &mut self,
        module: ModuleId,
        load_state: Option<LoadState>,
    ) -> ObjectId {
        let promise = create_promise(self);
        let load = self.modules.open_load(promise, load_state);
        self.walk_requests(load, module);
        promise
    }

    /// ECMA-262 §16.2.1.11 FinishLoadingImportedModule, for a request that the
    /// loader answers after its call.  A token without a row does nothing: it was
    /// answered before, or the requests were dropped.
    pub(crate) fn finish_loading_imported_module(
        &mut self,
        token: LoadToken,
        result: Result<ModuleId, LoadFailure>,
    ) {
        if let Some((load, module)) = self.take_answer(token, result) {
            self.walk_requests(load, module);
        }
    }

    /// Drop every load and every request.  The promises stay pending, and an
    /// answer that still comes finds nothing.
    pub(crate) fn drop_pending_module_loads(&mut self) {
        self.modules.drop_pending();
    }

    /// ECMA-262 §16.2.1.6.1.1.1 InnerModuleLoading, from `module` on.  A loop: the
    /// depth of the graph is in `cursors`.  While the loader runs, nothing here
    /// borrows from the VM.
    fn walk_requests(&mut self, load: LoadId, module: ModuleId) {
        let mut cursors = Vec::new();
        self.enter_module(load, module, &mut cursors);
        // Step 2.d.iv: a load that has ended asks for nothing more.
        while self.modules.loads.contains_key(&load) {
            let Some(cursor) = cursors.last_mut() else {
                return;
            };
            let (referrer, request) = (cursor.module, cursor.next);
            cursor.next += 1;
            let record = self.modules.record(referrer);
            if request == record.requests.len() {
                cursors.pop();
                self.leave_module(load);
                continue;
            }
            // Step 2.d.ii.
            if let Some(loaded) = record.loaded[request] {
                self.enter_module(load, loaded, &mut cursors);
                continue;
            }
            // Step 2.d.iii.
            let requests = Rc::clone(&record.requests);
            let load_state = self.modules.load_mut(load).load_state;
            let token = self.modules.open_request(PendingRequest {
                referrer,
                request,
                payload: Payload::Graph(load),
            });
            let answer = match self.modules.loader.clone() {
                Some(loader) => loader.load_imported_module(
                    Referrer::Module(referrer),
                    &requests[request],
                    load_state,
                    token,
                ),
                // VM-defined, as is the text.
                None => LoadAnswer::Now(Err(LoadFailure::New {
                    kind: LoadErrorKind::TypeError,
                    message: "no module loader is installed".to_owned(),
                })),
            };
            if let LoadAnswer::Now(result) = answer {
                if let Some((load, module)) = self.take_answer(token, result) {
                    self.enter_module(load, module, &mut cursors);
                }
            }
        }
    }

    /// Steps 1 and 2.a to 2.c of InnerModuleLoading.  A module whose requests are
    /// not looked at goes to steps 3 to 5 at once.
    fn enter_module(&mut self, load: LoadId, module: ModuleId, cursors: &mut Vec<Cursor>) {
        let record = self.modules.record(module);
        let is_new = record.status.get() == ModuleStatus::New;
        let count = record.requests.len();
        let state = self.modules.load_mut(load);
        if is_new && state.visited.insert(module) {
            state.pending_modules += count;
            cursors.push(Cursor { module, next: 0 });
        } else {
            self.leave_module(load);
        }
    }

    /// Steps 3 to 5 of InnerModuleLoading.
    fn leave_module(&mut self, load: LoadId) {
        let state = self.modules.load_mut(load);
        debug_assert!(state.pending_modules >= 1);
        state.pending_modules -= 1;
        if state.pending_modules == 0 {
            self.end_load(load, Ok(()));
        }
    }

    /// Take the answer to a request, which can be given once.  A module is noted
    /// in the referrer, also if the load has ended.  Returns where the walk goes
    /// on: the load and the module.
    fn take_answer(
        &mut self,
        token: LoadToken,
        result: Result<ModuleId, LoadFailure>,
    ) -> Option<(LoadId, ModuleId)> {
        let request = self.modules.requests.remove(&token)?;
        if let Ok(module) = result {
            self.modules
                .note_loaded(request.referrer, request.request, module);
        }
        // ECMA-262 §16.2.1.6.1.1.2 ContinueModuleLoading.
        let Payload::Graph(load) = request.payload;
        if !self.modules.loads.contains_key(&load) {
            return None;
        }
        match result {
            Ok(module) => Some((load, module)),
            Err(failure) => {
                self.end_load(load, Err(failure));
                None
            }
        }
    }

    /// End a load: its row goes, and its promise is settled.
    fn end_load(&mut self, load: LoadId, result: Result<(), LoadFailure>) {
        let load = self.modules.close_load(load);
        let mut roots = self.push_stack_scope();
        roots.stack.push(JsValue::Object(load.promise));
        let vm = &mut *roots;
        // The promise is the VM's own and is settled here only, so its gate is open.
        // A new error object is made with the promise on the stack, and is stored in
        // the promise with no allocation between.
        let _ = match result {
            Ok(()) => {
                vm.modules.mark_unlinked(load.visited);
                settle_promise_gated(vm, load.promise, false, JsValue::Undefined)
            }
            Err(LoadFailure::New { kind, message }) => {
                let error = match kind {
                    LoadErrorKind::TypeError => VmError::type_error(message),
                };
                reject_with_error(vm, load.promise, &error)
            }
            Err(LoadFailure::Value(value)) => {
                reject_with_error(vm, load.promise, &VmError::throw(value))
            }
        };
    }
}

impl Modules {
    /// Step 1 of FinishLoadingImportedModule.  The first answer stays.
    fn note_loaded(&mut self, referrer: ModuleId, request: usize, module: ModuleId) {
        // Asks that the record is there, at the call that gave the id.
        let _ = self.record(module);
        let entry = &mut self.record_mut(referrer).loaded[request];
        debug_assert!(
            entry.is_none_or(|loaded| loaded == module),
            "the loader gave two modules for one request"
        );
        entry.get_or_insert(module);
    }

    /// Step 5.b of InnerModuleLoading.
    fn mark_unlinked(&mut self, visited: impl IntoIterator<Item = ModuleId>) {
        for module in visited {
            let status = &mut self.record_mut(module).status;
            if status.get() == ModuleStatus::New {
                status.set(ModuleStatus::Unlinked);
            }
        }
    }
}
