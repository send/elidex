//! Running custom element reactions — HTML §4.13.7 "invoke custom
//! element reactions".
//!
//! `VmInner::invoke_reactions_above` runs the reactions of the elements above
//! a mark. `VmInner::leave_element_queue` calls it when an operation ends.
//! With no script on the stack the reactions go to the backup element queue:
//! `VmInner::defer_ce_reactions` moves them there and queues the microtask that
//! runs them. `VmInner::flush_ce_reactions` does so for what is left at the end
//! of a turn and performs a checkpoint.
//!
//! HTML §4.13.7 “invoke custom element reactions” catches and reports
//! upgrade exceptions and invokes callbacks with exception behavior
//! "report". The VM logs errors to stderr and continues with the next
//! reaction (`#11-html-report-an-exception`). A throwing constructor also leaves
//! the element in `CEState::Failed` (see [`super::upgrade::invoke_upgrade`]).

#![cfg(feature = "engine")]

use std::sync::PoisonError;

use elidex_custom_elements::{CustomElementReaction, CustomElementState, LifecycleCallback};
use elidex_ecs::Entity;

use super::super::super::value::{JsValue, NativeContext, VmError};
use super::super::super::VmInner;

impl VmInner {
    /// Move every pending custom element reaction to the backup element queue,
    /// and perform a microtask checkpoint if its microtask is queued. What is
    /// pending here was queued by a change to the DOM that no operation of a
    /// script made. A no-op when `HostData` is unbound.
    pub(crate) fn flush_ce_reactions(&mut self) {
        if !self.is_bound() {
            return;
        }
        self.run_pending_scripts(0);
        self.defer_ce_reactions(0);
        if self
            .host_data
            .as_deref()
            .is_some_and(|h| h.ce_element_queues.processing_backup())
        {
            self.drain_microtasks();
        }
    }

    /// HTML §4.13.7, enqueue on the backup element queue, step 2.4.
    pub(crate) fn defer_ce_reactions(&mut self, mark: usize) {
        if self
            .host_data
            .as_deref()
            .is_some_and(|h| h.ce_element_queues.defer_above(mark))
        {
            self.schedule_pending_notifications();
            self.microtask_queue
                .push_back(crate::vm::natives_promise::Microtask::InvokeBackupReactions);
        }
    }

    /// Invoke all batches, including any appended by a callback.
    pub(crate) fn invoke_backup_reactions(&mut self) {
        while let Some(host) = self.host_data.as_deref().filter(|h| h.is_bound()) {
            let elements = host.ce_element_queues.take_backup();
            if elements.is_empty() {
                break;
            }
            self.invoke_elements(elements);
        }
    }

    /// Current number of entries in the synchronous reaction queues.
    pub(crate) fn element_queue_length(&self) -> usize {
        #[cfg(test)]
        QUEUE_READS.with(|n| n.set(n.get() + 1));
        self.host_data
            .as_deref()
            .map_or(0, |h| h.ce_element_queues.length())
    }

    /// Read the shared sequence at entry and exit. Only a changed sequence
    /// requires resolving the two queues' individual boundaries.
    fn native_mark(&self) -> u64 {
        self.host_data.as_deref().map_or(0, |h| {
            #[cfg(test)]
            MARK_READS.with(|n| n.set(n.get() + 1));
            h.ce_element_queues
                .sequence()
                .load(std::sync::atomic::Ordering::Relaxed)
        })
    }

    /// A nested native entered after a replacement has a newer sequence
    /// mark. Keep its records separate even before inserted scripts run.
    pub(crate) fn enter_element_queue(&mut self) -> (u64, u64) {
        let mark = self.native_mark();
        let outer = self
            .host_data
            .as_deref_mut()
            .filter(|h| h.is_bound())
            .map_or(0, |host| host.session().replace_operation_mark(mark));
        (mark, outer)
    }

