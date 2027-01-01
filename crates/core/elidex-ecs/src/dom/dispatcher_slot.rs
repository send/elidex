//! The slot of the mutation dispatcher: its install and clear, and the one place from
//! which a mutation event is dispatched.

use hecs::Entity;

use super::{EcsDom, MutationDispatcher, MutationEvent};

/// The mutation-dispatcher slot. `Taken` is a dispatcher held by an open
/// [`DispatcherTake`](super::DispatcherTake) window (despawn / throwaway parse), which
/// puts it back. `Absent` is "never installed", "cleared at unbind", or the slot
/// during a dispatch (`dispatch_depth > 0` says which).
pub(in crate::dom) enum DispatcherSlot {
    Absent,
    Installed(Box<dyn MutationDispatcher + Send + Sync>),
    /// A take window is open. `pending`: the roots of the `FragmentParse` creation
    /// events fired inside it, in fire order. The close of the guard that took the
    /// dispatcher dispatches them (T3-pre memo §4.4).
    Taken {
        pending: Vec<Entity>,
    },
}

/// Panic-safe Drop guard for [`EcsDom::dispatch_event`]: restores the
/// taken-out dispatcher back into `dom.dispatcher` AND decrements the
/// re-entry depth counter on scope exit, even if the dispatch callback
/// panics.
///
/// The guard owns the `&mut EcsDom` borrow (no raw pointers).  The call
/// site borrows the guard's two fields separately: the callback is lent
/// the whole `&mut EcsDom` through `dom` while the taken-out dispatcher
/// stays in `pending`, and `Drop` writes back through the same borrow
/// afterwards.  Unwinding drops the guard, so the slot and the counter
/// are restored on the panic path as well.  The callback can reach
/// `dispatcher` / `dispatch_depth` itself.  `Drop` always restores the
/// slot and the counter first, then reports: a dispatcher *installed* from
/// inside a dispatch (the slot is `Installed` at drop) is displaced by the
/// restore and trips the debug assertion, after the state is already
/// consistent.  A dispatcher *cleared* or taken from inside a dispatch
/// cannot be told apart (the slot is `Absent` either way), so the restore
/// silently puts the old one back.
struct RestoreDispatcher<'a> {
    dom: &'a mut EcsDom,
    pending: Option<Box<dyn MutationDispatcher + Send + Sync>>,
}

impl Drop for RestoreDispatcher<'_> {
    fn drop(&mut self) {
        let displaced = std::mem::replace(
            &mut self.dom.dispatcher,
            match self.pending.take() {
                Some(d) => DispatcherSlot::Installed(d),
                None => DispatcherSlot::Absent,
            },
        );
        self.dom.dispatch_depth = self.dom.dispatch_depth.saturating_sub(1);
        debug_assert!(
            !matches!(displaced, DispatcherSlot::Installed(_)) || std::thread::panicking(),
            "a dispatcher was installed inside MutationDispatcher::dispatch; \
             the take-and-restore overwrote it"
        );
    }
}

impl EcsDom {
    /// Install the (single) mutation event dispatcher.  Returns the
    /// previously-installed dispatcher (if any) for replace-then-
    /// retrieve patterns.  Installing inside an open [`DispatcherTake`](super::DispatcherTake)
    /// window asserts in debug builds: the window's restore would displace
    /// the new dispatcher.
    /// Production caller: `Vm::bind` installs a `ConsumerDispatcher`
    /// composing the mutation consumers.
    pub fn set_mutation_dispatcher(
        &mut self,
        dispatcher: Box<dyn MutationDispatcher + Send + Sync>,
    ) -> Option<Box<dyn MutationDispatcher + Send + Sync>> {
        debug_assert!(
            !matches!(self.dispatcher, DispatcherSlot::Taken { .. }),
            "set_mutation_dispatcher inside an open DispatcherTake window: \
             the window's restore would displace the new dispatcher"
        );
        match std::mem::replace(&mut self.dispatcher, DispatcherSlot::Installed(dispatcher)) {
            DispatcherSlot::Installed(previous) => Some(previous),
            DispatcherSlot::Absent | DispatcherSlot::Taken { .. } => None,
        }
    }

    /// Drop the installed dispatcher, if any.  Unbind is legitimate at any
    /// time, so this also empties a `Taken` slot and discards its queued creation
    /// events; the open [`DispatcherTake`](super::DispatcherTake) window still puts its
    /// dispatcher back when it ends.
    pub fn clear_mutation_dispatcher(&mut self) {
        self.dispatcher = DispatcherSlot::Absent;
    }

    /// Dispatch one [`MutationEvent`] to the installed dispatcher (if
    /// any), using a take-and-restore borrow pattern so the dispatch
    /// callback can receive `&mut EcsDom`.  Panic-safe via the inline
    /// [`RestoreDispatcher`] `Drop` guard — both the dispatcher slot
    /// AND the re-entry depth counter are restored even if the
    /// callback unwinds.
    ///
    /// **Re-entry contract**: the dispatcher's `dispatch` impl MUST NOT
    /// invoke mutation primitives on the same `EcsDom`.  A
    /// `debug_assert!` on the `dispatch_depth` counter fires in debug
    /// builds when this is violated; release builds silently no-op
    /// (nested dispatch sees an empty dispatcher slot and skips).
    pub(in crate::dom) fn dispatch_event(&mut self, event: &MutationEvent<'_>) {
        #[cfg(any(test, feature = "fixtures"))]
        self.record_event(event);
        if self.versions.tracks_children {
            self.record_text_change(event);
        }
        debug_assert_eq!(
            self.dispatch_depth, 0,
            "EcsDom mutation primitive called from inside \
             MutationDispatcher::dispatch — violates re-entry contract \
             (see `MutationDispatcher::dispatch` docstring).  Queue the \
             work via per-consumer deferred state instead."
        );
        let dispatcher = match std::mem::replace(&mut self.dispatcher, DispatcherSlot::Absent) {
            DispatcherSlot::Installed(d) => d,
            // Absent / Taken: no dispatcher; the slot is left as it is.
            other => {
                self.dispatcher = other;
                return;
            }
        };
        self.dispatch_depth = self.dispatch_depth.saturating_add(1);
        let mut guard = RestoreDispatcher {
            dom: self,
            pending: Some(dispatcher),
        };
        // Disjoint borrows of the guard's two fields: the callback gets the
        // dom, the guard keeps the dispatcher to restore.
        if let Some(d) = guard.pending.as_mut() {
            let before = guard.dom.versions.descendants;
            d.dispatch(event, guard.dom);
            if before != guard.dom.versions.descendants {
                guard.dom.last_dispatch_edit = guard.dom.versions.descendants;
            }
        }
    }
}
