//! Generator iterator (ECMA-262 §27.8).
//!
//! The generator machinery itself lives inside the dispatcher — this module
//! just exposes it through the `Generator.prototype.next` native, builds
//! `{value, done}` iterator-result objects, and delegates the actual
//! resume/suspend work to [`VmInner::resume_generator`] (defined here).

use super::frame::{CallFrame, HandlerEntry, UpvalueState};
use super::natives_promise::Settle;
use super::shape::{self, PropertyAttrs};
use super::value::{
    FrameCompletion, GeneratorStatus, JsValue, NativeContext, Object, ObjectId, ObjectKind,
    PropertyKey, PropertyStorage, PropertyValue, ReactionOwner, SuspendedFrame, ThrowScript,
    VmError,
};
use super::VmInner;

// ---------------------------------------------------------------------------
// Suspend — invoked from the dispatcher on Op::Yield / Op::Await
// ---------------------------------------------------------------------------

/// Capture the current frame into its enclosing generator as a
/// [`SuspendedFrame`] and record the yielded value on
/// [`VmInner::generator_yielded`].  The dispatcher calls this from the
/// `Yield`, `YieldStar` and `Await` arms; resumption is handled separately by
/// [`VmInner::resume_generator`].
///
/// Semantics captured here:
/// - For a coroutine with a wrapper, subscribe the continuation steps to the
///   awaited Promise, while the frame still runs (Await step 7).
/// - Pop the current frame out of `vm.frames` and drain its stack slice.
/// - Close every open upvalue pointing at this frame's locals (save the
///   `(uv_id, slot)` pairs so `resume_generator` can reopen).
/// - Rebase frame-relative handler depths.
/// - Store the suspension kind with the built [`SuspendedFrame`].
///
/// Generator frames are [`super::frame::FrameKind::Function`], so the
/// body's `Op::PopCompletion` / `Op::ReturnUndefined` arms never touch
/// `VmInner::completion_value` — the caller's value is preserved
/// invariantly across the yield without an explicit save/restore.
pub(crate) fn op_yield_suspend(
    vm: &mut VmInner,
    frame_idx: usize,
    value: JsValue,
    status: GeneratorStatus,
) -> Result<(), VmError> {
    let gen_id = vm.frames[frame_idx]
        .generator
        .ok_or_else(|| VmError::internal("Yield/Await outside a coroutine frame"))?;

    // Await (§27.10.5.3 step 2) can throw before suspension. Normalize
    // in the live frame, including raw yields routed through the current
    // async driver. Synchronous generators pass their values through.
    let value = if async_wrapper(vm, gen_id).is_some() {
        let awaited = super::natives_promise_resolve::promise_resolve(vm, value)?;
        // PerformPromiseThen (step 7) runs while this frame is the running
        // execution context, so the reactions get its script.
        //
        // The Promise is held only by a Rust local here, and each step only
        // by one until `subscribe_then` has attached both to it.  A
        // collection in this window would reclaim them, so GC is off for the
        // allocations and the subscription.
        let saved_gc_enabled = vm.gc_enabled;
        vm.gc_enabled = false;
        let fulfill_step = alloc_async_step(vm, gen_id, false);
        let reject_step = alloc_async_step(vm, gen_id, true);
        super::natives_promise_reaction::subscribe_then(
            vm,
            awaited,
            fulfill_step,
            reject_step,
            ReactionOwner::AsyncFunction { gen: gen_id },
        );
        vm.gc_enabled = saved_gc_enabled;
        JsValue::Object(awaited)
    } else {
        value
    };
    let mut frame = vm.frames.pop().expect("frame for Yield");
    let stack_slice: Vec<JsValue> = vm.stack.drain(frame.base..).collect();

    // Close open upvalues; remember their slots for the later reopen.
    let mut upvalue_slots = Vec::with_capacity(frame.open_upvalue_ids().count());
    for uv_id in frame.open_upvalue_ids() {
        let uv = &mut vm.upvalues[uv_id.0 as usize];
        if let UpvalueState::Open { slot, .. } = uv.state {
            let captured = stack_slice
                .get(slot as usize)
                .copied()
                .unwrap_or(JsValue::Undefined);
            uv.state = UpvalueState::Closed(captured);
            upvalue_slots.push((uv_id, slot));
        }
    }

    // Make handler stack_depths frame-relative; `resume_generator` adds
    // the new base back on restore.
    for h in &mut frame.exception_handlers {
        if let HandlerEntry::Protected { stack_depth, .. } = h {
            *stack_depth = stack_depth.saturating_sub(frame.base);
        }
    }

    let suspended = SuspendedFrame {
        frame,
        stack_slice,
        upvalue_slots,
    };
    if let ObjectKind::Generator(state) = &mut vm.get_object_mut(gen_id).kind {
        state.suspended = Some(suspended);
        state.status = status;
    }
    vm.generator_yielded = Some(value);
    Ok(())
}

