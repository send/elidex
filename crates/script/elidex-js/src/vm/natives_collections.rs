//! ECMA-262 §§24.1–2 Map and Set intrinsics.
mod construct;
mod group_by;
pub(super) use group_by::object_group_by;
mod set_operations;
pub(super) mod weak;
use set_operations::{Operation, Predicate};
pub(super) mod iteration;
use super::collections::{Brand, Collection};
use super::shape::{PropertyAttrs, ROOT_SHAPE};
use super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, VmError,
};
use super::{NativeFn, VmInner};

impl Brand {
    pub(super) fn prototype(self, vm: &VmInner) -> Option<ObjectId> {
        match self {
            Self::Map => vm.map_prototype,
            Self::Set => vm.set_prototype,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Map => "Map",
            Self::Set => "Set",
        }
    }
}

impl VmInner {
    pub(super) fn alloc_keyed_collection(
        &mut self,
        brand: Brand,
        prototype: Option<ObjectId>,
    ) -> ObjectId {
        self.alloc_object(Object {
            kind: ObjectKind::Collection(Box::new(Collection::new(brand))),
            storage: PropertyStorage::shaped(ROOT_SHAPE),
            prototype,
            extensible: true,
        })
    }

    pub(super) fn register_collections(&mut self) {
        self.register_weak_collections();
        self.map_prototype = Some(self.collection_prototype(
            Brand::Map,
            construct::<true>,
            size::<true>,
            &[
                ("get", get, 1),
                ("getOrInsert", get_or_insert::<false>, 2),
                ("getOrInsertComputed", get_or_insert::<true>, 2),
                ("set", set, 2),
                ("delete", delete::<true>, 1),
                ("has", has::<true>, 1),
                ("clear", clear::<true>, 0),
                ("forEach", for_each::<true>, 1),
            ],
        ));
        self.set_prototype = Some(self.collection_prototype(
            Brand::Set,
            construct::<false>,
            size::<false>,
            &[
                (
                    "difference",
                    |ctx, this, args| Operation::Difference.apply(ctx.vm, this, arg(args, 0)),
                    1,
                ),
                (
                    "intersection",
                    |ctx, this, args| Operation::Intersection.apply(ctx.vm, this, arg(args, 0)),
                    1,
                ),
                (
                    "isDisjointFrom",
                    |ctx, this, args| Predicate::DisjointFrom.apply(ctx.vm, this, arg(args, 0)),
                    1,
                ),
                (
                    "isSubsetOf",
                    |ctx, this, args| Predicate::SubsetOf.apply(ctx.vm, this, arg(args, 0)),
                    1,
                ),
                (
                    "isSupersetOf",
                    |ctx, this, args| Predicate::SupersetOf.apply(ctx.vm, this, arg(args, 0)),
                    1,
                ),
                (
                    "symmetricDifference",
                    |ctx, this, args| {
                        Operation::SymmetricDifference.apply(ctx.vm, this, arg(args, 0))
                    },
                    1,
                ),
                (
                    "union",
                    |ctx, this, args| Operation::Union.apply(ctx.vm, this, arg(args, 0)),
                    1,
                ),
                ("add", add, 1),
                ("delete", delete::<false>, 1),
                ("has", has::<false>, 1),
                ("clear", clear::<false>, 0),
                ("forEach", for_each::<false>, 1),
            ],
        ));
    }

    fn collection_prototype(
        &mut self,
        brand: Brand,
        constructor: NativeFn,
        size_getter: NativeFn,
        methods: &[(&str, NativeFn, u8)],
    ) -> ObjectId {
        let (proto, ctor) = self.collection_pair(brand.name(), constructor, methods);
        if brand == Brand::Map {
            self.install_group_by(ctor, group_by::map_group_by);
        }
        let size_key = PropertyKey::String(self.strings.intern("size"));
        let getters: [(_, _, _, NativeFn); 2] = [
            (proto, size_key, "get size", size_getter),
            (
                ctor,
                PropertyKey::Symbol(self.well_known_symbols.species),
                "get [Symbol.species]",
                species,
            ),
        ];
        for (id, key, name, func) in getters {
            let getter = self.create_native_function(name, func);
            self.collection_length(getter, 0);
            self.define_shaped_property(
                id,
                key,
                PropertyValue::Accessor {
                    getter: Some(getter),
                    setter: None,
                },
                PropertyAttrs::ES_BUILTIN_ACCESSOR,
            );
        }
        proto
    }

