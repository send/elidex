//! How a document ends.

use elidex_script_session::{HostDriver, ScriptContext};

use crate::PipelineResult;

impl PipelineResult {
    /// Destroy this document without any event (HTML §7.5.10 *destroy a document*).
    /// Idempotent.
    pub(crate) fn destroy(&mut self) {
        self.dom.mark_destroyed(self.document);
        self.teardown_document();
    }

    /// Whether this document is destroyed.
    pub(crate) fn is_destroyed(&self) -> bool {
        self.dom.is_destroyed(self.document)
    }

    /// Release this document's browsing-context-scoped resources (force-close
    /// WS/SSE connections + terminate dedicated workers). Bracketless:
    /// `HostDriver::teardown_document` manages its own bind/unbind (it is
    /// terminal, not a per-turn deliver helper). Idempotent.
    #[allow(unsafe_code)]
    fn teardown_document(&mut self) {
        self.clear_document_animations();
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: `ctx` borrows `self.session` / `self.dom` exclusively for this
        // call and nothing else accesses them meanwhile — the `with_bound`
        // unaliased contract, upheld here because the call is synchronous and
        // terminal.
        unsafe {
            self.runtime.teardown_document(&mut ctx);
        }
    }
}
