//! The most memory that `decode` holds at once is bounded by the length of its
//! input.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::convert::Infallible;
use std::mem::size_of;
use std::sync::Arc;

use elidex_serialized_value::{
    BigInt, Builder, ElementKind, ErrorName, Field, Node, NodeId, Num, Reserved, SerializedValue,
    StrId, StringHandle, Value, ViewKind,
};

#[path = "../src/tests/corpus.rs"]
mod corpus;

thread_local! {
    static LIVE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
}

struct PeakAllocator;

#[global_allocator]
static ALLOCATOR: PeakAllocator = PeakAllocator;

fn count(bytes: isize) {
    let live = LIVE.get() + bytes;
    LIVE.set(live);
    PEAK.set(PEAK.get().max(live));
}

// `realloc` is the trait's default, so that the old and the new block of a
// growing list both count.
// SAFETY: all allocation and deallocation requests pass unchanged to System.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for PeakAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(isize::try_from(layout.size()).unwrap_or(isize::MAX));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(-isize::try_from(layout.size()).unwrap_or(isize::MAX));
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn peak_of_decode(bytes: &[u8]) -> usize {
    LIVE.set(0);
    PEAK.set(0);
    let result = SerializedValue::decode(bytes);
    let peak = PEAK.get();
    drop(result);
    usize::try_from(peak).unwrap()
}

/// The bytes allowed per input byte.
fn factor() -> usize {
    let value = size_of::<Value<StrId>>();
    // The size of an item over the least number of bytes it takes.
    let per_byte = [
        (size_of::<Node<StrId>>(), 1),
        // Where a string of the table ends.
        (size_of::<usize>(), 1),
        (value, 1),
        (value + size_of::<BigInt>(), 2),
        (size_of::<Node<StrId>>() + size_of::<BigInt>(), 2),
        (size_of::<(StrId, Value<StrId>)>(), 2),
        (size_of::<(u32, Value<StrId>)>(), 2),
        (size_of::<(Value<StrId>, Value<StrId>)>(), 2),
        (size_of::<(StrId, u8, Value<StrId>)>(), 3),
        (size_of::<(StrId, Field<StrId>)>(), 2),
    ];
    let m = per_byte
        .iter()
        .map(|&(size, least)| size.div_ceil(least))
        .max()
        .unwrap();
    3 * m + 4 * size_of::<&[u16]>()
}

const CONSTANT: usize = 4096;

#[track_caller]
fn check(bytes: &[u8]) -> usize {
    let peak = peak_of_decode(bytes);
    let bound = factor() * bytes.len() + CONSTANT;
    assert!(
        peak <= bound,
        "{peak} bytes for {} of input, over {bound}",
        bytes.len()
    );
    peak
}

/// An unsigned LEB128.
fn int(mut n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    while n >= 0x80 {
        out.push(n.to_le_bytes()[0] | 0x80);
        n >>= 7;
    }
    out.push(n.to_le_bytes()[0]);
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Index(u32);

impl StringHandle for Index {
    type BigInt = Infallible;
}

/// The bytes of one object or platform object of `count` distinct names.
fn names(count: u32, platform: bool) -> Vec<u8> {
    let texts: Vec<Vec<u16>> = (0..=count)
        .map(|n| format!("{n}n").encode_utf16().collect())
        .collect();
    let mut builder = Builder::<Index>::new();
    let reserved = builder.reserve().unwrap();
    let id = reserved.id();
    let node = if platform {
        Node::Platform {
            interface: Index(count),
            fields: (0..count)
                .map(|n| (Index(n), Field::Bytes(Arc::from([]))))
                .collect(),
        }
    } else {
        let mut run = builder.open_props(count as usize).unwrap();
        for n in 0..count {
            builder.push_prop(&mut run, Index(n), Value::Null).unwrap();
        }
        Node::Object { run: run.close() }
    };
    builder.fill(reserved, node);
    builder
        .finish(Value::Node(id))
        .unwrap()
        .into_table(|name| &texts[name.0 as usize], |none| match none {})
        .unwrap()
        .encode()
}

#[test]
fn decode_holds_memory_in_proportion_to_its_input() {
    for count in [1, 5, 1025, 40_000_usize] {
        // Nodes of one byte, which nothing names.
        let nodes = [&[1, 0][..], &int(count), &[0], &vec![2; count]].concat();
        let peak = check(&nodes);
        // The measurement sees the node table.
        assert!(peak >= count * size_of::<Node<StrId>>(), "{peak}");
        // Empty strings.
        check(&[&[1][..], &int(count), &vec![0; count], &[0, 0]].concat());
        // One Set of as many nulls, and as many BigInts with no bytes.
        let set = [&[1, 0, 1, 8, 0, 13][..], &int(count), &vec![1; count]].concat();
        check(&set);
        let zeros = [&[1, 0, 1, 8, 0, 13][..], &int(count), &[5, 0].repeat(count)].concat();
        check(&zeros);
    }
    for count in [1, 9, 1000, 20_000] {
        check(&names(count, false));
        check(&names(count, true));
    }
    corpus::each_mutated(|bytes| {
        check(bytes);
    });
}