// ---------------------------------------------------------------------------
// Create — invoked from the generator-call short-circuits
// ---------------------------------------------------------------------------

impl VmInner {
    /// Create a coroutine (a Generator in `SuspendedStart`) that owns the
    /// initial frame `frame` built by a call site, taking the frame's
    /// locals off the VM stack.  The one creation path for generator and
    /// async calls: `call_internal` and `push_js_call_frame` both end here.
    ///
    /// Spec counterparts (ECMA-262): the generator object and its
    /// suspended-start state of EvaluateGeneratorBody (§15.5.2) with
    /// GeneratorStart (§27.8.3.1), and the promise capability of
    /// EvaluateAsyncFunctionBody (§15.8.4); the first drive is
    /// [`make_async_coroutine_and_drive`] (AsyncFunctionStart, §27.10.5.1).
    /// Async generators are not implemented (`#11-vm-async-generators`):
    /// an `async function*` call takes the async-function path here.
    ///
    /// `frame.base..` is the locals region (including the rest array) and
    /// `frame.cleanup_base` the stack height to restore (callee and
    /// receiver below `base`; equal to `base` when there is nothing to
    /// drop).  The locals at `base..` and, on the `push_js_call_frame`
    /// entry, the callee and receiver below `base` are on the VM stack.
    /// On the `call_internal` entry, `call_dispatch` roots them (see its
    /// doc).  `create_coroutine` roots `actual_args` itself:
    /// `push_js_call_frame` clears an excess argument (no rest parameter)
    /// from its stack slot, so the `Vec` can be its only holder.
    ///
    /// Invariant: values leave the VM stack only into an already-allocated
    /// container, with no allocation between the drain and the install.
    /// [`VmInner::alloc_object`] may collect before it inserts its object
    /// and requires every `ObjectId` reachable only through that object to
    /// be rooted already; the locals, callee and receiver are rooted only
    /// while they are still on the stack.  So the shell is allocated
    /// **first** (its `suspended: None` is traceable as-is), then the
    /// locals are drained, then the frame is installed and back-linked.
    ///
    /// Async coroutines also get their wrapper Promise here, returned as
    /// the second element.  The wrapper is a fresh object held only by a
    /// Rust local while the coroutine is allocated.
    ///
    /// One stack scope, opened before the first allocation (the wrapper,
    /// else the shell), holds `actual_args` and the wrapper across the
    /// allocations.  It ends before the drain: anything still pushed would
    /// be drained into the frame's `stack_slice`.  A scope rather than
    /// `push_temp_root`, because the number of values is data-dependent and
    /// `push_temp_root` is engine-only while coroutines exist in every row.
    pub(crate) fn create_coroutine(
        &mut self,
        is_async: bool,
        callee: Option<ObjectId>,
        mut frame: CallFrame,
    ) -> (ObjectId, Option<ObjectId>) {
        let locals_end = self.stack.len();
        let (gen_id, wrapper) = {
            let mut scope = self.push_stack_scope();
            if let Some(args) = &frame.actual_args {
                scope.stack.extend_from_slice(args);
            }
            let wrapper = is_async.then(|| super::natives_promise::create_promise(&mut scope));
            if let Some(w) = wrapper {
                scope.stack.push(JsValue::Object(w));
            }
            // Generator functions have a writable, non-configurable data
            // property. Read the current value on each invocation (§15.5).
            let proto = if is_async {
                scope.generator_prototype
            } else {
                let id = callee.expect("generator function");
                let key = PropertyKey::String(scope.well_known.prototype);
                match super::property_lookup::data_without_getters_or_host(&scope, id, key) {
                    Some(JsValue::Object(p)) => Some(p),
                    _ => scope.generator_prototype,
                }
            };
            let gen_id = scope.alloc_object(Object {
                kind: ObjectKind::Generator(Box::new(super::value::GeneratorState {
                    status: GeneratorStatus::SuspendedStart,
                    suspended: None,
                    wrapper,
                })),
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: proto,
                extensible: true,
            });
            (gen_id, wrapper)
        };
        debug_assert_eq!(
            self.stack.len(),
            locals_end,
            "create_coroutine: the rooting scope must end before the locals are drained",
        );
        // No allocation from here to the install below.
        let stack_slice: Vec<JsValue> = self.stack.drain(frame.base..).collect();
        self.stack.truncate(frame.cleanup_base);
        frame.cleanup_base = frame.base;
        frame.generator = Some(gen_id);
        let ObjectKind::Generator(state) = &mut self.get_object_mut(gen_id).kind else {
            unreachable!("create_coroutine: allocated object is not a Generator");
        };
        state.suspended = Some(SuspendedFrame {
            frame,
            stack_slice,
            upvalue_slots: Vec::new(),
        });
        (gen_id, wrapper)
    }
}

