//! Call dispatch and frame entry for the bytecode interpreter.
//!
//! Holds `call_dispatch` (callable `ObjectKind` dispatch) and
//! `call_internal` / `push_js_call_frame` (frame push + run).  The entry
//! points (`eval`, `run_script`, `call`, `call_construct_native`,
//! `with_call_mode`, `run_function`) live in `interpreter.rs`.

use std::sync::Arc;

use super::frame::{CallFrame, FrameKind, FrameThisEnv};
use super::value::{FuncId, JsCalleeInfo, JsValue, ObjectId, ObjectKind, UpvalueId, VmError};
use super::VmInner;

impl VmInner {
    /// Dispatch a `[[Call]]` (or a native `[[Construct]]`) from Rust: the
    /// one entry for every Rust-side call.
    ///
    /// The callee, `this` and `args` arrive as Rust values that may be
    /// reachable from nothing else (the dispatcher's fallback has already
    /// dropped the callee from the VM stack; `GetProp` has popped the
    /// receiver that held a getter).  The callee's frame takes them only
    /// after allocations (a rest-parameter array, a coroutine and its
    /// wrapper), and `alloc_object` may collect before inserting, so all
    /// three are rooted on the VM stack for the whole dispatch.  Rooting the callee
    /// object keeps what it reaches alive too: a closure's upvalues, a
    /// bound function's target, bound `this` and bound arguments
    /// (`#11-vm-call-internal-callee-this-rooting`).  One scope here, not
    /// one per caller, so a new caller is rooted without doing anything.
    pub(super) fn call_dispatch(
        &mut self,
        func_obj_id: ObjectId,
        this: JsValue,
        args: &[JsValue],
        mode: super::value::CallMode,
    ) -> Result<JsValue, VmError> {
        let mut scope = self.push_stack_scope();
        scope.stack.push(JsValue::Object(func_obj_id));
        scope.stack.push(this);
        scope.stack.extend_from_slice(args);
        scope.call_dispatch_rooted(func_obj_id, this, args, mode)
    }

