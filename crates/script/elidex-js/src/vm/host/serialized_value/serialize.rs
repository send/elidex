//! A VM value into a record (HTML §2.7.4 StructuredSerializeInternal).
//!
//! The walk is an explicit stack of [`Frame`]s, so its depth is the page's to
//! choose and takes no native stack. A child's frame runs to its end before its
//! parent reads the next key: Get calls come in the order of steps 28.1 to 28.4,
//! each once.
//!
//! # Roots
//!
//! A getter runs page code and can collect. One stack scope holds, for the whole
//! operation, every source in the memo (a reused `ObjectId` would name another
//! object there), and the entries of every Map and Set being walked. The strings
//! of the record and of the key snapshots need no root: the pool keeps them.

#[cfg(test)]
use std::cell::Cell;

use elidex_indexeddb::key_path::BLOB_INTERFACE;
use elidex_serialized_value::{
    BuildError, Builder, Elem, ErrorName, Node, NodeId, Num, OpenRun, Prop, Reserved, Value,
    ViewKind,
};
use hashbrown::HashMap;

use crate::stack_guard::ensure_stack;

use super::super::super::array_index::{own_property, OwnKey, OwnSnapshot};
use super::super::super::coerce;
use super::super::super::collections::Brand;
use super::super::super::globals_errors::serialized_error_name;
use super::super::super::shape::PropertyAttrs;
use super::super::super::temp_root::VmStackScope;
use super::super::super::value::{
    JsValue, ObjectId, ObjectKind, PropertyKey, PropertyValue, StringId, VmError,
};
use super::super::super::VmInner;
use super::super::array_buffer::{array_buffer_bytes, is_detached_buffer};
use super::classify::{classify, data_clone_error, CloneKind};
use super::interfaces::{Steps, BLOB, CRYPTO_KEY, CRYPTO_KEY_INTERFACE};
use super::{build_error, serializer_defect, Record};

type Val = Value<StringId>;

#[cfg(test)]
thread_local! {
    static BREAK_NEXT_RECORD: Cell<bool> = const { Cell::new(false) };
}

/// Makes the second property of the next plain object take the name of the first,
/// which no valid record has.
#[cfg(test)]
pub(in crate::vm) fn break_next_record() {
    BREAK_NEXT_RECORD.set(true);
}

/// HTML §2.7.5 StructuredSerialize.
pub(super) fn serialize(vm: &mut VmInner, input: JsValue) -> Result<Record, VmError> {
    let mut serializer = Serializer::new(vm, input);
    let root = serializer.walk(input)?;
    let Serializer {
        mut vm, builder, ..
    } = serializer;
    builder
        .finish(root)
        .map_err(|error| build_error(&mut vm, error))
}

/// HTML §2.7.8 StructuredSerializeWithTransfer steps 2 and 3, with no record: the
/// nodes of `buffers` stay empty.
pub(super) fn serialize_with_transferred(
    vm: &mut VmInner,
    input: JsValue,
    buffers: &[ObjectId],
) -> Result<(), VmError> {
    let mut serializer = Serializer::new(vm, input);
    for &id in buffers {
        if !matches!(serializer.vm.get_object(id).kind, ObjectKind::ArrayBuffer)
            || serializer.known(id).is_some()
        {
            return Err(data_clone_error(
                &serializer.vm,
                "invalid or duplicate Transferable",
            ));
        }
        serializer.reserve(id)?;
    }
    serializer.walk(input)?;
    Ok(())
}

pub(super) struct Serializer<'a> {
    /// The stack scope of the operation.
    pub(super) vm: VmStackScope<'a>,
    builder: Builder<StringId>,
    /// The source of node 0. It is not in `memo`, so that a graph of one object
    /// allocates no map.
    first: Option<(ObjectId, NodeId)>,
    /// The memory map of the algorithm.
    memo: HashMap<ObjectId, NodeId>,
    /// The number of bytes copied of each buffer. A buffer that is to be
    /// transferred has no entry, as nothing is copied of it.
    copied: HashMap<NodeId, u64>,
}

impl<'a> Serializer<'a> {
    fn new(vm: &'a mut VmInner, input: JsValue) -> Self {
        let mut vm = vm.push_stack_scope();
        vm.stack.push(input);
        Self {
            vm,
            builder: Builder::new(),
            first: None,
            memo: HashMap::new(),
            copied: HashMap::new(),
        }
    }

