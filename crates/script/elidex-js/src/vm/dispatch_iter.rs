//! Iterator-protocol opcode handlers extracted from the main dispatch loop.

use super::array_index::{OwnKey, OwnSnapshot};
use super::coerce::{get_property, PROTO_CHAIN_LIMIT};
use super::value::{
    ForInCursor, ForInState, JsValue, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    StringId, VmError, VmErrorKind,
};
use super::VmInner;

/// ECMA-262 §7.4.11 distinguishes incoming throws from every other completion.
#[derive(Clone, Copy)]
pub(super) enum CloseCompletion {
    Throw,
    NonThrow,
}

/// Format a `usize` into a stack-allocated buffer, returning a `&str`.
/// Avoids heap allocation from `i.to_string()`.
fn format_usize(n: usize, buf: &mut [u8; 20]) -> &str {
    use std::io::Write;
    let mut cursor = std::io::Cursor::new(&mut buf[..]);
    write!(cursor, "{n}").unwrap();
    let len = cursor.position() as usize;
    std::str::from_utf8(&buf[..len]).unwrap()
}

impl VmInner {
    /// Resolve the `@@iterator` for a value and call it to get an iterator object.
    ///
    /// Returns `Ok(Some(iterator))` on success, `Ok(None)` when the value has no
    /// iterator protocol (e.g. numbers, booleans), or propagates call errors.
    pub(crate) fn resolve_iterator(&mut self, val: JsValue) -> Result<Option<JsValue>, VmError> {
        let lookup_id = match val {
            JsValue::Object(id) => Some(id),
            JsValue::String(_) => self.string_prototype,
            _ => None,
        };
        let Some(obj_id) = lookup_id else {
            return Ok(None);
        };
        let iter_key = PropertyKey::Symbol(self.well_known_symbols.iterator);
        let Some(iter_result) = get_property(self, obj_id, iter_key) else {
            return Ok(None);
        };
        let iter_fn = self.resolve_property(iter_result, val)?;
        let result = self.call_value(iter_fn, val, &[])?;
        Ok(Some(result))
    }

    /// `Op::ArraySpread` — spread an iterable into the array on the stack top.
    pub(super) fn op_array_spread(&mut self) -> Result<(), VmError> {
        let source = self.pop()?;
        let arr_val = self.peek()?;
        let iterator = match self.resolve_iterator(source)? {
            Some(iter @ JsValue::Object(_)) => iter,
            Some(_) => return Err(VmError::type_error("@@iterator must return an object")),
            None => return Err(VmError::type_error("value is not iterable")),
        };
        let (mut frame, next) = self.root_iterator(iterator)?;
        // ECMA-262 §§13.2.4.1, 13.3.8.1: ArrayAccumulation and
        // ArgumentListEvaluation propagate IteratorStepValue failures
        // directly, without looking up return.
        while let Some(value) = frame.iter_next_with_method(iterator, next)? {
            if let JsValue::Object(arr_id) = arr_val {
                if let Some(index) = frame.get_object(arr_id).kind.array_len() {
                    frame.write_array_index(arr_id, index, value)?;
                }
            }
        }
        Ok(())
    }

    /// `Op::GetIterator` — call `[Symbol.iterator]()` on the top-of-stack value.
    ///
    /// For objects, looks up `@@iterator` on the object itself (+ prototype chain).
    /// For strings, looks up `@@iterator` on `String.prototype`.
    pub(super) fn op_get_iterator(&mut self) -> Result<(), VmError> {
        let val = self.pop()?;
        let Some(iterator) = self.resolve_iterator(val)? else {
            return Err(VmError::type_error("value is not iterable"));
        };
        let record = {
            let (mut frame, next) = self.root_iterator(iterator)?;
            frame.alloc_object(Object {
                kind: ObjectKind::IteratorRecord {
                    iterator,
                    next,
                    done: false,
                },
                storage: PropertyStorage::shaped(super::shape::ROOT_SHAPE),
                prototype: None,
                extensible: false,
            })
        };
        self.stack.push(JsValue::Object(record));
        Ok(())
    }

    fn iterator_parts(&self) -> Result<(JsValue, JsValue, bool), VmError> {
        if let JsValue::Object(id) = self.peek()? {
            if let ObjectKind::IteratorRecord {
                iterator,
                next,
                done,
            } = &self.get_object(id).kind
            {
                return Ok((*iterator, *next, *done));
            }
        }
        Err(VmError::internal("expected iterator record"))
    }

