//! Live collection iterators (ECMA-262 §§24.1.5 and 24.2.6).
use super::{
    brand, receiver, Brand, JsValue, NativeContext, NativeFn, Object, ObjectId, ObjectKind,
    PropertyAttrs, PropertyKey, PropertyStorage, PropertyValue, VmError, VmInner, ROOT_SHAPE,
};

#[derive(Clone, Copy)]
enum Projection {
    Key,
    Value,
    Pair,
}

/// Keep the owner through the final yield. A completed iterator never resumes.
#[derive(Clone, Copy)]
pub struct Cursor {
    pub(in crate::vm) owner: Option<ObjectId>,
    brand: Brand,
    position: u64,
    projection: Projection,
}

fn create<const MAP: bool>(
    vm: &mut VmInner,
    this: JsValue,
    projection: Projection,
) -> Result<JsValue, VmError> {
    receiver::<MAP>(vm, this)?;
    let JsValue::Object(owner) = this else {
        unreachable!()
    };
    let mut vm = vm.push_stack_scope();
    vm.stack.push(this);
    let prototype = if MAP {
        vm.map_iterator_prototype
    } else {
        vm.set_iterator_prototype
    };
    let kind = ObjectKind::CollectionIterator(Cursor {
        owner: Some(owner),
        brand: brand::<MAP>(),
        position: 0,
        projection,
    });
    Ok(JsValue::Object(vm.alloc_object(Object {
        kind,
        storage: PropertyStorage::shaped(ROOT_SHAPE),
        prototype,
        extensible: true,
    })))
}

fn keys(ctx: &mut NativeContext<'_>, this: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    create::<true>(ctx.vm, this, Projection::Key)
}
fn values<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    create::<MAP>(ctx.vm, this, Projection::Value)
}
fn entries<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    create::<MAP>(ctx.vm, this, Projection::Pair)
}
fn next<const MAP: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    advance::<MAP>(ctx.vm, this)
}

fn advance<const MAP: bool>(vm: &mut VmInner, this: JsValue) -> Result<JsValue, VmError> {
    let wrong = || VmError::type_error("Incompatible collection iterator receiver");
    let JsValue::Object(id) = this else {
        return Err(wrong());
    };
    let ObjectKind::CollectionIterator(mut cursor) = vm.get_object(id).kind else {
        return Err(wrong());
    };
    if cursor.brand != brand::<MAP>() {
        return Err(wrong());
    }
    let mut scope = vm.push_stack_scope();
    scope.stack.push(this);
    let item = if let Some(owner) = cursor.owner {
        receiver::<MAP>(&mut scope, JsValue::Object(owner))?.advance(&mut cursor.position)
    } else {
        None
    };
    if item.is_none() {
        cursor.owner = None;
    }
    scope.get_object_mut(id).kind = ObjectKind::CollectionIterator(cursor);
    let value = match item {
        None => JsValue::Undefined,
        Some((k, v)) => match cursor.projection {
            Projection::Key => k,
            Projection::Value => v,
            Projection::Pair => JsValue::Object(scope.create_array_object(vec![k, v])),
        },
    };
    scope.stack.push(value);
    Ok(JsValue::Object(
        scope.create_iter_result(value, item.is_none()),
    ))
}

impl VmInner {
    pub(in crate::vm) fn register_collection_iterators(&mut self, parent: ObjectId) {
        self.map_iterator_prototype = Some(self.make_collection_iterator::<true>(parent));
        self.set_iterator_prototype = Some(self.make_collection_iterator::<false>(parent));
    }

    fn make_collection_iterator<const MAP: bool>(&mut self, parent: ObjectId) -> ObjectId {
        let proto = brand::<MAP>()
            .prototype(self)
            .expect("collection intrinsic");
        let iter = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(ROOT_SHAPE),
            prototype: Some(parent),
            extensible: true,
        });
        let tag = self
            .strings
            .intern(if MAP { "Map Iterator" } else { "Set Iterator" });
        self.define_shaped_property(
            iter,
            PropertyKey::Symbol(self.well_known_symbols.to_string_tag),
            PropertyValue::Data(JsValue::String(tag)),
            PropertyAttrs {
                writable: false,
                ..PropertyAttrs::METHOD
            },
        );
        let mut install = |target, name: &str, func: NativeFn| {
            let sid = self.strings.intern(name);
            let id = self.install_native_method(target, sid, func, PropertyAttrs::METHOD);
            self.collection_length(id, 0);
            id
        };
        install(iter, "next", next::<MAP>);
        let pairs = install(proto, "entries", entries::<MAP>);
        let vals = install(proto, "values", values::<MAP>);
        if MAP {
            install(proto, "keys", keys);
        } else {
            let key = PropertyKey::String(self.strings.intern("keys"));
            self.define_shaped_property(
                proto,
                key,
                PropertyValue::Data(JsValue::Object(vals)),
                PropertyAttrs::METHOD,
            );
        }
        self.define_shaped_property(
            proto,
            PropertyKey::Symbol(self.well_known_symbols.iterator),
            PropertyValue::Data(JsValue::Object(if MAP { pairs } else { vals })),
            PropertyAttrs::METHOD,
        );
        iter
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::Vm;

    #[test]
    fn collections_cursor_releases_owner_only_on_done() {
        for map in [false, true] {
            let mut vm = Vm::new();
            let vm = &mut vm.inner;
            let brand = if map { Brand::Map } else { Brand::Set };
            let owner = vm.alloc_keyed_collection(brand, brand.prototype(vm));
            vm.stack.push(JsValue::Object(owner));
            let key = vm.create_array_object(vec![JsValue::Boolean(true)]);
            vm.insert_keyed_entry(
                JsValue::Object(owner),
                JsValue::Object(key),
                map.then_some(JsValue::Null),
            )
            .unwrap();
            let source = JsValue::Object(owner);
            let cursor = if map {
                create::<true>(vm, source, Projection::Pair)
            } else {
                create::<false>(vm, source, Projection::Pair)
            }
            .unwrap();
            vm.stack.pop();
            vm.stack.push(cursor);
            let step = |vm: &mut VmInner| {
                if map {
                    advance::<true>(vm, cursor)
                } else {
                    advance::<false>(vm, cursor)
                }
            };
            vm.collect_garbage();
            assert!(vm.objects[owner.0 as usize].is_some());
            assert!(vm.objects[key.0 as usize].is_some());
            vm.force_gc_before_next_alloc = true;
            let JsValue::Object(result) = step(vm).unwrap() else {
                panic!()
            };
            assert!(!vm.force_gc_before_next_alloc);
            let JsValue::Object(pair) = vm
                .get_property_value(result, PropertyKey::String(vm.well_known.value))
                .unwrap()
            else {
                panic!()
            };
            let ObjectKind::Array { elements, .. } = &vm.get_object(pair).kind else {
                panic!()
            };
            assert_eq!(elements[0], JsValue::Object(key));
            vm.collect_garbage();
            assert!(vm.objects[owner.0 as usize].is_some());
            step(vm).unwrap();
            vm.collect_garbage();
            assert!(vm.objects[owner.0 as usize].is_none());
            let _replacement = vm.create_array_object(vec![JsValue::Null]);
            let JsValue::Object(done) = step(vm).unwrap() else {
                panic!()
            };
            assert_eq!(
                vm.get_property_value(done, PropertyKey::String(vm.well_known.done))
                    .unwrap(),
                JsValue::Boolean(true)
            );
        }
    }
}
