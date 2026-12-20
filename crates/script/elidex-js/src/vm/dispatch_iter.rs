//! Iterator-protocol opcode handlers extracted from the main dispatch loop.

use super::coerce::{get_property, PROTO_CHAIN_LIMIT};
use super::value::{
    ForInState, JsValue, Object, ObjectKind, PropertyKey, PropertyStorage, VmError, VmErrorKind,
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
                if let ObjectKind::Array { elements, .. } = &frame.get_object(arr_id).kind {
                    let index = elements.len();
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

    /// WebIDL §3.10 named-property exotic for-in collection.
    /// Returns `Some(keys)` when `obj_id` is a `DOMStringMap` or
    /// `Storage` wrapper (sealed wrappers whose enumerable keys
    /// come from the supported-property-names hook, not the
    /// ordinary storage walk).  Returns `None` so the ordinary
    /// for-in path runs for everything else.
    ///
    /// Errors from the underlying handler propagate (a stale
    /// `Entity` or bridge failure on `dataset.keys` / a storage
    /// backend error on the Storage path surfaces as a thrown
    /// exception instead of a silent "no own keys").
    #[cfg(feature = "engine")]
    fn try_named_property_exotic_keys(
        &mut self,
        obj_id: super::value::ObjectId,
    ) -> Result<Option<Vec<super::value::StringId>>, VmError> {
        let kind = self.objects[obj_id.0 as usize].as_ref().map(|o| &o.kind);
        if matches!(kind, Some(ObjectKind::DOMStringMap { .. })) {
            if let Some(result) = super::host::dataset::collect_keys(self, obj_id) {
                return Ok(Some(result?));
            }
        }
        // Storage [[OwnPropertyKeys]] — gated with the `Legacy` Web Storage
        // surface (A2); absent in `App`-profile builds.
        #[cfg(all(feature = "engine", feature = "compat-webapi"))]
        if matches!(
            self.objects[obj_id.0 as usize].as_ref().map(|o| &o.kind),
            Some(ObjectKind::Storage { .. })
        ) {
            if let Some(result) = super::host::storage::collect_keys(self, obj_id) {
                return Ok(Some(result?));
            }
        }
        Ok(None)
    }

    /// `Op::ForInIterator` — collect enumerable string keys from the object
    /// and its prototype chain into a `ForInIterator` object.
    pub(super) fn op_for_in_iterator(&mut self) -> Result<(), VmError> {
        let obj = self.pop()?;
        // Collect enumerable string keys from the object and its
        // prototype chain, skipping shadowed properties.
        let keys = if let JsValue::Object(obj_id) = obj {
            // DOMStringMap (HTMLElement.dataset) for-in: yield only
            // the supported property names (camelCase keys backing
            // each `data-*` attribute) per WebIDL §3.10.  No
            // ordinary own keys are visible (the wrapper is sealed
            // with `extensible: false`), and prototype enumeration
            // skips because `Object.prototype` has no enumerable
            // properties.
            #[cfg(feature = "engine")]
            if let Some(keys) = self.try_named_property_exotic_keys(obj_id)? {
                let iter_obj = self.alloc_object(Object {
                    kind: ObjectKind::ForInIterator(ForInState { keys, index: 0 }),
                    storage: PropertyStorage::shaped(super::shape::ROOT_SHAPE),
                    prototype: None,
                    extensible: true,
                });
                self.stack.push(JsValue::Object(iter_obj));
                return Ok(());
            }
            let mut keys = Vec::new();
            let mut seen = std::collections::HashSet::new();
            let mut current = Some(obj_id);
            // ECMA-262 §10.1.11.1 OrdinaryOwnPropertyKeys: integer indices in ascending numeric order first,
            // then string keys in insertion order.
            if let Some(obj_ref) = self.objects[obj_id.0 as usize].as_ref() {
                // Collect integer indices from elements (non-Empty) + storage.
                let mut index_keys: Vec<(usize, super::value::StringId)> = Vec::new();
                let mut non_index_keys: Vec<super::value::StringId> = Vec::new();
                if let ObjectKind::Array { ref elements, .. } = obj_ref.kind {
                    let mut buf = [0u8; 20];
                    for (i, elem) in elements.iter().enumerate() {
                        if !elem.is_empty() {
                            let s = format_usize(i, &mut buf);
                            let idx_str = self.strings.intern(s);
                            if seen.insert(idx_str) {
                                index_keys.push((i, idx_str));
                            }
                        }
                    }
                }
                // Own storage properties on the first object.
                for (key, attrs) in obj_ref.storage.iter_keys(&self.shapes) {
                    if let PropertyKey::String(sid) = key {
                        if attrs.enumerable && seen.insert(sid) {
                            let units = self.strings.get(sid);
                            if let Some(idx) = super::ops::parse_array_index_u16(units) {
                                index_keys.push((idx, sid));
                            } else {
                                non_index_keys.push(sid);
                            }
                        }
                    }
                }
                index_keys.sort_unstable_by_key(|(idx, _)| *idx);
                keys.extend(index_keys.into_iter().map(|(_, sid)| sid));
                keys.extend(non_index_keys);
                // Continue with prototype chain (skip obj_id, already processed).
                current = obj_ref.prototype;
            }
            // Prototype-chain cap matches `find_inherited_property` /
            // bind depth: prevents attacker-built deep chains from causing
            // unbounded iteration in `for (k in obj)`.
            let mut hops = 0usize;
            while let Some(id) = current {
                if hops >= PROTO_CHAIN_LIMIT {
                    return Err(VmError::range_error(
                        "Prototype chain depth exceeded in for-in iteration",
                    ));
                }
                hops += 1;
                let obj_ref = self.objects[id.0 as usize]
                    .as_ref()
                    .ok_or_else(|| VmError::type_error("cannot iterate freed object"))?;
                for (key, attrs) in obj_ref.storage.iter_keys(&self.shapes) {
                    if let PropertyKey::String(sid) = key {
                        if attrs.enumerable && seen.insert(sid) {
                            keys.push(sid);
                        }
                    }
                }
                current = obj_ref.prototype;
            }
            keys
        } else {
            Vec::new()
        };
        let iter_obj = self.alloc_object(Object {
            kind: ObjectKind::ForInIterator(ForInState { keys, index: 0 }),
            storage: PropertyStorage::shaped(super::shape::ROOT_SHAPE),
            prototype: None,
            extensible: true,
        });
        self.stack.push(JsValue::Object(iter_obj));
        Ok(())
    }

    /// `Op::ForInNext` — advance the for-in iterator, pushing the next key
    /// and a done flag.
    pub(super) fn op_for_in_next(&mut self) -> Result<(), VmError> {
        // Stack: [iterator] → [iterator key done]
        let iter_val = *self
            .stack
            .last()
            .ok_or_else(|| VmError::internal("empty stack on ForInNext"))?;
        if let JsValue::Object(iter_id) = iter_val {
            let iter_obj = self.objects[iter_id.0 as usize]
                .as_mut()
                .ok_or_else(|| VmError::internal("freed for-in iterator"))?;
            if let ObjectKind::ForInIterator(state) = &mut iter_obj.kind {
                if state.index < state.keys.len() {
                    let key_sid = state.keys[state.index];
                    state.index += 1;
                    let key_val = JsValue::String(key_sid);
                    self.stack.push(key_val);
                    self.stack.push(JsValue::Boolean(false)); // not done
                } else {
                    self.stack.push(JsValue::Undefined);
                    self.stack.push(JsValue::Boolean(true)); // done
                }
            } else {
                self.stack.push(JsValue::Undefined);
                self.stack.push(JsValue::Boolean(true));
            }
        } else {
            self.stack.push(JsValue::Undefined);
            self.stack.push(JsValue::Boolean(true));
        }
        Ok(())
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