    fn mark_iterator_done(&mut self) -> Result<(), VmError> {
        if let JsValue::Object(id) = self.peek()? {
            if let ObjectKind::IteratorRecord { done, .. } = &mut self.get_object_mut(id).kind {
                *done = true;
                return Ok(());
            }
        }
        Err(VmError::internal("expected iterator record"))
    }

    /// ECMA-262 §15.5.5 yield* calls the saved method with the resume value.
    pub(super) fn op_unpack_iterator(&mut self) -> Result<(), VmError> {
        let (iterator, next, _) = self.iterator_parts()?;
        self.pop()?;
        self.stack.push(iterator);
        self.stack.push(next);
        Ok(())
    }

    /// ECMA-262 §§14.7.5.6 and 14.7.5.10.1. Keep the source on the
    /// operand stack while boxing it and allocating the iterator.
    pub(super) fn op_for_in_iterator(&mut self) -> Result<(), VmError> {
        let value = self.peek()?;
        let current = if value.is_nullish() {
            None
        } else {
            let id = super::coerce::to_object(self, value)?;
            *self.stack.last_mut().expect("source") = JsValue::Object(id);
            Some(id)
        };
        let iter = self.alloc_object(Object {
            kind: ObjectKind::ForInIterator(ForInState {
                current,
                cursor: current.map(|_| Box::default()),
            }),
            storage: PropertyStorage::shaped(super::shape::ROOT_SHAPE),
            prototype: None,
            extensible: true,
        });
        *self.stack.last_mut().expect("source") = JsValue::Object(iter);
        Ok(())
    }

    fn for_in_state(&mut self, iter: ObjectId) -> &mut ForInState {
        let ObjectKind::ForInIterator(state) = &mut self.get_object_mut(iter).kind else {
            unreachable!("ForInNext requires a for-in iterator")
        };
        state
    }

    pub(super) fn op_for_in_next(&mut self) -> Result<(), VmError> {
        let JsValue::Object(iter) = self.peek()? else {
            return Err(VmError::internal("expected for-in iterator"));
        };
        // The cursor contains no heap handles. Leave current in the
        // stack-rooted iterator across host calls and drop it on failure.
        let state = self.for_in_state(iter);
        let next = if let (Some(id), Some(mut cursor)) = (state.current, state.cursor.take()) {
            let result = self.next_for_in_key(iter, id, &mut cursor);
            let state = self.for_in_state(iter);
            if matches!(result, Ok(Some(_))) {
                state.cursor = Some(cursor);
            } else {
                state.current = None;
            }
            result?
        } else {
            None
        };
        self.stack
            .push(next.map_or(JsValue::Undefined, JsValue::String));
        self.stack.push(JsValue::Boolean(next.is_none()));
        Ok(())
    }

    /// §14.7.5.10.2.1. Snapshot each tier on entry. A deleted
    /// candidate does not shadow a later inherited property.
    fn next_for_in_key(
        &mut self,
        iter: ObjectId,
        mut id: ObjectId,
        cursor: &mut ForInCursor,
    ) -> Result<Option<StringId>, VmError> {
        loop {
            if cursor.remaining.is_none() {
                // Array length is a permanent non-enumerable own key
                // outside named storage. Record its shadow at tier entry.
                if self.get_object(id).kind.array_len().is_some() {
                    cursor.visited.insert(self.well_known.length);
                }
                let keys = self.for_in_keys(id)?;
                cursor.visited.reserve(keys.len());
                cursor.remaining = Some(keys.enumerate());
            }
            for (pos, key) in cursor.remaining.as_mut().expect("tier snapshot") {
                let name = match key {
                    OwnKey::Named(PropertyKey::Symbol(_)) => continue,
                    OwnKey::Named(PropertyKey::String(s)) => s,
                    OwnKey::Dense(i) => self.strings.intern(format_usize(i, &mut [0; 20])),
                };
                let hashbrown::hash_set::Entry::Vacant(entry) = cursor.visited.entry(name) else {
                    continue;
                };
                if let Some(enumerable) = self.for_in_enumerable(id, key, pos)? {
                    entry.insert();
                    if enumerable {
                        return Ok(Some(name));
                    }
                }
            }
            let Some(proto) = self.get_object(id).prototype else {
                return Ok(None);
            };
            if cursor.hops >= PROTO_CHAIN_LIMIT {
                return Err(VmError::range_error(
                    "Prototype chain depth exceeded in for-in iteration",
                ));
            }
            cursor.hops += 1;
            cursor.remaining = None;
            id = proto;
            self.for_in_state(iter).current = Some(id);
        }
    }

