//! The dispatcher-take window: a scope in which no mutation event reaches the
//! installed dispatcher, and the queue of the creation events that wait for its end.

use hecs::Entity;

use super::{CreationCause, DispatcherSlot, EcsDom, MutationDispatcher, MutationEvent};

/// A dispatcher-take window: the only way to take the mutation dispatcher out of
/// an [`EcsDom`].
///
/// The guard borrows the dom, so while the window is open its body reaches the dom
/// only through [`Self::dom`].
///
/// **Invariant**: when a guard that took the box is closed or dropped, on return or
/// on unwind, the slot holds that box. A guard that took nothing writes nothing.
///
/// **Restore point**: in a nest of windows the dispatcher is restored at the
/// outermost guard's [`Self::close`], and nowhere else on a returning path. An inner
/// guard finds the slot taken and holds nothing, so code after its close still runs
/// with the dispatcher out.
///
/// **Queue**: a `FragmentParse` creation event fired while the slot is
/// `DispatcherSlot::Taken` ([`EcsDom::fire_subtree_created`]) waits in the slot. The
/// close of the guard that took the dispatcher restores it and then dispatches the
/// waiting events in fire order, for the roots that are still alive. Every other
/// event fired meanwhile is dropped. A window opened on a slot with no dispatcher
/// leaves it `Absent`: nothing waits, and nothing is dispatched at its close.
#[must_use = "close the window on every returning path"]
pub struct DispatcherTake<'a> {
    dom: &'a mut EcsDom,
    taken: Option<Box<dyn MutationDispatcher + Send + Sync>>,
}

impl<'a> DispatcherTake<'a> {
    /// Takes the installed dispatcher out and holds it. A slot with no dispatcher, or
    /// one that is already taken, is left as it is and nothing is held.
    pub fn open(dom: &'a mut EcsDom) -> Self {
        let window = DispatcherSlot::Taken {
            pending: Vec::new(),
        };
        let taken = match std::mem::replace(&mut dom.dispatcher, window) {
            DispatcherSlot::Installed(dispatcher) => Some(dispatcher),
            // An outer window's queue is in `previous`, so it goes back whole.
            previous @ (DispatcherSlot::Absent | DispatcherSlot::Taken { .. }) => {
                dom.dispatcher = previous;
                None
            }
        };
        Self { dom, taken }
    }

    /// Lends the dom to the window's body.
    pub fn dom(&mut self) -> &mut EcsDom {
        self.dom
    }

    /// Closes the window on a returning path.
    pub fn close(mut self) {
        self.close_in_place();
    }

    /// The body of [`Self::close`], for a window that holds this guard as a field.
    /// It restores, then dispatches the queue of the window (T3-pre memo §4.4).
    pub(in crate::dom) fn close_in_place(&mut self) {
        let took = self.taken.is_some();
        let pending = self.restore();
        // Also the precondition of the dispatches below: a taken slot drops them.
        debug_assert!(
            !took || !matches!(self.dom.dispatcher, DispatcherSlot::Taken { .. }),
            "a closed dispatcher-take window left the slot taken"
        );
        for root in pending {
            // The window's body may have despawned a root after its fire.
            if self.dom.contains(root) {
                self.dom.dispatch_event(&MutationEvent::SubtreeCreated {
                    root,
                    cause: CreationCause::FragmentParse,
                });
            }
        }
    }

    /// Puts the held box back and empties the guard, so exactly one of `close` and
    /// `Drop` restores. Returns the queue of the window that this ends; it is empty
    /// for a guard that holds nothing, and for a slot that was cleared inside the
    /// window (T3-pre memo §4.4). It writes the slot directly:
    /// [`EcsDom::set_mutation_dispatcher`] rejects a taken slot.
    fn restore(&mut self) -> Vec<Entity> {
        let Some(dispatcher) = self.taken.take() else {
            return Vec::new();
        };
        let displaced = std::mem::replace(
            &mut self.dom.dispatcher,
            DispatcherSlot::Installed(dispatcher),
        );
        match displaced {
            DispatcherSlot::Taken { pending } => pending,
            DispatcherSlot::Absent | DispatcherSlot::Installed(_) => Vec::new(),
        }
    }
}

impl Drop for DispatcherTake<'_> {
    /// Restores when `close` was not reached (an unwind or an early return). It
    /// dispatches nothing and discards the queue: no consumer runs in an unwind. A
    /// queue lost on a returning path is a missing `close`, which asserts in debug
    /// builds once the slot is consistent (T3-pre memo §4.4).
    fn drop(&mut self) {
        let pending = self.restore();
        debug_assert!(
            pending.is_empty() || std::thread::panicking(),
            "a take window holding queued creation events was dropped without close \
             on a returning path"
        );
    }
}

impl EcsDom {
    /// Fire [`MutationEvent::SubtreeCreated`]; see there for the created set.
    ///
    /// **Caller ordering contract**: MUST be invoked after the whole subtree exists
    /// and before the creating entry returns.
    ///
    /// While the slot is `DispatcherSlot::Taken` (T3-pre memo §4.4), a
    /// [`CreationCause::FragmentParse`] event is queued, and the close of the
    /// [`DispatcherTake`] that took the dispatcher dispatches it. A
    /// [`CreationCause::Clone`] event then debug-asserts, and is dropped in release
    /// builds. With no dispatcher installed, neither happens and nothing is notified.
    pub fn fire_subtree_created(&mut self, root: Entity, cause: CreationCause) {
        if let DispatcherSlot::Taken { pending } = &mut self.dispatcher {
            debug_assert!(
                !matches!(cause, CreationCause::Clone(_)),
                "a clone fired its creation event while the mutation dispatcher is taken out \
                 (inside an open DispatcherTake window): the event would be dropped and the \
                 clone's custom-element upgrade and form-state passes lost.  Close the window \
                 before cloning."
            );
            if cause == CreationCause::FragmentParse {
                pending.push(root);
            }
            return;
        }
        self.dispatch_event(&MutationEvent::SubtreeCreated { root, cause });
    }
}
