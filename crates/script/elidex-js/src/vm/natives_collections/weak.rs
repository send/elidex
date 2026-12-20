//! ECMA-262 §§24.3–4. Weak collection intrinsics.
use super::super::value::SymbolId;
use super::{
    arg, construct, JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey,
    PropertyStorage, VmError, VmInner, ROOT_SHAPE,
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Object(ObjectId),
    Symbol(SymbolId),
}

pub enum Store {
    Map(HashMap<Key, JsValue>),
    Set(HashSet<Key>),
}

impl VmInner {
    pub(super) fn register_weak_collections(&mut self) {
        self.weak_map_prototype = Some(
            self.collection_pair(
                "WeakMap",
                new::<true>,
                &[
                    ("delete", query::<true, true>, 1),
                    ("get", get, 1),
                    ("getOrInsert", insert::<false>, 2),
                    ("getOrInsertComputed", insert::<true>, 2),
                    ("has", query::<true, false>, 1),
                    ("set", put::<true>, 2),
                ],
            )
            .0,
        );
        self.weak_set_prototype = Some(
            self.collection_pair(
                "WeakSet",
                new::<false>,
                &[
                    ("add", put::<false>, 1),
                    ("delete", query::<false, true>, 1),
                    ("has", query::<false, false>, 1),
                ],
            )
            .0,
        );
    }
}

fn new<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    _: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let target = ctx
        .new_target()
        .ok_or_else(|| VmError::type_error("Weak collection constructor requires new"))?;
    let prototype =
        match ctx.get_property_value(target, PropertyKey::String(ctx.vm.well_known.prototype))? {
            JsValue::Object(id) => Some(id),
            _ if MAP => ctx.vm.weak_map_prototype,
            _ => ctx.vm.weak_set_prototype,
        };
    let store = if MAP {
        Store::Map(HashMap::new())
    } else {
        Store::Set(HashSet::new())
    };
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.extend(prototype.map(JsValue::Object));
    let id = roots.alloc_object(Object {
        kind: ObjectKind::WeakCollection(Box::new(store)),
        storage: PropertyStorage::shaped(ROOT_SHAPE),
        prototype,
        extensible: true,
    });
    let input = arg(args, 0);
    if !input.is_nullish() {
        construct::populate::<MAP>(&mut roots, id, input)?;
    }
    Ok(JsValue::Object(id))
}

// §9.13 CanBeHeldWeakly
fn key(vm: &VmInner, value: JsValue) -> Option<Key> {
    match value {
        JsValue::Object(id) => Some(Key::Object(id)),
        JsValue::Symbol(id) if !vm.symbol_reverse_registry.contains_key(&id) => {
            Some(Key::Symbol(id))
        }
        _ => None,
    }
}

fn receiver<const MAP: bool>(vm: &mut VmInner, this: JsValue) -> Result<&mut Store, VmError> {
    if let JsValue::Object(id) = this {
        if let ObjectKind::WeakCollection(store) = &mut vm.get_object_mut(id).kind {
            if matches!(**store, Store::Map(_)) == MAP {
                return Ok(store);
            }
        }
    }
    Err(VmError::type_error("Incompatible weak collection receiver"))
}

fn query<const MAP: bool, const DELETE: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let k = key(ctx.vm, arg(args, 0));
    let store = receiver::<MAP>(ctx.vm, this)?;
    Ok(JsValue::Boolean(k.is_some_and(|k| match store {
        Store::Map(m) if DELETE => m.remove(&k).is_some(),
        Store::Map(m) => m.contains_key(&k),
        Store::Set(s) if DELETE => s.remove(&k),
        Store::Set(s) => s.contains(&k),
    })))
}

