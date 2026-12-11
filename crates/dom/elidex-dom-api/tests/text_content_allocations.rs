//! Measure requested heap bytes during a textContent read, excluding fixture setup.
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
