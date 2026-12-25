//! What `vm/tests` needs of the record. No function gives one out.

use std::convert::Infallible;

use elidex_serialized_value::{BigInt, Builder, Field, Node, SerializedValue, Value};
use num_bigint::Sign;
use static_assertions::{assert_impl_all, assert_not_impl_any};

use super::super::super::value::{JsValue, StringId, VmError};
use super::super::super::VmInner;
use super::deserialize::deserialize;
use super::serialize::serialize;
use super::Record;

// `StringId` is `Send`; a record that names strings by it is not.
assert_impl_all!(StringId: Send, Sync);
assert_not_impl_any!(Record: Send, Sync);

/// [`super::structured_clone`] that calls `between`, with the node count, when the
/// record is made.
pub(in crate::vm) fn clone_with(
    vm: &mut VmInner,
    input: JsValue,
    between: impl FnOnce(&mut VmInner, usize),
) -> Result<JsValue, VmError> {
    let record = serialize(vm, input)?;
    between(vm, record.node_ids().count());
    deserialize(vm, record)
}

/// [`super::structured_clone`] with the record taken to the string-table form, to
/// bytes and back, which validates it twice.
pub(in crate::vm) fn clone_through_bytes(
    vm: &mut VmInner,
    input: JsValue,
) -> Result<JsValue, VmError> {
    let table = serialize(vm, input)?
        .into_table(
            |name| vm.strings.get(name),
            |n| {
                let (sign, magnitude) = vm.bigints.get(n).to_bytes_le();
                BigInt::new(sign == Sign::Minus, magnitude)
            },
        )
        .expect("the serializer writes a valid record");
    let bytes = table.encode();
    let record = SerializedValue::decode(&bytes).expect("the encoder's bytes are a record");
    assert_eq!(record.encode(), bytes);
    let VmInner {
        strings, bigints, ..
    } = &mut *vm;
    let Ok(record) = record.into_handles(
        |units| Ok::<_, Infallible>(strings.intern_utf16(units)),
        |n| {
            let sign = if n.is_negative() {
                Sign::Minus
            } else {
                Sign::Plus
            };
            // An empty magnitude gives zero whatever the sign is.
            Ok(bigints.alloc(num_bigint::BigInt::from_bytes_le(sign, n.magnitude())))
        },
    );
    deserialize(vm, record)
}

/// Deserializes a record of the one node `node`.
pub(in crate::vm) fn deserialize_node(
    vm: &mut VmInner,
    node: Node<StringId>,
) -> Result<JsValue, VmError> {
    let mut builder = Builder::new();
    let slot = builder.reserve().unwrap();
    let root = Value::Node(slot.id());
    builder.fill(slot, node);
    deserialize(vm, builder.finish(root).unwrap())
}

/// Deserializes a platform object of these fields.
pub(in crate::vm) fn deserialize_platform(
    vm: &mut VmInner,
    interface: &str,
    fields: Vec<(&str, Field<StringId>)>,
) -> Result<JsValue, VmError> {
    let node = Node::Platform {
        interface: vm.strings.intern(interface),
        fields: fields
            .into_iter()
            .map(|(name, field)| (vm.strings.intern(name), field))
            .collect(),
    };
    deserialize_node(vm, node)
}
