//! `EcsDom::dispatch_event`'s take-and-restore guard, and what reaches the slot
//! while a `DispatcherTake` window is open.
//!
//! The `take_window_*` cells pin the queue of a window: which creation events its
//! close dispatches, and what an unwind, an unbind and an early return do with them.
//!
//! The old raw-pointer guard was undefined behaviour under Stacked Borrows.
//! The normal runner checks only the restore behaviour; the borrow-validity
//! half shows only under `cargo +nightly miri test` (red on the raw-pointer
//! guard, green on this one).

use std::panic::{catch_unwind, AssertUnwindSafe};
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

/// One event as [`CreationLog`] saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Seen {
    /// A [`MutationEvent::SubtreeCreated`], with `(version_propagation_suppressed,
    /// focus_clear_suppressed)` as they were at the dispatch.
    Created(Entity, CreationCause, (bool, bool)),
    Other,
}

/// The [`Seen`] of a fragment-parse event dispatched outside every window.
pub(super) fn parsed(root: Entity) -> Seen {
    Seen::Created(root, CreationCause::FragmentParse, (false, false))
}

pub(super) type SeenLog = Arc<Mutex<Vec<Seen>>>;

/// Records every event; with `panic_once`, panics after it has recorded the first.
#[derive(Default)]
struct CreationLog {
    log: SeenLog,
    panic_once: bool,
}

impl MutationDispatcher for CreationLog {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        let seen = match *event {
            MutationEvent::SubtreeCreated { root, cause } => Seen::Created(
                root,
                cause,
                (
                    dom.version_propagation_suppressed,
                    dom.focus_clear_suppressed,
                ),
            ),
            _ => Seen::Other,
        };
        self.log.lock().unwrap().push(seen);
        assert!(
            !std::mem::take(&mut self.panic_once),
            "intentional panic in the creation log"
        );
    }
}

pub(super) fn install_creation_log(dom: &mut EcsDom, panic_once: bool) -> SeenLog {
    let log = SeenLog::default();
    let hook = CreationLog {
        log: log.clone(),
        panic_once,
    };
    assert!(dom.set_mutation_dispatcher(Box::new(hook)).is_none());
    log
}

