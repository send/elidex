//! The dispatcher-take window: a scope in which no mutation event reaches the
//! installed dispatcher.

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
#[must_use = "close the window on every returning path"]
pub struct DispatcherTake<'a> {
    dom: &'a mut EcsDom,
    taken: Option<Box<dyn MutationDispatcher + Send + Sync>>,
}

impl<'a> DispatcherTake<'a> {
    /// Takes the installed dispatcher out and holds it. A slot with no dispatcher, or
    /// one that is already taken, is left as it is and nothing is held.
    pub fn open(dom: &'a mut EcsDom) -> Self {
        let taken = match std::mem::replace(&mut dom.dispatcher, DispatcherSlot::Taken) {
            DispatcherSlot::Installed(dispatcher) => Some(dispatcher),
            previous @ (DispatcherSlot::Absent | DispatcherSlot::Taken) => {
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
    pub(in crate::dom) fn close_in_place(&mut self) {
        let took = self.taken.is_some();
        self.restore();
        debug_assert!(
            !took || !matches!(self.dom.dispatcher, DispatcherSlot::Taken),
            "a closed dispatcher-take window left the slot taken"
        );
    }

    /// Puts the held box back and empties the guard, so exactly one of `close` and
    /// `Drop` restores. It writes the slot directly:
    /// [`EcsDom::set_mutation_dispatcher`] rejects a taken slot.
    fn restore(&mut self) {
        if let Some(dispatcher) = self.taken.take() {
            let _displaced = std::mem::replace(
                &mut self.dom.dispatcher,
                DispatcherSlot::Installed(dispatcher),
            );
        }
    }
}

impl Drop for DispatcherTake<'_> {
    /// Restores when `close` was not reached (an unwind or an early return). It
    /// dispatches nothing.
    fn drop(&mut self) {
        self.restore();
    }
}

impl EcsDom {
    /// Fire [`MutationEvent::SubtreeCreated`].
    pub fn fire_subtree_created(&mut self, root: Entity, cause: CreationCause) {
        self.dispatch_event(&MutationEvent::SubtreeCreated { root, cause });
    }
}