// ---------------------------------------------------------------------------
// Resume — invoked by Generator.prototype.next
// ---------------------------------------------------------------------------

impl VmInner {
    /// Resume `gen_id` with the given completion injected at the yield
    /// point. Returns the yielded (or returned) value plus a `done` flag.
    /// During delegation the yielded value is already an iterator result.
    /// All three synchronous callers share the wrapping rule in `resume_sync`.
    ///
    /// `completion`:
    /// - [`FrameCompletion::Normal`]`(v)` — resume `.next(v)`.  `v` is used
    ///   as the value of the yield expression (or discarded on the first
    ///   entry, which hasn't hit a yield yet).
    /// - [`FrameCompletion::Throw`]`(e)` — resume `.throw(e)`: inject an
    ///   exception at the yield point, letting any in-scope catch/finally
    ///   observe it.
    /// - [`FrameCompletion::Return`]`(v)` — resume `.return(v)` or implicit
    ///   iterator close (e.g. `for (… of gen) { break }`): walk handlers
    ///   to find a finally block, run it, then complete with `v`.  If no
    ///   finally is in scope, no body runs — the generator is marked
    ///   Completed directly.
    ///
    /// Only a call that resumes the body pushes a frame and asks
    /// [`check_frame`](super::resource_limit::check_frame): a completed or
    /// running generator, and `return` / `throw` of one that has not started,
    /// answer without it.
    ///
    /// Failure modes (same across variants):
    /// - The frame is refused → `ResourceLimit`; the generator stays
    ///   suspended.
    /// - Generator not started → `Return(v)` returns `(v, true)` and
    ///   `Throw(e)` surfaces the thrown value; both complete the generator.
    /// - Generator already Running → TypeError.
    /// - Generator already Completed → `Normal` returns
    ///   `(undefined, true)`; `Return(v)` returns `(v, true)`; `Throw(e)`
    ///   surfaces the thrown value as a `VmError`.
    /// - Body throws uncaught → propagate and mark Completed.
    #[allow(clippy::too_many_lines)] // Normal / Return / Throw + setup share one frame-restore
    pub(crate) fn resume_generator(
        &mut self,
        gen_id: ObjectId,
        completion: FrameCompletion,
    ) -> Result<(JsValue, bool), VmError> {
        // CP-2 (P0a-1 §4.3): before the generator is taken and marked
        // Running, so a failed check leaves it resumable.
        super::resource_limit::check_entry(super::resource_limit::EntryKind::Resume)?;
        // Read before the generator is borrowed.
        let (frames, slots) = (self.frames.len(), self.stack.len());
        // ── Early exits + lift the suspended frame in one borrow ────────
        //
        // Hot path (Normal + SuspendedYield → take the frame, transition
        // to Running) takes a single `get_object_mut`; the cold error /
        // completed, running and not-started branches short-circuit out
        // before the take, and push no frame.
        let (suspended, status) = {
            let ObjectKind::Generator(state) = &mut self.get_object_mut(gen_id).kind else {
                return Err(VmError::type_error("resume on non-Generator"));
            };
            match (state.status, completion) {
                (GeneratorStatus::Completed, FrameCompletion::Normal(_)) => {
                    return Ok((JsValue::Undefined, true));
                }
                (GeneratorStatus::Completed, FrameCompletion::Return(v)) => {
                    return Ok((v, true));
                }
                (GeneratorStatus::Completed, FrameCompletion::Throw(e, _)) => {
                    // ECMA-262 §27.8.3.4 GeneratorResumeAbrupt step 3: the
                    // completion itself.
                    return Err(VmError::throw(e));
                }
                (GeneratorStatus::Running, _) => {
                    return Err(VmError::type_error(
                        "Cannot resume a generator that is already running",
                    ));
                }
                // ECMA-262 §27.8.3.4 GeneratorResumeAbrupt steps 2-3: a
                // generator that has not started is completed without running
                // its body.  Its frame never ran: no cell and no handler.
                (GeneratorStatus::SuspendedStart, FrameCompletion::Return(v)) => {
                    state.status = GeneratorStatus::Completed;
                    state.suspended = None;
                    return Ok((v, true));
                }
                (GeneratorStatus::SuspendedStart, FrameCompletion::Throw(e, _)) => {
                    state.status = GeneratorStatus::Completed;
                    state.suspended = None;
                    return Err(VmError::throw(e));
                }
                (status, _) => {
                    // Before the take, so a refused generator stays suspended.
                    super::resource_limit::check_frame(frames, slots)?;
                    state.status = GeneratorStatus::Running;
                    (state.suspended.take().expect("suspended frame"), status)
                }
            }
        };

        // ── Rebase + restore the frame onto the VM stack ────────────────
        let super::value::SuspendedFrame {
            mut frame,
            stack_slice,
            upvalue_slots,
        } = suspended;
        let entry_frames = self.frames.len();
        let new_base = self.stack.len();

        // Write the restored slots back onto the stack.
        self.stack.extend(stack_slice);

        // Reopen closed upvalues pointing to this frame's locals — before
        // reopening, write the *current* closed value back into the stack
        // slot so writes done while the generator was suspended aren't lost.
        //
        // The frame's tracking of these cells is not touched here: the
        // suspended frame kept it (`op_yield_suspend` only reads it), and
        // adding `uv_id` again would track the cell twice.
        for (uv_id, slot) in &upvalue_slots {
            if let UpvalueState::Closed(val) = self.upvalues[uv_id.0 as usize].state {
                let idx = new_base + *slot as usize;
                if idx < self.stack.len() {
                    self.stack[idx] = val;
                }
            }
            self.upvalues[uv_id.0 as usize].state = UpvalueState::Open {
                frame_base: new_base,
                slot: *slot,
            };
        }

        // Rebase frame + handler absolute depths.
        frame.base = new_base;
        frame.cleanup_base = new_base;
        for h in &mut frame.exception_handlers {
            // stack_depth was made frame-relative in Op::Yield; restore.
            if let HandlerEntry::Protected { stack_depth, .. } = h {
                *stack_depth += new_base;
            }
        }

        let mark_completed = |vm: &mut Self| {
            if let ObjectKind::Generator(state) = &mut vm.get_object_mut(gen_id).kind {
                state.status = GeneratorStatus::Completed;
                state.suspended = None;
            }
        };

        let delegated = status == GeneratorStatus::SuspendedDelegate;
        match completion {
            _ if delegated => self.frames.push(frame),
            FrameCompletion::Normal(arg) => {
                // On resume from yield, the arg becomes the value of the
                // `yield` expression.  On the initial `.next()` call the
                // generator hasn't hit a yield yet, so we don't push
                // anything (arg is discarded).
                if status != GeneratorStatus::SuspendedStart {
                    self.stack.push(arg);
                }
                self.frames.push(frame);
            }
            FrameCompletion::Return(v) => {
                // §27.8.3.4: skip catches, but run every enclosing cleanup.
                self.frames.push(frame);
                if !self.route_abrupt(FrameCompletion::Return(v)) {
                    self.pop_frame();
                    mark_completed(self);
                    return Ok((v, true));
                }
            }
            FrameCompletion::Throw(reason, _) => {
                self.frames.push(frame);
                let script = self.active_script();
                let entry_frames_post = self.frames.len() - 1;
                if !self.handle_exception(reason, script, entry_frames_post) {
                    // No handler — frame was left in place
                    // (handle_exception stops at entry_frame_depth).
                    // Clean up the frame properly: close any upvalues
                    // we reopened on the restored frame, drop the
                    // restored stack slice, then pop.  Using raw
                    // `frames.pop()` without these would leak
                    // `UpvalueState::Open` pointers into a stack slot
                    // we're about to discard.
                    for (uv_id, _) in &upvalue_slots {
                        let val = match self.upvalues[uv_id.0 as usize].state {
                            UpvalueState::Open { frame_base, slot } => {
                                self.stack[frame_base + slot as usize]
                            }
                            UpvalueState::Closed(v) => v,
                        };
                        self.upvalues[uv_id.0 as usize].state = UpvalueState::Closed(val);
                    }
                    self.stack.truncate(new_base);
                    self.frames.pop();
                    mark_completed(self);
                    return Err(VmError::throw(reason).or_script(script));
                }
            }
        }

        // ── Run until Yield / Return / Throw ───────────────────────────
        let run_result = self.run_with_delegate(delegated.then_some(completion));

        // An uncaught throw inside the body leaves the frame in place —
        // the dispatcher's Throw handler only unwinds above
        // `entry_frame_depth + 1`.  Pop the dangling entry frame so
        // subsequent opcodes in the outer script run in the correct
        // frame (same cleanup pattern as `call_internal`).
        if run_result.is_err()
            && self.frames.len() > entry_frames
            && self.frames.last().map(|f| f.base) == Some(new_base)
        {
            self.pop_frame();
        }

        // ── Branch on how the body exited ───────────────────────────────
        // Taking the yield marker tells us whether to treat run_result as
        // a yield value (discard) or a return value (propagate).
        let yielded = self.generator_yielded.take();

        match run_result {
            Ok(_) if yielded.is_some() => {
                // Yield path — `generator_yielded` holds the value, and
                // Op::Yield has already re-populated `state.suspended`.
                // The Ok value itself is a placeholder (JsValue::Undefined)
                // written by Op::Yield's exit branch.
                let value = yielded.expect("just checked");
                Ok((value, false))
            }
            Ok(return_value) => {
                // Body ran off the end (ReturnUndefined path) or hit an
                // explicit `return expr` — either way `run()` returns the
                // value to use for the last iterator result.
                mark_completed(self);
                Ok((return_value, true))
            }
            Err(e) => {
                mark_completed(self);
                Err(e)
            }
        }
    }