/// `N` detached elements, and a log of what is dispatched.
fn logged_roots<const N: usize>(panic_once: bool) -> (EcsDom, [Entity; N], SeenLog) {
    let mut dom = EcsDom::new();
    let roots = std::array::from_fn(|_| elem(&mut dom, "div"));
    let log = install_creation_log(&mut dom, panic_once);
    (dom, roots, log)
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
fn fire_subtree_created_for_a_clone_asserts_while_dispatcher_is_taken() {
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.set_mutation_dispatcher(Box::new(CountHook::default()));
    let mut window = DispatcherTake::open(&mut dom);
    window
        .dom()
        .fire_subtree_created(el, CreationCause::Clone(CloneScope::Subtree));
}

/// (w2) A take that finds nothing leaves the slot `Absent`: the unbound `EcsDom` stays a
/// silent no-op.
#[test]
fn fire_subtree_created_for_a_clone_is_silent_after_empty_take() {
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.fire_subtree_created(el, CreationCause::Clone(CloneScope::Subtree));
    let mut window = DispatcherTake::open(&mut dom);
    assert!(matches!(window.dom().dispatcher, DispatcherSlot::Absent));
    window
        .dom()
        .fire_subtree_created(el, CreationCause::Clone(CloneScope::Subtree));
    window.close();
    assert!(matches!(dom.dispatcher, DispatcherSlot::Absent));
}

/// (w3) After the window is closed the event dispatches.
#[test]
fn fire_subtree_created_for_a_clone_dispatches_after_take_and_restore() {
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    let hook = CountHook::default();
    let count = hook.count.clone();
    dom.set_mutation_dispatcher(Box::new(hook));
    let mut window = DispatcherTake::open(&mut dom);
    assert!(matches!(
        window.dom().dispatcher,
        DispatcherSlot::Taken { .. }
    ));
    window.close();
    assert!(matches!(dom.dispatcher, DispatcherSlot::Installed(_)));
    dom.fire_subtree_created(el, CreationCause::Clone(CloneScope::SelfOnly));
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
    window
        .dom()
        .fire_subtree_created(el, CreationCause::Clone(CloneScope::Subtree));
    assert_eq!(*count.lock().unwrap(), 0);
    window.close();
    assert!(matches!(dom.dispatcher, DispatcherSlot::Installed(_)));
    dom.fire_subtree_created(el, CreationCause::Clone(CloneScope::Subtree));
    assert_eq!(*count.lock().unwrap(), 1);
}

/// A clone fired from inside a dispatch is the re-entry case: the depth
/// assertion fires (the slot is `Absent` there, so the window check is quiet).
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "violates re-entry contract")]
fn fire_subtree_created_for_a_clone_from_inside_dispatch_hits_reentry_assertion() {
    struct Reenter(Entity);
    impl MutationDispatcher for Reenter {
        fn dispatch(&mut self, _event: &MutationEvent<'_>, dom: &mut EcsDom) {
            dom.fire_subtree_created(self.0, CreationCause::Clone(CloneScope::Subtree));
        }
    }
    let mut dom = EcsDom::new();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.set_mutation_dispatcher(Box::new(Reenter(el)));
    dom.fire_subtree_created(el, CreationCause::Clone(CloneScope::Subtree));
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

/// The creation events of a window wait for the close of the guard that took the
/// dispatcher. That close dispatches them in fire order and skips a dead root; a
/// nested window keeps the queue and adds to it.
#[test]
fn take_window_dispatches_live_roots_in_fire_order_at_the_outer_close() {
    let (mut dom, [r1, r2, r3, r4], log) = logged_roots(false);
    let mut outer = DispatcherTake::open(&mut dom);
    for root in [r1, r2, r3] {
        outer
            .dom()
            .fire_subtree_created(root, CreationCause::FragmentParse);
    }
    assert!(outer.dom().despawn_subtree(r2));
    let mut inner = DispatcherTake::open(outer.dom());
    inner
        .dom()
        .fire_subtree_created(r4, CreationCause::FragmentParse);
    inner.close();
    assert!(matches!(
        outer.dom().dispatcher,
        DispatcherSlot::Taken { .. }
    ));
    assert_eq!(*log.lock().unwrap(), []);
    outer.close();
    assert_eq!(*log.lock().unwrap(), [parsed(r1), parsed(r3), parsed(r4)]);
}

/// A panic that ends the window discards the queue: no consumer runs in an unwind.
#[test]
fn take_window_discards_its_queue_on_unwind() {
    let (mut dom, [r1, r2], log) = logged_roots(false);
    let unwound = catch_unwind(AssertUnwindSafe(|| {
        let mut outer = DispatcherTake::open(&mut dom);
        outer
            .dom()
            .fire_subtree_created(r1, CreationCause::FragmentParse);
        let mut inner = DispatcherTake::open(outer.dom());
        inner
            .dom()
            .fire_subtree_created(r2, CreationCause::FragmentParse);
        inner.close();
        std::panic::panic_any("intentional panic in the window");
    }));
    assert_eq!(
        unwound.unwrap_err().downcast_ref::<&str>(),
        Some(&"intentional panic in the window")
    );
    assert!(matches!(dom.dispatcher, DispatcherSlot::Installed(_)));
    assert_eq!(*log.lock().unwrap(), []);
}

/// A panic that ends only a nested window, and is caught inside the outer one,
/// discards nothing.
#[test]
fn take_window_queue_survives_an_unwound_nested_window() {
    let (mut dom, [r1, r2, r3, r4], log) = logged_roots(false);
    let mut outer = DispatcherTake::open(&mut dom);
    for root in [r1, r2, r3] {
        outer
            .dom()
            .fire_subtree_created(root, CreationCause::FragmentParse);
    }
    assert!(outer.dom().despawn_subtree(r2));
    let unwound = catch_unwind(AssertUnwindSafe(|| {
        let mut inner = DispatcherTake::open(outer.dom());
        inner
            .dom()
            .fire_subtree_created(r4, CreationCause::FragmentParse);
        std::panic::panic_any("intentional panic in the nested window");
    }));
    assert_eq!(
        unwound.unwrap_err().downcast_ref::<&str>(),
        Some(&"intentional panic in the nested window")
    );
    assert_eq!(*log.lock().unwrap(), []);
    outer.close();
    assert_eq!(*log.lock().unwrap(), [parsed(r1), parsed(r3), parsed(r4)]);
}

/// `clear_mutation_dispatcher` (unbind) discards the queue with the window state.
#[test]
fn take_window_queue_is_discarded_by_clear() {
    let (mut dom, [root], log) = logged_roots(false);
    let mut window = DispatcherTake::open(&mut dom);
    window
        .dom()
        .fire_subtree_created(root, CreationCause::FragmentParse);
    window.dom().clear_mutation_dispatcher();
    window.close();
    assert!(matches!(dom.dispatcher, DispatcherSlot::Installed(_)));
    assert_eq!(*log.lock().unwrap(), []);
}

/// A window with a queue that ends without `close` on a returning path asserts,
/// after the dispatcher is back.
#[cfg(debug_assertions)]
#[test]
fn take_window_with_a_queue_asserts_when_dropped_without_close() {
    let (mut dom, [root], log) = logged_roots(false);
    let dropped = catch_unwind(AssertUnwindSafe(|| {
        let mut window = DispatcherTake::open(&mut dom);
        window
            .dom()
            .fire_subtree_created(root, CreationCause::FragmentParse);
    }));
    let payload = dropped.expect_err("the drop asserts");
    let message = payload.downcast_ref::<&str>().copied().unwrap_or_default();
    assert!(
        message.contains("dropped without close on a returning path"),
        "{message:?}"
    );
    assert!(matches!(dom.dispatcher, DispatcherSlot::Installed(_)));
    assert_eq!(*log.lock().unwrap(), []);
}

/// A consumer that panics during the flush leaves a consistent slot, and the rest
/// of the queue is never dispatched.
#[test]
fn take_window_flush_stops_at_a_consumer_panic() {
    let (mut dom, [r1, r2], log) = logged_roots(true);
    let flushed = catch_unwind(AssertUnwindSafe(|| {
        let mut window = DispatcherTake::open(&mut dom);
        for root in [r1, r2] {
            window
                .dom()
                .fire_subtree_created(root, CreationCause::FragmentParse);
        }
        window.close();
    }));
    assert_eq!(*log.lock().unwrap(), [parsed(r1)]);
    assert!(flushed.is_err(), "the consumer's panic propagates");
    assert!(matches!(dom.dispatcher, DispatcherSlot::Installed(_)));
    assert_eq!(dom.dispatch_depth, 0);
    assert!(dom.set_attribute(r1, "id", "a").did_set);
    assert_eq!(*log.lock().unwrap(), [parsed(r1), Seen::Other]);
}
