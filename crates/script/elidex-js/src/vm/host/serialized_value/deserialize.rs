//! A record into a VM value (HTML §2.7.7 StructuredDeserialize).
//!
//! Two loops over the nodes, and no script. The first makes one object for each
//! node in the order of the ids, a view after its buffer; the second fills them.
//! The objects are on one stack scope, whose slots are the memory map of step 24:
//! an allocation of the first loop can collect.

use elidex_plugin::PlatformInterface;
use elidex_serialized_value::{ErrorName, Node, NodeId, Value, ViewKind};

use super::super::super::array_length::LengthWrite;
use super::super::super::collections::Brand;
use super::super::super::ops::DENSE_ARRAY_LEN_LIMIT;
use super::super::super::shape::{PropertyAttrs, ROOT_SHAPE};
use super::super::super::temp_root::VmStackScope;
use super::super::super::value::{
    JsValue, Object, ObjectId, ObjectKind, Property, PropertyKey, PropertyStorage, PropertyValue,
    StringId, VmError,
};
use super::super::super::VmInner;
use super::super::array_buffer::create_array_buffer_from_bytes;
use super::super::platform_object::platform_body;
use super::super::typed_array_methods::subclass_prototype_for;
use super::classify::data_clone_error;
use super::interfaces::{Steps, INTERFACES};
use super::Record;

type Val = Value<StringId>;

/// The clone is in no root of the collector.
pub(super) fn deserialize(vm: &mut VmInner, mut record: Record) -> Result<JsValue, VmError> {
    debug_assert_eq!(record.check(|s| vm.strings.get(s)), Ok(()));
    let mut targets = Targets::new(vm);
    for id in record.node_ids() {
        let object = targets.create(&mut record, id)?;
        targets.vm.stack.push(JsValue::Object(object));
    }
    for id in record.node_ids() {
        targets.fill(&record, id)?;
    }
    Ok(targets.value(record.root()))
}

/// The objects made so far.
pub(super) struct Targets<'a> {
    pub(super) vm: VmStackScope<'a>,
    /// The stack slot of node 0; the others follow by id.
    base: usize,
}

impl<'a> Targets<'a> {
    fn new(vm: &'a mut VmInner) -> Self {
        let vm = vm.push_stack_scope();
        let base = vm.saved_len();
        Self { vm, base }
    }

    fn slot(&self, node: NodeId) -> JsValue {
        self.vm.stack[self.base + node.index()]
    }

    fn object(&self, node: NodeId) -> ObjectId {
        let JsValue::Object(id) = self.slot(node) else {
            unreachable!("the scope holds the objects only");
        };
        id
    }

    /// The sub-deserialization of step 25.4, for the steps of an interface, of a node
    /// that comes before the platform object's own; `None` for any other, as no
    /// object is made for it yet and the serializer writes no such field. The steps
    /// ask before they push anything on the stack.
    pub(super) fn made(&self, node: NodeId) -> Option<ObjectId> {
        match self.vm.stack.get(self.base.checked_add(node.index())?) {
            Some(JsValue::Object(id)) => Some(*id),
            _ => None,
        }
    }

    /// Steps 2 and 3.
    fn value(&mut self, value: &Val) -> JsValue {
        match value {
            Value::Undefined => JsValue::Undefined,
            Value::Null => JsValue::Null,
            Value::Boolean(b) => JsValue::Boolean(*b),
            Value::Number(n) => JsValue::Number(n.get()),
            Value::BigInt(n) => JsValue::BigInt(*n),
            Value::String(s) => JsValue::String(*s),
            Value::Node(node) => self.slot(*node),
        }
    }

    /// Steps 7 to 23, and 25.4: the object of a node, with nothing in it that names
    /// another node but a view's buffer and what the steps of an interface take of
    /// the nodes before. So a platform object is complete here.
    fn create(&mut self, record: &mut Record, id: NodeId) -> Result<ObjectId, VmError> {
        if let Some(bytes) = record.take_bytes(id) {
            return Ok(create_array_buffer_from_bytes(&mut self.vm, bytes));
        }
        let Some(node) = record.node(id) else {
            return Err(VmError::internal("a node id of the record's own is absent"));
        };
        let vm = &mut *self.vm;
        let (kind, prototype) = match node {
            Node::Object { .. } => (ObjectKind::Ordinary, vm.object_prototype),
            Node::Array { .. } => return Ok(vm.create_array_object(Vec::new())),
            Node::Boolean(b) => (ObjectKind::BooleanWrapper(*b), vm.boolean_prototype),
            Node::Number(n) => (ObjectKind::NumberWrapper(n.get()), vm.number_prototype),
            Node::BigInt(n) => (ObjectKind::BigIntWrapper(*n), vm.bigint_prototype),
            Node::String(s) => (ObjectKind::StringWrapper(*s), vm.string_prototype),
            Node::Date(time) => return Ok(vm.create_date(time.get())),
            Node::RegExp { source, flags } => return regexp(vm, *source, *flags),
            // `take_bytes` answered for it.
            Node::ArrayBuffer { .. } => {
                return Ok(create_array_buffer_from_bytes(vm, Vec::new()));
            }
            Node::View {
                kind,
                buffer,
                byte_offset,
                byte_length,
            } => return self.view(*kind, *buffer, *byte_offset, *byte_length),
            Node::Map { .. } => {
                return Ok(vm.alloc_keyed_collection(Brand::Map, Brand::Map.prototype(vm)));
            }
            Node::Set { .. } => {
                return Ok(vm.alloc_keyed_collection(Brand::Set, Brand::Set.prototype(vm)));
            }
            Node::Error { name, .. } => {
                let prototype = vm.error_intrinsic_prototype(*name);
                return Ok(vm.create_error_object(prototype));
            }
            Node::Platform { interface, fields } => {
                // Step 23.2: an interface is exposed when it has steps.
                return steps_of(vm, *interface)
                    .and_then(|steps| (steps.deserialize)(self, fields))
                    .ok_or_else(|| data_clone_error(&self.vm, "platform object"));
            }
        };
        Ok(alloc(vm, kind, prototype))
    }

