//! VM heap allocation + object access methods on [`super::VmInner`].
//!
//! Split from [`super`] (the file `vm/mod.rs` itself) to keep
//! that file below the 1000-line convention (cleanup tranche 2).
//! `vm/mod.rs` retains the [`super::VmInner`] / [`super::Vm`]
//! struct definitions, the module-tree wiring, and the
//! workspace-level constants; this sibling holds the
//! `impl VmInner` block of allocation / promotion / receiver
//! coercion / object-access utility methods.
//!
//! ## Method groups
//!
//! - **Listener cleanup**:
//!   `super::VmInner::remove_listener_and_prune_back_ref` (engine-only)
//! - **Allocation**: [`super::VmInner::alloc_symbol`] /
//!   [`super::VmInner::alloc_object`] /
//!   [`super::VmInner::create_string_wrapper`]
//! - **Receiver coercion + promotion**:
//!   [`super::VmInner::ensure_instance_or_alloc`] /
//!   [`super::VmInner::promote_to_string_wrapper`]
//! - **Object access**: [`super::VmInner::get_object`] /
//!   [`super::VmInner::get_object_mut`] / [`super::VmInner::live_object`]

use super::shape;
use super::value::{self, JsValue, Object, ObjectId, ObjectKind, StringId, SymbolId, SymbolRecord};
use super::VmInner;

impl VmInner {
    /// Whether a session + dom are bound (`false` without installed
    /// `HostData`). Post-unbind natives check this before reaching into
    /// engine-bound state, since wrappers can outlive `Vm::unbind()`.
    #[cfg(feature = "engine")]
    #[must_use]
    pub(crate) fn is_bound(&self) -> bool {
        self.host_data
            .as_deref()
            .is_some_and(super::host_data::HostData::is_bound)
    }

    /// Drop a `ListenerId` from `HostData::listener_store` AND prune
    /// any `AbortSignal` back-ref to it.
    ///
    /// This is the canonical retirement path — both
    /// `removeEventListener` and the `{once}` auto-removal that
    /// `event_dispatch` triggers via `Engine::remove_listener` route
    /// through this helper so the back-ref index stays bounded
    /// regardless of how the listener was retired.  Skipping the
    /// back-ref scrub would let `abort_listener_back_refs` and
    /// `abort_signal_states[…].bound_listener_removals` grow
    /// unbounded across `addEventListener({signal}, {once: true})`
    /// dispatch cycles.
    ///
    /// Engine-only: `abort_signal_states` /
    /// `abort_listener_back_refs` only exist behind the `engine`
    /// feature; without it, the helper just defers to
    /// `host_data.remove_listener`.
    #[cfg(feature = "engine")]
    pub(crate) fn remove_listener_and_prune_back_ref(
        &mut self,
        listener_id: elidex_script_session::ListenerId,
    ) {
        if let Some(host) = self.host_data.as_deref_mut() {
            host.remove_listener(listener_id);
        }
        if let Some(signal_id) = self.abort_listener_back_refs.remove(&listener_id) {
            if let Some(state) = self.abort_signal_states.get_mut(&signal_id) {
                state.bound_listener_removals.remove(&listener_id);
            }
        }
    }

    /// Allocate a new symbol, returning its `SymbolId`.
    pub(crate) fn alloc_symbol(&mut self, description: Option<StringId>) -> SymbolId {
        let id = SymbolId(self.symbols.len() as u32);
        self.symbols.push(SymbolRecord { description });
        id
    }

    /// Estimated byte cost per object allocation (struct size + inline overhead).
    const OBJECT_ALLOC_ESTIMATE: usize = std::mem::size_of::<Object>() + 64;

    /// [`Self::OBJECT_ALLOC_ESTIMATE`] for tests that place a collection at
    /// the k-th `alloc_object` through `gc_threshold`.
    #[cfg(test)]
    pub(crate) const fn object_alloc_estimate() -> usize {
        Self::OBJECT_ALLOC_ESTIMATE
    }