    /// §27.8.3.6 GeneratorYield forwards a delegate's result unchanged.
    fn resume_sync(
        &mut self,
        id: ObjectId,
        completion: FrameCompletion,
    ) -> Result<JsValue, VmError> {
        let (value, done) = self.resume_generator(id, completion)?;
        if !done
            && matches!(&self.get_object(id).kind, ObjectKind::Generator(state)
            if state.status == GeneratorStatus::SuspendedDelegate)
        {
            return Ok(value);
        }
        let mut scope = self.push_stack_scope();
        scope.stack.push(value);
        Ok(JsValue::Object(scope.create_iter_result(value, done)))
    }

    /// Build a `{ value, done }` iterator-result object (§7.4.16
    /// CreateIteratorResultObject).  Shared between generator `.next` /
    /// `.return` / `.throw`, array iterator next, string iterator next,
    /// and any other `IteratorResult`-shaped allocation.
    ///
    /// Prototype is `%Object.prototype%` per spec (CreateIteratorResultObject
    /// step 1: OrdinaryObjectCreate(%Object.prototype%)), making
    /// `gen.next().toString === Object.prototype.toString`.
    pub(crate) fn create_iter_result(&mut self, value: JsValue, done: bool) -> ObjectId {
        let obj = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: self.object_prototype,
            extensible: true,
        });
        let value_key = PropertyKey::String(self.well_known.value);
        self.define_shaped_property(
            obj,
            value_key,
            PropertyValue::Data(value),
            PropertyAttrs::DATA,
        );
        let done_key = PropertyKey::String(self.well_known.done);
        self.define_shaped_property(
            obj,
            done_key,
            PropertyValue::Data(JsValue::Boolean(done)),
            PropertyAttrs::DATA,
        );
        obj
    }
}

