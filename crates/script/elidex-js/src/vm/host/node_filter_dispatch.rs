//! Shared NodeFilter callback dispatch — converts an opaque
//! `ObjectId` bits handle to a typed callback, invokes it with the
//! current node wrapper, applies Web IDL `unsigned short` conversion to the
//! return value, and parses via
//! [`NodeFilterResult::from_unsigned_short`].
//!
//! Used by [`super::tree_walker_proto`] and
//! [`super::node_iterator_proto`] for `acceptNode` dispatch.

#![cfg(feature = "engine")]

use elidex_dom_api::traversal::{
    FilterAction, FilterActivity, FilterError, NodeFilterResult, TraversalFilter,
};
use elidex_ecs::Entity;
use elidex_script_session::ScriptFailure;

use super::super::value::{JsValue, NativeContext, ObjectId, PropertyKey, VmError};
use super::super::VmInner;

/// A `FilterAction` impl that drives a JS `NodeFilter` callback for
/// each visited node.
///
/// Lifetime-tied to the caller's mutable `NativeContext` borrow —
/// each `accept` call must be able to call into the VM, hence the
/// borrowed reference rather than an owned context.
///
/// `callback` holds the filter identity and activity flag, or
/// `None` for "no filter" (every node ACCEPTed without callback).
///
/// **The `pending_error` invariant.** `accept` returns
/// `Err(FilterError::Script(_))` only after `pending_error = Some(value)`;
/// the proto consumes `pending_error` in the `Script` arm of the traversal
/// result ([`Self::take_script_error`]) and nowhere else.  The value is the
/// `VmError` itself, so its kind reaches the script's `throw_error`
/// unchanged.
pub(super) struct JsFilter<'ctx, 'a> {
    pub(super) ctx: &'ctx mut NativeContext<'a>,
    callback: Option<TraversalFilter>,
    /// The error behind a `FilterError::Script` (the invariant above).
    pub(super) pending_error: Option<VmError>,
}

impl<'ctx, 'a> JsFilter<'ctx, 'a> {
    pub(super) fn new(ctx: &'ctx mut NativeContext<'a>, callback: Option<TraversalFilter>) -> Self {
        Self {
            ctx,
            callback,
            pending_error: None,
        }
    }

    /// The `Script` arm of a traversal result: the error `accept` stored.
    /// Without one the invariant is breached; the step then fails with an
    /// internal error, never a value.
    pub(super) fn take_script_error(&mut self) -> VmError {
        let pending = self.pending_error.take();
        debug_assert!(
            pending.is_some(),
            "JsFilter pending_error invariant breached: FilterError::Script without a pending error"
        );
        pending.unwrap_or_else(|| {
            VmError::internal("NodeFilter failed without a pending error (pending_error invariant)")
        })
    }
}

impl FilterAction for JsFilter<'_, '_> {
    fn activity(&self) -> Option<&FilterActivity> {
        self.callback.as_ref().map(|f| &f.activity)
    }

    fn accept(&mut self, node: Entity) -> Result<NodeFilterResult, FilterError> {
        let callback = self.callback.as_ref().expect("classify skips null filters");
        let filter_obj = ObjectId(callback.callback_bits as u32);
        // Allocate a wrapper for the node.  Wrappers identity-cache
        // by entity, so repeated visits return the same `ObjectId`.
        let wrapper = self.ctx.vm.create_element_wrapper(node);
        let arg = JsValue::Object(wrapper);

        // Try `acceptNode` member if filter is an object with that
        // method; otherwise treat the filter itself as callable.
        // Copilot R2: route through `get_property_value` so accessor
        // getters on `acceptNode` resolve per WebIDL §3.10 `Get`
        // semantics (rather than treating accessor descriptors as
        // non-callable).
        let callable = match pick_callable(self.ctx.vm, filter_obj) {
            Ok(Some(c)) => c,
            Err(e) => {
                self.pending_error = Some(e);
                return Err(FilterError::Script(ScriptFailure));
            }
            Ok(None) => {
                self.pending_error =
                    Some(VmError::type_error("NodeFilter callback is not callable."));
                return Err(FilterError::Script(ScriptFailure));
            }
        };

        let result_val = match self
            .ctx
            .call_function(callable, JsValue::Object(filter_obj), &[arg])
        {
            Ok(v) => v,
            Err(e) => {
                self.pending_error = Some(e);
                return Err(FilterError::Script(ScriptFailure));
            }
        };

        // WebIDL `unsigned short` coercion + classify.
        let n = super::super::coerce::to_uint16(self.ctx.vm, result_val).map_err(|e| {
            self.pending_error = Some(e);
            FilterError::Script(ScriptFailure)
        })?;
        Ok(NodeFilterResult::from_unsigned_short(n))
    }
}

/// Pick the actual callable for a JS NodeFilter — either the object
/// itself (if a Function) or its `acceptNode` member.
///
/// Per WHATWG §6.3 the NodeFilter callback interface accepts either
/// shape; browsers tolerate function-instance filters directly.  Copilot
/// R2 fix: lookup goes through `get_property_value` so accessor
/// getters on `acceptNode` resolve per WebIDL §3.10 `Get` semantics.
/// Returns `Err` if the getter itself threw; `Ok(None)` if the lookup
/// yielded a non-callable value (or filter is a non-callable plain
/// object); `Ok(Some(callable))` otherwise.
fn pick_callable(vm: &mut VmInner, filter_obj: ObjectId) -> Result<Option<ObjectId>, VmError> {
    if vm.get_object(filter_obj).kind.is_callable() {
        return Ok(Some(filter_obj));
    }
    let key = PropertyKey::String(vm.well_known.accept_node_method);
    let value = vm.get_property_value(filter_obj, key)?;
    let JsValue::Object(method_id) = value else {
        return Ok(None);
    };
    if vm.get_object(method_id).kind.is_callable() {
        Ok(Some(method_id))
    } else {
        Ok(None)
    }
}