    fn for_in_keys(&mut self, id: ObjectId) -> Result<std::vec::IntoIter<OwnKey>, VmError> {
        Ok(OwnSnapshot::capture(self, id)?.into_keys())
    }

    fn for_in_enumerable(
        &mut self,
        id: ObjectId,
        key: OwnKey,
        pos: usize,
    ) -> Result<Option<bool>, VmError> {
        if self.get_object(id).kind.has_virtual_names() {
            return Ok(key.current(self, id)?.map(|p| p.enumerable));
        }
        // Named keys usually retain their insertion position. Check the
        // current shape and key before using the slot, since numeric ordering
        // and mutations can both change the correspondence.
        if let (OwnKey::Named(k), PropertyStorage::Shaped { shape, .. }) =
            (key, &self.get_object(id).storage)
        {
            if let Some((stored, attrs)) = self.shapes[*shape as usize].ordered_entries.get(pos) {
                if *stored == k {
                    return Ok(Some(attrs.enumerable));
                }
            }
        }
        Ok(key.ordinary(self, id).map(|p| p.enumerable))
    }

    /// `Op::IteratorNext` — call `iterator.next()` and push `value` + `done`.
    pub(super) fn op_iterator_next(&mut self) -> Result<(), VmError> {
        let (iterator, next, done) = self.iterator_parts()?;
        let value = if done {
            None
        } else {
            // ECMA-262 IteratorStepValue sets [[Done]] on exhaustion and
            // on abrupt completion of next, done or value access.
            let step = self.iter_next_with_method(iterator, next);
            if !matches!(step, Ok(Some(_))) {
                self.mark_iterator_done()?;
            }
            step?
        };
        self.stack.push(value.unwrap_or(JsValue::Undefined));
        self.stack.push(JsValue::Boolean(value.is_none()));
        Ok(())
    }

    /// `Op::IteratorRest` — collect remaining iterator elements into a new array.
    pub(super) fn op_iterator_rest(&mut self) -> Result<(), VmError> {
        let (iterator, next, done) = self.iterator_parts()?;
        let elements = if done {
            Ok(Vec::new())
        } else {
            self.collect_remaining(iterator, next, "Array allocation failed")
        };
        self.pop()?;
        let arr = self.create_array_object(elements?);
        self.stack.push(JsValue::Object(arr));
        Ok(())
    }

    /// `Op::IteratorClose` — keep the record rooted across the return getter and call.
    pub(super) fn op_iterator_close(&mut self, completion: CloseCompletion) -> Result<(), VmError> {
        let (iterator, _, done) = self.iterator_parts()?;
        let result = if done {
            Ok(())
        } else {
            self.mark_iterator_done()?;
            self.iter_close(iterator, completion)
        };
        self.pop()?;
        result
    }

    /// Native callers keep their original error in Rust. Root any thrown
    /// JS value just as IteratorCloseThrow does on the operand stack.
    pub(super) fn close_on_throw(&mut self, iterator: JsValue, error: VmError) -> VmError {
        let mut frame = self.push_stack_scope();
        if let VmErrorKind::ThrowValue(value) = error.kind {
            frame.stack.push(value);
        }
        let _ = frame.iter_close(iterator, CloseCompletion::Throw);
        error
    }

    /// ECMA-262 §7.4.11 IteratorClose. GetMethod and Call run even on a
    /// throw. Step 5 preserves it before either the error or object check.
    pub(super) fn iter_close(
        &mut self,
        iterator: JsValue,
        completion: CloseCompletion,
    ) -> Result<(), VmError> {
        let mut frame = self.push_stack_scope();
        frame.stack.push(iterator);
        let inner = frame.call_iterator_return(iterator);
        if matches!(completion, CloseCompletion::Throw) {
            return Ok(());
        }
        match inner? {
            None | Some(JsValue::Object(_)) => Ok(()),
            Some(_) => Err(VmError::type_error(
                "iterator.return() must return an object",
            )),
        }
    }

    /// GetMethod (§7.3.10) treats null and undefined as absent. Keep a
    /// present method's result distinct even when it returns undefined.
    fn call_iterator_return(&mut self, iterator: JsValue) -> Result<Option<JsValue>, VmError> {
        let JsValue::Object(id) = iterator else {
            return Err(VmError::type_error("iterator must be an object"));
        };
        let key = PropertyKey::String(self.well_known.return_str);
        let method = self.get_property_value(id, key)?;
        if method.is_nullish() {
            return Ok(None);
        }
        self.call_value(method, iterator, &[]).map(Some)
    }
}
