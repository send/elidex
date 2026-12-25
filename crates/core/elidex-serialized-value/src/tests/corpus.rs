//! The inputs of the mutation test. `tests/decode_allocations.rs` takes them too,
//! so this file names the crate's items through `super` only.

use super::{
    Arc, BigInt, Builder, ElementKind, ErrorName, Field, Node, NodeId, Num, Reserved, StringHandle,
    Value, ViewKind,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Name(u32);

impl StringHandle for Name {
    type BigInt = Digits;
}

/// A sign and up to three bytes of magnitude.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Digits {
    negative: bool,
    bytes: [u8; 3],
    len: usize,
}

/// Distinct texts, none an array index or a name that a rule reserves.
const TEXTS: [&[u16]; 8] = [
    &[0x61],
    &[0x62],
    &[0x63],
    &[0x64],
    &[0x65],
    &[],
    &[0xd800],
    &[0x100, 0x3042],
];

/// Xorshift: the same inputs in every run.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).unwrap()
    }
}

fn encode(builder: Builder<Name>, root: Value<Name>) -> Vec<u8> {
    builder
        .finish(root)
        .unwrap()
        .into_table(
            |name| TEXTS[name.0 as usize],
            |n| BigInt::new(n.negative, n.bytes[..n.len].to_vec()),
        )
        .unwrap()
        .encode()
}

fn add(builder: &mut Builder<Name>, node: Node<Name>) -> NodeId {
    let reserved = builder.reserve().unwrap();
    let id = reserved.id();
    builder.fill(reserved, node);
    id
}

/// A record of one node, which is its root and may name itself.
fn single(node: impl FnOnce(&mut Builder<Name>, NodeId) -> Node<Name>) -> Vec<u8> {
    let mut builder = Builder::new();
    let reserved = builder.reserve().unwrap();
    let id = reserved.id();
    let node = node(&mut builder, id);
    builder.fill(reserved, node);
    encode(builder, Value::Node(id))
}

fn viewed(kind: ViewKind) -> Vec<u8> {
    let mut builder = Builder::new();
    let buffer = add(&mut builder, Node::ArrayBuffer { bytes: vec![0; 8] });
    let view = Node::View {
        kind,
        buffer,
        byte_offset: 2,
        byte_length: 4,
    };
    let root = add(&mut builder, view);
    encode(builder, Value::Node(root))
}

/// One record for each kind of value and node.
pub fn corpus() -> Vec<Vec<u8>> {
    let bigint = |negative| Digits {
        negative,
        bytes: [1, 2, 0],
        len: 2,
    };
    let values = [
        Value::Undefined,
        Value::Null,
        Value::Boolean(false),
        Value::Boolean(true),
        Value::Number(Num::new(f64::NAN)),
        Value::BigInt(bigint(false)),
        Value::BigInt(bigint(true)),
        Value::String(Name(6)),
    ];
    let mut all: Vec<Vec<u8>> = values
        .into_iter()
        .map(|value| encode(Builder::new(), value))
        .collect();
    all.push(single(|builder, _| {
        let mut run = builder.open_props(2).unwrap();
        builder.push_prop(&mut run, Name(0), Value::Null).unwrap();
        builder.push_prop(&mut run, Name(1), Value::Null).unwrap();
        Node::Object { run: run.close() }
    }));
    all.push(single(|builder, _| {
        let run = builder.open_elements([Value::Null].into_iter()).unwrap();
        Node::Array {
            length: 200,
            run: run.close(),
            rest: vec![(3, Value::Null), (150, Value::Null)],
            named: vec![(Name(0), Value::Null)],
        }
    }));
    let plain = [
        Node::Boolean(true),
        Node::Number(Num::new(-0.0)),
        Node::BigInt(bigint(true)),
        Node::String(Name(7)),
        Node::Date(Num::new(8.64e15)),
        Node::RegExp {
            source: Name(0),
            flags: Name(5),
        },
        Node::ArrayBuffer {
            bytes: vec![0, 128, 255],
        },
        Node::Error {
            name: ErrorName::UriError,
            message: Some(Name(0)),
            extra: vec![(Name(1), 7, Value::Null), (Name(2), 2, Value::Null)],
        },
        Node::Platform {
            interface: Name(0),
            fields: vec![
                (Name(1), Field::Value(Value::Null)),
                (Name(2), Field::Bytes(Arc::from([1_u8, 2]))),
                (Name(3), Field::Secret(Box::from([3_u8]))),
            ],
        },
    ];
    all.extend(plain.map(|node| single(|_, _| node)));
    all.push(single(|_, itself| Node::Map {
        entries: vec![(Value::Node(itself), Value::Null)],
    }));
    all.push(single(|_, itself| Node::Set {
        entries: vec![Value::Node(itself), Value::Null],
    }));
    all.push(viewed(ViewKind::DataView));
    all.push(viewed(ViewKind::TypedArray(ElementKind::Uint16)));
    all
}

fn random_value(rng: &mut Rng, nodes: &[NodeId]) -> Value<Name> {
    match rng.below(8) {
        0 => Value::Undefined,
        1 => Value::Null,
        2 => Value::Boolean(rng.below(2) == 1),
        3 => Value::Number(Num::new(f64::from_bits((rng.below(1 << 16) as u64) << 48))),
        4 => Value::BigInt(random_bigint(rng)),
        5 => Value::String(Name(u32::try_from(rng.below(TEXTS.len())).unwrap())),
        _ => Value::Node(nodes[rng.below(nodes.len())]),
    }
}

