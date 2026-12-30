//! A class's instance elements: the record on its constructor
//! (ECMA-262 §15.7.14 ClassDefinitionEvaluation steps 29-30,
//! `[[PrivateMethods]]` and `[[Fields]]`), and the op that adds them to an
//! instance (§7.3.33 InitializeInstanceElements).

use super::frame::FrameThisEnv;
use super::value::{CallMode, JsValue, ObjectId, ObjectKind, PropertyKey, VmError};
use super::VmInner;

/// What adding a class's instance elements needs at run time.
///
/// VM-defined: one brand stands for all the private methods and accessors, and
/// one function defines all the fields in source order, so the names that are
/// not computed and the initializers are in its bytecode.
#[derive(Default)]
pub(crate) struct InstanceElements {
    /// The brand of the instance methods and accessors, a name cell.
    pub(crate) brand: Option<ObjectId>,
    /// The function that defines the fields, called with the instance as
    /// `this` and the computed keys as arguments.
    pub(crate) initializer: Option<ObjectId>,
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
        let computed_keys: Box<[_]> = self
            .stack
            .drain(start..)
            .map(|key| match key {
                JsValue::String(s) => Ok(PropertyKey::String(s)),
                JsValue::Symbol(s) => Ok(PropertyKey::Symbol(s)),
                _ => Err(VmError::internal("SetInstanceElements: not a property key")),
            })
            .collect::<Result<_, _>>()?;
        let record = self.instance_record("SetInstanceElements")?;
        record.initializer = Some(initializer);
        record.computed_keys = computed_keys;
        Ok(())
    }

    /// `SetInstanceBrand` — `[ctor brand -- ctor]`.
    pub(super) fn op_set_instance_brand(&mut self) -> Result<(), VmError> {
        let JsValue::Object(brand) = self.pop()? else {
            return Err(VmError::internal("SetInstanceBrand: no brand"));
        };
        self.instance_record("SetInstanceBrand")?.brand = Some(brand);
        Ok(())
    }

    /// The record of the constructor on top of the stack, made if it is
    /// missing.
    fn instance_record(&mut self, op: &str) -> Result<&mut InstanceElements, VmError> {
        let JsValue::Object(ctor) = self.peek()? else {
            return Err(VmError::internal(format!("{op}: no constructor")));
        };
        let ObjectKind::Function(function) = &mut self.get_object_mut(ctor).kind else {
            return Err(VmError::internal(format!("{op}: not a function")));
        };
        Ok(function.instance_elements.get_or_insert_with(Box::default))
    }

    /// `InitializeFields` — `[ -- undefined]`.  Adds the recorded brand to the
    /// constructor's `this`, then pushes the frame of the recorded initializer,
    /// called on it, as `Op::CallMethod` would: its return leaves the
    /// undefined, and a throw goes through the constructor's frame.  Without an
    /// initializer, pushes the undefined itself.  The caller throws an error of
    /// this function, a refused add of the brand or push included, as
    /// `Op::CallMethod` does.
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
        let brand = elements.brand;
        let initializer = elements.initializer;
        let keys: Vec<_> = elements
            .computed_keys
            .iter()
            .map(|key| match *key {
                PropertyKey::String(s) => JsValue::String(s),
                PropertyKey::Symbol(s) => JsValue::Symbol(s),
            })
            .collect();
        // §7.3.33 steps 1-3: the methods and accessors come before the fields.
        if let Some(brand) = brand {
            let JsValue::Object(obj) = receiver else {
                return Err(VmError::internal("InitializeFields: not an object"));
            };
            self.add_private_brand(obj, brand)?;
        }
        let Some(initializer) = initializer else {
            self.stack.push(JsValue::Undefined);
            return Ok(());
        };
        let callee = self
            .extract_js_callee(initializer)
            .ok_or_else(|| VmError::internal("InitializeFields: no initializer"))?;
        let key_count = keys.len();
        self.stack.extend([receiver, JsValue::Object(initializer)]);
        self.stack.extend(keys);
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
