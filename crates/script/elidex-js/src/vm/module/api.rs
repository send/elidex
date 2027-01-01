//! The methods of [`Vm`] for an embedder that runs modules.

use std::rc::Rc;

use super::super::value::{ObjectId, VmError};
use super::super::Vm;
use super::{LoadFailure, LoadState, LoadToken, ModuleId, ModuleLoader, ParsedModule};

impl Vm {
    /// Parse the source text of a module and make its record.
    ///
    /// The caller owns the record until it gives the [`ParsedModule`] to
    /// [`Self::release_module`].  The value and its id belong to this VM and end
    /// with it.
    ///
    /// # Errors
    ///
    /// A source that does not parse is a thrown SyntaxError object, which is valid
    /// until the next call into the VM that can allocate.  If the VM refused the
    /// source at a limit, [`VmError::is_resource_limit`] is true.
    pub fn parse_module(&mut self, source: &str) -> Result<ParsedModule, VmError> {
        self.inner.parse_module(source)
    }

    /// Give up a module record.  It stays for as long as something else leads to
    /// it: a load, a module that has loaded it, or a function of the module.
    ///
    /// # Panics
    ///
    /// Can panic if `module` is of another VM.
    pub fn release_module(&mut self, module: ParsedModule) {
        self.inner.release_module(module);
    }

    /// Install the loader that this VM asks for modules.  Without one, a module that
    /// requests another does not load: its load is rejected with a TypeError.
    pub fn set_module_loader(&mut self, loader: Rc<dyn ModuleLoader>) {
        self.inner.modules.loader = Some(loader);
    }

    /// Load the graph of `module` (ECMA-262 §16.2.1.6.1.1 LoadRequestedModules) and
    /// return the promise of the load.  Core hands `load_state` to the loader with
    /// each request of this load.
    ///
    /// The promise is valid until the next call into the VM that can allocate.  While
    /// the load is under way, the VM keeps it.
    ///
    /// # Panics
    ///
    /// Panics if the record of `module` has been collected.
    pub fn load_requested_modules(
        &mut self,
        module: ModuleId,
        load_state: Option<LoadState>,
    ) -> ObjectId {
        self.inner.load_requested_modules(module, load_state)
    }

    /// Answer a request that the loader answered with
    /// [`LoadAnswer::Later`](super::LoadAnswer::Later) (ECMA-262 §16.2.1.11
    /// FinishLoadingImportedModule).
    ///
    /// The first answer for a token counts, and any other does nothing; so does an
    /// answer after [`Self::drop_pending_module_loads`].  After its load has failed,
    /// an answer only tells the referrer which module it asked for.
    ///
    /// `token` and what `result` names must be of this VM.  The token of another VM
    /// can be equal to one of this VM and would answer that request.
    ///
    /// # Panics
    ///
    /// Panics if the record that `result` names has been collected.
    pub fn finish_loading_imported_module(
        &mut self,
        token: LoadToken,
        result: Result<ModuleId, LoadFailure>,
    ) {
        self.inner.finish_loading_imported_module(token, result);
    }

    /// Link `module` and every module it leads to (ECMA-262 §16.2.1.6.1.2 Link),
    /// once its graph is loaded.  A graph that is linked already stays as it is.
    ///
    /// # Errors
    ///
    /// A SyntaxError if an imported or re-exported name is missing or ambiguous, and
    /// a TypeError for a module namespace, which is not supported.  The module is
    /// not linked then and can be given again; each call makes a new error.
    ///
    /// # Panics
    ///
    /// Panics if the record of `module` has been collected.
    pub fn link_module(&mut self, module: ModuleId) -> Result<(), VmError> {
        self.inner.link_module(module)
    }

    /// Evaluate `module` and every module it leads to (ECMA-262 §16.2.1.6.1.3
    /// Evaluate), once it is linked, and return the promise of the evaluation.  Each
    /// body runs at most once.  What one throws is kept, and rejects the promise of
    /// every module that needs it.
    ///
    /// Another call for the module gives the same promise, as does one for any module
    /// of the same cycle if the evaluation did not fail.  The promise is valid for as
    /// long as the record is kept.
    ///
    /// A module with an `await` at its top level does not run, and its promise is
    /// rejected with a TypeError: this is not supported.
    ///
    /// No microtask checkpoint is performed; that is for the caller.
    ///
    /// # Panics
    ///
    /// Panics if the record of `module` has been collected.
    pub fn evaluate_module(&mut self, module: ModuleId) -> ObjectId {
        self.inner.evaluate_module(module)
    }

    /// Forget every load that is under way and every request that waits, as at the
    /// end of a document.  The promises of the loads stay pending.
    pub fn drop_pending_module_loads(&mut self) {
        self.inner.drop_pending_module_loads();
    }
}