    fn collection_pair(
        &mut self,
        name: &str,
        constructor: NativeFn,
        methods: &[(&str, NativeFn, u8)],
    ) -> (ObjectId, ObjectId) {
        let proto = self.create_object_with_methods(&[]);
        let ctor = self.create_constructor_only_function(name, constructor);
        self.collection_length(ctor, 0);
        self.wire_constructor_global(name, ctor, proto);
        let tag = self.strings.intern(name);
        self.define_shaped_property(
            proto,
            PropertyKey::Symbol(self.well_known_symbols.to_string_tag),
            PropertyValue::Data(JsValue::String(tag)),
            PropertyAttrs {
                writable: false,
                ..PropertyAttrs::METHOD
            },
        );
        for &(name, func, length) in methods {
            let sid = self.strings.intern(name);
            let id = self.install_native_method(proto, sid, func, PropertyAttrs::METHOD);
            self.collection_length(id, length);
        }
        (proto, ctor)
    }

    pub(super) fn install_group_by(&mut self, ctor: ObjectId, func: NativeFn) {
        let name = self.strings.intern("groupBy");
        let method = self.install_native_method(ctor, name, func, PropertyAttrs::METHOD);
        self.collection_length(method, 2);
    }

    fn collection_length(&mut self, id: ObjectId, length: u8) {
        self.define_shaped_property(
            id,
            PropertyKey::String(self.well_known.length),
            PropertyValue::Data(JsValue::Number(f64::from(length))),
            PropertyAttrs {
                writable: false,
                ..PropertyAttrs::METHOD
            },
        );
    }
}

fn brand<const MAP: bool>() -> Brand {
    if MAP {
        Brand::Map
    } else {
        Brand::Set
    }
}

fn construct<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    _: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let target = ctx
        .new_target()
        .ok_or_else(|| VmError::type_error("Collection constructor requires new"))?;
    let proto =
        match ctx.get_property_value(target, PropertyKey::String(ctx.vm.well_known.prototype))? {
            JsValue::Object(id) => Some(id),
            _ => brand::<MAP>().prototype(ctx.vm),
        };
    let target = ctx.vm.alloc_keyed_collection(brand::<MAP>(), proto);
    let input = arg(args, 0);
    if !input.is_nullish() {
        construct::populate::<MAP>(ctx.vm, target, input)?;
    }
    Ok(JsValue::Object(target))
}

fn arg(args: &[JsValue], i: usize) -> JsValue {
    args.get(i).copied().unwrap_or(JsValue::Undefined)
}

fn receiver<const MAP: bool>(vm: &mut VmInner, this: JsValue) -> Result<&mut Collection, VmError> {
    vm.keyed_receiver(this, brand::<MAP>())
}

#[allow(clippy::unnecessary_wraps)] // NativeFn signature.
pub(super) fn species(
    _: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(this)
}

fn size<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(super::natives_array::index_to_number(
        receiver::<MAP>(ctx.vm, this)?.len(),
    ))
}
fn get(ctx: &mut NativeContext<'_>, this: JsValue, args: &[JsValue]) -> Result<JsValue, VmError> {
    Ok(receiver::<true>(ctx.vm, this)?
        .get(arg(args, 0))
        .unwrap_or(JsValue::Undefined))
}