    /// [`Self::call_dispatch`]'s body, entered with the callee, `this`
    /// and `args` rooted on the VM stack.
    #[allow(clippy::too_many_lines)] // dispatch table over every callable ObjectKind variant
    fn call_dispatch_rooted(
        &mut self,
        func_obj_id: ObjectId,
        this: JsValue,
        args: &[JsValue],
        mode: super::value::CallMode,
    ) -> Result<JsValue, VmError> {
        // Unwrap BoundFunction chain iteratively to avoid stack overflow
        // on deeply nested .bind() chains.  MAX_BIND_CHAIN_DEPTH caps O(N²)
        // copy cost for attacker-controlled chain depth.
        let mut current_id = func_obj_id;
        let mut effective_this = this;
        let mut owned_args: Option<Vec<JsValue>> = None;
        let mut depth = 0usize;

        loop {
            let obj = self.get_object(current_id);
            match &obj.kind {
                ObjectKind::Function(fo) => {
                    let func_id = fo.func_id;
                    let upvalue_ids = fo.upvalue_ids.clone();
                    let resolved_this =
                        Self::this_env_for_call(fo.this_mode, effective_this, fo.this_env);
                    let call_args = owned_args.as_deref().unwrap_or(args);
                    #[cfg(feature = "engine")]
                    self.schedule_pending_notifications();
                    return self.call_internal(
                        func_id,
                        resolved_this,
                        call_args,
                        upvalue_ids,
                        FrameKind::Function,
                        Some(current_id),
                    );
                }
                ObjectKind::NativeFunction(nf) => {
                    // Dispatch-side `CallShape` gate — the chokepoint for
                    // every native function, replacing the historic per-body
                    // `if !ctx.is_construct() { ... }` /
                    // `Err(type_error("Illegal constructor"))` entry guards.
                    // `call_dispatch` is entered in BOTH `[[Call]]` and
                    // `[[Construct]]` mode for natives (the construct path
                    // routes here via `do_new` → `call_construct_native` and
                    // `dispatch_class.rs::construct_synchronous`), so the arms
                    // below must stay mode-correct:
                    //   * `ConstructorOnly` IS constructable, so it guards on
                    //     `!mode.is_construct()` — only the bare-call is rejected;
                    //     `new` falls through to run the ctor body.
                    //   * `IllegalConstructor` throws UNCONDITIONALLY: the
                    //     first step of both modes is the throw. (A direct
                    //     `new X()` and `super()` are in practice rejected
                    //     upstream by the construct admission
                    //     (`VmInner::admit_construct`, called by `do_new` and
                    //     `construct_synchronous`), before reaching here —
                    //     but the unconditional throw deliberately also
                    //     guards any construct-mode entry, so do NOT add a
                    //     `!mode.is_construct()` guard to it.)
                    match nf.shape {
                        // ConstructorOnly rejects bare calls. For Promise(executor), ECMA-262
                        // §27.5.3.1 step 1 throws TypeError when NewTarget is undefined.
                        super::value::CallShape::ConstructorOnly if !mode.is_construct() => {
                            let name = self.strings.get_utf8(nf.name);
                            return Err(VmError::type_error(format!(
                                "Failed to construct '{name}': Please use the 'new' operator"
                            )));
                        }
                        // WebIDL §3.7.1 (Interface object) creation algorithm
                        // step 1.1: an interface object declaring no constructor
                        // operation throws "when called, both as a function and
                        // as a constructor" — hence this arm is UNCONDITIONAL
                        // (no mode guard; see the block comment above). The
                        // message SoT lives in `VmError::illegal_constructor` so
                        // both chokepoints (`admit_construct` + here) stay in sync.
                        super::value::CallShape::IllegalConstructor => {
                            let name = self.strings.get_utf8(nf.name);
                            return Err(VmError::illegal_constructor(&name));
                        }
                        _ => {}
                    }
                    let func = nf.func;
                    let saved_gc = self.gc_enabled;
                    // Stage the accessor's bound key (re-entrancy: a native may
                    // call another native, so save/restore rather than clear).
                    let saved_bound_key = self.active_bound_key;
                    self.active_bound_key = nf.bound_key;
                    self.gc_enabled = false;
                    #[cfg(feature = "engine")]
                    let mark = self.enter_element_queue();
                    let call_args = owned_args.as_deref().unwrap_or(args);
                    // Primary native dispatch site: bake `mode` from
                    // the outer [`Self::with_call_mode`] boundary into
                    // [`super::value::NativeContext::mode`] so the
                    // body's `ctx.is_construct()` / `ctx.new_target()`
                    // reads see the entry-frame's construct discipline
                    // (D-17b-r1 §7.2 — replaces the pre-r1
                    // `native_construct_stack` top-of-stack read).
                    let mut ctx = match mode {
                        super::value::CallMode::Construct { new_target } => {
                            super::value::NativeContext::new_construct(self, new_target)
                        }
                        super::value::CallMode::Call => super::value::NativeContext::new_call(self),
                    };
                    let result = func(&mut ctx, effective_this, call_args);
                    ctx.vm.gc_enabled = saved_gc;
                    ctx.vm.active_bound_key = saved_bound_key;
                    #[cfg(feature = "engine")]
                    ctx.vm.leave_element_queue(
                        mark,
                        &[result.as_ref().map_or_else(VmError::thrown_value, |v| *v)],
                    );
                    return result;
                }
                ObjectKind::BoundFunction {
                    target,
                    bound_this,
                    bound_args,
                } => {
                    depth += 1;
                    if depth > crate::vm::MAX_BIND_CHAIN_DEPTH {
                        return Err(VmError::range_error("Maximum bind chain depth exceeded"));
                    }
                    let next_id = *target;
                    effective_this = *bound_this;
                    if !bound_args.is_empty() {
                        let prev = owned_args.take();
                        let extra = prev.as_deref().unwrap_or(args);
                        let n = super::ops::checked_arg_count(bound_args.len(), extra.len())?;
                        let mut combined = Vec::with_capacity(n);
                        combined.extend_from_slice(bound_args);
                        combined.extend_from_slice(extra);
                        owned_args = Some(combined);
                    }
                    current_id = next_id;
                }
                ObjectKind::AsyncUnwrap { done } => {
                    let done = *done;
                    let value = owned_args
                        .as_deref()
                        .unwrap_or(args)
                        .first()
                        .copied()
                        .unwrap_or(JsValue::Undefined);
                    let mut scope = self.push_stack_scope();
                    scope.stack.push(value);
                    return Ok(JsValue::Object(scope.create_iter_result(value, done)));
                }
                ObjectKind::AsyncRejectClose { iterator } => {
                    let iterator = *iterator;
                    let reason = owned_args
                        .as_deref()
                        .unwrap_or(args)
                        .first()
                        .copied()
                        .unwrap_or(JsValue::Undefined);
                    return Err(self.close_on_throw(iterator, VmError::throw(reason)));
                }
                ObjectKind::PromiseExecutor(_) => {
                    let args = owned_args.as_deref().unwrap_or(args);
                    let ObjectKind::PromiseExecutor(pair) =
                        &mut self.get_object_mut(current_id).kind
                    else {
                        unreachable!()
                    };
                    if pair.iter().any(|v| !matches!(v, JsValue::Undefined)) {
                        return Err(VmError::type_error("Promise executor already initialized"));
                    }
                    for (slot, arg) in pair.iter_mut().zip(args) {
                        *slot = *arg;
                    }
                    return Ok(JsValue::Undefined);
                }
                ObjectKind::PromiseResolver {
                    promise,
                    continuation,
                    is_reject,
                } => {
                    // §27.5.1.3. Claim the cell before a then getter can reenter.
                    let Some(target) = promise.take() else {
                        return Ok(JsValue::Undefined);
                    };
                    let value = owned_args
                        .as_deref()
                        .unwrap_or(args)
                        .first()
                        .copied()
                        .unwrap_or(JsValue::Undefined);
                    let (continuation, is_reject) = (*continuation, *is_reject);
                    if continuation {
                        super::natives_promise::finish_resolution(self, target, is_reject, value);
                        return Ok(JsValue::Undefined);
                    }
                    return super::natives_promise::settle_promise(self, target, is_reject, value);
                }
                ObjectKind::PromiseCombinatorStep(step) => {
                    let step = *step;
                    let call_args = owned_args.as_deref().unwrap_or(args);
                    let value = call_args.first().copied().unwrap_or(JsValue::Undefined);
                    // The last step can invoke a user-provided capability callback.
                    return super::natives_promise_combinator::step_combinator(self, step, value);
                }
                ObjectKind::PromiseFinallyStep { action, is_reject } => {
                    let call_args = owned_args.as_deref().unwrap_or(args);
                    let value = call_args.first().copied().unwrap_or(JsValue::Undefined);
                    return super::natives_promise_finally::run_finally_step(
                        self, *action, *is_reject, value,
                    );
                }
                ObjectKind::AsyncDriverStep { gen, is_throw } => {
                    let gen = *gen;
                    let is_throw = *is_throw;
                    let call_args = owned_args.as_deref().unwrap_or(args);
                    let value = call_args.first().copied().unwrap_or(JsValue::Undefined);
                    super::natives_generator::drive_async_coroutine(self, gen, value, is_throw)?;
                    return Ok(JsValue::Undefined);
                }
                #[cfg(feature = "engine")]
                ObjectKind::ReadableStreamStartStep {
                    stream_id,
                    is_reject,
                } => {
                    let stream_id = *stream_id;
                    let is_reject = *is_reject;
                    let call_args = owned_args.as_deref().unwrap_or(args);
                    let value = call_args.first().copied().unwrap_or(JsValue::Undefined);
                    return super::host::readable_stream::run_start_step(
                        self, stream_id, is_reject, value,
                    );
                }
                #[cfg(feature = "engine")]
                ObjectKind::ReadableStreamPullStep {
                    stream_id,
                    is_reject,
                } => {
                    let stream_id = *stream_id;
                    let is_reject = *is_reject;
                    let call_args = owned_args.as_deref().unwrap_or(args);
                    let value = call_args.first().copied().unwrap_or(JsValue::Undefined);
                    return super::host::readable_stream::run_pull_step(
                        self, stream_id, is_reject, value,
                    );
                }
                #[cfg(feature = "engine")]
                ObjectKind::ReadableStreamCancelStep { promise, is_reject } => {
                    let promise = *promise;
                    let is_reject = *is_reject;
                    let call_args = owned_args.as_deref().unwrap_or(args);
                    let value = call_args.first().copied().unwrap_or(JsValue::Undefined);
                    return super::host::readable_stream::run_cancel_step(
                        self, promise, is_reject, value,
                    );
                }
                // D-16 `#11-wasm-vm` — exported wasm function exotic
                // dispatch (WASM JS API §5.6).  The call adapter
                // resolves the engine-bridge `WasmFunc` from
                // `wasm_exported_func_storage[func_obj_id]` and
                // dispatches via F1 `WasmFunc::call(args,
                // ScriptHostBinding)`.  The arm threads `this =
                // JsValue::Object(func_obj_id)` so the adapter can
                // recover the payload by its own ObjectId (the
                // standard call path passes the callee as `this`
                // when no bound receiver is set).
                #[cfg(feature = "engine")]
                ObjectKind::WasmExportedFunction => {
                    let saved_gc = self.gc_enabled;
                    self.gc_enabled = false;
                    let mark = self.enter_element_queue();
                    let call_args = owned_args.as_deref().unwrap_or(args);
                    let mut ctx = match mode {
                        super::value::CallMode::Construct { new_target } => {
                            super::value::NativeContext::new_construct(self, new_target)
                        }
                        super::value::CallMode::Call => super::value::NativeContext::new_call(self),
                    };
                    let result = super::host::wasm::exported_func::call_wasm_exported_function(
                        &mut ctx, current_id, call_args,
                    );
                    ctx.vm.gc_enabled = saved_gc;
                    // The module's imports write to the DOM without a native.
                    // Their reactions run here, once for the whole call.
                    ctx.vm.leave_element_queue(
                        mark,
                        &[result.as_ref().map_or_else(VmError::thrown_value, |v| *v)],
                    );
                    return result;
                }
                _ => return Err(VmError::type_error("not a function")),
            }
        }
    }

