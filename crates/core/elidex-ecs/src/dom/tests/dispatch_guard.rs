//! `EcsDom::dispatch_event`'s take-and-restore guard, and what reaches the slot
//! while a `DispatcherTake` window is open.
//!
//! The old raw-pointer guard was undefined behaviour under Stacked Borrows.
//! The normal runner checks only the restore behaviour; the borrow-validity
//! half shows only under `cargo +nightly miri test` (red on the raw-pointer
//! guard, green on this one).

use std::sync::{Arc, Mutex};

use super::*;

/// Counts every dispatch.
#[derive(Default)]
pub(super) struct CountHook {
    pub(super) count: Arc<Mutex<usize>>,
}

impl MutationDispatcher for CountHook {
    fn dispatch(&mut self, _event: &MutationEvent<'_>, _dom: &mut EcsDom) {
        *self.count.lock().unwrap() += 1;
    }
}

/// Panics on every dispatch.
struct PanicHook;

impl MutationDispatcher for PanicHook {
    fn dispatch(&mut self, _event: &MutationEvent<'_>, _dom: &mut EcsDom) {
        panic!("intentional dispatcher panic");
    }
}

#[test]
fn dispatch_event_restores_dispatcher_and_depth() {
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    let hook = CountHook::default();
    let count = hook.count.clone();
    dom.set_mutation_dispatcher(Box::new(hook));

    assert!(dom.set_attribute(el, "id", "a").did_set);
    assert_eq!(*count.lock().unwrap(), 1);
    assert_eq!(dom.dispatch_depth, 0);
    assert!(
        matches!(dom.dispatcher, DispatcherSlot::Installed(_)),
        "dispatcher not restored"
    );

    // The restored dispatcher keeps firing.
    dom.remove_attribute(el, "id");
    assert_eq!(*count.lock().unwrap(), 2);
    assert_eq!(dom.dispatch_depth, 0);
}

/// Same restore contract when the callback panics: unwinding drops the
/// guard, which restores the slot and the depth counter.
#[test]
fn dispatch_event_restores_dispatcher_and_depth_after_panic() {
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.set_mutation_dispatcher(Box::new(PanicHook));

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        dom.set_attribute(el, "id", "a");
    }));
    assert!(result.is_err(), "dispatcher panic should propagate");
    assert_eq!(dom.dispatch_depth, 0, "depth not restored after unwind");
    assert!(
        matches!(dom.dispatcher, DispatcherSlot::Installed(_)),
        "dispatcher not restored after unwind"
    );
}

/// (w1) A clone fired inside an open window asserts: the event would be dropped.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "dispatcher is taken out")]
fn fire_clone_created_asserts_while_dispatcher_is_taken() {
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.set_mutation_dispatcher(Box::new(CountHook::default()));
    let mut window = DispatcherTake::open(&mut dom);
    window.dom().fire_clone_created(el, CloneScope::Subtree);
}

/// (w2) A take that finds nothing leaves the slot `Absent`: the unbound `EcsDom` stays a
/// silent no-op.
#[test]
fn fire_clone_created_is_silent_after_empty_take() {
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.fire_clone_created(el, CloneScope::Subtree);
    let mut window = DispatcherTake::open(&mut dom);
    assert!(matches!(window.dom().dispatcher, DispatcherSlot::Absent));
    window.dom().fire_clone_created(el, CloneScope::Subtree);
    window.close();
    assert!(matches!(dom.dispatcher, DispatcherSlot::Absent));
}

/// (w3) After the window is closed the event dispatches.
#[test]
fn fire_clone_created_dispatches_after_take_and_restore() {
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    let hook = CountHook::default();
    let count = hook.count.clone();
    dom.set_mutation_dispatcher(Box::new(hook));
    let mut window = DispatcherTake::open(&mut dom);
    assert!(matches!(window.dom().dispatcher, DispatcherSlot::Taken));
    window.close();
    assert!(matches!(dom.dispatcher, DispatcherSlot::Installed(_)));
    dom.fire_clone_created(el, CloneScope::SelfOnly);
    assert_eq!(*count.lock().unwrap(), 1);
    assert_eq!(dom.dispatch_depth, 0);
}

