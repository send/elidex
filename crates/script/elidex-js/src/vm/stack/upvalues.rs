//! Reading, writing and closing the cells that closures capture.

use super::super::frame::UpvalueState;
use super::super::value::JsValue;
use super::super::VmInner;

impl VmInner {
    /// Close each `Open` upvalue in `upvalue_ids` with its stack slot's
    /// current value.
    ///
    /// Never panics while a panic is unwinding: the `VmStackScope` /
    /// `VmTempRoot` panic branch calls it (through [`Self::unwind_to`])
    /// from `Drop`, where a second panic aborts the process.  An unknown
    /// upvalue or a slot past the end of the stack is a corrupted frame:
    /// outside unwinding it panics (in every build), and while unwinding
    /// the upvalue is skipped or closed with `undefined` rather than left
    /// `Open` past the end.
    pub(crate) fn close_upvalues(
        &mut self,
        upvalue_ids: impl IntoIterator<Item = super::value::UpvalueId>,
    ) {
        for uv_id in upvalue_ids {
            let Some(upvalue) = self.upvalues.get(uv_id.0 as usize) else {
                assert!(
                    std::thread::panicking(),
                    "close_upvalues: unknown {uv_id:?}"
                );
                continue;
            };
            if let UpvalueState::Open { frame_base, slot } = upvalue.state {
                let idx = frame_base + slot as usize;
                assert!(
                    idx < self.stack.len() || std::thread::panicking(),
                    "close_upvalues: slot {idx} past the stack end {}",
                    self.stack.len(),
                );
                let val = self.stack.get(idx).copied().unwrap_or(JsValue::Undefined);
                self.upvalues[uv_id.0 as usize].state = UpvalueState::Closed(val);
            }
        }
    }

    /// Detach the cell that the closures over local `slot` of frame
    /// `frame_idx` share, if there is one.  It leaves the slot and is closed
    /// with the current value, so only those closures hold it, and the next
    /// capture of the slot makes a new one.
    pub(crate) fn close_local(&mut self, frame_idx: usize, slot: usize) {
        let frame = &mut self.frames[frame_idx];
        let Some(id) = frame.shared_upvalues.get_mut(slot).and_then(Option::take) else {
            return;
        };
        self.close_upvalues([id]);
    }

    pub(crate) fn read_upvalue(&self, uv_id: super::value::UpvalueId) -> JsValue {
        match self.upvalues[uv_id.0 as usize].state {
            UpvalueState::Open { frame_base, slot } => self.stack[frame_base + slot as usize],
            UpvalueState::Closed(val) => val,
        }
    }

    pub(crate) fn write_upvalue(&mut self, uv_id: super::value::UpvalueId, val: JsValue) {
        match self.upvalues[uv_id.0 as usize].state {
            UpvalueState::Open { frame_base, slot } => {
                self.stack[frame_base + slot as usize] = val;
            }
            UpvalueState::Closed(ref mut v) => {
                *v = val;
            }
        }
    }
}
