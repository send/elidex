//! The status of a module record, and the walks over a graph of records that
//! change it.

use std::rc::Rc;

use super::super::natives_promise::{create_promise, reject_with_error, settle_promise_gated};
use super::super::script_table::ThrowScript;
use super::super::value::{JsValue, ObjectId, VmError};
use super::super::VmInner;
use super::loader::{
    LoadAnswer, LoadErrorKind, LoadFailure, LoadId, LoadState, LoadToken, Payload, PendingRequest,
    Referrer,
};
use super::{broken, ModuleId, Modules};

/// `[[Status]]` of a Cyclic Module Record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ModuleStatus {
    New,
    /// Every module of its graph is loaded.
    Unlinked,
    /// On the stack of the Link under way.
    Linking {
        ancestor_index: u32,
    },
    Linked,
    /// On the stack of the Evaluate under way.
    Evaluating {
        ancestor_index: u32,
    },
    Evaluated(Evaluated),
}

/// How the evaluation of a module ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Evaluated {
    /// Its component is complete.  `cycle_root` is the `[[CycleRoot]]`.
    Done { cycle_root: ModuleId },
    /// Its body, or a module it needs, threw.
    Failed(EvaluationError),
}

/// `[[EvaluationError]]`: the thrown value, and the script of its first throw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EvaluationError {
    pub(super) value: JsValue,
    pub(super) script: ThrowScript,
}

impl From<EvaluationError> for VmError {
    fn from(error: EvaluationError) -> Self {
        let EvaluationError { value, script } = error;
        Self {
            script,
            ..Self::throw(value)
        }
    }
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

    /// The value that the module failed with, for the collector.
    pub(in crate::vm) fn kept_error(&self) -> Option<JsValue> {
        match self.0 {
            ModuleStatus::Evaluated(Evaluated::Failed(error)) => Some(error.value),
            _ => None,
        }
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

// ── The walks of Link and Evaluate ───────────────────────────────

/// A module of a depth-first walk whose requests are being looked at.
struct DfsCursor {
    module: ModuleId,
    /// `moduleIndex` of the algorithm.
    index: u32,
    next: usize,
}

/// The state of a depth-first walk over a graph.  The depth of the graph is in
/// `cursors`.
#[derive(Default)]
struct Dfs {
    cursors: Vec<DfsCursor>,
    /// `stack` of the algorithm: the modules whose component is not complete.
    component: Vec<ModuleId>,
    next_index: u32,
}

impl Dfs {
    /// Steps 5 to 8 of InnerModuleLinking, 6 to 10 of InnerModuleEvaluation.
    /// Returns the index of the module.
    fn enter(&mut self, module: ModuleId) -> u32 {
        let index = self.next_index;
        self.next_index += 1;
        self.component.push(module);
        self.cursors.push(DfsCursor {
            module,
            index,
            next: 0,
        });
        index
    }
}

/// Keeps the module that a walk started from, and with it the graph, for as long
/// as the walk runs.
struct Walk<'a>(&'a mut VmInner);

impl Drop for Walk<'_> {
    fn drop(&mut self) {
        self.0.modules.walk = None;
    }
}

impl VmInner {
    /// Neither a job nor code of the host runs inside a walk, so there is one at a
    /// time.
    fn open_walk(&mut self, module: ModuleId) -> Walk<'_> {
        debug_assert!(self.modules.walk.is_none(), "a walk is under way");
        self.modules.walk = Some(module);
        Walk(self)
    }
}

// ── Linking ────────────────────────────────────────────────────────

impl VmInner {
    /// ECMA-262 §16.2.1.6.1.2 Link.
    pub(crate) fn link_module(&mut self, module: ModuleId) -> Result<(), VmError> {
        let walk = self.open_walk(module);
        let vm = &mut *walk.0;
        let mut dfs = Dfs::default();
        let result = vm.link_graph(module, &mut dfs);
        debug_assert!(result.is_err() || dfs.component.is_empty());
        // Step 4.a.
        for member in dfs.component {
            vm.modules.set_status(member, ModuleStatus::Unlinked);
        }
        result
    }