    fn walk(&mut self, input: JsValue) -> Result<Val, VmError> {
        let mut work = Vec::new();
        let (root, frame) = self.value(input)?;
        work.extend(frame);
        while let Some(frame) = work.last_mut() {
            if let Some(child) = frame.advance(self)? {
                work.push(child);
            } else if let Some(done) = work.pop() {
                done.close(&mut self.builder);
            }
        }
        Ok(root)
    }

    fn known(&self, id: ObjectId) -> Option<NodeId> {
        match self.first {
            Some((first, node)) if first == id => Some(node),
            _ => self.memo.get(&id).copied(),
        }
    }

    /// Step 27: takes a node for `id`, enters it in the memo and roots `id`.
    fn reserve(&mut self, id: ObjectId) -> Result<Reserved, VmError> {
        let node = self.builder.reserve();
        let node = self.built(node)?;
        self.vm.stack.push(JsValue::Object(id));
        if self.first.is_none() {
            self.first = Some((id, node.id()));
        } else {
            self.memo.insert(id, node.id());
        }
        Ok(node)
    }

    fn built<T>(&mut self, result: Result<T, BuildError>) -> Result<T, VmError> {
        result.map_err(|error| build_error(&mut self.vm, error))
    }

    /// The record of a value, and the frame that reads what is inside it, where
    /// there is something.
    fn value(&mut self, value: JsValue) -> Result<(Val, Option<Frame>), VmError> {
        if let Some(value) = primitive(value.or_undefined()) {
            return Ok((value, None));
        }
        let JsValue::Object(id) = value else {
            // Step 6.
            return Err(data_clone_error(&self.vm, "Symbol"));
        };
        // Step 2.
        if let Some(node) = self.known(id) {
            return Ok((Value::Node(node), None));
        }
        // Steps 8 to 25.
        let kind = classify(&self.vm.get_object(id).kind);
        let node = match kind {
            CloneKind::Ordinary => return self.object(id),
            CloneKind::Array => return self.array(id),
            CloneKind::Collection => return self.collection(id),
            CloneKind::Error => return self.error(id),
            CloneKind::NumberWrapper(n) => Node::Number(Num::new(n)),
            CloneKind::Date(time) => Node::Date(Num::new(time)),
            CloneKind::StringWrapper(s) => Node::String(s),
            CloneKind::BooleanWrapper(b) => Node::Boolean(b),
            CloneKind::BigIntWrapper(n) => Node::BigInt(n),
            CloneKind::RegExp => self.regexp(id),
            CloneKind::ArrayBuffer => return Ok((Value::Node(self.buffer(id)?), None)),
            CloneKind::TypedArray | CloneKind::DataView => self.view(id)?,
            CloneKind::Blob => self.platform(id, BLOB_INTERFACE, &BLOB)?,
            CloneKind::CryptoKey => self.platform(id, CRYPTO_KEY_INTERFACE, &CRYPTO_KEY)?,
            CloneKind::Platform(interface, steps) => self.platform(id, interface, steps)?,
            CloneKind::Unclonable(label) => return Err(data_clone_error(&self.vm, label)),
        };
        let slot = self.reserve(id)?;
        let node_id = slot.id();
        self.builder.fill(slot, node);
        Ok((Value::Node(node_id), None))
    }

    /// Step 25, and the snapshot of step 28.4.
    fn object(&mut self, id: ObjectId) -> Result<(Val, Option<Frame>), VmError> {
        let node = self.reserve(id)?;
        let value = Value::Node(node.id());
        let keys = Keys::new(&mut self.vm, id, 0, &[])?;
        let run = self.builder.open_props(keys.list.len());
        let run = self.built(run)?;
        Ok((value, Some(Frame::Object { node, keys, run })))
    }

