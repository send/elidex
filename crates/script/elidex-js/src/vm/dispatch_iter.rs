//! Iterator-protocol opcode handlers extracted from the main dispatch loop.

use super::array_index::{OwnKey, OwnSnapshot};
use super::coerce::PROTO_CHAIN_LIMIT;
use super::value::{
    ForInCursor, ForInState, FrameCompletion, JsValue, Object, ObjectId, ObjectKind, PropertyKey,
    PropertyStorage, StringId, VmError, VmErrorKind,
};
use super::VmInner;

/// ECMA-262 §15.5.5 step 8, synchronous generator.
pub(super) enum DelegateStep {
    Yield(ObjectId),
    Complete(JsValue),
    Return(JsValue),
}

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
        let Some(iter_result) = self.lookup_property(obj_id, iter_key)? else {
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
        let record = self.new_iterator_record(iterator)?;
        self.stack.push(JsValue::Object(record));
        Ok(())
    }

    pub(super) fn new_iterator_record(&mut self, iterator: JsValue) -> Result<ObjectId, VmError> {
        let (mut frame, next) = self.root_iterator(iterator)?;
        Ok(frame.alloc_object(Object {
            kind: ObjectKind::IteratorRecord {
                iterator,
                next,
                done: false,
            },
            storage: PropertyStorage::shaped(super::shape::ROOT_SHAPE),
            prototype: None,
            extensible: false,
        }))
    }

    fn iterator_parts(&self) -> Result<(JsValue, JsValue, bool), VmError> {
        self.record_parts(self.peek()?)
    }

    pub(super) fn record_parts(
        &self,
        record: JsValue,
    ) -> Result<(JsValue, JsValue, bool), VmError> {
        if let JsValue::Object(id) = record {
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

    /// ECMA-262 §15.5.5 step 8. The iterator record remains rooted on
    /// the operand stack across user getters, calls and repeated yields.
    pub(super) fn delegate_step(
        &mut self,
        received: FrameCompletion,
    ) -> Result<DelegateStep, VmError> {
        let (iterator, next, _) = self.iterator_parts()?;
        let mut scope = self.push_stack_scope();
        let (FrameCompletion::Normal(arg)
        | FrameCompletion::Throw(arg)
        | FrameCompletion::Return(arg)) = received;
        scope.stack.push(arg);
        let result = match received {
            FrameCompletion::Normal(_) => scope.call_value(next, iterator, &[arg])?,
            FrameCompletion::Throw(_) => {
                let name = scope.well_known.throw_str;
                let Some(result) = scope.call_iterator_method(iterator, name, &[arg])? else {
                    // 8.b.iii: a normal close, so any close failure wins.
                    scope.iter_close(iterator, CloseCompletion::NonThrow)?;
                    return Err(VmError::type_error("yield* iterator has no throw method"));
                };
                result
            }
            FrameCompletion::Return(_) => {
                let name = scope.well_known.return_str;
                let Some(result) = scope.call_iterator_method(iterator, name, &[arg])? else {
                    return Ok(DelegateStep::Return(arg));
                };
                result
            }
        };
        let JsValue::Object(id) = result else {
            return Err(VmError::type_error(
                "yield* iterator result must be an object",
            ));
        };
        scope.stack.push(result);
        let key = PropertyKey::String(scope.well_known.done);
        let done = scope.get_property_value(id, key)?;
        if !super::coerce::to_boolean(&scope, done) {
            // GeneratorYield takes the result itself, without Get(value).
            return Ok(DelegateStep::Yield(id));
        }
        let key = PropertyKey::String(scope.well_known.value);
        let value = scope.get_property_value(id, key)?;
        Ok(if matches!(received, FrameCompletion::Return(_)) {
            DelegateStep::Return(value)
        } else {
            DelegateStep::Complete(value)
        })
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
                if let Some(enumerable) = self.for_in_enumerable(id, key, name, pos)? {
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
        #[cfg(feature = "engine")]
        if let Some(keys) = self.try_named_property_exotic_keys(id)? {
            return Ok(keys
                .into_iter()
                .map(|s| OwnKey::Named(PropertyKey::String(s)))
                .collect::<Vec<_>>()
                .into_iter());
        }
        Ok(OwnSnapshot::for_in(self, id))
    }

    fn for_in_enumerable(
        &mut self,
        id: ObjectId,
        key: OwnKey,
        name: StringId,
        pos: usize,
    ) -> Result<Option<bool>, VmError> {
        #[cfg(feature = "engine")]
        match self.get_object(id).kind {
            ObjectKind::DOMStringMap { .. } => {
                return super::host::dataset::try_has(self, id, JsValue::String(name)).transpose()
            }
            #[cfg(feature = "compat-webapi")]
            ObjectKind::Storage { .. } => {
                return super::host::storage::try_has(self, id, JsValue::String(name))
                    .transpose()
                    .map(|present| present.filter(|&v| v))
            }
            _ => {}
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
        #[cfg(not(feature = "engine"))]
        let _ = name;
        Ok(key.current(self, id).map(|p| p.enumerable))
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
        frame
            .iter_close(iterator, CloseCompletion::Throw)
            .err()
            .unwrap_or(error)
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
        let name = frame.well_known.return_str;
        let inner = frame.call_iterator_method(iterator, name, &[]);
        if matches!(completion, CloseCompletion::Throw) {
            // Preserve the incoming JS throw, but surface VM exhaustion.
            return match inner {
                Err(error) if error.is_resource_limit() => Err(error),
                _ => Ok(()),
            };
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
    pub(super) fn call_iterator_method(
        &mut self,
        iterator: JsValue,
        name: StringId,
        args: &[JsValue],
    ) -> Result<Option<JsValue>, VmError> {
        let JsValue::Object(id) = iterator else {
            return Err(VmError::type_error("iterator must be an object"));
        };
        let key = PropertyKey::String(name);
        let method = self.get_property_value(id, key)?;
        if method.is_nullish() {
            return Ok(None);
        }
        // A getter may return a fresh function with no other owner.
        let mut scope = self.push_stack_scope();
        scope.stack.push(method);
        scope.call_value(method, iterator, args).map(Some)
    }
}
