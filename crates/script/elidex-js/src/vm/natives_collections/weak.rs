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

fn put<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let k = key(ctx.vm, arg(args, 0));
    let store = receiver::<MAP>(ctx.vm, this)?;
    let k = k.ok_or_else(|| VmError::type_error("Invalid weak key"))?;
    match store {
        Store::Map(m) => {
            m.insert(k, arg(args, 1));
        }
        Store::Set(s) => {
            s.insert(k);
        }
    }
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
    map(&mut frame, this)?.insert(k, value);
    Ok(value)
}
