//! A class's public instance fields: the record on its constructor
//! (ECMA-262 §15.7.14 ClassDefinitionEvaluation step 30, `[[Fields]]`), and the
//! op that defines them on an instance (§7.3.33 InitializeInstanceElements).

use super::frame::FrameThisEnv;
use super::value::{CallMode, JsValue, ObjectId, ObjectKind, PropertyKey, VmError};
use super::VmInner;

/// What defining a class's public instance fields needs at run time.
///
/// VM-defined: one function defines all the fields in source order, so the
/// names that are not computed and the initializers are in its bytecode.
pub(crate) struct InstanceElements {
    /// Called with the instance as `this` and the computed keys as arguments.
    pub(crate) initializer: ObjectId,
    /// The computed keys, in source order, as converted when the class was
    /// evaluated (§15.7.10 ClassFieldDefinitionEvaluation step 1).
    pub(crate) computed_keys: Box<[PropertyKey]>,
}

impl VmInner {
    /// `SetInstanceElements` — `[ctor key1..keyN init -- ctor]`.
    pub(super) fn op_set_instance_elements(&mut self, key_count: usize) -> Result<(), VmError> {
        let JsValue::Object(initializer) = self.pop()? else {
            return Err(VmError::internal("SetInstanceElements: no initializer"));
        };
        let start = self
            .stack
            .len()
            .checked_sub(key_count)
            .ok_or_else(|| VmError::internal("SetInstanceElements: stack underflow"))?;
        let computed_keys = self
            .stack
            .drain(start..)
            .map(|key| match key {
                JsValue::String(s) => Ok(PropertyKey::String(s)),
                JsValue::Symbol(s) => Ok(PropertyKey::Symbol(s)),
                _ => Err(VmError::internal("SetInstanceElements: not a property key")),
            })
            .collect::<Result<_, _>>()?;
        let JsValue::Object(ctor) = self.peek()? else {
            return Err(VmError::internal("SetInstanceElements: no constructor"));
        };
        let ObjectKind::Function(function) = &mut self.get_object_mut(ctor).kind else {
            return Err(VmError::internal("SetInstanceElements: not a function"));
        };
        function.instance_elements = Some(Box::new(InstanceElements {
            initializer,
            computed_keys,
        }));
        Ok(())
    }

    /// `InitializeFields` — `[ -- undefined]`.  Pushes the frame of the
    /// recorded initializer, called on the constructor's `this`, as
    /// `Op::CallMethod` would: its return leaves the undefined, and a throw
    /// goes through the constructor's frame.  Without a record, pushes the
    /// undefined itself.  The caller throws an error of this function, a
    /// refused push included, as `Op::CallMethod` does.
    pub(super) fn op_initialize_fields(&mut self) -> Result<(), VmError> {
        let frame = self
            .frames
            .last()
            .ok_or_else(|| VmError::internal("InitializeFields: no frame"))?;
        // §13.3.7.1 step 12 also runs in arrows sharing the constructor's record.
        let (ctor, _) = self.constructor_context(frame)?;
        let ObjectKind::Function(function) = &self.get_object(ctor).kind else {
            return Err(VmError::internal("InitializeFields: not a function"));
        };
        let Some(elements) = &function.instance_elements else {
            self.stack.push(JsValue::Undefined);
            return Ok(());
        };
        let receiver = self.this_binding(&frame.this_env)??;
        let initializer = elements.initializer;
        let key_count = elements.computed_keys.len();
        let callee = self
            .extract_js_callee(initializer)
            .ok_or_else(|| VmError::internal("InitializeFields: no initializer"))?;
        let keys = elements.computed_keys.iter().map(|key| match *key {
            PropertyKey::String(s) => JsValue::String(s),
            PropertyKey::Symbol(s) => JsValue::Symbol(s),
        });
        let operands: Vec<_> = [receiver, JsValue::Object(initializer)]
            .into_iter()
            .chain(keys)
            .collect();
        self.stack.extend(operands);
        self.push_js_call_frame(
            callee,
            FrameThisEnv::bound(receiver),
            key_count,
            2,
            None,
            CallMode::Call,
        )
    }
}