    /// Step 17.
    fn view(
        &mut self,
        kind: ViewKind,
        buffer: NodeId,
        byte_offset: u64,
        byte_length: u64,
    ) -> Result<ObjectId, VmError> {
        let buffer_id = self.object(buffer);
        let vm = &mut *self.vm;
        let (Ok(byte_offset), Ok(byte_length)) =
            (u32::try_from(byte_offset), u32::try_from(byte_length))
        else {
            // The VM's views end at 4 GiB, so its serializer writes none past it.
            return Err(data_clone_error(vm, "ArrayBuffer view past 4 GiB"));
        };
        let (kind, prototype) = match kind {
            ViewKind::DataView => (
                ObjectKind::DataView {
                    buffer_id,
                    byte_offset,
                    byte_length,
                },
                vm.data_view_prototype,
            ),
            ViewKind::TypedArray(element_kind) => (
                ObjectKind::TypedArray {
                    buffer_id,
                    byte_offset,
                    byte_length,
                    element_kind,
                },
                subclass_prototype_for(vm, element_kind),
            ),
        };
        Ok(alloc(vm, kind, prototype))
    }

    /// Steps 22.10 to 22.13 and 25: what is inside the object of a node.
    fn fill(&mut self, record: &Record, id: NodeId) -> Result<(), VmError> {
        match record.node(id) {
            Some(Node::Object { .. }) => {
                let target = self.object(id);
                let properties = record.properties(id).unwrap_or_default();
                self.reserve_slots(target, properties.len());
                for (name, value) in properties {
                    self.define(target, *name, value, PropertyAttrs::DATA);
                }
            }
            Some(Node::Array {
                length,
                rest,
                named,
                ..
            }) => {
                let target = self.object(id);
                let run = record.elements(id).unwrap_or_default();
                self.fill_array(target, *length, run, rest)?;
                for (name, value) in named {
                    self.define(target, *name, value, PropertyAttrs::DATA);
                }
            }
            Some(Node::Map { entries }) => {
                let target = self.slot(id);
                self.vm
                    .keyed_receiver(target, Brand::Map)?
                    .reserve(entries.len());
                for (key, value) in entries {
                    let key = self.value(key);
                    let value = self.value(value);
                    self.vm.insert_keyed_entry(target, key, Some(value))?;
                }
            }
            Some(Node::Set { entries }) => {
                let target = self.slot(id);
                self.vm
                    .keyed_receiver(target, Brand::Set)?
                    .reserve(entries.len());
                for entry in entries {
                    let entry = self.value(entry);
                    self.vm.insert_keyed_entry(target, entry, None)?;
                }
            }
            Some(Node::Error {
                name,
                message,
                extra,
            }) => {
                let target = self.object(id);
                self.define_error_name(target, *name);
                if let Some(message) = message {
                    let name = self.vm.well_known.message;
                    self.define(
                        target,
                        name,
                        &Value::String(*message),
                        PropertyAttrs::METHOD,
                    );
                }
                for (name, attributes, value) in extra {
                    self.define(target, *name, value, attributes_of(*attributes));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// What the error constructors do, while the native errors share one prototype:
    /// the clone's `name` is the record's. `#11-vm-native-error-prototypes` deletes
    /// this with the constructors' own.
    fn define_error_name(&mut self, target: ObjectId, name: ErrorName) {
        let text = match name {
            ErrorName::Error => return,
            ErrorName::EvalError => "EvalError",
            ErrorName::RangeError => "RangeError",
            ErrorName::ReferenceError => "ReferenceError",
            ErrorName::SyntaxError => "SyntaxError",
            ErrorName::TypeError => "TypeError",
            ErrorName::UriError => "URIError",
        };
        let text = Value::String(self.vm.strings.intern(text));
        let name = self.vm.well_known.name;
        self.define(target, name, &text, PropertyAttrs::METHOD);
    }

    /// The names of one node do not repeat, so the property is new. `target` is not
    /// an Array where `name` is an array index or `length`.
    fn define(&mut self, target: ObjectId, name: StringId, value: &Val, attrs: PropertyAttrs) {
        let value = PropertyValue::Data(self.value(value));
        self.vm
            .define_shaped_property(target, PropertyKey::String(name), value, attrs);
    }

    /// `count` properties come next. Shaped storage holds at most `u16::MAX`.
    fn reserve_slots(&mut self, target: ObjectId, count: usize) {
        if let PropertyStorage::Shaped { slots, .. } = &mut self.vm.get_object_mut(target).storage {
            slots.reserve_exact(count.min(usize::from(u16::MAX)));
        }
    }

    /// One vector and what lies past it or, where the store refuses that, one
    /// element after the other from an empty Array, as script builds one. The store
    /// limits the bytes of its vector and its table together, so a long vector can
    /// leave no room for the elements past it.
    fn fill_array(
        &mut self,
        target: ObjectId,
        length: u32,
        run: &[Val],
        rest: &[(u32, Val)],
    ) -> Result<(), VmError> {
        if self.fill_by_vector(target, run, rest).is_err() {
            self.vm.promote_to_array(target, Vec::new())?;
            let far = rest.iter().map(|(index, value)| (*index as usize, value));
            self.put_elements(target, run.iter().enumerate().chain(far))?;
        }
        if self.vm.get_object(target).kind.array_len() != Some(length as usize) {
            self.vm
                .array_set_length(target, LengthWrite::Resize(length as usize))?;
        }
        Ok(())
    }

    fn put_elements<'v>(
        &mut self,
        target: ObjectId,
        elements: impl Iterator<Item = (usize, &'v Val)>,
    ) -> Result<(), VmError> {
        for (index, value) in elements {
            let property = Property::data(self.value(value));
            self.vm.put_array_property(target, index, property)?;
        }
        Ok(())
    }

    /// Hands the elements over as one vector. It goes on past a hole only while at
    /// least half of its slots are filled, so that its size is bounded by the
    /// elements of the record, not by an index. The later ones go one by one to the
    /// store, which keeps them in its table.
    fn fill_by_vector(
        &mut self,
        target: ObjectId,
        run: &[Val],
        rest: &[(u32, Val)],
    ) -> Result<(), VmError> {
        // The limit of the store's own vector.
        const MOST: usize = DENSE_ARRAY_LEN_LIMIT - 1;
        let in_vector = run.len().min(MOST);
        let mut size = in_vector;
        let mut filled = in_vector;
        let mut from_rest = 0;
        if in_vector == run.len() {
            for &(index, _) in rest {
                let end = index as usize + 1;
                if end > MOST || (filled + 1) * 2 < end {
                    break;
                }
                size = end;
                filled += 1;
                from_rest += 1;
            }
        }
        let mut elements = Vec::new();
        elements
            .try_reserve_exact(size)
            .map_err(|_| VmError::range_error("Array allocation failed"))?;
        elements.extend(run[..in_vector].iter().map(|value| self.value(value)));
        for (index, value) in &rest[..from_rest] {
            elements.resize(*index as usize, JsValue::Empty);
            elements.push(self.value(value));
        }
        self.vm.promote_to_array(target, elements)?;
        let past_the_limit = run.iter().enumerate().skip(in_vector);
        let far = rest[from_rest..].iter().map(|(i, v)| (*i as usize, v));
        self.put_elements(target, past_the_limit.chain(far))
    }
}

fn alloc(vm: &mut VmInner, kind: ObjectKind, prototype: Option<ObjectId>) -> ObjectId {
    vm.alloc_object(Object {
        kind,
        storage: PropertyStorage::shaped(ROOT_SHAPE),
        prototype,
        extensible: true,
    })
}

/// Step 12, less `[[RegExpMatcher]]`: the record has none, and the source and the
/// flags give it again (VM-defined). The compilation needs native stack and ends in
/// a `RangeError` where there is too little.
fn regexp(vm: &mut VmInner, source: StringId, flags: StringId) -> Result<ObjectId, VmError> {
    let compiled = vm.compile_regexp(vm.strings.get(source), vm.strings.get(flags))?;
    match vm.new_regexp(source, flags, compiled, vm.regexp_prototype) {
        JsValue::Object(id) => Ok(id),
        _ => unreachable!("new_regexp gives an object"),
    }
}

/// The steps of the interface whose identifier is `name`.
fn steps_of(vm: &VmInner, name: StringId) -> Option<&'static Steps> {
    let name = vm.strings.get(name);
    let is_name = |identifier: &str| identifier.encode_utf16().eq(name.iter().copied());
    PlatformInterface::ALL
        .iter()
        .find(|interface| is_name(interface.name()))
        .and_then(|interface| platform_body(*interface).steps())
        .or_else(|| {
            let mut others = INTERFACES.iter();
            others.find(|(name, _)| is_name(name)).map(|row| row.1)
        })
}

/// The attributes that the bits of an Error node's `extra` say.
fn attributes_of(bits: u8) -> PropertyAttrs {
    PropertyAttrs {
        writable: bits & 1 != 0,
        enumerable: bits & 2 != 0,
        configurable: bits & 4 != 0,
        is_accessor: false,
    }
}
