//! Private fields of objects (ECMA-262 §6.2.10 PrivateElement, §6.2.12 Private
//! Names) and the ops that add, read and write them.
//!
//! A private name is an object of kind [`ObjectKind::PrivateName`], so it has
//! identity and a lifetime.  Script never gets it: it is on the operand stack,
//! in a binding of the class that declared it, or in the key of an element.
//!
//! The elements of all objects are in one column indexed by object id
//! (`VmInner::private_elements`), not in the objects.  A live object's slot is
//! its own; the sweep empties the slot of an object that it frees, before the
//! id is used again.  An element keeps its key and value alive for as long as
//! its object is alive.
//!
//! The ops read their operands in place and cut the stack at the end, so the
//! operands are roots while script can run.

use super::gc::{mark_object, mark_value};
use super::shape;
use super::value::{
    FuncId, JsValue, Object, ObjectId, ObjectKind, PropertyStorage, StringId, VmError,
};
use super::VmInner;
use crate::bytecode::opcode::Op;

/// A private field of one object (the spec's PrivateElement of kind field).
pub(crate) struct PrivateElement {
    /// The cell of the private name.
    key: ObjectId,
    value: JsValue,
}

/// The private elements of one object, in the order they were added.
#[derive(Default)]
pub(crate) struct PrivateElements(Vec<PrivateElement>);

impl PrivateElements {
    #[inline]
    fn find(&self, key: ObjectId) -> Option<&PrivateElement> {
        self.0.iter().find(|element| element.key == key)
    }

    fn find_mut(&mut self, key: ObjectId) -> Option<&mut PrivateElement> {
        self.0.iter_mut().find(|element| element.key == key)
    }

    fn push(&mut self, element: PrivateElement) {
        self.0.push(element);
    }

    /// The key and value of every element, for the collection tests.
    #[cfg(test)]
    pub(super) fn entries(&self) -> Vec<(ObjectId, JsValue)> {
        self.0.iter().map(|e| (e.key, e.value)).collect()
    }

    /// Mark the keys and values.
    pub(super) fn trace(&self, obj_marks: &mut [u64], work: &mut Vec<u32>) {
        for element in &self.0 {
            mark_object(element.key, obj_marks, work);
            mark_value(element.value, obj_marks, work);
        }
    }
}

/// What an access to an element was for, in the message of a miss.
#[derive(Clone, Copy)]
enum Access {
    Read,
    Write,
}

impl VmInner {
    /// PrivateElementFind (ECMA-262 §7.3.26).  Compares ids only: the kind of
    /// the name is checked where a search misses and where an element is added.
    #[inline]
    fn private_element(&self, obj: ObjectId, name: ObjectId) -> Option<&PrivateElement> {
        self.private_elements
            .get(obj.0 as usize)?
            .as_ref()?
            .find(name)
    }

    /// The description of the private name in the cell `name`.
    fn private_name_description(&self, name: ObjectId) -> Result<StringId, VmError> {
        match self.get_object(name).kind {
            ObjectKind::PrivateName { description } => Ok(description),
            _ => Err(VmError::internal("private element: not a private name")),
        }
    }

    /// The TypeError of an access to an element that the value does not have,
    /// or an internal error if the name operand is no name.
    fn missing_private_element(&self, name: ObjectId, access: Access) -> VmError {
        let verb = match access {
            Access::Read => "read",
            Access::Write => "write",
        };
        match self.private_name_description(name) {
            Ok(description) => VmError::type_error(format!(
                "Cannot {verb} private field '{}' of a value that does not have it",
                String::from_utf16_lossy(self.strings.get(description))
            )),
            Err(error) => error,
        }
    }

    /// The stack index of the first of the `count` operands on top.
    fn private_operands(&self, count: usize) -> Result<usize, VmError> {
        self.stack
            .len()
            .checked_sub(count)
            .ok_or_else(|| VmError::internal("private element: stack underflow"))
    }

    /// The name operand at `at`.
    fn private_name_at(&self, at: usize) -> Result<ObjectId, VmError> {
        match self.stack[at] {
            JsValue::Object(name) => Ok(name),
            _ => Err(VmError::internal("private element: no name operand")),
        }
    }

    /// PrivateGet (ECMA-262 §7.3.30) of the operands `[obj name]` at `base`.  A
    /// base that is not an object has no elements: ToObject (§6.2.5.5 step 3.a)
    /// throws for null and undefined and boxes any other primitive in an object
    /// that nothing else holds.
    #[inline]
    fn private_value(&self, base: usize) -> Result<JsValue, VmError> {
        let name = self.private_name_at(base + 1)?;
        if let JsValue::Object(obj) = self.stack[base] {
            if let Some(element) = self.private_element(obj, name) {
                return Ok(element.value);
            }
        }
        Err(self.missing_private_element(name, Access::Read))
    }

    /// PrivateSet (ECMA-262 §7.3.31) on the value at `base` under the name
    /// above it.
    fn private_store(&mut self, base: usize, value: JsValue) -> Result<(), VmError> {
        let name = self.private_name_at(base + 1)?;
        if let JsValue::Object(obj) = self.stack[base] {
            if let Some(element) = self
                .private_elements
                .get_mut(obj.0 as usize)
                .and_then(Option::as_mut)
                .and_then(|elements| elements.find_mut(name))
            {
                element.value = value;
                return Ok(());
            }
        }
        Err(self.missing_private_element(name, Access::Write))
    }

