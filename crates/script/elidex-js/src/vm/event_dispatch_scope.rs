//! An event under dispatch: its dispatch flag (DOM §2.9 steps 1 and 10) is a field of the
//! event object, and its GC root is an entry of the value stack.

use super::value::{JsValue, ObjectId, ObjectKind};
use super::VmInner;

/// The root of one dispatch, for [`VmInner::leave_event_dispatch`].
pub(crate) struct DispatchMark {
    pub(crate) event: ObjectId,
    stack_len: usize,
    frames: usize,
}

impl VmInner {
    /// Root `event` and set its dispatch flag.
    ///
    /// VM-defined: a dispatch with an event object uses one slot of the value stack. So a
    /// listener called at the last free slot is refused (`resource_limit::MAX_STACK_SLOTS`).
    pub(crate) fn enter_event_dispatch(&mut self, event: ObjectId) -> DispatchMark {
        let mark = DispatchMark {
            event,
            stack_len: self.stack.len(),
            frames: self.frames.len(),
        };
        self.stack.push(JsValue::Object(event));
        self.event_state_mut(event).dispatching = true;
        mark
    }

    /// Release the root. The flag is still set only if a panic skipped step 10. Then do
    /// steps 7–10 here, but not step 11, which can allocate.
    pub(crate) fn leave_event_dispatch(&mut self, mark: &DispatchMark) {
        if self.is_event_dispatching(mark.event) {
            debug_assert!(std::thread::panicking(), "a dispatch ended before step 10");
            let _ = self.finish_dispatch(mark.event);
        }
        self.release_temp_root(mark.stack_len, mark.frames, JsValue::Object(mark.event));
    }

    pub(crate) fn event_dispatch_scope(&mut self, event: ObjectId) -> DispatchScope<'_> {
        let mark = self.enter_event_dispatch(event);
        DispatchScope { vm: self, mark }
    }

    pub(crate) fn is_event_dispatching(&self, event: ObjectId) -> bool {
        matches!(&self.get_object(event).kind, ObjectKind::Event { state, .. } if state.dispatching)
    }
}

/// Keeps an event under dispatch while it borrows the VM. The shell entry cannot hold that
/// borrow; there a frame of the engine has the mark.
pub(crate) struct DispatchScope<'a> {
    pub(crate) vm: &'a mut VmInner,
    mark: DispatchMark,
}

impl Drop for DispatchScope<'_> {
    fn drop(&mut self) {
        self.vm.leave_event_dispatch(&self.mark);
    }
}
