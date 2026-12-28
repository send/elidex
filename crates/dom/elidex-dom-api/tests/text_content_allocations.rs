//! Measure requested heap bytes during textContent and normalize operations, excluding fixture setup.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use elidex_dom_api::element::collect_text_content;
use elidex_ecs::{Attributes, EcsDom};
use elidex_plugin::DomString;

thread_local! { static BYTES: Cell<usize> = const { Cell::new(0) }; }

struct CountingAllocator;

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

// SAFETY: all allocation and deallocation requests pass unchanged to System.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        BYTES.with(|n| n.set(n.get().wrapping_add(layout.size())));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn bytes_for(width: usize) -> usize {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let first = dom.create_text_ownerless_fixture(DomString::from_units(vec![0xd800]));
    assert!(dom.append_child(root, first));
    for _ in 0..width {
        let child = dom.create_text_ownerless_fixture("x");
        assert!(dom.append_child(root, child));
    }
    BYTES.with(|n| n.set(0));
    let text = collect_text_content(root, &dom);
    let allocated = BYTES.with(Cell::get);
    assert!(text
        .units()
        .eq(std::iter::once(0xd800).chain(std::iter::repeat_n(120, width))));
    allocated
}

#[test]
fn descendant_text_with_unpaired_prefix_allocates_linearly() {
    let small = bytes_for(128);
    let large = bytes_for(512);
    assert!(
        large <= 6 * small,
        "4x nodes requested {large} bytes versus {small}"
    );
}

fn normalize_sample(
    width: usize,
    registered: bool,
    units: &impl Fn(usize) -> Vec<u16>,
) -> [usize; 2] {
    use elidex_api_observers::mutation::{MutationObserverInit, MutationObserverRegistry};
    use elidex_dom_api::Normalize;
    use elidex_script_session::{DomApiHandler, MutationKind, SessionCore};

    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut expected = Vec::new();
    let mut lengths = Vec::new();
    for index in 0..width {
        let data = units(index);
        if index != 0 && !data.is_empty() {
            lengths.push(expected.len());
        }
        expected.extend_from_slice(&data);
        let child = dom.create_text_ownerless_fixture(DomString::from_units(data));
        assert!(dom.append_child(root, child));
    }
    let first = dom.get_first_child(root).unwrap();
    let mut registry = MutationObserverRegistry::new();
    let id = registry.register();
    if registered {
        registry.observe(
            &mut dom,
            id,
            root,
            MutationObserverInit {
                child_list: true,
                subtree: true,
                character_data: true,
                character_data_old_value: true,
                ..Default::default()
            },
        );
    }

    BYTES.with(|n| n.set(0));
    Normalize.invoke(root, &[], &mut session, &mut dom).unwrap();
    let producer = BYTES.with(Cell::get);
    let records = session.take_notify_records();
    for record in &records {
        if record.kind == MutationKind::ChildList {
            registry.add_transient_observers(&mut dom, record.target, &record.removed_nodes);
        }
        registry.notify(&dom, record);
    }
    let cumulative = BYTES.with(Cell::get);

    assert_eq!(records.len(), width - 1 + lengths.len());
    assert_eq!(
        records
            .iter()
            .filter(|r| r.kind == MutationKind::ChildList)
            .count(),
        width - 1
    );
    let delivered = registry.take_records(id);
    assert_eq!(delivered.len(), if registered { records.len() } else { 0 });
    for (sent, received) in records.iter().zip(&delivered) {
        assert_eq!(sent.target, received.target);
        assert_eq!(sent.removed_nodes, received.removed_nodes);
        assert_eq!(sent.old_value, received.old_value);
    }
    let mut old = records.iter().filter_map(|r| r.old_value.as_ref());
    for len in lengths {
        let data = old.next().unwrap();
        assert_eq!(data.len(), len);
        assert_eq!(data.units().next(), Some(expected[0]));
        assert_eq!(data.units().last(), Some(expected[len - 1]));
    }
    assert!(old.next().is_none());
    assert_eq!(dom.children(root), [first]);
    assert!(collect_text_content(root, &dom).units().eq(expected));
    [producer, cumulative]
}

fn check_normalize_growth(units: impl Fn(usize) -> Vec<u16>) {
    for registered in [false, true] {
        let samples = [512, 1024, 2048].map(|width| normalize_sample(width, registered, &units));
        eprintln!("normalize registered={registered} [producer, cumulative] for 512, 1024, 2048: {samples:?}");
        for pair in samples.windows(2) {
            for (smaller, larger) in pair[0].into_iter().zip(pair[1]) {
                assert!(
                    larger * 2 <= smaller * 5,
                    "doubling exceeded 2.5x: {samples:?}"
                );
            }
        }
    }
}

#[test]
fn normalize_growth_scalar() {
    check_normalize_growth(|_| vec![120]);
}

#[test]
fn normalize_growth_long_scalar() {
    check_normalize_growth(|_| vec![120; 16]);
}

#[test]
fn normalize_growth_unpaired_prefix() {
    check_normalize_growth(|i| vec![if i == 0 { 0xd800 } else { 120 }]);
}

#[test]
fn normalize_growth_split_pairs() {
    check_normalize_growth(|i| vec![if i % 2 == 0 { 0xd83d } else { 0xde00 }]);
}

#[test]
fn normalize_growth_empty_followers() {
    check_normalize_growth(|i| if i == 0 { vec![120] } else { Vec::new() });
}