/// Installing a dispatcher inside an open window asserts: the window's restore
/// would displace it.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "set_mutation_dispatcher inside an open DispatcherTake window")]
fn installing_inside_a_take_window_asserts() {
    let mut dom = EcsDom::new();
    dom.set_mutation_dispatcher(Box::new(CountHook::default()));
    let mut window = DispatcherTake::open(&mut dom);
    window
        .dom()
        .set_mutation_dispatcher(Box::new(CountHook::default()));
}

/// `clear_mutation_dispatcher` empties the slot for the rest of the window; the
/// close still puts the taken box back.
#[test]
fn clear_inside_a_take_window_is_undone_by_its_close() {
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    let hook = CountHook::default();
    let count = hook.count.clone();
    dom.set_mutation_dispatcher(Box::new(hook));
    let mut window = DispatcherTake::open(&mut dom);
    window.dom().clear_mutation_dispatcher();
    assert!(
        matches!(window.dom().dispatcher, DispatcherSlot::Absent),
        "clear must leave the slot Absent, not Taken"
    );
    window.dom().fire_clone_created(el, CloneScope::Subtree);
    assert_eq!(*count.lock().unwrap(), 0);
    window.close();
    assert!(matches!(dom.dispatcher, DispatcherSlot::Installed(_)));
    dom.fire_clone_created(el, CloneScope::Subtree);
    assert_eq!(*count.lock().unwrap(), 1);
}

/// A clone fired from inside a dispatch is the re-entry case: the depth
/// assertion fires (the slot is `Absent` there, so the window check is quiet).
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "violates re-entry contract")]
fn fire_clone_created_from_inside_dispatch_hits_reentry_assertion() {
    struct Reenter(Entity);
    impl MutationDispatcher for Reenter {
        fn dispatch(&mut self, _event: &MutationEvent<'_>, dom: &mut EcsDom) {
            dom.fire_clone_created(self.0, CloneScope::Subtree);
        }
    }
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.set_mutation_dispatcher(Box::new(Reenter(el)));
    dom.fire_clone_created(el, CloneScope::Subtree);
}

/// A dispatcher installed from inside its own dispatch trips the debug
/// assertion in `RestoreDispatcher::drop`; the restore runs BEFORE the
/// assertion, so after catching the panic the slot and the depth counter are
/// already consistent and the original dispatcher is the one installed.
#[cfg(debug_assertions)]
#[test]
fn installing_inside_dispatch_asserts_after_restoring_state() {
    struct Installer {
        count: Arc<Mutex<usize>>,
    }
    impl MutationDispatcher for Installer {
        fn dispatch(&mut self, _event: &MutationEvent<'_>, dom: &mut EcsDom) {
            *self.count.lock().unwrap() += 1;
            dom.set_mutation_dispatcher(Box::new(PanicHook));
        }
    }
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    let count = Arc::new(Mutex::new(0));
    dom.set_mutation_dispatcher(Box::new(Installer {
        count: count.clone(),
    }));

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        dom.set_attribute(el, "id", "a");
    }));
    assert!(result.is_err(), "the displaced install should assert");
    assert_eq!(*count.lock().unwrap(), 1);
    assert_eq!(
        dom.dispatch_depth, 0,
        "depth not restored before the assert"
    );
    assert!(
        matches!(dom.dispatcher, DispatcherSlot::Installed(_)),
        "dispatcher not restored before the assert"
    );
    // The installed dispatcher is the ORIGINAL one (the displaced PanicHook is
    // gone): another event reaches `Installer`, not `PanicHook`.
    let again = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        dom.set_attribute(el, "id", "b");
    }));
    assert!(again.is_err(), "Installer asserts again");
    assert_eq!(
        *count.lock().unwrap(),
        2,
        "original dispatcher not restored"
    );
}
