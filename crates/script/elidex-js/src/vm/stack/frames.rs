//! How a frame is left and how an abrupt completion is routed.

use super::super::frame::HandlerEntry;
use super::super::script_table::ScriptId;
use super::super::value::{FrameCompletion, JsValue};
use super::super::VmInner;

impl VmInner {
    /// Try to handle an exception by finding a handler in the current or parent frames.
    /// Returns `true` if a handler was found and ip was redirected, `false` if unhandled.
    /// `script` is the script of the exception: it is read before this removes
    /// the frame that the exception was thrown in.
    pub(crate) fn handle_exception(
        &mut self,
        thrown_value: JsValue,
        script: Option<ScriptId>,
        entry_frame_depth: usize,
    ) -> bool {
        // Search from the current frame outward.
        loop {
            if self.frames.is_empty() {
                return false;
            }
            let frame_idx = self.frames.len() - 1;

            if self.route_abrupt(FrameCompletion::Throw(thrown_value, script.into())) {
                return true;
            }

            // No handler in this frame — pop it and try the parent.
            if frame_idx <= entry_frame_depth {
                return false;
            }
            let frame = self.frames.pop().unwrap();
            self.close_upvalues(frame.open_upvalue_ids());
            self.stack.truncate(frame.cleanup_base);
        }
    }

    /// ECMA-262 §14.15.3. Leaving an active finally abruptly supersedes
    /// its completion. A catch nested *inside* it stops unwinding earlier.
    pub(in crate::vm) fn route_abrupt(&mut self, completion: FrameCompletion) -> bool {
        let frame = self.frames.last_mut().expect("active frame");
        while let Some(entry) = frame.exception_handlers.pop() {
            let HandlerEntry::Protected {
                catch_ip,
                finally_ip,
                stack_depth,
            } = entry
            else {
                continue;
            };
            if let (FrameCompletion::Throw(value, script), Some(ip)) = (completion, catch_ip) {
                self.current_exception = (value, script);
                self.stack.truncate(stack_depth);
                frame.ip = ip as usize;
                return true;
            }
            if let Some(ip) = finally_ip {
                self.stack.truncate(stack_depth);
                frame
                    .exception_handlers
                    .push(HandlerEntry::Finally(completion));
                frame.ip = ip as usize;
                return true;
            }
        }
        false
    }

    pub(crate) fn pop_frame(&mut self) {
        if let Some(frame) = self.frames.pop() {
            self.close_upvalues(frame.open_upvalue_ids());
            self.stack.truncate(frame.cleanup_base);
        }
    }

    /// Unwind the VM to a saved depth, `frames_len` frames and
    /// `stack_len` stack slots: pop every frame above `frames_len`, top
    /// down, closing its upvalues while the stack slots they read still
    /// exist, then truncate the stack.  Top down, so a closure escaped
    /// from frame N that captures frame N-1's local still observes the
    /// snapshot taken at frame N-1's close.  Closing after the truncate would
    /// read past the end (an `Open { frame_base, slot }` indexes the
    /// stack absolutely).  Every unwind to a saved depth uses it:
    /// `with_call_mode`'s exit and the panic branch of the GC-root guards
    /// `VmStackScope` / `VmTempRoot`
    /// (`#11-vm-stack-guard-panic-unwind-order`).  The per-frame pops
    /// (`pop_frame` and the dispatcher's throw cleanup, which repeats its
    /// three steps inline) keep the same close-before-truncate order frame
    /// by frame.
    pub(crate) fn unwind_to(&mut self, frames_len: usize, stack_len: usize) {
        while self.frames.len() > frames_len {
            let frame = self
                .frames
                .pop()
                .expect("frames.len() > frames_len per loop guard");
            self.close_upvalues(frame.open_upvalue_ids());
        }
        self.stack.truncate(stack_len);
    }
}