    /// `GetPrivate` — `[obj name -- value]`.
    pub(super) fn op_private_get(&mut self) -> Result<(), VmError> {
        let base = self.private_operands(2)?;
        let value = self.private_value(base)?;
        self.stack.truncate(base);
        self.stack.push(value);
        Ok(())
    }

    /// `SetPrivate` — `[obj name value -- value]`.
    pub(super) fn op_private_set(&mut self) -> Result<(), VmError> {
        let base = self.private_operands(3)?;
        let value = self.stack[base + 2];
        self.private_store(base, value)?;
        self.stack.truncate(base);
        self.stack.push(value);
        Ok(())
    }

    /// The private ops other than `GetPrivate` and `SetPrivate`.
    pub(super) fn op_private(&mut self, op: Op, func_id: FuncId) -> Result<(), VmError> {
        match op {
            Op::PrivateIn => self.op_private_in(),
            Op::NewPrivateName => self.op_new_private_name(func_id),
            Op::DefinePrivateField => self.op_define_private_field(),
            Op::GetPrivateRef => self.op_private_get_ref(),
            Op::IncPrivate => self.op_private_update(true),
            Op::DecPrivate => self.op_private_update(false),
            _ => Err(VmError::internal("not a private element op")),
        }
    }

    /// `GetPrivateRef` — `[obj name -- obj name value]`.
    fn op_private_get_ref(&mut self) -> Result<(), VmError> {
        let base = self.private_operands(2)?;
        let value = self.private_value(base)?;
        self.stack.push(value);
        Ok(())
    }

    /// `PrivateIn` — `[obj name -- bool]` (ECMA-262 §13.10.1).
    fn op_private_in(&mut self) -> Result<(), VmError> {
        let base = self.private_operands(2)?;
        let JsValue::Object(obj) = self.stack[base] else {
            // Step 4.
            return Err(VmError::type_error(
                "The right side of 'in' after a private name is not an object",
            ));
        };
        let name = self.private_name_at(base + 1)?;
        let found = self.private_element(obj, name).is_some();
        if !found {
            self.private_name_description(name)?;
        }
        self.stack.truncate(base);
        self.stack.push(JsValue::Boolean(found));
        Ok(())
    }

    /// `IncPrivate` / `DecPrivate` — `[obj name -- numeric]`, plus the `prefix`
    /// operand (ECMA-262 §13.4.2.1–§13.4.5.1).
    fn op_private_update(&mut self, increment: bool) -> Result<(), VmError> {
        let prefix = self.read_u8_op() != 0;
        let base = self.private_operands(2)?;
        let value = self.private_value(base)?;
        // ToNumeric can run script: the element is searched again.
        let (old, new) = self.update_numeric(value, increment)?;
        self.private_store(base, new)?;
        self.stack.truncate(base);
        self.stack.push(if prefix { new } else { old });
        Ok(())
    }

    /// `NewPrivateName` — `[ -- name]`, plus the constant index of the
    /// description.
    fn op_new_private_name(&mut self, func_id: FuncId) -> Result<(), VmError> {
        let idx = self.read_u32_op();
        let description = self.constant_to_string_id(func_id, idx)?;
        let cell = self.alloc_object(Object {
            kind: ObjectKind::PrivateName { description },
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: None,
            extensible: false,
        });
        self.stack.push(JsValue::Object(cell));
        Ok(())
    }

    /// `DefinePrivateField` — `[obj name value -- obj]`, PrivateFieldAdd
    /// (ECMA-262 §7.3.27).
    fn op_define_private_field(&mut self) -> Result<(), VmError> {
        let base = self.private_operands(3)?;
        let JsValue::Object(obj) = self.stack[base] else {
            return Err(VmError::internal("DefinePrivateField: not an object"));
        };
        let key = self.private_name_at(base + 1)?;
        let description = self.private_name_description(key)?;
        let value = self.stack[base + 2];
        // Step 1.
        self.can_add_private_element(obj)?;
        // Steps 2-3.
        if self.private_element(obj, key).is_some() {
            return Err(VmError::type_error(format!(
                "Cannot add private field '{}' to the same object twice",
                String::from_utf16_lossy(self.strings.get(description))
            )));
        }
        let index = obj.0 as usize;
        if self.private_elements.len() <= index {
            self.private_elements
                .resize_with(self.objects.len(), || None);
        }
        self.private_elements[index]
            .get_or_insert_with(Box::default)
            .push(PrivateElement { key, value });
        self.gc_bytes_since_last = self
            .gc_bytes_since_last
            .saturating_add(std::mem::size_of::<PrivateElement>());
        self.stack.truncate(base + 1);
        Ok(())
    }

    /// Whether `obj` is the global object of a Window, which is also its
    /// WindowProxy in this VM.
    fn is_window_global(&self, obj: ObjectId) -> bool {
        if obj != self.global_object {
            return false;
        }
        // Without the engine there is no other kind of global scope.
        #[cfg(feature = "engine")]
        if !matches!(self.global_scope_kind, super::GlobalScopeKind::Window) {
            return false;
        }
        true
    }

    /// HostEnsureCanAddPrivateElement (ECMA-262 §7.3.29; WHATWG HTML
    /// §8.1.6.1): refuses a WindowProxy and a Location.  Two calls for one
    /// object give the same answer.
    fn can_add_private_element(&self, obj: ObjectId) -> Result<(), VmError> {
        let refused = self.is_window_global(obj);
        #[cfg(feature = "engine")]
        let refused = refused || self.remote_window(obj).is_some() || self.is_location(obj);
        if refused {
            return Err(VmError::type_error(
                "Cannot add a private member to a Window or Location object",
            ));
        }
        Ok(())
    }
}