// ---------------------------------------------------------------------------
// Native: Generator.prototype.next (+ [Symbol.iterator] = self)
// ---------------------------------------------------------------------------

/// `Generator.prototype.next(value)` — §25.4.1.2
pub(super) fn native_generator_next(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(gen_id) = this else {
        return Err(VmError::type_error(
            "Generator.prototype.next called on non-Generator",
        ));
    };
    if !matches!(ctx.get_object(gen_id).kind, ObjectKind::Generator(_)) {
        return Err(VmError::type_error(
            "Generator.prototype.next called on non-Generator",
        ));
    }
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    ctx.vm.resume_sync(gen_id, FrameCompletion::Normal(arg))
}

/// `Generator.prototype.return(value)` — §25.4.1.3.
///
/// Injects a `return v` completion at the suspension point.  The
/// generator's in-scope `finally` blocks run (via the shared
/// [`VmInner::resume_generator`] path); if a finally performs its own
/// abrupt completion that overrides per §13.15.  If no finally is in
/// scope, the generator is simply completed with `v`.
pub(super) fn native_generator_return(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(gen_id) = this else {
        return Err(VmError::type_error(
            "Generator.prototype.return called on non-Generator",
        ));
    };
    if !matches!(ctx.get_object(gen_id).kind, ObjectKind::Generator(_)) {
        return Err(VmError::type_error(
            "Generator.prototype.return called on non-Generator",
        ));
    }
    let value = args.first().copied().unwrap_or(JsValue::Undefined);
    ctx.vm.resume_sync(gen_id, FrameCompletion::Return(value))
}

