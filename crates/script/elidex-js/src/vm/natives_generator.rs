//! Generator iterator (ECMA-262 §27.8).
//!
//! The generator machinery itself lives inside the dispatcher — this module
//! just exposes it through the `Generator.prototype.next` native, builds
//! `{value, done}` iterator-result objects, and delegates the actual
//! resume/suspend work to [`VmInner::resume_generator`] (defined here).

use super::frame::{CallFrame, UpvalueState};
use super::natives_promise::Settle;
use super::shape::{self, PropertyAttrs};
use super::value::{
    FrameCompletion, GeneratorStatus, JsValue, NativeContext, Object, ObjectId, ObjectKind,
    PropertyKey, PropertyStorage, PropertyValue, ReactionOwner, SuspendedFrame, VmError,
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

    let mut frame = vm.frames.pop().expect("frame for Yield");
    let stack_slice: Vec<JsValue> = vm.stack.drain(frame.base..).collect();

    // Close open upvalues; remember their slots for the later reopen.
    let mut upvalue_slots = Vec::with_capacity(frame.local_upvalue_ids.len());
    for &uv_id in &frame.local_upvalue_ids {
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
        h.stack_depth = h.stack_depth.saturating_sub(frame.base);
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
                match super::coerce::get_property(&scope, id, key) {
                    Some(super::coerce::PropertyResult::Data(JsValue::Object(p))) => Some(p),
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
    /// Failure modes (same across variants):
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
        // ── Early exits + lift the suspended frame in one borrow ────────
        //
        // Hot path (Normal + SuspendedYield → take the frame, transition
        // to Running) takes a single `get_object_mut`; the cold error /
        // already-completed branches short-circuit out before the take.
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
                (GeneratorStatus::Completed, FrameCompletion::Throw(e)) => {
                    // §25.4.1.4: throw on a completed iterator propagates
                    // the reason as the thrown completion.
                    return Err(VmError::throw(e));
                }
                (GeneratorStatus::Running, _) => {
                    return Err(VmError::type_error(
                        "Cannot resume a generator that is already running",
                    ));
                }
                (status, _) => {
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
        // We do NOT re-push `uv_id` into `frame.local_upvalue_ids`: the list
        // was preserved verbatim in the suspended frame (`op_yield_suspend`
        // iterates it without mutating), so pushing here would accumulate
        // duplicates across every yield/resume cycle — each subsequent
        // suspend would then close the same upvalue multiple times.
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
            h.stack_depth += new_base;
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
                // `.return(v)` injection: if the suspended frame has no
                // finally in scope, abandon it entirely — no user code
                // runs, the generator is simply completed with `v`.  Spec
                // §25.4.1.3 step 3 plus §13.15: `.return(v)` bypasses
                // `catch` blocks, only finally observes it.
                let has_finally = frame
                    .exception_handlers
                    .iter()
                    .any(|h| h.finally_ip.is_some());
                if !has_finally {
                    // Pop closed upvalues we already reopened (they'd
                    // otherwise dangle), drop the frame and stack slice.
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
                    mark_completed(self);
                    return Ok((v, true));
                }
                self.frames.push(frame);
                // Route to innermost finally on the now-top frame.
                let target_ip = self
                    .route_to_next_finally(FrameCompletion::Return(v))
                    .expect("has_finally checked above");
                self.frames.last_mut().unwrap().ip = target_ip;
            }
            FrameCompletion::Throw(reason) => {
                self.frames.push(frame);
                let entry_frames_post = self.frames.len() - 1;
                if !self.handle_exception(reason, entry_frames_post) {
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
                    return Err(VmError::throw(reason));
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
    ctx.vm.resume_sync(gen_id, FrameCompletion::Throw(reason))
}

// ---------------------------------------------------------------------------
// Async coroutine — Promise-wrapped generator
// ---------------------------------------------------------------------------

/// Drive one step of an async coroutine — invoked initially by the async
/// function call site, and subsequently by Promise `.then` continuations
/// attached to each awaited Promise.
///
/// On yield: treat the yielded value as a Promise, subscribe continuation
/// steps (`AsyncDriverStep { is_throw: false/true }`) for fulfil/reject.
///
/// On return: resolve the wrapper Promise with the final return value.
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
        FrameCompletion::Throw(value)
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

    match result {
        Ok((yielded_value, false)) => {
            // Await: treat the yielded value as a Promise (auto-wrap).
            // `AsyncDriverStep` dispatch in `interpreter_call.rs` does not
            // save/restore `gc_enabled` (user JS inside the resumed body
            // needs GC to keep running), so the intervening allocations
            // below could observe a collection cycle between the first
            // `alloc_async_step` and the call to `subscribe_then`.  The
            // first step would then exist only as an `ObjectId` in a Rust
            // local — not a GC root — and be reclaimed.  Disable GC for
            // the allocation + linkage window and restore on exit; once
            // `subscribe_then` has attached the step to the awaited
            // promise's reaction list, normal reachability takes over.
            let awaited = match yielded_value {
                JsValue::Object(id) if matches!(vm.get_object(id).kind, ObjectKind::Promise(_)) => {
                    id
                }
                other => {
                    // `other` (e.g. an awaited plain object) has left the
                    // coroutine's stack and is held only by this Rust
                    // local.  `alloc_object` may collect before inserting
                    // and requires every value reachable only through the
                    // new object to be rooted already, so root `other` on
                    // the VM stack across `create_promise`; once
                    // `settle_promise` stores it as `p`'s result it is
                    // reachable through `p`, and nothing allocates before
                    // the GC-off window below links `p` into the graph.
                    let mut scope = vm.push_stack_scope();
                    scope.stack.push(other);
                    let p = super::natives_promise::create_promise(&mut scope);
                    let _ = super::natives_promise::settle_promise(&mut scope, p, false, other);
                    p
                }
            };
            // Attach fulfil + reject continuation steps.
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
        }
        Ok((return_value, true)) => {
            let _ = super::natives_promise::settle_promise(vm, wrapper, false, return_value);
        }
        Err(e) => {
            let reason = vm.vm_error_to_thrown(&e);
            // AsyncBlockStart step 1.h's channel, through the resolver's gate
            // (the same rejection as `reject_async_wrapper`).
            let _ = super::natives_promise::settle_promise_gated(vm, wrapper, true, reason);
        }
    }
    Ok(())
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
/// `reason`; the generator stays suspended and is not resumed.  A `gen_id`
/// without a wrapper (not an async coroutine) answers
/// [`Settle::AlreadyFinal`]: nothing was settled, so the caller reports the
/// error (the fail-safe direction for a case no subscriber reaches).
pub(crate) fn reject_async_wrapper(vm: &mut VmInner, gen_id: ObjectId, reason: JsValue) -> Settle {
    match async_wrapper(vm, gen_id) {
        // AsyncBlockStart step 1.h's channel, through the resolver's gate
        // (the same rejection as `drive_async_coroutine`'s `Err` arm).
        Some(wrapper) => super::natives_promise::settle_promise_gated(vm, wrapper, true, reason),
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
/// once the body suspends its frame has left `frames`, and
/// `drive_async_coroutine` allocates (the Promise wrapping a non-Promise
/// `await` operand; the Error object for a non-`ThrowValue` abrupt
/// completion) while the coroutine and its wrapper are otherwise held only
/// by Rust locals.  After a suspension the coroutine is reachable through
/// the continuation steps subscribed to the awaited Promise.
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
