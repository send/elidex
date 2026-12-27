//! What `vm/tests` needs of the record. No function gives one out.

use elidex_serialized_value::{Builder, Field, Node, NodeId, Reserved, SerializedValue, Value};
use static_assertions::{assert_impl_all, assert_not_impl_any};

use super::super::super::value::{JsValue, StringId, VmError};
use super::super::super::VmInner;
use super::deserialize::deserialize;
use super::serialize::serialize;
use super::{into_handles, into_table, Record};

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
    let record = serialize(vm, input)?;
    let table = into_table(vm, record).expect("the serializer writes a valid record");
    let bytes = table.encode();
    let record = SerializedValue::decode(&bytes).expect("the encoder's bytes are a record");
    assert_eq!(record.encode(), bytes);
    let record = into_handles(vm, record).expect("the pool has room");
    deserialize(vm, record)
}

/// Deserializes the record of the nodes that `make` gives for their ids, whose root
/// is the node at `root`.
pub(in crate::vm) fn deserialize_nodes<const N: usize>(
    vm: &mut VmInner,
    root: usize,
    make: impl FnOnce(&mut VmInner, [NodeId; N]) -> [Node<StringId>; N],
) -> Result<JsValue, VmError> {
    let mut builder = Builder::new();
    let slots = [(); N].map(|()| builder.reserve().unwrap());
    let ids = slots.each_ref().map(Reserved::id);
    let nodes = make(vm, ids);
    for (slot, node) in slots.into_iter().zip(nodes) {
        builder.fill(slot, node);
    }
    deserialize(vm, builder.finish(Value::Node(ids[root])).unwrap())
}

/// A node of a platform object of these fields.
pub(in crate::vm) fn platform_node(
    vm: &mut VmInner,
    interface: &str,
    fields: Vec<(&str, Field<StringId>)>,
) -> Node<StringId> {
    Node::Platform {
        interface: vm.strings.intern(interface),
        fields: fields
            .into_iter()
            .map(|(name, field)| (vm.strings.intern(name), field))
            .collect(),
    }
}

/// Deserializes a platform object of these fields.
pub(in crate::vm) fn deserialize_platform(
    vm: &mut VmInner,
    interface: &str,
    fields: Vec<(&str, Field<StringId>)>,
) -> Result<JsValue, VmError> {
    deserialize_nodes(vm, 0, |vm, [_]| [platform_node(vm, interface, fields)])
}