    /// Collect if the bytes since the last collection, plus `upcoming`, reach
    /// the threshold. Does nothing while GC is disabled.
    pub(crate) fn collect_if_over_threshold(&mut self, upcoming: usize) {
        if self.gc_enabled && self.gc_bytes_since_last.saturating_add(upcoming) >= self.gc_threshold
        {
            self.collect_garbage();
        }
    }

    /// Allocate an object, returning its `ObjectId`.
    ///
    /// May trigger a GC cycle if the allocation pressure threshold is exceeded.
    /// GC runs **before** the new object is placed in the heap, so the new
    /// object cannot be prematurely collected.
    pub(crate) fn alloc_object(&mut self, obj: Object) -> ObjectId {
        // GC trigger BEFORE insertion.  Callers must ensure that any
        // ObjectIds reachable only through `obj`'s fields (prototype,
        // array elements, property slots) are already rooted on the VM
        // stack or otherwise reachable from GC roots.  Prototype ObjectIds
        // from VmInner fields (e.g., `self.object_prototype`) are always
        // rooted.  For complex cases (e.g., `create_closure`, `do_new`),
        // callers temporarily push values onto the stack or disable GC.
        // Test-only one-shot: force a GC before installing the new
        // object, landing a collection at an arbitrary allocation
        // site (e.g. INSIDE the realtime dispatch window) that the
        // pressure threshold can't deterministically hit.  Only fires
        // while GC is enabled, matching the production invariant that
        // native windows with `gc_enabled = false` never collect.
        // Clears itself so it fires exactly once.
        #[cfg(test)]
        if self.gc_enabled && self.force_gc_before_next_alloc {
            self.force_gc_before_next_alloc = false;
            self.collect_garbage();
        }
        #[cfg(test)]
        if self.gc_enabled && self.gc_every_allocation {
            self.collect_garbage();
        }
        self.collect_if_over_threshold(Self::OBJECT_ALLOC_ESTIMATE);
        // Increment AFTER potential GC so the current allocation is still
        // counted towards the next cycle's threshold.
        // Saturating: a refused `memory.grow` can have charged almost `usize::MAX`.
        self.gc_bytes_since_last = self
            .gc_bytes_since_last
            .saturating_add(Self::OBJECT_ALLOC_ESTIMATE);

        // In the test mode an id is never used again.
        #[cfg(test)]
        if self.gc_every_allocation {
            return self.append_object(obj);
        }
        if let Some(idx) = self.free_objects.pop() {
            self.objects[idx as usize] = Some(obj);
            ObjectId(idx)
        } else {
            self.append_object(obj)
        }
    }

    /// Put `obj` at a new place at the end of the object table.
    fn append_object(&mut self, obj: Object) -> ObjectId {
        let id = ObjectId(self.objects.len() as u32);
        self.objects.push(Some(obj));
        id
    }

