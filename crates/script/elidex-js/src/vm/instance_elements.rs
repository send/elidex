//! A class's public instance fields: the record on its constructor
//! (ECMA-262 §15.7.14 ClassDefinitionEvaluation step 30, [[Fields]]).

use super::value::{JsValue, ObjectId, ObjectKind, PropertyKey, VmError};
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
}