    /// Internal: push a frame and run a compiled function.
    ///
    /// Used by the public `call()` API and `NativeContext` re-entrant calls.
    /// The inline dispatch path uses `push_js_call_frame` instead.
    ///
    /// `kind` discriminates script/`eval` body entries (only reached
    /// via `run_function` from `Vm::eval` / `Vm::run_script`) from
    /// every other entry; async + generator bodies are always
    /// `Function`-kind regardless of caller (§27.8/§27.10 completion
    /// machinery is not script-completion-value-shaped).
    ///
    /// Entry precondition: `this`, `args` and the callee whose
    /// `upvalue_ids` these are must be rooted by the caller — reached only
    /// from [`Self::call_dispatch`] (whose entry scope roots all three),
    /// `run_function` (no callee object, the global object — a GC root — as
    /// `this`, no arguments) and [`Self::run_module_function`] (no callee
    /// object, `undefined` as `this`, no arguments).
    /// A new caller must go through `call_dispatch` instead.
    #[allow(clippy::too_many_lines)] // generator + async + regular frame paths
    pub(super) fn call_internal(
        &mut self,
        func_id: FuncId,
        this_env: FrameThisEnv,
        args: &[JsValue],
        upvalue_ids: Arc<[UpvalueId]>,
        kind: FrameKind,
        callee_id: Option<ObjectId>,
    ) -> Result<JsValue, VmError> {
        // ECMA-262 §10.2.1 step 4: class constructors throw a
        // TypeError when invoked in `[[Call]]` mode (i.e. without
        // `new`). `call_internal` builds its frame inline rather
        // than via `push_js_call_frame` (where the equivalent guard
        // lives for the Op::Call / Op::CallMethod / `Vm::call`
        // entry paths), so we replicate the check here for the
        // `Vm::call`-Function-arm + `run_function` entry paths.
        // Construct mode (`do_new` / `construct_synchronous`) goes
        // through `push_js_call_frame` directly and never reaches
        // `call_internal`, so this guard does not gate legitimate
        // construct paths.
        let compiled = self.get_compiled(func_id);
        if compiled.is_class_ctor {
            let name = self.strings.get_utf8(self.initial_function_name(func_id));
            let msg = if name.is_empty() {
                "Class constructor cannot be invoked without 'new'".to_string()
            } else {
                format!("Class constructor {name} cannot be invoked without 'new'")
            };
            return Err(VmError::type_error(msg));
        }
        let local_count = compiled.local_count as usize;
        let param_count = compiled.param_count as usize;
        let needs_arguments = compiled.needs_arguments;
        let is_generator = compiled.is_generator;
        let is_async = compiled.is_async;
        // A coroutine's frame does not stay: the resume asks for it.
        if !(is_async || is_generator) {
            super::resource_limit::check_frame(self.frames.len(), self.stack.len())?;
        }
        // Eval-kind callers (top-level script via `run_function`) must
        // not target an async or generator FuncId — the coroutine
        // branch below builds its frame as `FrameKind::Function` and a
        // mismatched `kind` would be silently dropped. Top-level
        // script bodies are never async/generator in elidex-js core
        // (per `docs/design/ja/14-script-engines-webapi.md` §14.1
        // strict-only baseline + top-level await deferred), so this
        // is a sanity guard against future refactors that route an
        // async/generator FuncId through `run_function`.
        debug_assert!(
            matches!(kind, FrameKind::Function) || !(is_async || is_generator),
            "call_internal: FrameKind::Eval requested for async/generator FuncId — \
             top-level script must be a non-async non-generator function",
        );
        // `home_class` is always `None` on the `call_internal` entry
        // path: class-ctor invocations (`new ClassCtor(...)`) go
        // through `push_js_call_frame` (which threads
        // `Some(closure_obj_id)` itself); any class-ctor frame that
        // reached here would have been rejected by the
        // `is_class_ctor` early-return above. Kept as an explicit
        // local so the `push_js_call_frame`-call below stays uniform
        // with its construct-mode siblings — D-17b R9 G9-1 dead-
        // branch + dead-parameter removal.
        let home_class: Option<ObjectId> = None;
        // Rest-param packing (Stage 0 prereq) — must materialize the
        // rest array BEFORE the args copy below clobbers slot
        // (param_count - 1) with the first excess arg only.
        let has_rest_param = compiled.has_rest_param;
        let module = compiled.module;

        let entry_frames = self.frames.len();
        let base = self.stack.len();

        // Allocate locals (initialized to Undefined).
        self.stack.resize(base + local_count, JsValue::Undefined);

        // Copy args into param slots.
        let copy_count = args.len().min(param_count);
        self.stack[base..base + copy_count].copy_from_slice(&args[..copy_count]);

        // Rest-param packing for the entry-call path (Stage 0
        // sibling of `push_js_call_frame`'s logic): pack
        // `args[param_count - 1 ..]` into a fresh Array stored in
        // slot `param_count - 1`. Mirrors the inline-dispatch
        // pre-slot-adjust snapshot — call_internal pads with
        // Undefined first, so we snapshot directly from the `args`
        // slice (which still holds the actual values, including
        // any beyond `param_count - 1` that copy_count truncated).
        if has_rest_param && param_count > 0 {
            let rest_slot_idx = param_count - 1;
            let rest_elements: Vec<JsValue> = if args.len() > rest_slot_idx {
                args[rest_slot_idx..].to_vec()
            } else {
                Vec::new()
            };
            let arr_id = self.create_array_object(rest_elements);
            self.stack[base + rest_slot_idx] = JsValue::Object(arr_id);
        }

        let (tdz_bits, tdz_overflow) = CallFrame::tdz_init(local_count);

        let frame = CallFrame {
            func_id,
            module,
            ip: 0,
            base,
            upvalue_ids,
            local_upvalue_ids: Vec::new(),
            shared_upvalues: Vec::new(),
            this_env,
            exception_handlers: Vec::new(),
            tdz_bits,
            tdz_overflow,
            actual_args: if needs_arguments {
                Some(args.to_vec())
            } else {
                None
            },
            cleanup_base: base,
            new_instance: None,
            mode: super::value::CallMode::Call,
            home_class,
            kind,
            generator: None,
        };

        // Async / generator: the coroutine owns the frame (see
        // `VmInner::create_coroutine`).  `call_dispatch`'s rooting scope,
        // below `base`, holds the callee object as called, the caller's
        // `this` and `args`; the frame's own `this` and closure are those
        // or reachable from them (a bound function's target and bound
        // `this`, an arrow's this-environment cell).  `actual_args` is a copy of
        // `args`; `create_coroutine` roots it across its own allocations.
        // A coroutine frame is always `FrameKind::Function` (the
        // `debug_assert!` above), whatever `kind` was passed.
        if is_async || is_generator {
            let frame = CallFrame {
                kind: FrameKind::Function,
                ..frame
            };
            let (gen_id, wrapper) = self.create_coroutine(is_async, callee_id, frame);
            return match wrapper {
                Some(w) => {
                    super::natives_generator::make_async_coroutine_and_drive(self, gen_id, w)
                }
                None => Ok(JsValue::Object(gen_id)),
            };
        }
        self.frames.push(frame);

        let result = self.run();

        // On error, clean up the frame if it's still on the stack.
        // The inner run() may have left it if the throw was uncaught.
        if result.is_err()
            && self.frames.len() > entry_frames
            && self.frames.last().map(|f| f.base) == Some(base)
        {
            self.pop_frame();
        }

        result
    }