    /// VM-defined receiver selection for native constructors. Construct
    /// mode reuses any object supplied as `this`. Otherwise, including
    /// every Call invocation, allocate a fresh Ordinary with `prototype`.
    ///
    /// For example, ECMA-262 §20.5.1.1 steps 1–2 use the active Error
    /// function as newTarget on a plain call. OrdinaryCreateFromConstructor
    /// (§10.1.13 steps 2 and 5) resolves the prototype and creates a new
    /// object. This helper takes the prototype directly. §10.2.2 step 3.a
    /// applies only to base ECMAScript function constructors.
    ///
    /// Conformance defect (`#11-vm-native-ctor-receiver-promotion-admission`):
    /// a second super() can supply an already initialized object. Reusing
    /// it can overwrite its brand where a fresh object is required.
    ///
    /// `mode` comes from the entry frame's `NativeContext::mode`
    /// (baked by `Vm::with_call_mode` at the outer dispatch boundary)
    /// — caller-supplied so the precondition is type-level rather
    /// than depending on an out-of-band side channel.
    pub(crate) fn ensure_instance_or_alloc(
        &mut self,
        this: JsValue,
        prototype: Option<ObjectId>,
        mode: super::value::CallMode,
    ) -> JsValue {
        if mode.is_construct() {
            if let JsValue::Object(_) = this {
                return this;
            }
        }
        let obj = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: value::PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype,
            extensible: true,
        });
        JsValue::Object(obj)
    }

    /// Allocate a `StringWrapper` with `length` stored as a non-writable data
    /// property (immutable inner string → no accessor needed).
    pub(crate) fn create_string_wrapper(&mut self, sid: StringId) -> ObjectId {
        #[allow(clippy::cast_precision_loss)]
        let len = self.strings.get(sid).len() as f64;
        let obj = self.alloc_object(Object {
            kind: ObjectKind::StringWrapper(sid),
            storage: value::PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: self.string_prototype,
            extensible: true,
        });
        self.install_string_wrapper_length(obj, len);
        obj
    }

    /// Promote an existing Ordinary instance (typically pre-allocated by
    /// `do_new` for a native constructor) into a StringWrapper in place,
    /// reusing the object slot to avoid a second allocation.
    pub(crate) fn promote_to_string_wrapper(&mut self, obj_id: ObjectId, sid: StringId) {
        #[allow(clippy::cast_precision_loss)]
        let len = self.strings.get(sid).len() as f64;
        {
            let obj = self.get_object_mut(obj_id);
            obj.kind = ObjectKind::StringWrapper(sid);
        }
        self.install_string_wrapper_length(obj_id, len);
    }

    /// Allocate a `NumberWrapper` (`new Number(n)`) with `Number.prototype`.
    pub(crate) fn create_number_wrapper(&mut self, n: f64) -> ObjectId {
        self.alloc_object(Object {
            kind: ObjectKind::NumberWrapper(n),
            storage: value::PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: self.number_prototype,
            extensible: true,
        })
    }

    /// Promote a `do_new`-preallocated Ordinary instance into a `NumberWrapper` in place.
    pub(crate) fn promote_to_number_wrapper(&mut self, obj_id: ObjectId, n: f64) {
        self.get_object_mut(obj_id).kind = ObjectKind::NumberWrapper(n);
    }

    /// Allocate a `Date` (`new Date(...)`) with `Date.prototype`, holding the
    /// given `[[DateValue]]` time value (ECMA-262 §21.4).
    pub(crate) fn create_date(&mut self, tv: f64) -> ObjectId {
        self.alloc_object(Object {
            kind: ObjectKind::Date(tv),
            storage: value::PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: self.date_prototype,
            extensible: true,
        })
    }

    /// Store a `[[DateValue]]` time value on `obj_id`: promotes the
    /// `do_new`-preallocated Ordinary instance in the `new Date` constructor,
    /// and updates an existing Date in place from the `set*` methods.
    pub(crate) fn promote_to_date(&mut self, obj_id: ObjectId, tv: f64) {
        self.get_object_mut(obj_id).kind = ObjectKind::Date(tv);
    }

    /// Allocate an object with an `[[ErrorData]]` slot (ECMA-262 §20.5.4) on
    /// `prototype`.
    pub(crate) fn create_error_object(&mut self, prototype: Option<ObjectId>) -> ObjectId {
        self.alloc_object(Object {
            kind: ObjectKind::Error,
            storage: value::PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype,
            extensible: true,
        })
    }

    /// Give a constructor's receiver its `[[ErrorData]]` slot, leaving its
    /// prototype alone (a subclass keeps newTarget's).  Only an `Ordinary`
    /// receiver takes it: any other kind is the identity of its object.
    pub(crate) fn promote_to_error(&mut self, obj_id: ObjectId) {
        let obj = self.get_object_mut(obj_id);
        if matches!(obj.kind, ObjectKind::Ordinary) {
            obj.kind = ObjectKind::Error;
        }
    }

    /// Allocate a `BooleanWrapper` (`new Boolean(b)`) with `Boolean.prototype`.
    pub(crate) fn create_boolean_wrapper(&mut self, b: bool) -> ObjectId {
        self.alloc_object(Object {
            kind: ObjectKind::BooleanWrapper(b),
            storage: value::PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: self.boolean_prototype,
            extensible: true,
        })
    }

    /// Promote a `do_new`-preallocated Ordinary instance into a `BooleanWrapper` in place.
    pub(crate) fn promote_to_boolean_wrapper(&mut self, obj_id: ObjectId, b: bool) {
        self.get_object_mut(obj_id).kind = ObjectKind::BooleanWrapper(b);
    }

    fn install_string_wrapper_length(&mut self, obj_id: ObjectId, len: f64) {
        let length_key = value::PropertyKey::String(self.well_known.length);
        self.define_shaped_property(
            obj_id,
            length_key,
            value::PropertyValue::Data(JsValue::Number(len)),
            shape::PropertyAttrs {
                writable: false,
                enumerable: false,
                configurable: false,
                is_accessor: false,
            },
        );
    }

    /// The object at `id`, or `None` if its place in the object table is
    /// empty, for a caller that has an answer for an empty place. Such a read
    /// goes through here or through [`Self::find_live_object`];
    /// [`Self::get_object`] is for one that has none.
    ///
    /// # Panics
    /// If the table has no place for `id`. In the test mode
    /// `gc_every_allocation`, also if the place is empty.
    #[inline]
    #[cfg_attr(test, track_caller)]
    pub(crate) fn live_object(&self, id: ObjectId) -> Option<&Object> {
        live_place(
            self.objects[id.0 as usize].as_ref(),
            #[cfg(test)]
            self.gc_every_allocation,
            #[cfg(test)]
            id,
        )
    }

    /// [`Self::live_object`] for a caller that has an answer also for an id
    /// that the table has no place for.
    ///
    /// # Panics
    /// In the test mode `gc_every_allocation`, if it gives `None`.
    #[inline]
    #[cfg_attr(test, track_caller)]
    pub(crate) fn find_live_object(&self, id: ObjectId) -> Option<&Object> {
        live_place(
            self.objects.get(id.0 as usize).and_then(Option::as_ref),
            #[cfg(test)]
            self.gc_every_allocation,
            #[cfg(test)]
            id,
        )
    }

    /// Whether there is an object at `id`, for a read for which a collected
    /// object is a correct answer. Never panics in the test mode.
    #[cfg(test)]
    pub(crate) fn is_live(&self, id: ObjectId) -> bool {
        self.objects.get(id.0 as usize).is_some_and(Option::is_some)
    }

    /// Get a reference to an object.
    ///
    /// # Panics
    /// Panics if the object has been freed.
    #[inline]
    pub(crate) fn get_object(&self, id: ObjectId) -> &Object {
        self.objects[id.0 as usize]
            .as_ref()
            .expect("object already freed")
    }

    /// Get a mutable reference to an object.
    ///
    /// # Panics
    /// Panics if the object has been freed.
    #[inline]
    pub(crate) fn get_object_mut(&mut self, id: ObjectId) -> &mut Object {
        self.objects[id.0 as usize]
            .as_mut()
            .expect("object already freed")
    }
}