/// `Generator.prototype.throw(err)` — §25.4.1.4.
///
/// Injects a throw at the suspension point so in-scope catch / finally
/// can observe it.  An uncaught throw propagates out as a [`VmError`]
/// and marks the generator Completed.
pub(super) fn native_generator_throw(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(gen_id) = this else {
        return Err(VmError::type_error(
            "Generator.prototype.throw called on non-Generator",
        ));
    };
    if !matches!(ctx.get_object(gen_id).kind, ObjectKind::Generator(_)) {
        return Err(VmError::type_error(
            "Generator.prototype.throw called on non-Generator",
        ));
    }
    let reason = args.first().copied().unwrap_or(JsValue::Undefined);
    ctx.vm
        .resume_sync(gen_id, FrameCompletion::Throw(reason, ThrowScript::UNSET))
}

// ---------------------------------------------------------------------------
// Async coroutine — Promise-wrapped generator
// ---------------------------------------------------------------------------

/// Drive one step of an async coroutine — invoked initially by the async
/// function call site, and subsequently by Promise `.then` continuations
/// attached to each awaited Promise.
///
/// On suspension: nothing left to do ([`op_yield_suspend`] has subscribed the
/// continuation steps, `AsyncDriverStep { is_throw: false/true }`).
///
/// On return: nothing left to do ([`resolve_async_wrapper`] has run).
///
/// On throw: reject the wrapper Promise with the thrown reason.
pub(crate) fn drive_async_coroutine(
    vm: &mut VmInner,
    gen_id: ObjectId,
    value: JsValue,
    is_throw: bool,
) -> Result<(), VmError> {
    // Resume: either with a value (from fulfill) or a throw (from reject).
    let completion = if is_throw {
        FrameCompletion::Throw(value, ThrowScript::UNSET)
    } else {
        FrameCompletion::Normal(value)
    };
    let result = vm.resume_generator(gen_id, completion);

    // Look up the wrapper promise (pre-established at async function call).
    let Some(wrapper) = async_wrapper(vm, gen_id) else {
        // Someone drove a user-visible generator via this path — shouldn't
        // happen; the Generator.prototype.next native uses a different
        // entry point.  Just forward the error upward.
        return result.map(|_| ());
    };

    if let Err(e) = result {
        // AsyncBlockStart step 1.h's channel, through the resolver's gate
        // (the same rejection as `reject_async_wrapper`).
        let _ = super::natives_promise::reject_with_error(vm, wrapper, &e);
    }
    Ok(())
}

