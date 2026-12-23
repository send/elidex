//! Running custom element reactions — HTML §4.13.7 "invoke custom
//! element reactions".
//!
//! `VmInner::invoke_reactions_above` runs the reactions of the elements above
//! a mark. `VmInner::leave_element_queue` calls it when an operation ends.
//! `VmInner::flush_ce_reactions` is the checkpoint for the backup element
//! queue: mark 0, then the microtasks.
//!
//! HTML §4.13.7 “invoke custom element reactions” catches and reports
//! upgrade exceptions and invokes callbacks with exception behavior
//! "report". The VM logs errors to stderr and continues with the next
//! reaction (`#11-html-report-an-exception`). A throwing constructor also leaves
//! the element in `CEState::Failed` (see [`super::upgrade::invoke_upgrade`]).

#![cfg(feature = "engine")]

use std::sync::PoisonError;

use elidex_custom_elements::{CustomElementReaction, CustomElementState};
use elidex_ecs::Entity;

use super::super::super::value::{JsValue, NativeContext, PropertyKey, VmError};
use super::super::super::VmInner;

impl VmInner {
    /// Run every pending custom element reaction, then the microtasks if a
    /// reaction ran. A no-op when `HostData` is unbound.
    pub(crate) fn flush_ce_reactions(&mut self) {
        if self.invoke_reactions_above(0) {
            self.drain_microtasks();
        }
    }

    /// The number of elements in all element queues. An operation reads it
    /// before it can queue a reaction, and passes it to
    /// [`Self::leave_element_queue`].
    pub(crate) fn element_queue_length(&self) -> usize {
        self.host_data
            .as_deref()
            .map_or(0, |h| h.ce_element_queues.length())
    }

    /// The end of an operation with `[CEReactions]` (HTML §4.13.7): run the
    /// reactions that it queued above `mark`, before its caller goes on. `kept`
    /// is rooted meanwhile: the operation's result or thrown value, and what
    /// its caller still needs. No microtask runs here.
    ///
    /// Called for every native function and every exported WebAssembly function
    /// (`call_dispatch_rooted`), and by the operations of the bytecode that
    /// write to the DOM without a native: `dataset::try_set`,
    /// `dataset::try_delete` and `legacy_own::set_option`. A host object that
    /// gets a named or indexed setter or deleter with `[CEReactions]` has to
    /// call it too. A native that queues a reaction but has no `[CEReactions]`
    /// in its IDL (such as `click()`) must not run it here; there is none yet,
    /// and whoever adds one has to add the distinction.
    pub(crate) fn leave_element_queue(&mut self, mark: usize, kept: &[JsValue]) {
        if self.element_queue_length() <= mark {
            return;
        }
        let mut scope = self.push_stack_scope();
        scope.stack.extend_from_slice(kept);
        scope.invoke_reactions_above(mark);
    }

    /// Run the reactions of the elements above `mark`, one element's queue to
    /// its end before the next element's, until no element is left above it.
    /// Returns whether a reaction ran. Runs no microtasks.
    ///
    /// A reaction can queue others: on the element whose queue is running, or
    /// (an upgrade) on an element that is listed again. The operations a
    /// callback calls have emptied their own queues when they return.
    fn invoke_reactions_above(&mut self, mark: usize) -> bool {
        let mut ran = false;
        loop {
            let Some(host) = self.host_data.as_deref().filter(|h| h.is_bound()) else {
                return ran;
            };
            #[cfg(test)]
            RUNS.with(|n| n.set(n.get() + 1));
            let elements = host.ce_element_queues.take_above(mark);
            if elements.is_empty() {
                return ran;
            }
            for entity in elements {
                while let Some(reaction) = self.take_next_ce_reaction(entity) {
                    ran = true;
                    let _ = invoke_one(self, reaction);
                }
            }
        }
    }

    /// Remove the oldest reaction of `entity`; `None` when there is none, or
    /// when a callback has unbound the VM.
    fn take_next_ce_reaction(&self, entity: Entity) -> Option<CustomElementReaction> {
        let host = self.host_data.as_deref().filter(|h| h.is_bound())?;
        elidex_custom_elements::take_next_reaction(host.dom_shared(), entity)
    }
}