/// [`VmInner::live_object`] for a caller that holds another field of the VM
/// borrowed, and so reads the object table itself: the place it has found.
#[inline]
#[cfg_attr(test, track_caller)]
pub(super) fn live_place<T>(
    found: Option<T>,
    #[cfg(test)] gc_every_allocation: bool,
    #[cfg(test)] id: ObjectId,
) -> Option<T> {
    #[cfg(test)]
    assert!(
        found.is_some() || !gc_every_allocation,
        "read of an empty place in the object table: {id:?}"
    );
    found
}

/// The variable whose presence puts every VM of a test run in the mode
/// `gc_every_allocation`.
#[cfg(test)]
pub(super) const GC_EVERY_ALLOCATION_VAR: &str = "ELIDEX_GC_EVERY_ALLOCATION";

/// Whether the value of [`GC_EVERY_ALLOCATION_VAR`] asks for the mode.
#[cfg(test)]
pub(super) fn gc_every_allocation_from(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some()
}

/// The mode a new VM starts in, from the environment, which is read once.
#[cfg(test)]
pub(super) fn gc_every_allocation_by_default() -> bool {
    static FROM_ENVIRONMENT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FROM_ENVIRONMENT.get_or_init(|| {
        gc_every_allocation_from(std::env::var_os(GC_EVERY_ALLOCATION_VAR).as_deref())
    })
}