fn random_bigint(rng: &mut Rng) -> Digits {
    let len = rng.below(4);
    let mut bytes = [0; 3];
    for byte in &mut bytes[..len] {
        *byte = u8::try_from(rng.below(256)).unwrap();
    }
    Digits {
        negative: rng.below(2) == 1,
        bytes,
        len,
    }
}

/// Up to four entries under distinct names.
fn random_named<T>(rng: &mut Rng, mut entry: impl FnMut(&mut Rng, Name) -> T) -> Vec<T> {
    (0..rng.below(5))
        .map(|at| entry(rng, Name(u32::try_from(at).unwrap())))
        .collect()
}

/// The first of `nodes` is an `ArrayBuffer` of 8 bytes.
fn random_node(rng: &mut Rng, nodes: &[NodeId], builder: &mut Builder<Name>) -> Node<Name> {
    let value = |rng: &mut Rng| random_value(rng, nodes);
    let values = |rng: &mut Rng| (0..rng.below(4)).map(|_| value(rng)).collect::<Vec<_>>();
    let text = |rng: &mut Rng| Name(u32::try_from(rng.below(TEXTS.len())).unwrap());
    match rng.below(14) {
        0 => {
            let props = random_named(rng, |rng, name| (name, value(rng)));
            let mut run = builder.open_props(props.len()).unwrap();
            for (name, value) in props {
                builder.push_prop(&mut run, name, value).unwrap();
            }
            Node::Object { run: run.close() }
        }
        1 => {
            let leading = values(rng);
            let mut index = u32::try_from(leading.len()).unwrap();
            let run = builder.open_elements(leading.into_iter()).unwrap();
            let rest = values(rng)
                .into_iter()
                .map(|value| {
                    index += 1 + u32::try_from(rng.below(100)).unwrap();
                    (index, value)
                })
                .collect();
            Node::Array {
                length: index + 1,
                run: run.close(),
                rest,
                named: random_named(rng, |rng, name| (name, value(rng))),
            }
        }
        2 => Node::Boolean(rng.below(2) == 1),
        3 => Node::Number(Num::new(f64::NAN)),
        4 => Node::BigInt(random_bigint(rng)),
        5 => Node::String(text(rng)),
        6 => Node::Date(Num::new([f64::NAN, 0.0, 1.0, -8.64e15][rng.below(4)])),
        7 => Node::RegExp {
            source: text(rng),
            flags: text(rng),
        },
        8 => Node::ArrayBuffer {
            bytes: vec![7; rng.below(5)],
        },
        9 => Node::View {
            kind: [ViewKind::DataView, ViewKind::TypedArray(ElementKind::Int32)][rng.below(2)],
            buffer: nodes[0],
            byte_offset: 4 * rng.below(2) as u64,
            byte_length: 4 * rng.below(2) as u64,
        },
        10 => Node::Map {
            entries: values(rng).into_iter().map(|k| (k, value(rng))).collect(),
        },
        11 => Node::Set {
            entries: values(rng),
        },
        12 => Node::Error {
            name: ErrorName::RangeError,
            message: (rng.below(2) == 1).then(|| text(rng)),
            extra: random_named(rng, |rng, name| {
                (name, u8::try_from(rng.below(8)).unwrap(), value(rng))
            }),
        },
        _ => Node::Platform {
            interface: text(rng),
            fields: random_named(rng, |rng, name| {
                let field = match rng.below(3) {
                    0 => Field::Value(value(rng)),
                    1 => Field::Bytes(Arc::from(vec![1; rng.below(4)])),
                    _ => Field::Secret(vec![2; rng.below(4)].into()),
                };
                (name, field)
            }),
        },
    }
}

/// A buffer, random nodes that name any node, and a root Set of them all.
pub fn generated(seed: u64) -> Vec<u8> {
    let mut rng = Rng::new(seed);
    let others = 1 + rng.below(8);
    let mut builder = Builder::new();
    let buffer = add(&mut builder, Node::ArrayBuffer { bytes: vec![0; 8] });
    let reserved: Vec<_> = (0..others).map(|_| builder.reserve().unwrap()).collect();
    let mut nodes = vec![buffer];
    nodes.extend(reserved.iter().map(Reserved::id));
    for slot in reserved {
        let node = random_node(&mut rng, &nodes, &mut builder);
        builder.fill(slot, node);
    }
    let all = nodes.into_iter().map(Value::Node).collect();
    let root = add(&mut builder, Node::Set { entries: all });
    encode(builder, Value::Node(root))
}

/// Every single-byte change of the corpus, then random changes, insertions and
/// removals in generated records.
pub fn each_mutated(mut visit: impl FnMut(&[u8])) {
    for bytes in corpus() {
        let mut mutated = bytes.clone();
        for at in 0..bytes.len() {
            for byte in 0..=u8::MAX {
                if byte != bytes[at] {
                    mutated[at] = byte;
                    visit(&mutated);
                }
            }
            mutated[at] = bytes[at];
        }
    }
    for seed in 0..64 {
        let bytes = generated(seed);
        let mut rng = Rng::new(seed ^ 0xfeed);
        for _ in 0..1000 {
            let mut mutated = bytes.clone();
            for _ in 0..=rng.below(3) {
                let at = rng.below(mutated.len());
                let byte = u8::try_from(rng.below(256)).unwrap();
                match rng.below(4) {
                    0 => mutated.insert(at, byte),
                    1 if mutated.len() > 1 => {
                        mutated.remove(at);
                    }
                    2 => mutated[at] ^= 1 << (byte % 8),
                    _ => mutated[at] = byte,
                }
            }
            visit(&mutated);
        }
    }
}