#[cfg(test)]
thread_local! {
    static RUNS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
impl VmInner {
    /// How often this thread has taken elements off the element queues.
    pub(crate) fn reaction_runs() -> u32 {
        RUNS.with(std::cell::Cell::get)
    }
}

fn invoke_one(vm: &mut VmInner, reaction: CustomElementReaction) -> Result<(), VmError> {
    let mut ctx = NativeContext::new_call(vm);
    match reaction {
        CustomElementReaction::Upgrade(entity) => {
            if let Err(err) = super::upgrade::invoke_upgrade(&mut ctx, entity) {
                eprintln!("[CE Upgrade Error] {}", err.message);
            }
        }
        CustomElementReaction::Connected(entity) => {
            let cb_sid = ctx.vm.well_known.connected_callback;
            invoke_callback(&mut ctx, entity, cb_sid, &[]);
        }
        CustomElementReaction::Disconnected(entity) => {
            let cb_sid = ctx.vm.well_known.disconnected_callback;
            invoke_callback(&mut ctx, entity, cb_sid, &[]);
        }
        CustomElementReaction::AttributeChanged {
            entity,
            name,
            old_value,
            new_value,
        } => {
            let name_sid = ctx.vm.strings.intern_dom(&name);
            let old_val = old_value.as_ref().map_or(JsValue::Null, |v| {
                JsValue::String(ctx.vm.strings.intern_dom(v))
            });
            let new_val = new_value.as_ref().map_or(JsValue::Null, |v| {
                JsValue::String(ctx.vm.strings.intern_dom(v))
            });
            // HTML §4.13.5 step 4 (upgrade) and DOM §4.9 "handle attribute
            // changes" step 2 pass the attribute namespace last. The reaction
            // carries no namespace yet (`#11-attribute-namespace-model`).
            let args = [JsValue::String(name_sid), old_val, new_val, JsValue::Null];
            let cb_sid = ctx.vm.well_known.attribute_changed_callback;
            invoke_callback(&mut ctx, entity, cb_sid, &args);
        }
        CustomElementReaction::Adopted {
            entity,
            old_document,
            new_document,
        } => {
            // DOM §4.5 “adopt” step 3.3.3 supplies the two documents.
            // HTML §4.13.7 invokes the callback with those arguments.
            // Each Document resolves to its wrapper as `ownerDocument`
            // does (the identity cache), so `n === node.ownerDocument`.
            // `invoke_callback` reads `adoptedCallback` at reaction time, not
            // once at `define()`: `#11-ce-lifecycle-callbacks-read-once-at-define`.
            let old = JsValue::Object(ctx.vm.create_element_wrapper(old_document));
            let new = JsValue::Object(ctx.vm.create_element_wrapper(new_document));
            let cb_sid = ctx.vm.well_known.adopted_callback;
            invoke_callback(&mut ctx, entity, cb_sid, &[old, new]);
        }
    }
    Ok(())
}

/// Look up the named callback on `entity`'s constructor prototype and
/// invoke it with `args` (this = the element wrapper). The VM logs
/// errors to stderr and continues the drain. HTML §4.13.7 invokes the
/// stored callback with exception behavior "report".
fn invoke_callback(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    callback_sid: super::super::super::value::StringId,
    args: &[JsValue],
) {
    let Some(host) = ctx.host_if_bound() else {
        return;
    };
    let constructor_id_u64 = {
        let dom = host.dom_shared();
        let Ok(state) = dom.world().get::<&CustomElementState>(entity) else {
            return;
        };
        if !matches!(state.state, elidex_custom_elements::CEState::Custom) {
            return;
        }
        let Some(key) = state.registry_key() else {
            return;
        };
        let registry = host
            .ce_registry
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match registry.get(key) {
            Some(def) => def.constructor_id,
            None => return,
        }
    };
    let Some(constructor) = host.ce_constructors.get(&constructor_id_u64).copied() else {
        return;
    };
    // Resolve `constructor.prototype.<callback_sid>` — present iff the
    // CE class defines the lifecycle method.
    let proto_key = PropertyKey::String(ctx.vm.well_known.prototype);
    let proto_value = match ctx.vm.get_property_value(constructor, proto_key) {
        Ok(v) => v,
        Err(err) => {
            // Log lookup failures to stderr just like callback exceptions.
            eprintln!("[CE Callback Error] {}", err.message);
            return;
        }
    };
    let JsValue::Object(proto_obj) = proto_value else {
        // HTML §4.13.4 `define` step 14.2 checks the prototype at
        // definition time. The VM checks it again during dispatch.
        eprintln!("[CE Callback Error] constructor.prototype is not an object");
        return;
    };
    let cb_value = match ctx
        .vm
        .get_property_value(proto_obj, PropertyKey::String(callback_sid))
    {
        Ok(v) => v,
        Err(err) => {
            eprintln!("[CE Callback Error] {}", err.message);
            return;
        }
    };
    // HTML §4.13.7 “enqueue a custom element callback reaction” step 4
    // skips a null callback in the definition. The VM reads the property
    // at dispatch and skips both undefined and null here
    // (`#11-ce-lifecycle-callbacks-read-once-at-define`).
    if matches!(cb_value, JsValue::Undefined | JsValue::Null) {
        return;
    }
    let JsValue::Object(cb_id) = cb_value else {
        // HTML §4.13.4 `define` step 14.4.2 converts values other than
        // undefined to Function. Web IDL §3.2.19 step 1 rejects non-callable
        // values with TypeError. Here the VM logs a diagnostic at dispatch.
        eprintln!("[CE Callback Error] non-callable lifecycle property");
        return;
    };
    if !ctx.vm.get_object(cb_id).kind.is_callable() {
        eprintln!("[CE Callback Error] non-callable lifecycle property");
        return;
    }
    let wrapper_id = ctx.vm.create_element_wrapper(entity);
    if let Err(err) = ctx.vm.call(cb_id, JsValue::Object(wrapper_id), args) {
        eprintln!("[CE Callback Error] {}", err.message);
    }
}