// Estimate GC pressure from live record sizes, excluding allocator overhead.
// The insertion result also detects a key installed by a reentrant callback.
fn store_entry<const MAP: bool>(
    vm: &mut VmInner,
    this: JsValue,
    key: Option<Key>,
    value: JsValue,
) -> Result<(), VmError> {
    let store = receiver::<MAP>(vm, this)?;
    let key = key.ok_or_else(|| VmError::type_error("Invalid weak key"))?;
    let (added, bytes) = match store {
        Store::Map(m) => (
            m.insert(key, value).is_none(),
            std::mem::size_of::<(Key, JsValue)>(),
        ),
        Store::Set(s) => (s.insert(key), std::mem::size_of::<Key>()),
    };
    if added {
        vm.gc_bytes_since_last = vm.gc_bytes_since_last.saturating_add(bytes);
    }
    Ok(())
}

fn put<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let k = key(ctx.vm, arg(args, 0));
    store_entry::<MAP>(ctx.vm, this, k, arg(args, 1))?;
    Ok(this)
}

fn map(vm: &mut VmInner, this: JsValue) -> Result<&mut HashMap<Key, JsValue>, VmError> {
    let Store::Map(m) = receiver::<true>(vm, this)? else {
        unreachable!()
    };
    Ok(m)
}

fn get(ctx: &mut NativeContext<'_>, this: JsValue, args: &[JsValue]) -> Result<JsValue, VmError> {
    let k = key(ctx.vm, arg(args, 0));
    let entries = map(ctx.vm, this)?;
    Ok(k.and_then(|k| entries.get(&k).copied())
        .unwrap_or(JsValue::Undefined))
}

// §§24.3.3.4–5. The callback can mutate the same entry and run GC.
fn insert<const COMPUTED: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let raw = arg(args, 0);
    let init = arg(args, 1);
    map(ctx.vm, this)?;
    let k = key(ctx.vm, raw).ok_or_else(|| VmError::type_error("Invalid weak key"))?;
    if COMPUTED && !matches!(init,JsValue::Object(id) if ctx.get_object(id).kind.is_callable()) {
        return Err(VmError::type_error("Expected a callable"));
    }
    if let Some(value) = map(ctx.vm, this)?.get(&k) {
        return Ok(*value);
    }
    let mut frame = ctx.vm.push_stack_scope();
    frame.stack.extend([this, raw, init]);
    let value = if COMPUTED {
        frame.call_value(init, JsValue::Undefined, &[raw])?
    } else {
        init
    };
    store_entry::<true>(&mut frame, this, Some(k), value)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weak_collections_charge_only_new_entries() {
        let mut vm = crate::vm::Vm::new();
        let weak_map = vm.eval("globalThis.m = new WeakMap(); m;").unwrap();
        let weak_set = vm.eval("globalThis.s = new WeakSet(); s;").unwrap();
        let shared_key = vm.eval("globalThis.a = {}; a;").unwrap();
        let default_key = vm.eval("globalThis.b = {}; b;").unwrap();
        let computed_key = vm.eval("globalThis.c = {}; c;").unwrap();
        let callback = vm.eval("(k => { m.set(k, 1); return 2; })").unwrap();
        let ctx = &mut NativeContext::new_call(&mut vm.inner);
        let before = ctx.vm.gc_bytes_since_last;
        put::<true>(ctx, weak_map, &[shared_key, JsValue::Null]).unwrap();
        let entry = ctx.vm.gc_bytes_since_last - before;
        assert_eq!(entry, std::mem::size_of::<(Key, JsValue)>());
        put::<true>(ctx, weak_map, &[shared_key, JsValue::Undefined]).unwrap();
        put::<false>(ctx, weak_set, &[shared_key]).unwrap();
        put::<false>(ctx, weak_set, &[shared_key]).unwrap();
        assert_eq!(
            ctx.vm.gc_bytes_since_last,
            before + entry + std::mem::size_of::<Key>()
        );
        let before = ctx.vm.gc_bytes_since_last;
        insert::<false>(ctx, weak_map, &[default_key, JsValue::Null]).unwrap();
        insert::<false>(ctx, weak_map, &[default_key, JsValue::Undefined]).unwrap();
        assert_eq!(ctx.vm.gc_bytes_since_last, before + entry);
        let result = insert::<true>(ctx, weak_map, &[computed_key, callback]).unwrap();
        assert_eq!(result, JsValue::Number(2.0));
        assert_eq!(ctx.vm.gc_bytes_since_last, before + 2 * entry);
    }
}