/// Resolve the wrapper of coroutine `gen_id`, if it has one, with the value that
/// its body returns.  The frame of the body is still there: the first run of the
/// body has the context of the async function below its own (ECMA-262
/// AsyncFunctionStart, §27.10.5.1, steps 2-4), so after AsyncBlockStart 1.e the
/// script of the function is still the active one.  Nothing thrown here enters
/// the body: a failing `then` getter rejects the wrapper.
pub(super) fn resolve_async_wrapper(vm: &mut VmInner, gen_id: ObjectId, value: JsValue) {
    if let Some(wrapper) = async_wrapper(vm, gen_id) {
        let _ = super::natives_promise::settle_promise(vm, wrapper, false, value);
    }
}

/// The wrapper promise of async coroutine `gen_id`; `None` for a
/// user-visible generator.
fn async_wrapper(vm: &VmInner, gen_id: ObjectId) -> Option<ObjectId> {
    match &vm.get_object(gen_id).kind {
        ObjectKind::Generator(state) => state.wrapper,
        _ => None,
    }
}

/// The async-function owner's sink of a failed reaction step (plan P0a-1
/// §5.5, `ReactionOwner::AsyncFunction`): reject `gen_id`'s wrapper with
/// `error`; the generator stays suspended and is not resumed.  A `gen_id`
/// without a wrapper (not an async coroutine) answers
/// [`Settle::AlreadyFinal`]: nothing was settled, so the caller reports the
/// error (the fail-safe direction for a case no subscriber reaches).
pub(crate) fn reject_async_wrapper(vm: &mut VmInner, gen_id: ObjectId, error: &VmError) -> Settle {
    match async_wrapper(vm, gen_id) {
        // AsyncBlockStart step 1.h's channel, through the resolver's gate
        // (the same rejection as `drive_async_coroutine`'s `Err` arm).
        Some(wrapper) => super::natives_promise::reject_with_error(vm, wrapper, error),
        None => Settle::AlreadyFinal,
    }
}

/// Allocate an `AsyncDriverStep` callable for a continuation.
fn alloc_async_step(vm: &mut VmInner, gen: ObjectId, is_throw: bool) -> ObjectId {
    let proto = vm.function_prototype;
    vm.alloc_object(Object {
        kind: ObjectKind::AsyncDriverStep { gen, is_throw },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    })
}

/// Drive the first step of a coroutine freshly made by
/// [`VmInner::create_coroutine`] for an async call (ECMA-262
/// AsyncFunctionStart, §27.10.5.1).  Returns the wrapper Promise (the async
/// function's return value).
///
/// The coroutine is rooted on the VM stack for the whole initial drive —
/// after an abrupt completion its frame has left `frames`, and
/// `drive_async_coroutine` allocates (the Error object for a non-`ThrowValue`
/// completion) while the coroutine and its wrapper are otherwise held only
/// by Rust locals.  At a suspension [`op_yield_suspend`] subscribes the
/// continuation steps to the awaited Promise before the frame leaves
/// `frames`; the coroutine is then reachable through them.
pub(crate) fn make_async_coroutine_and_drive(
    vm: &mut VmInner,
    gen_id: ObjectId,
    wrapper: ObjectId,
) -> Result<JsValue, VmError> {
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(gen_id));
    // Initial drive: arg value is ignored for SuspendedStart (it's never
    // pushed onto the body's stack), so we pass Undefined.
    drive_async_coroutine(&mut scope, gen_id, JsValue::Undefined, false)?;
    Ok(JsValue::Object(wrapper))
}