    /// ECMA-262 §16.2.1.6.1.2.1 InnerModuleLinking, as a loop.
    fn link_graph(&mut self, module: ModuleId, dfs: &mut Dfs) -> Result<(), VmError> {
        match self.modules.status(module) {
            ModuleStatus::Unlinked => self.modules.start_linking(module, dfs),
            ModuleStatus::Linked | ModuleStatus::Evaluated(_) => return Ok(()),
            ModuleStatus::New | ModuleStatus::Linking { .. } | ModuleStatus::Evaluating { .. } => {
                return Err(broken("Link needs a module whose graph is loaded"));
            }
        }
        while let Some(cursor) = dfs.cursors.last_mut() {
            let (module, index, request) = (cursor.module, cursor.index, cursor.next);
            let loaded = &self.modules.record(module).loaded;
            if request == loaded.len() {
                self.initialize_module_environment(module)
                    .map_err(|error| error.or_script(Some(self.modules.record(module).script)))?;
                if self.modules.ancestor_index(module)? == index {
                    self.modules
                        .complete_component(module, ModuleStatus::Linked, dfs)?;
                }
                dfs.cursors.pop();
                continue;
            }
            // Step 9.  A module that is entered here is looked at again when it is
            // done.
            #[allow(clippy::cast_possible_truncation)] // the index of a request is a `u32`
            let required = self.modules.imported_module(module, request as u32)?;
            match self.modules.status(required) {
                ModuleStatus::Unlinked => {
                    self.modules.start_linking(required, dfs);
                    continue;
                }
                // Step 9.c.iii.
                ModuleStatus::Linking { ancestor_index } => {
                    let own = self.modules.ancestor_index(module)?;
                    let ancestor_index = own.min(ancestor_index);
                    self.modules
                        .set_status(module, ModuleStatus::Linking { ancestor_index });
                }
                ModuleStatus::Linked | ModuleStatus::Evaluated(_) => {}
                ModuleStatus::New | ModuleStatus::Evaluating { .. } => {
                    return Err(broken("a module of a loaded graph can be linked"));
                }
            }
            cursor.next += 1;
        }
        Ok(())
    }
}

// ── Evaluation ─────────────────────────────────────────────────────

impl VmInner {
    /// ECMA-262 §16.2.1.6.1.3 Evaluate.
    pub(crate) fn evaluate_module(&mut self, module: ModuleId) -> ObjectId {
        // Step 3.
        let module = match self.modules.status(module) {
            ModuleStatus::Evaluated(Evaluated::Done { cycle_root }) => cycle_root,
            _ => module,
        };
        // Step 4.
        if let Some(promise) = self.modules.record(module).evaluation_promise {
            return promise;
        }
        let walk = self.open_walk(module);
        let vm = &mut *walk.0;
        // Steps 6 and 7.  From here on the record keeps the promise.
        let promise = create_promise(vm);
        vm.modules.record_mut(module).evaluation_promise = Some(promise);
        let mut dfs = Dfs::default();
        let result = vm.evaluate_graph(module, &mut dfs);
        debug_assert!(result.is_err() || dfs.component.is_empty());
        // The promise is the VM's own and is settled here only, so its gate is open.
        let _ = match result {
            Ok(()) => settle_promise_gated(vm, promise, false, JsValue::Undefined),
            Err(error) => {
                // Step 9.  Nothing allocates between the making of an error object
                // and its place in the records and the promise.
                let error = EvaluationError {
                    value: vm.vm_error_to_thrown(&error),
                    script: error.script,
                };
                let failed = ModuleStatus::Evaluated(Evaluated::Failed(error));
                for member in dfs.component {
                    vm.modules.set_status(member, failed);
                }
                reject_with_error(vm, promise, &error.into())
            }
        };
        promise
    }