    /// Step 19, and step 28.4 for the leading elements. They are read from the
    /// element store while they are primitives: its vector holds only data
    /// properties with the default attributes, and reading one runs no script, so
    /// the snapshot taken after them is the one of before.
    fn array(&mut self, id: ObjectId) -> Result<(Val, Option<Frame>), VmError> {
        let node = self.reserve(id)?;
        let value = Value::Node(node.id());
        let vm = &*self.vm;
        let Some((length, slots, no_others)) = vm.array_parts(id) else {
            unreachable!("classify gives Array for this kind only");
        };
        let leading = slots.iter().map_while(|&v| primitive(v));
        let run = self.builder.open_elements(leading);
        let only_leading = no_others && run.as_ref().is_ok_and(|r| r.len() == slots.len());
        let mut run = self.built(run)?;
        let keys = if only_leading {
            Keys {
                source: id,
                list: Vec::new(),
                at: 0,
            }
        } else {
            Keys::new(&mut self.vm, id, run.len(), &[])?
        };
        // The slots of the elements that follow with no index missing.
        let first = run.len();
        let more = keys
            .list
            .iter()
            .enumerate()
            .take_while(|&(at, key)| matches!(key, OwnKey::Dense(i) if *i == first + at))
            .count();
        if more > 0 {
            let grown = self.builder.grow(&mut run, more);
            self.built(grown)?;
        }
        let frame = Frame::Array {
            node,
            length,
            keys,
            run,
            rest: Vec::new(),
            named: Vec::new(),
        };
        Ok((value, Some(frame)))
    }

    /// Steps 16 and 17, and the copied lists of steps 28.1 and 28.2. The leading
    /// entries are read from the store while they are primitives, as reading one runs
    /// no script. The others are copied first: a getter can empty the collection.
    fn collection(&mut self, id: ObjectId) -> Result<(Val, Option<Frame>), VmError> {
        let node = self.reserve(id)?;
        let node_id = node.id();
        let vm = &*self.vm;
        let ObjectKind::Collection(store) = &vm.get_object(id).kind else {
            unreachable!("classify gives Collection for this kind only");
        };
        let mut entries = store.entries();
        let mut rest = Vec::new();
        let frame = if matches!(store.brand, Brand::Map) {
            let mut out = Vec::with_capacity(store.len());
            for (key, value) in entries.by_ref() {
                let value = value.unwrap_or(JsValue::Undefined);
                if let (Some(key), Some(value)) = (primitive(key), primitive(value)) {
                    out.push((key, value));
                } else {
                    rest.push((key, Some(value)));
                    break;
                }
            }
            rest.extend(entries);
            Frame::Map {
                node,
                entries: rest.into_iter(),
                half: None,
                out,
            }
        } else {
            let mut out = Vec::with_capacity(store.len());
            for (entry, _) in entries.by_ref() {
                if let Some(entry) = primitive(entry) {
                    out.push(entry);
                } else {
                    rest.push((entry, None));
                    break;
                }
            }
            rest.extend(entries);
            Frame::Set {
                node,
                entries: rest.into_iter(),
                out,
            }
        };
        if let Frame::Map { entries, .. } | Frame::Set { entries, .. } = &frame {
            for &(key, value) in entries.as_slice() {
                self.vm.stack.push(key);
                self.vm.stack.extend(value);
            }
        }
        Ok((Value::Node(node_id), Some(frame)))
    }

    /// Steps 18.1 to 18.6. They run page code before the memory entry of step 27.
    fn error(&mut self, id: ObjectId) -> Result<(Val, Option<Frame>), VmError> {
        self.vm.stack.push(JsValue::Object(id));
        let name_key = PropertyKey::String(self.vm.well_known.name);
        let name = self.vm.get_property_value(id, name_key)?;
        let name = serialized_error_name(&self.vm, name);
        // Step 18.4 converts the value of a data property only.
        let message_key = PropertyKey::String(self.vm.well_known.message);
        let message = match own_property(&mut self.vm, id, message_key).map(|p| p.slot) {
            Some(PropertyValue::Data(value)) => {
                self.vm.stack.push(value);
                Some(coerce::to_string(&mut self.vm, value)?)
            }
            Some(PropertyValue::Accessor { .. }) | None => None,
        };
        let node = self.reserve(id)?;
        let value = Value::Node(node.id());
        let frame = Frame::Error {
            node,
            source: id,
            name,
            message,
            hidden: [self.vm.well_known.cause, self.vm.well_known.errors].into_iter(),
            rest: None,
            extra: Vec::new(),
        };
        Ok((value, Some(frame)))
    }

