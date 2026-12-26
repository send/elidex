//! `DispatcherTake` and `TeardownWindow`: what a window suppresses, and what its
//! close and an unwind put back.
//!
//! The dispatcher is a counting box, so a later event that increments the same
//! counter shows that the same box is back.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::dispatch_guard::{install_creation_log, parsed, CountHook};
use super::*;
use crate::components::ElementState;
use crate::dom::tree::TeardownWindow;

type Count = Arc<Mutex<usize>>;

/// A Document with `parent` in it and `child` under `parent`.
struct Page {
    dom: EcsDom,
    parent: Entity,
    child: Entity,
}

fn page() -> Page {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "p");
    assert!(dom.append_child(document, parent));
    assert!(dom.append_child(parent, child));
    Page { dom, parent, child }
}

fn install_counter(dom: &mut EcsDom) -> Count {
    let hook = CountHook::default();
    let count = hook.count.clone();
    assert!(dom.set_mutation_dispatcher(Box::new(hook)).is_none());
    count
}

/// `(version_propagation_suppressed, focus_clear_suppressed)`.
fn flags(dom: &EcsDom) -> (bool, bool) {
    (
        dom.version_propagation_suppressed,
        dom.focus_clear_suppressed,
    )
}

/// The slot is `Installed`, and an append under `parent` reaches `count`'s box.
fn assert_installed_and_counting(dom: &mut EcsDom, parent: Entity, count: &Count) {
    assert!(matches!(dom.dispatcher, DispatcherSlot::Installed(_)));
    let before = *count.lock().unwrap();
    let extra = elem(dom, "i");
    assert!(dom.append_child(parent, extra));
    assert!(
        *count.lock().unwrap() > before,
        "another dispatcher is back"
    );
}

#[test]
fn teardown_window_suppresses_and_restores_on_return() {
    let Page {
        mut dom,
        parent,
        child,
    } = page();
    let count = install_counter(&mut dom);
    let observed = Arc::new(AtomicBool::new(false));
    let seen = observed.clone();
    dom.observe_next_unlink_fixture(move |dom, _| {
        assert_eq!(flags(dom), (true, true));
        assert!(matches!(dom.dispatcher, DispatcherSlot::Taken { .. }));
        seen.store(true, Ordering::SeqCst);
    });

    assert!(dom.despawn_subtree(child));

    assert!(observed.load(Ordering::SeqCst), "the observer ran");
    assert_eq!(flags(&dom), (false, false));
    assert_eq!(*count.lock().unwrap(), 0, "the teardown fires nothing");
    assert_installed_and_counting(&mut dom, parent, &count);
}

#[test]
fn teardown_window_nested_leaves_outer_flags_on() {
    let Page {
        mut dom, parent, ..
    } = page();
    let count = install_counter(&mut dom);
    let before = dom.inclusive_descendants_version(parent);

    let mut outer = TeardownWindow::open(&mut dom);
    let inner = TeardownWindow::open(outer.dom());
    inner.close();
    assert_eq!(flags(outer.dom()), (true, true));
    assert!(matches!(
        outer.dom().dispatcher,
        DispatcherSlot::Taken { .. }
    ));
    outer.dom().rev_version(parent);
    assert_eq!(
        outer.dom().inclusive_descendants_version(parent),
        before,
        "the bump is still deferred"
    );
    outer.close();

    assert_eq!(flags(&dom), (false, false));
    assert!(dom.inclusive_descendants_version(parent) > before);
    assert_eq!(*count.lock().unwrap(), 0);
    assert_installed_and_counting(&mut dom, parent, &count);
}

#[test]
fn despawn_subtree_restores_slot_and_flags_on_unwind() {
    const PANIC: &str = "intentional panic in the unlink observer";
    let Page {
        mut dom,
        parent,
        child,
    } = page();
    let count = install_counter(&mut dom);
    dom.observe_next_unlink_fixture(|dom, _| {
        assert_eq!(flags(dom), (true, true));
        assert!(matches!(dom.dispatcher, DispatcherSlot::Taken { .. }));
        std::panic::panic_any(PANIC);
    });

    let payload = catch_unwind(AssertUnwindSafe(|| dom.despawn_subtree(child)))
        .expect_err("the observer panics inside the teardown");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&PANIC));

    assert_eq!(flags(&dom), (false, false));
    assert_eq!(*count.lock().unwrap(), 0);
    assert_installed_and_counting(&mut dom, parent, &count);
}

#[test]
fn teardown_window_without_dispatcher_leaves_slot_absent() {
    let Page { mut dom, child, .. } = page();
    assert!(dom.despawn_subtree(child));
    assert!(matches!(dom.dispatcher, DispatcherSlot::Absent));
    assert_eq!(flags(&dom), (false, false));
}

#[test]
fn dispatcher_take_restores_only_at_the_outermost_close() {
    let Page {
        mut dom, parent, ..
    } = page();
    let count = install_counter(&mut dom);

    let mut outer = DispatcherTake::open(&mut dom);
    let inner = DispatcherTake::open(outer.dom());
    inner.close();
    assert!(matches!(
        outer.dom().dispatcher,
        DispatcherSlot::Taken { .. }
    ));
    outer.close();

    assert_installed_and_counting(&mut dom, parent, &count);
}

#[test]
fn dispatcher_take_close_restores_once_and_drop_then_writes_nothing() {
    let Page {
        mut dom, parent, ..
    } = page();
    DispatcherTake::open(&mut dom).close();
    assert!(matches!(dom.dispatcher, DispatcherSlot::Absent));

    let count = install_counter(&mut dom);
    DispatcherTake::open(&mut dom).close();
    assert_installed_and_counting(&mut dom, parent, &count);
}

#[test]
fn teardown_window_close_pays_then_restores() {
    let Page {
        mut dom,
        parent,
        child,
    } = page();
    let count = install_counter(&mut dom);
    let detached = elem(&mut dom, "input");
    dom.world_mut()
        .insert_one(detached, ElementState(ElementState::FOCUS))
        .unwrap();
    let before = dom.inclusive_descendants_version(parent);

    assert!(dom.despawn_subtree(child));

    let state = *dom.world().get::<&ElementState>(detached).unwrap();
    assert!(!state.contains(ElementState::FOCUS), "the focus reset ran");
    assert!(dom.inclusive_descendants_version(parent) > before);
    assert_installed_and_counting(&mut dom, parent, &count);
}

/// A teardown window flushes its queue like any other, after its flags are back.
#[test]
fn teardown_window_close_dispatches_its_queue_with_the_flags_back() {
    let Page { mut dom, child, .. } = page();
    let log = install_creation_log(&mut dom, false);
    let mut window = TeardownWindow::open(&mut dom);
    window
        .dom()
        .fire_subtree_created(child, CreationCause::FragmentParse);
    assert_eq!(*log.lock().unwrap(), []);
    window.close();
    assert_eq!(*log.lock().unwrap(), [parsed(child)]);
}