    pub(crate) fn run_pending_scripts(&mut self, start: u64) {
        let Some(host) = self.host_data.as_deref_mut().filter(|host| host.is_bound()) else {
            return;
        };
        // A nested operation must not publish the outer replacement.
        let replacement = host.session().take_replacement(start);
        #[cfg(test)]
        QUEUE_READS.with(|n| n.set(n.get() + 1));
        if host.insertions.pending_since(start) {
            if let Some(document) = host.document_entity_opt() {
                #[cfg(test)]
                INSERTION_READS.with(|n| n.set(n.get() + 1));
                let changes = host.insertions.take(host.dom_shared(), document, start);
                let flags = host.sandbox_flags();
                elidex_script_element::run_insertions(self, document, flags, changes);
            }
        }
        if let Some(record) = replacement {
            if let Some(host) = self.host_data.as_deref_mut().filter(|host| host.is_bound()) {
                let (dom, observers) = host.split_dom_mut_and_observers();
                observers.notify(dom, &record);
                self.schedule_pending_notifications();
            }
        }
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
    /// in its IDL (such as `attachShadow()`) transfers its entries to the backup
    /// queue before reaching this point.
    /// Also schedule pending observer and slot notifications here, even without reactions.
    pub(crate) fn leave_element_queue(&mut self, (mark, outer): (u64, u64), kept: &[JsValue]) {
        if let Some(host) = self.host_data.as_deref_mut().filter(|h| h.is_bound()) {
            host.session().replace_operation_mark(outer);
        }
        self.schedule_pending_notifications();
        if self.native_mark() == mark {
            return;
        }
        let mut scope = self.push_stack_scope();
        scope.stack.extend_from_slice(kept);
        #[cfg(test)]
        QUEUE_READS.with(|n| n.set(n.get() + 1));
        let boundary = scope
            .host_data
            .as_deref()
            .map_or(0, |h| h.ce_element_queues.boundary(mark));
        scope.run_pending_scripts(mark);
        if scope.element_queue_length() > boundary {
            scope.invoke_reactions_above(boundary);
        }
    }

    /// Run the reactions of the elements above `mark`, one element's queue to
    /// its end before the next element's, until no element is left above it.
    /// Runs no microtasks.
    ///
    /// A reaction can queue others: on the element whose queue is running, or
    /// (an upgrade) on an element that is listed again. The operations a
    /// callback calls have emptied their own queues when they return.
    fn invoke_reactions_above(&mut self, mark: usize) {
        while let Some(host) = self.host_data.as_deref().filter(|h| h.is_bound()) {
            #[cfg(test)]
            RUNS.with(|n| n.set(n.get() + 1));
            let elements = host.ce_element_queues.take_above(mark);
            if elements.is_empty() {
                return;
            }
            self.invoke_elements(elements);
        }
    }

    fn invoke_elements(&mut self, elements: Vec<Entity>) {
        for entity in elements {
            while let Some(reaction) = self.take_next_ce_reaction(entity) {
                let _ = invoke_one(self, reaction);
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
    static MARK_READS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static QUEUE_READS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static INSERTION_READS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static RUNS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
impl VmInner {
    pub(crate) fn take_native_reads() -> (u32, u32) {
        (MARK_READS.take(), QUEUE_READS.take())
    }

    pub(crate) fn insertion_reads() -> u32 {
        INSERTION_READS.with(std::cell::Cell::get)
    }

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
            invoke_callback(&mut ctx, entity, LifecycleCallback::Connected, &[]);
        }
        CustomElementReaction::Disconnected(entity) => {
            invoke_callback(&mut ctx, entity, LifecycleCallback::Disconnected, &[]);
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
            invoke_callback(&mut ctx, entity, LifecycleCallback::AttributeChanged, &args);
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
            let old = JsValue::Object(ctx.vm.create_element_wrapper(old_document));
            let new = JsValue::Object(ctx.vm.create_element_wrapper(new_document));
            invoke_callback(&mut ctx, entity, LifecycleCallback::Adopted, &[old, new]);
        }
    }
    Ok(())
}

/// Call the `callback` that `define()` stored for `entity`'s definition, with
/// `args` (this = the element wrapper). The VM logs errors to stderr. HTML
/// §4.13.7 invokes the callback with exception behavior "report".
fn invoke_callback(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    callback: LifecycleCallback,
    args: &[JsValue],
) {
    let Some(host) = ctx.host_if_bound() else {
        return;
    };
    let constructor_id = {
        let Ok(state) = host.dom_shared().world().get::<&CustomElementState>(entity) else {
            return;
        };
        let registry = host
            .ce_registry
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(definition) = state.registry_key().and_then(|key| registry.get(key)) else {
            return;
        };
        definition.constructor_id
    };
    let Some(function) = host
        .ce_constructors
        .get(&constructor_id)
        .and_then(|c| c.callbacks[callback as usize])
    else {
        return;
    };
    let wrapper_id = ctx.vm.create_element_wrapper(entity);
    if let Err(err) = ctx.vm.call(function, JsValue::Object(wrapper_id), args) {
        eprintln!("[CE Callback Error] {}", err.message);
    }
}