/// ECMA-262 §§24.1.3.7–8. Validate the callback even on a hit.
fn get_or_insert<const COMPUTED: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    receiver::<true>(ctx.vm, this)?;
    let init = arg(args, 1);
    if COMPUTED && !matches!(init, JsValue::Object(id) if ctx.get_object(id).kind.is_callable()) {
        return Err(VmError::type_error("Expected a callable"));
    }
    let key = super::collections::canonical_key(arg(args, 0));
    if let Some(value) = receiver::<true>(ctx.vm, this)?.get(key) {
        return Ok(value);
    }
    let value = if COMPUTED {
        ctx.vm.call_value(init, JsValue::Undefined, &[key])?
    } else {
        init
    };
    // Reacquire the store and replace in place if the callback inserted key.
    ctx.vm.insert_keyed_entry(this, key, Some(value))?;
    Ok(value)
}

fn set(ctx: &mut NativeContext<'_>, this: JsValue, args: &[JsValue]) -> Result<JsValue, VmError> {
    ctx.vm
        .insert_keyed_entry(this, arg(args, 0), Some(arg(args, 1)))?;
    Ok(this)
}
fn add(ctx: &mut NativeContext<'_>, this: JsValue, args: &[JsValue]) -> Result<JsValue, VmError> {
    ctx.vm.insert_keyed_entry(this, arg(args, 0), None)?;
    Ok(this)
}
fn has<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Boolean(
        receiver::<MAP>(ctx.vm, this)?.has(arg(args, 0)),
    ))
}
fn delete<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Boolean(
        receiver::<MAP>(ctx.vm, this)?.delete(arg(args, 0)),
    ))
}
fn clear<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    receiver::<MAP>(ctx.vm, this)?.clear();
    Ok(JsValue::Undefined)
}

/// ECMA-262 §§24.1.3.5 and 24.2.4.7. Reacquire the live list after each callback.
fn for_each<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    receiver::<MAP>(ctx.vm, this)?;
    let callback = arg(args, 0);
    let this_arg = arg(args, 1);
    let JsValue::Object(id) = callback else {
        return Err(VmError::type_error("Expected a callable"));
    };
    if !ctx.get_object(id).kind.is_callable() {
        return Err(VmError::type_error("Expected a callable"));
    }
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.extend([this, callback, this_arg]);
    let mut position = 0;
    while let Some((key, value)) = receiver::<MAP>(&mut roots, this)?.advance(&mut position) {
        let mut step = roots.push_stack_scope();
        step.stack.extend([key, value]);
        step.call(id, this_arg, &[value, key, this])?;
    }
    Ok(JsValue::Undefined)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::Vm;

    #[test]
    fn collections_for_each_roots_deleted_arguments() {
        fn arm(
            ctx: &mut NativeContext<'_>,
            _this: JsValue,
            _args: &[JsValue],
        ) -> Result<JsValue, VmError> {
            ctx.vm.force_gc_before_next_alloc = true;
            Ok(JsValue::Undefined)
        }

        for (map, source, expected) in [
            (true, "new Map().set({n:1},{n:2})", 3.0),
            (false, "new Set().add({n:2})", 4.0),
        ] {
            let mut vm = Vm::new();
            let arm_gc = vm.inner.create_native_function("arm", arm);
            vm.set_global("arm", JsValue::Object(arm_gc));
            let callback = vm
                .eval(
                    "(function(v,k,owner) {
                       owner.clear();
                       arm();
                       var trigger = [];
                       globalThis.sum = k.n + v.n + trigger.length;
                     });",
                )
                .unwrap();
            vm.inner.stack.push(callback);
            let owner = vm.eval(source).unwrap();
            vm.inner.stack.pop();
            assert!(vm.inner.gc_enabled);
            let mut ctx = NativeContext::new_call(&mut vm.inner);
            if map {
                for_each::<true>(&mut ctx, owner, &[callback]).unwrap();
            } else {
                for_each::<false>(&mut ctx, owner, &[callback]).unwrap();
            }
            assert!(!vm.inner.force_gc_before_next_alloc);
            assert_eq!(vm.get_global("sum"), Some(JsValue::Number(expected)));
        }
    }
}
