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

fn check_normalize_growth(unit_at: impl Fn(usize) -> Option<u16>) {
    use elidex_dom_api::Normalize;
    use elidex_script_session::{DomApiHandler, SessionCore};

    let samples = [512, 1024, 2048].map(|width| {
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let root = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut expected = Vec::new();
        for index in 0..width {
            let unit = unit_at(index);
            expected.extend(unit);
            let text = DomString::from_units(unit.into_iter().collect());
            let child = dom.create_text_ownerless_fixture(text);
            assert!(dom.append_child(root, child));
        }
        let first = dom.get_first_child(root).unwrap();

        BYTES.with(|n| n.set(0));
        Normalize.invoke(root, &[], &mut session, &mut dom).unwrap();
        let bytes = BYTES.with(Cell::get);

        assert_eq!(dom.children(root), [first]);
        assert!(collect_text_content(root, &dom).units().eq(expected));
        bytes
    });
    eprintln!("normalize requested bytes for 512, 1024, 2048 nodes: {samples:?}");
    for pair in samples.windows(2) {
        assert!(
            pair[1] * 2 <= pair[0] * 5,
            "doubling exceeded 2.5x: {samples:?}"
        );
    }
}

#[test]
fn normalize_growth_scalar() {
    check_normalize_growth(|_| Some(120));
}

#[test]
fn normalize_growth_unpaired_prefix() {
    check_normalize_growth(|i| Some(if i == 0 { 0xd800 } else { 120 }));
}

#[test]
fn normalize_growth_split_pairs() {
    check_normalize_growth(|i| Some(if i % 2 == 0 { 0xd83d } else { 0xde00 }));
}

#[test]
fn normalize_growth_empty_followers() {
    check_normalize_growth(|i| (i == 0).then_some(120));
}