    fn regexp(&self, id: ObjectId) -> Node<StringId> {
        let ObjectKind::RegExp { pattern, flags, .. } = self.vm.get_object(id).kind else {
            unreachable!("classify gives RegExp for this kind only");
        };
        Node::RegExp {
            source: pattern,
            flags,
        }
    }

    /// Step 14.2. A view reads its buffer through here too, and step 15.1 refuses a
    /// view of a detached buffer whether or not the buffer is in the memo.
    fn buffer(&mut self, id: ObjectId) -> Result<NodeId, VmError> {
        if is_detached_buffer(&self.vm, id) {
            return Err(data_clone_error(&self.vm, "detached ArrayBuffer"));
        }
        if let Some(node) = self.known(id) {
            return Ok(node);
        }
        // Reads the live bytes of a Wasm memory too.
        let bytes = array_buffer_bytes(&self.vm, id);
        let slot = self.reserve(id)?;
        let node = slot.id();
        self.copied.insert(node, bytes.len() as u64);
        self.builder.fill(slot, Node::ArrayBuffer { bytes });
        Ok(node)
    }

    /// Step 15. The buffer's node comes before the view's.
    fn view(&mut self, id: ObjectId) -> Result<Node<StringId>, VmError> {
        let (kind, buffer, byte_offset, byte_length) = match self.vm.get_object(id).kind {
            ObjectKind::TypedArray {
                buffer_id,
                byte_offset,
                byte_length,
                element_kind,
            } => (
                ViewKind::TypedArray(element_kind),
                buffer_id,
                byte_offset,
                byte_length,
            ),
            ObjectKind::DataView {
                buffer_id,
                byte_offset,
                byte_length,
            } => (ViewKind::DataView, buffer_id, byte_offset, byte_length),
            _ => unreachable!("classify gives a view for these kinds only"),
        };
        let (byte_offset, byte_length) = (u64::from(byte_offset), u64::from(byte_length));
        let buffer = self.buffer(buffer)?;
        // VM-defined. The copy is made once, and Wasm code that a getter calls can
        // lengthen its memory afterwards. There the specification detaches the
        // buffer (WebAssembly JS Interface §5.3, refresh the Memory buffer, step
        // 5.1), so step 15.1 refuses its views; here the buffer grows in place, and a
        // view made then can be longer than the copy.
        let copied = self.copied.get(&buffer);
        if copied.is_some_and(|&copied| byte_offset + byte_length > copied) {
            return Err(data_clone_error(
                &self.vm,
                "ArrayBuffer view that is out of bounds",
            ));
        }
        Ok(Node::View {
            kind,
            buffer,
            byte_offset,
            byte_length,
        })
    }

    /// Steps 20 and 28.3. The steps run no script, so their place before the memory
    /// entry cannot be seen. An object that they serialize gets its node before the
    /// platform object, as a buffer does before its view.
    fn platform(
        &mut self,
        id: ObjectId,
        interface: &str,
        steps: &Steps,
    ) -> Result<Node<StringId>, VmError> {
        let fields = (steps.serialize)(self, id)?;
        Ok(Node::Platform {
            interface: self.vm.strings.intern(interface),
            fields,
        })
    }

    /// The sub-serialization of step 28.3, for the steps of an interface, of an
    /// object with nothing inside it but a view's buffer. The native recursion ends
    /// here: such an object is complete with its node.
    pub(super) fn leaf(&mut self, id: ObjectId) -> Result<Val, VmError> {
        ensure_stack().map_err(|_| VmError::resource_limit())?;
        match self.value(JsValue::Object(id))? {
            (value, None) => Ok(value),
            (_, Some(_)) => Err(serializer_defect(&mut self.vm)),
        }
    }
}

/// Step 5. `None` for a Symbol, an object and the empty slot of an Array.
fn primitive(value: JsValue) -> Option<Val> {
    Some(match value {
        JsValue::Undefined => Value::Undefined,
        JsValue::Null => Value::Null,
        JsValue::Boolean(b) => Value::Boolean(b),
        JsValue::Number(n) => Value::Number(Num::new(n)),
        JsValue::String(s) => Value::String(s),
        JsValue::BigInt(n) => Value::BigInt(n),
        JsValue::Empty | JsValue::Symbol(_) | JsValue::Object(_) => return None,
    })
}