    /// Push a JS function call frame for the single dispatcher.
    ///
    /// Args are already on the stack. `cleanup_offset` is the number of
    /// extra slots below the args (1 for callee, 2 for receiver + callee).
    /// Does **not** call `run()` — the caller must `continue` the dispatch loop.
    ///
    /// Returns `Err` (without mutating the stack or frame state)
    /// when [`check_frame`](super::resource_limit::check_frame) refuses the
    /// frame, or when invoked in [`CallMode::Call`](super::value::CallMode::Call) mode on a class
    /// constructor — ECMA-262 §10.2.1 step 4 requires throwing a
    /// `TypeError` at the call boundary. Single chokepoint for this
    /// check so every Op::Call / Op::CallMethod / Vm::call entry
    /// path inherits the gate without per-site duplication
    /// (One-issue-one-way).
    pub(crate) fn push_js_call_frame(
        &mut self,
        callee: JsCalleeInfo,
        this_env: FrameThisEnv,
        argc: usize,
        cleanup_offset: usize,
        new_instance: Option<ObjectId>,
        mode: super::value::CallMode,
    ) -> Result<(), VmError> {
        let compiled = self.get_compiled(callee.func_id);
        // ECMA-262 §10.2.1 step 4 — class constructor in call mode is
        // a TypeError. Construct-mode entries (`do_new` /
        // `construct_synchronous`) pass [`CallMode::Construct`] and so
        // bypass this guard.
        if compiled.is_class_ctor && !mode.is_construct() {
            let name = self
                .strings
                .get_utf8(self.initial_function_name(callee.func_id));
            let msg = if name.is_empty() {
                "Class constructor cannot be invoked without 'new'".to_string()
            } else {
                format!("Class constructor {name} cannot be invoked without 'new'")
            };
            return Err(VmError::type_error(msg));
        }
        let local_count = compiled.local_count as usize;
        let param_count = compiled.param_count as usize;
        let needs_arguments = compiled.needs_arguments;
        let is_generator = compiled.is_generator;
        let is_async = compiled.is_async;
        let has_rest_param = compiled.has_rest_param;
        let module = compiled.module;
        // A coroutine's frame does not stay: the resume asks for it.
        if !(is_async || is_generator) {
            super::resource_limit::check_frame(self.frames.len(), self.stack.len())?;
        }
        let new_instance = if compiled.is_derived_ctor {
            None
        } else {
            new_instance
        };
        // Class-ctor frames carry `home_class = Some(closure_id)` so
        // `Op::SuperCall` ([C13] SuperCall) resolves the super class
        // via `home_class.[[Prototype]]`. Regular methods + non-class
        // functions get `None` (CE-minimal scope per D-17b §3.1(c)
        // — non-ctor super-property reads stay Step-9-deferred, defer
        // slot `#11-step9-class-extras`).
        let home_class: Option<ObjectId> = if compiled.is_class_ctor {
            Some(callee.callee_obj_id)
        } else {
            None
        };

        let base = self.stack.len() - argc;
        let cleanup_base = base - cleanup_offset;

        // Capture actual args before mutating the stack (only when needed).
        let actual_args = if needs_arguments {
            Some(self.stack[base..base + argc].to_vec())
        } else {
            None
        };

        // Snapshot rest-param contents BEFORE slot adjust: the resize below
        // may drop excess args (argc > local_count) or pad with Undefined
        // (argc < local_count), either of which would lose the actual rest
        // values. The packed Array is installed after the resize via the
        // rest_args_snapshot path below.
        let rest_args_snapshot: Option<Vec<JsValue>> = if has_rest_param && param_count > 0 {
            let rest_slot_idx = param_count - 1;
            Some(if argc > rest_slot_idx {
                self.stack[base + rest_slot_idx..base + argc].to_vec()
            } else {
                Vec::new()
            })
        } else {
            None
        };

        // Overwrite slots at positions `param_count..argc` with Undefined:
        // these positions are non-param locals in this function, so the
        // excess argument values captured above (in `actual_args`) get
        // discarded from the stack frame itself.
        let clear_end = argc.min(local_count);
        for i in param_count..clear_end {
            self.stack[base + i] = JsValue::Undefined;
        }

        // Adjust stack to exactly local_count slots.
        if argc > local_count {
            self.stack.truncate(base + local_count);
        } else {
            self.stack.resize(base + local_count, JsValue::Undefined);
        }

        let (tdz_bits, tdz_overflow) = CallFrame::tdz_init(local_count);

        let frame = CallFrame {
            func_id: callee.func_id,
            module,
            ip: 0,
            base,
            upvalue_ids: callee.upvalue_ids,
            local_upvalue_ids: Vec::new(),
            shared_upvalues: Vec::new(),
            this_env,
            exception_handlers: Vec::new(),
            tdz_bits,
            tdz_overflow,
            actual_args,
            cleanup_base,
            new_instance,
            mode,
            home_class,
            kind: FrameKind::Function,
            generator: None,
        };

        // Register the frame before the first allocation: the frame can be
        // the only holder of the receiver (`do_new`'s instance is a Rust
        // value until here), and `alloc_object` may collect.
        self.frames.push(frame);

        // Pack rest args into a fresh Array and install at slot
        // `param_count - 1`. Performed after the resize so the slot is
        // guaranteed to exist (local_count >= param_count by construction
        // in compile_nested_function / compile_arrow_function).
        if let Some(rest_vec) = rest_args_snapshot {
            let arr_id = self.create_array_object(rest_vec);
            let rest_slot_idx = param_count - 1;
            self.stack[base + rest_slot_idx] = JsValue::Object(arr_id);
        }

        // Async / generator: the coroutine owns the frame and the call
        // pushes its result in place of the callee (+ receiver) — see
        // `VmInner::create_coroutine`.  An async call returns its wrapper
        // Promise; a generator call returns the Generator without running
        // the body.
        if is_async || is_generator {
            let frame = self.frames.pop().expect("the frame pushed above");
            let (gen_id, wrapper) =
                self.create_coroutine(is_async, Some(callee.callee_obj_id), frame);
            let result = match wrapper {
                // `make_async_coroutine_and_drive` settles the wrapper Promise
                // on throw and returns Ok; any Err is an internal bug.
                // Fall back to undefined so the caller's stack shape
                // stays valid.
                Some(w) => {
                    super::natives_generator::make_async_coroutine_and_drive(self, gen_id, w)
                        .unwrap_or(JsValue::Undefined)
                }
                None => JsValue::Object(gen_id),
            };
            self.stack.push(result);
        }
        Ok(())
    }
}