    /// ECMA-262 §16.2.1.6.1.3.1 InnerModuleEvaluation, as a loop.
    fn evaluate_graph(&mut self, module: ModuleId, dfs: &mut Dfs) -> Result<(), VmError> {
        match self.modules.status(module) {
            ModuleStatus::Linked => self.modules.start_evaluating(module, dfs),
            ModuleStatus::Evaluated(Evaluated::Done { .. }) => return Ok(()),
            // Step 2.b.
            ModuleStatus::Evaluated(Evaluated::Failed(error)) => return Err(error.into()),
            ModuleStatus::New
            | ModuleStatus::Unlinked
            | ModuleStatus::Linking { .. }
            | ModuleStatus::Evaluating { .. } => {
                return Err(broken("Evaluate needs a linked module"));
            }
        }
        while let Some(cursor) = dfs.cursors.last_mut() {
            let (module, index, request) = (cursor.module, cursor.index, cursor.next);
            let record = self.modules.record(module);
            if request == record.loaded.len() {
                let script = record.script;
                self.execute_module(module)
                    .map_err(|error| error.or_script(Some(script)))?;
                // Step 16.
                if self.modules.ancestor_index(module)? == index {
                    let done = Evaluated::Done { cycle_root: module };
                    self.modules
                        .complete_component(module, ModuleStatus::Evaluated(done), dfs)?;
                }
                dfs.cursors.pop();
                continue;
            }
            // Step 11.  A module that is entered here is looked at again when it is
            // done.
            #[allow(clippy::cast_possible_truncation)] // the index of a request is a `u32`
            let required = self.modules.imported_module(module, request as u32)?;
            match self.modules.status(required) {
                ModuleStatus::Linked => {
                    self.modules.start_evaluating(required, dfs);
                    continue;
                }
                // Step 11.c.iii.
                ModuleStatus::Evaluating { ancestor_index } => {
                    let own = self.modules.ancestor_index(module)?;
                    let ancestor_index = own.min(ancestor_index);
                    self.modules
                        .set_status(module, ModuleStatus::Evaluating { ancestor_index });
                }
                // Step 11.c.iv.
                ModuleStatus::Evaluated(Evaluated::Done { cycle_root }) => {
                    debug_assert!(matches!(
                        self.modules.status(cycle_root),
                        ModuleStatus::Evaluated(Evaluated::Done { .. })
                    ));
                }
                ModuleStatus::Evaluated(Evaluated::Failed(error)) => return Err(error.into()),
                ModuleStatus::New | ModuleStatus::Unlinked | ModuleStatus::Linking { .. } => {
                    return Err(broken("a module of a linked graph is linked"));
                }
            }
            cursor.next += 1;
        }
        Ok(())
    }

    /// Steps 12 and 13 of InnerModuleEvaluation, with ECMA-262 §16.2.1.7.3.2
    /// ExecuteModule.
    fn execute_module(&mut self, module: ModuleId) -> Result<(), VmError> {
        let record = self.modules.record(module);
        if record.has_top_level_await {
            // The refusal and its text are VM-defined.
            return Err(VmError::type_error("top-level await is not supported"));
        }
        let body = record.body;
        debug_assert_eq!(self.get_compiled(body).module, Some(module));
        debug_assert_eq!(self.script_of_function(body), Some(record.script));
        self.run_module_function(body)
    }
}

impl Modules {
    fn status(&self, module: ModuleId) -> ModuleStatus {
        self.record(module).status.get()
    }

    fn set_status(&mut self, module: ModuleId, status: ModuleStatus) {
        self.record_mut(module).status.set(status);
    }

    /// Steps 4 to 8 of InnerModuleLinking.
    fn start_linking(&mut self, module: ModuleId, dfs: &mut Dfs) {
        let ancestor_index = dfs.enter(module);
        self.set_status(module, ModuleStatus::Linking { ancestor_index });
    }

    /// Steps 5 to 10 of InnerModuleEvaluation.
    fn start_evaluating(&mut self, module: ModuleId, dfs: &mut Dfs) {
        let ancestor_index = dfs.enter(module);
        self.set_status(module, ModuleStatus::Evaluating { ancestor_index });
    }

    /// `[[DFSAncestorIndex]]` of a module on the stack of the walk.
    fn ancestor_index(&self, module: ModuleId) -> Result<u32, VmError> {
        match self.status(module) {
            ModuleStatus::Linking { ancestor_index }
            | ModuleStatus::Evaluating { ancestor_index } => Ok(ancestor_index),
            _ => Err(broken("a module on the stack is being linked or evaluated")),
        }
    }

    /// Step 13.b of InnerModuleLinking and 16.b of InnerModuleEvaluation: the
    /// component that `module` was the first of is complete, and each member gets
    /// `status`.
    fn complete_component(
        &mut self,
        module: ModuleId,
        status: ModuleStatus,
        dfs: &mut Dfs,
    ) -> Result<(), VmError> {
        loop {
            let member = dfs.component.pop();
            let member = member.ok_or_else(|| broken("the module is on the stack"))?;
            self.set_status(member, status);
            if member == module {
                return Ok(());
            }
        }
    }
}