/// The attributes in the bits of an Error node's `extra`.
fn attribute_bits(attrs: PropertyAttrs) -> u8 {
    u8::from(attrs.writable)
        | (u8::from(attrs.enumerable) << 1)
        | (u8::from(attrs.configurable) << 2)
}

/// The keys of step 28.4: the own enumerable string keys of `source`, taken before
/// the first Get.
struct Keys {
    source: ObjectId,
    list: Vec<OwnKey>,
    /// The position of the next key in `list`.
    at: usize,
}

impl Keys {
    /// Leaves out the elements before the index `first` and the names in `skip`.
    fn new(
        vm: &mut VmInner,
        source: ObjectId,
        first: usize,
        skip: &[PropertyKey],
    ) -> Result<Self, VmError> {
        let list = OwnSnapshot::new(vm, source)?
            .into_keys()
            .enumerate()
            .filter(|&(at, key)| {
                let wanted = match key {
                    OwnKey::Named(PropertyKey::Symbol(_)) => false,
                    OwnKey::Named(name) => !skip.contains(&name),
                    OwnKey::Dense(index) => index >= first,
                };
                wanted
                    && key
                        .shaped_at(vm, source, at)
                        .or_else(|| key.ordinary(vm, source))
                        .is_some_and(|property| property.enumerable)
            })
            .map(|(_, key)| key)
            .collect();
        Ok(Self {
            source,
            list,
            at: 0,
        })
    }

    /// Step 28.4.1 up to its Get: the next key that is still an own property, and
    /// its value.
    fn next(&mut self, vm: &mut VmInner) -> Result<Option<(OwnKey, JsValue)>, VmError> {
        while let Some(&key) = self.list.get(self.at) {
            let at = self.at;
            self.at += 1;
            // An element of the live store is a data property: this is the check
            // and the Get.
            if let OwnKey::Dense(index) = key {
                if let Some(value) = vm.dense_index(self.source, index) {
                    return Ok(Some((key, value)));
                }
            }
            let property = key
                .shaped_at(vm, self.source, at)
                .or_else(|| key.ordinary(vm, self.source));
            if let Some(property) = property {
                let value = key.get(vm, self.source, property)?;
                return Ok(Some((key, value)));
            }
        }
        Ok(None)
    }
}

fn name_of(vm: &mut VmInner, key: OwnKey) -> StringId {
    match key.materialize(vm) {
        PropertyKey::String(name) => name,
        PropertyKey::Symbol(_) => unreachable!("Keys::new leaves out the Symbols"),
    }
}

type Entries = std::vec::IntoIter<(JsValue, Option<JsValue>)>;

/// An object whose content is being read.
enum Frame {
    Object {
        node: Reserved,
        keys: Keys,
        run: OpenRun<Prop>,
    },
    Array {
        node: Reserved,
        length: u32,
        keys: Keys,
        run: OpenRun<Elem>,
        rest: Vec<(u32, Val)>,
        named: Vec<(StringId, Val)>,
    },
    Map {
        node: Reserved,
        entries: Entries,
        /// A key whose value was not read yet, and that value.
        half: Option<(Val, JsValue)>,
        out: Vec<(Val, Val)>,
    },
    Set {
        node: Reserved,
        entries: Entries,
        out: Vec<Val>,
    },
    Error {
        node: Reserved,
        source: ObjectId,
        name: ErrorName,
        message: Option<StringId>,
        /// The names whose data property is carried, hidden or not.
        hidden: std::array::IntoIter<StringId, 2>,
        /// The other keys, taken after `hidden` was read.
        rest: Option<Keys>,
        extra: Vec<(StringId, u8, Val)>,
    },
}

