//! ECMA-262 §7.3.35 GroupBy, §20.1.2.13 Object.groupBy and §24.1.2.1 Map.groupBy.
use super::super::{
    coerce, collections::canonical, natives_array::index_to_number, ops::DENSE_ARRAY_LEN_LIMIT,
};
use super::{
    arg, construct, Brand, JsValue, NativeContext, Object, ObjectKind, PropertyAttrs, PropertyKey,
    PropertyStorage, VmError, VmInner, ROOT_SHAPE,
};
use std::collections::HashMap;

type Groups = Vec<(JsValue, Vec<JsValue>)>;

impl VmInner {
    /// PROPERTY selects ToPropertyKey for Object.groupBy. Otherwise preserve
    /// collection identity. Finish within the scope that roots all groups.
    fn group_by<const PROPERTY: bool>(
        &mut self,
        items: JsValue,
        callback: JsValue,
        finish: impl FnOnce(&mut VmInner, Groups) -> Result<JsValue, VmError>,
    ) -> Result<JsValue, VmError> {
        coerce::require_object_coercible(items)?;
        if !matches!(callback, JsValue::Object(id) if self.get_object(id).kind.is_callable()) {
            return Err(VmError::type_error("GroupBy requires a callable"));
        }
        let mut roots = self.push_stack_scope();
        roots.stack.extend([items, callback]);
        let iterator = construct::get_iterator(&mut roots, items)?;
        let (mut frame, next) = roots.root_iterator(iterator)?;
        let mut groups: Groups = Vec::new();
        let mut positions = HashMap::new();
        let mut index = 0;
        loop {
            // The VM's materialization limit is reached before 2^53 - 1.
            // As for collect_remaining, an excess item closes the iterator.
            let Some(value) = frame.iter_next_with_method(iterator, next)? else {
                return finish(&mut frame, groups);
            };
            if index == DENSE_ARRAY_LEN_LIMIT {
                return Err(
                    frame.close_on_throw(iterator, VmError::range_error("Too many grouped items"))
                );
            }
            frame.stack.push(value);
            let raw = frame
                .call_value(
                    callback,
                    JsValue::Undefined,
                    &[value, index_to_number(index)],
                )
                .map_err(|err| frame.close_on_throw(iterator, err))?;
            let key = if PROPERTY {
                let mut step = frame.push_stack_scope();
                step.stack.push(raw);
                property_key(&mut step, raw).map_err(|err| step.close_on_throw(iterator, err))?
            } else {
                raw
            };
            // §7.3.34 AddValueToKeyedGroup. Reuse Map's canonical zero and NaN
            // equality while the vector preserves first occurrence order.
            let (lookup, key) = canonical(key);
            let position = *positions.entry(lookup).or_insert_with(|| {
                frame.stack.push(key);
                groups.push((key, Vec::new()));
                groups.len() - 1
            });
            groups[position].1.push(value);
            index += 1;
        }
    }
}

// §7.1.21 ToPropertyKey also preserves a symbol returned by @@toPrimitive.
fn property_key(vm: &mut VmInner, value: JsValue) -> Result<JsValue, VmError> {
    let primitive = vm.to_primitive(value, "string")?;
    match primitive {
        JsValue::Symbol(_) => Ok(primitive),
        _ => coerce::to_string(vm, primitive).map(JsValue::String),
    }
}

pub(super) fn map_group_by(
    ctx: &mut NativeContext<'_>,
    _: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    ctx.vm
        .group_by::<false>(arg(args, 0), arg(args, 1), |vm, groups| {
            let map = JsValue::Object(vm.alloc_keyed_collection(Brand::Map, vm.map_prototype));
            vm.stack.push(map);
            for (key, values) in groups {
                let array = vm.create_array_object(values);
                vm.insert_keyed_entry(map, key, Some(JsValue::Object(array)))?;
            }
            Ok(map)
        })
}

/// §20.1.2.13 steps 2–4. Each group creates one own data property on
/// a fresh, extensible object with a null prototype.
pub(in crate::vm) fn object_group_by(
    ctx: &mut NativeContext<'_>,
    _: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    ctx.vm
        .group_by::<true>(arg(args, 0), arg(args, 1), |vm, groups| {
            let id = vm.alloc_object(Object {
                kind: ObjectKind::Ordinary,
                storage: PropertyStorage::shaped(ROOT_SHAPE),
                prototype: None,
                extensible: true,
            });
            vm.stack.push(JsValue::Object(id));
            for (key, values) in groups {
                let property = match key {
                    JsValue::String(s) => PropertyKey::String(s),
                    JsValue::Symbol(s) => PropertyKey::Symbol(s),
                    _ => unreachable!("GroupBy property mode applies ToPropertyKey"),
                };
                let array = vm.create_array_object(values);
                vm.upsert_data_property(id, property, JsValue::Object(array), PropertyAttrs::DATA)?;
            }
            Ok(JsValue::Object(id))
        })
}