impl Frame {
    /// Reads on until a value has something inside it, and gives the frame of that
    /// value; `None` at the end.
    fn advance(&mut self, s: &mut Serializer<'_>) -> Result<Option<Frame>, VmError> {
        match self {
            Self::Object { keys, run, .. } => {
                while let Some((key, value)) = keys.next(&mut s.vm)? {
                    let name = name_of(&mut s.vm, key);
                    #[cfg(test)]
                    let name = if run.len() == 1 && BREAK_NEXT_RECORD.replace(false) {
                        name_of(&mut s.vm, keys.list[0])
                    } else {
                        name
                    };
                    let (value, child) = s.value(value)?;
                    let pushed = s.builder.push_prop(run, name, value);
                    s.built(pushed)?;
                    if child.is_some() {
                        return Ok(child);
                    }
                }
            }
            Self::Array {
                keys,
                run,
                rest,
                named,
                ..
            } => {
                while let Some((key, value)) = keys.next(&mut s.vm)? {
                    let (value, child) = s.value(value)?;
                    match key {
                        OwnKey::Dense(index) if index == run.len() => {
                            let pushed = s.builder.push_element(run, value);
                            s.built(pushed)?;
                        }
                        OwnKey::Dense(index) => {
                            // Below the length, a `u32`.
                            rest.push((u32::try_from(index).unwrap_or(u32::MAX), value));
                        }
                        OwnKey::Named(_) => named.push((name_of(&mut s.vm, key), value)),
                    }
                    if child.is_some() {
                        return Ok(child);
                    }
                }
            }
            Self::Map {
                entries, half, out, ..
            } => loop {
                // Step 28.1.3: a key, all that is inside it, then its value.
                let child = if let Some((key, value)) = half.take() {
                    let (value, child) = s.value(value)?;
                    out.push((key, value));
                    child
                } else if let Some((key, value)) = entries.next() {
                    let (key, child) = s.value(key)?;
                    *half = Some((key, value.unwrap_or(JsValue::Undefined)));
                    child
                } else {
                    break;
                };
                if child.is_some() {
                    return Ok(child);
                }
            },
            Self::Set { entries, out, .. } => {
                // Step 28.2.3.
                for (entry, _) in entries {
                    let (entry, child) = s.value(entry)?;
                    out.push(entry);
                    if child.is_some() {
                        return Ok(child);
                    }
                }
            }
            Self::Error {
                source,
                hidden,
                rest,
                extra,
                ..
            } => return advance_error(s, *source, hidden, rest, extra),
        }
        Ok(None)
    }

    fn close(self, builder: &mut Builder<StringId>) {
        let (slot, node) = match self {
            Self::Object { node, run, .. } => (node, Node::Object { run: run.close() }),
            Self::Array {
                node,
                length,
                run,
                rest,
                named,
                ..
            } => (
                node,
                Node::Array {
                    length,
                    run: run.close(),
                    rest,
                    named,
                },
            ),
            Self::Map { node, out, .. } => (node, Node::Map { entries: out }),
            Self::Set { node, out, .. } => (node, Node::Set { entries: out }),
            Self::Error {
                node,
                name,
                message,
                extra,
                ..
            } => (
                node,
                Node::Error {
                    name,
                    message,
                    extra,
                },
            ),
        };
        builder.fill(slot, node);
    }
}

/// Step 18.7, whose accompanying data are VM-defined: the own data properties
/// `cause` and `errors` with their attributes, then the other properties that step
/// 28.4 would read of a plain object. An accessor named `cause` or `errors`, a
/// hidden property of another name and a Symbol key are left out. So is `name`,
/// which step 18.2 has settled.
fn advance_error(
    s: &mut Serializer<'_>,
    source: ObjectId,
    hidden: &mut std::array::IntoIter<StringId, 2>,
    rest: &mut Option<Keys>,
    extra: &mut Vec<(StringId, u8, Val)>,
) -> Result<Option<Frame>, VmError> {
    for name in hidden {
        let Some(property) = own_property(&mut s.vm, source, PropertyKey::String(name)) else {
            continue;
        };
        let PropertyValue::Data(value) = property.slot else {
            continue;
        };
        let (value, child) = s.value(value)?;
        extra.push((name, attribute_bits(property.attrs()), value));
        if child.is_some() {
            return Ok(child);
        }
    }
    if rest.is_none() {
        let known = &s.vm.well_known;
        let skip = [known.name, known.message, known.cause, known.errors].map(PropertyKey::String);
        *rest = Some(Keys::new(&mut s.vm, source, 0, &skip)?);
    }
    if let Some(keys) = rest {
        while let Some((key, value)) = keys.next(&mut s.vm)? {
            let name = name_of(&mut s.vm, key);
            let (value, child) = s.value(value)?;
            extra.push((name, attribute_bits(PropertyAttrs::DATA), value));
            if child.is_some() {
                return Ok(child);
            }
        }
    }
    Ok(None)
}
