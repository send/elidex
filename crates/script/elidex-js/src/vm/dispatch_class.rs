//! Class-related opcode handlers: `Op::SuperCall`, `Op::SuperCallSpread`,
//! `Op::NewTarget`, `Op::AssertConstructor`, plus the synchronous
//! `[[Construct]]` helper (`construct_synchronous`) used to invoke a
//! constructor via `super(...)`.
//!
//! Spec references via D-17b §0.5 citation table:
//! - \[C11\] ECMA-262 §10.2.2 `[[Construct]]` semantics — new_target
//!   parameter discipline drives the per-invocation NewTarget rather
//!   than a global flag.
//! - \[C13\] ECMA-262 §13.3.7.1 SuperCall evaluation — invokes the
//!   super constructor with the **outer execution context's
//!   NewTarget** unchanged (propagation invariant).
//! - \[C19\] ECMA-262 §13.3.8.1 ArgumentListEvaluation (spread variant)
//!   — `Op::SuperCallSpread` consumes a pre-built args array.

use super::construct_admission::ConstructEntry;
use super::value::{CallMode, JsValue, ObjectId, ObjectKind, VmError};
use super::VmInner;

impl VmInner {
    /// Read `new.target` from the topmost JS call frame (\[C11\]
    /// step 4 — propagated from the constructor that started the
    /// `new` chain). `Op::NewTarget` handler.
    ///
    /// Returns `JsValue::Object(new_target)` when inside a `new`
    /// invocation, else `JsValue::Undefined` (per ECMA-262 §9.4.5
    /// `GetNewTarget`, which reads the active Function Environment
    /// Record's `[[NewTarget]]` slot — §9.1.1.3).
    #[inline]
    pub(super) fn op_new_target(&mut self) {
        let frame_idx = self.frames.len() - 1;
        let val = match self.frames[frame_idx].mode {
            CallMode::Construct { new_target } => JsValue::Object(new_target),
            CallMode::Call => JsValue::Undefined,
        };
        self.stack.push(val);
    }

    /// `Op::AssertConstructor` — `[value -- ]`, the caller has popped `value`.
    pub(super) fn op_assert_constructor(&mut self, value: JsValue) -> Result<(), VmError> {
        // ECMA-262 §15.7.14 step 8
        // ClassDefinitionEvaluation: the heritage value
        // must be either `null` (step 8.f — protoParent
        // = null, ctorParent = %Function.prototype%)
        // or a constructor (step 8.g throws). Other values
        // (arrow functions, other primitives, ordinary objects)
        // throw TypeError at class-definition time. VM defect (#11-vm-symbol-bigint-class-heritage):
        // CallableOnly also rejects Symbol and BigInt as heritage.
        // Emitted by `compile_class` for the Expr arm
        // BEFORE the prototype splices; the splice phase
        // then runtime-branches on Null so the null path
        // matches `ClassHeritage::Null`.
        let ok = matches!(value, JsValue::Null)
            || matches!(value, JsValue::Object(id) if super::construct_admission::is_constructor(self, id));
        if !ok {
            return Err(VmError::type_error(
                "Class extends value is not a constructor or null",
            ));
        }
        Ok(())
    }

    /// `Op::SuperCall <argc>` — `super(...)` invocation in a derived
    /// class constructor body. Pops `argc` args from the stack,
    /// resolves the super class via `home_class.[[Prototype]]`
    /// (\[C13\] GetSuperConstructor), dispatches `[[Construct]]` with
    /// the outer frame's `new_target` propagated unchanged, and
    /// installs the returned object in the shared this-environment.
    pub(super) fn op_super_call(&mut self, argc: usize) -> Result<(), VmError> {
        let start = self
            .stack
            .len()
            .checked_sub(argc)
            .ok_or_else(|| VmError::internal("super call: stack underflow"))?;
        let values = self.stack.drain(start..).collect::<Vec<_>>();
        self.dispatch_super_inner(&values)
    }

    fn dispatch_super_inner(&mut self, args: &[JsValue]) -> Result<(), VmError> {
        let frame_idx = self.frames.len() - 1;
        let (home, new_target) = self.constructor_context(&self.frames[frame_idx])?;
        // GetSuperConstructor (ECMA-262 §13.3.7.2): home.[[Prototype]],
        // an Object or `null`.  The read does not refuse: SuperCall
        // Evaluation (§13.3.7.1) step 5's IsConstructor, `null` included,
        // is the admission's in `construct_synchronous`.
        let super_ctor = self
            .get_object(home)
            .prototype
            .map_or(JsValue::Null, JsValue::Object);
        let receiver = self
            .take_super_receiver(frame_idx)?
            .unwrap_or(JsValue::Undefined);
        let pre_alloc = match receiver {
            JsValue::Object(id) => Some(id),
            _ => None,
        };

        let result = self.construct_synchronous(
            super_ctor,
            ConstructEntry::Super,
            receiver,
            args,
            CallMode::Construct { new_target },
            pre_alloc,
        )?;

        // Update the shared record, including when an arrow called super().
        if matches!(result, JsValue::Object(_)) {
            self.bind_this(frame_idx, result)?;
        }

        self.stack.push(result);
        Ok(())
    }

    /// Unwrap a BoundFunction chain on `ctor_id` (ECMA-262 §10.4.1.2
    /// Bound Function Exotic Objects `[[Construct]]`). Returns the innermost
    /// non-bound callable's `ObjectId` plus the bound-args segments
    /// concatenated in innermost→outermost order, ready to splice in
    /// front of the user's call args.
    ///
    /// Returns `Err(RangeError)` when the chain exceeds
    /// [`super::MAX_BIND_CHAIN_DEPTH`]. The chain itself is acyclic
    /// by construction (each `BoundFunction::target` is captured at
    /// bind-time and cannot be mutated), but an attacker can build
    /// arbitrarily long chains.
    ///
    /// Shared SoT for `[[Construct]]` BoundFunction unwrapping: called
    /// by the construct admission [`Self::admit_construct`] — which
    /// both [`super::VmInner::do_new`] (the user-visible `new` path)
    /// and [`Self::construct_synchronous`] (the `super(...)` /
    /// invoke_upgrade path) call — and, through its target-only form
    /// [`Self::bound_chain_target`], by the predicate
    /// [`super::construct_admission::is_constructor`] and by the
    /// TypedArray resolver (`vm/host/typed_array_static.rs`), so the
    /// depth limit is applied by one piece of code. Keeping the logic
    /// in one place ensures
    /// `new BoundCtor()` and `class B extends BoundCtor { ... }` /
    /// `super()` behave consistently — D-17b R4 G4-4 fix for the
    /// divergence where `construct_synchronous` rejected BoundFunction
    /// outright.
    pub(crate) fn unwrap_bound_function_chain(
        &self,
        ctor_id: ObjectId,
        argc: usize,
    ) -> Result<(ObjectId, Vec<JsValue>), VmError> {
        let mut segments: Vec<&[JsValue]> = Vec::new();
        let target = self.walk_bound_chain(ctor_id, |bound_args| {
            if !bound_args.is_empty() {
                segments.push(bound_args);
            }
        })?;
        // Check the final length before allocating even the prefix vector.
        let combined = segments
            .iter()
            .try_fold(argc, |n, part| super::ops::checked_arg_count(n, part.len()))?;
        let total = combined - argc;
        let mut prepended: Vec<JsValue> = Vec::with_capacity(total);
        for seg in segments.iter().rev() {
            prepended.extend_from_slice(seg);
        }
        Ok((target, prepended))
    }

    /// Target-only form of [`Self::unwrap_bound_function_chain`]: the
    /// same walk and the same depth `RangeError`, without collecting the
    /// bound arguments (for callers that classify the target only).
    pub(crate) fn bound_chain_target(&self, ctor_id: ObjectId) -> Result<ObjectId, VmError> {
        self.walk_bound_chain(ctor_id, |_| {})
    }

    /// The one depth loop behind both forms: follows `BoundFunction`
    /// targets from `ctor_id` (outermost first, handing each link's
    /// `bound_args` to `visit`) and returns the first non-bound object.
    fn walk_bound_chain<'a>(
        &'a self,
        ctor_id: ObjectId,
        mut visit: impl FnMut(&'a [JsValue]),
    ) -> Result<ObjectId, VmError> {
        let mut id = ctor_id;
        for _ in 0..super::MAX_BIND_CHAIN_DEPTH {
            let ObjectKind::BoundFunction {
                target, bound_args, ..
            } = &self.get_object(id).kind
            else {
                break;
            };
            visit(bound_args);
            id = *target;
        }
        if matches!(self.get_object(id).kind, ObjectKind::BoundFunction { .. }) {
            return Err(VmError::range_error("Maximum bind chain depth exceeded"));
        }
        Ok(id)
    }

    /// Synchronous `[[Construct]]` dispatch (\[C11\]) used by
    /// `Op::SuperCall` / `Op::SuperCallSpread` and the custom-element
    /// upgrade.
    /// Threads `mode` through both the native-call path (via the
    /// outer `with_call_mode` boundary that bakes `NativeContext::mode`
    /// for the entry frame) and the JS-call path (via the
    /// `push_js_call_frame` `mode` arg → `CallFrame::mode`), then
    /// completes JS frames inside run before the receiver binding is lost.
    /// Only native constructors need the fallback here.
    ///
    /// Always invoked with [`CallMode::Construct`] in current callers
    /// (`dispatch_super_inner` and the custom-element upgrade; `do_new`
    /// pushes its JS frame inline and does not come here); the `mode`
    /// parameter keeps the signature symmetric with
    /// [`super::VmInner::push_js_call_frame`]; `Reflect.construct`
    /// (owned by `#11-vm-proxy-reflect`, slice-plan row 10a) consumes
    /// this helper.
    ///
    /// `callee` is admitted by [`Self::admit_construct`] before any
    /// callee effect, keyed by `entry`: `dispatch_super_inner` passes
    /// [`ConstructEntry::Super`] (its callee is GetSuperConstructor's
    /// result, possibly `null`), the custom-element upgrade passes
    /// [`ConstructEntry::New`] (HTML "upgrade an element" §4.13.5 step
    /// 11.3 "constructing C" reaches WebIDL "construct a callback
    /// function" §3.12, whose step 3 is IsConstructor; the entry key
    /// stays `New`).  The admission unwraps a
    /// BoundFunction (`class B extends A.bind(null) { ... super() ...
    /// }`) via [`Self::unwrap_bound_function_chain`], so the inner
    /// callable is dispatched with the chain's bound args prepended —
    /// the same as `do_new`.
    pub(crate) fn construct_synchronous(
        &mut self,
        callee: JsValue,
        entry: ConstructEntry,
        receiver: JsValue,
        args: &[JsValue],
        mode: CallMode,
        pre_alloc_instance: Option<ObjectId>,
    ) -> Result<JsValue, VmError> {
        // [[Construct]] precondition: the post-call substitution at
        // the tail of this function (Object-return-wins-else-pre-alloc)
        // is specific to construction and meaningless under
        // Call mode. Document the still-load-bearing precondition as
        // a type-level assert until a Call-mode caller is wired
        // intentionally (the signature accepts `CallMode` for symmetry
        // with `push_js_call_frame` per the docstring — current
        // callers all pass `Construct`).
        debug_assert!(
            mode.is_construct(),
            "construct_synchronous called with CallMode::Call; \
             post-call substitution would silently apply Construct semantics"
        );
        // SuperCall Evaluation (ECMA-262 §13.3.7.1) step 5 /
        // ClassDefinitionEvaluation (§15.7.14) step 14.a.iv.3:
        // IsConstructor, after the arguments (already evaluated into
        // `args`) and before any frame push or callee body.  The
        // admission owns every refusal and unwraps a bound chain.
        let (ctor_id, prepended) = self.admit_construct(callee, entry, args.len())?;
        // Bound Function Exotic Objects `[[Construct]]` (ECMA-262 §10.4.1.2
        // step 5): a newTarget that is the bound function being constructed
        // becomes its target.  One that is an inner bound function of the
        // callee's chain is not handled: nothing can pass it before
        // `Reflect.construct` exists (`#11-vm-proxy-reflect`).
        let mode = match mode {
            CallMode::Construct { new_target } if JsValue::Object(new_target) == callee => {
                CallMode::Construct {
                    new_target: ctor_id,
                }
            }
            other => other,
        };
        let mut allocation = self.push_stack_scope();
        let (receiver, pre_alloc_instance) =
            if pre_alloc_instance.is_none() && matches!(receiver, JsValue::Undefined) {
                // The receiver takes its prototype from new.target, which a
                // repeated SuperCall keeps (§13.3.7.1 step 6).
                let target = mode
                    .new_target()
                    .ok_or_else(|| VmError::internal("construct_synchronous: no new.target"))?;
                // Reading the prototype may run script after arguments were popped.
                allocation.stack.push(JsValue::Object(ctor_id));
                allocation.stack.extend_from_slice(&prepended);
                allocation.stack.extend_from_slice(args);
                let id = allocation.new_receiver(target)?;
                allocation.stack.push(JsValue::Object(id));
                (JsValue::Object(id), Some(id))
            } else {
                // An escaped arrow can consume the cell's last receiver root.
                allocation.stack.push(receiver);
                (receiver, pre_alloc_instance)
            };
        let combined_args: Vec<JsValue> = if prepended.is_empty() {
            args.to_vec()
        } else {
            let mut v = Vec::with_capacity(prepended.len() + args.len());
            v.extend_from_slice(&prepended);
            v.extend_from_slice(args);
            v
        };
        let args = combined_args.as_slice();

        // Admitted: a JS function with `[[Construct]]`, or a
        // constructable native.
        let is_js = matches!(
            &allocation.get_object(ctor_id).kind,
            ObjectKind::Function(_)
        );

        // Thread `mode` through both the JS and native dispatch
        // branches via the outer `with_call_mode` boundary
        // (D-17b-r1 §7.3): the JS branch threads `mode` into
        // `push_js_call_frame` so `CallFrame::mode` matches, and the
        // native branch threads it into `NativeContext::new_construct`
        // so the body's `ctx.is_construct()` / `ctx.new_target()` see
        // the right context. Single SoT for per-invocation construct
        // mode (replaces D-17b §7 `native_construct_stack`).
        let raw_result = allocation.with_call_mode(mode, |vm, mode| {
            if is_js {
                // JS construct: push frame + re-entrant `run()` until the
                // pushed frame returns. push_js_call_frame consumes
                // [callee, arg0..argN] from the stack (cleanup_offset=1),
                // matching `Op::Call`'s shape — so we lay it out then
                // hand off to the dispatcher. The `with_call_mode`
                // closure binds the catch_unwind boundary so a panic
                // during `run()` is caught and the frame/value stacks
                // are truncated back to the entry depth before
                // re-raise (D-17b-r1 R2 CRIT-1 fix).
                match vm.extract_js_callee(ctor_id) {
                    Some(callee) => {
                        vm.stack.push(JsValue::Object(ctor_id));
                        for &a in args {
                            vm.stack.push(a);
                        }
                        // Construct mode threads `mode` directly; the
                        // class-ctor-call-mode guard never fires when
                        // `mode = CallMode::Construct { .. }`.
                        let frames_before = vm.frames.len();
                        let env = super::frame::FrameThisEnv::for_construct(
                            receiver, vm.get_compiled(callee.func_id).is_derived_ctor);
                        vm.push_js_call_frame(
                            callee,
                            env,
                            args.len(),
                            1,
                            pre_alloc_instance,
                            mode,
                        )?;
                        // The re-entrant `run()` below executes until the
                        // frame just pushed returns, so a callee whose
                        // call returns without pushing one would run the
                        // caller's frame instead.  The admission refuses
                        // every such kind (generator / async kinds have
                        // no `[[Construct]]`); this guards against a
                        // later frameless kind, not a second check.
                        debug_assert_eq!(
                            vm.frames.len(),
                            frames_before + 1,
                            "construct_synchronous: admitted JS callee pushed no frame"
                        );
                        vm.run()
                    }
                    None => Err(VmError::internal(
                        "construct_synchronous: ObjectKind::Function lost between probe and dispatch",
                    )),
                }
            } else {
                // Native construct: dispatch directly inside the
                // boundary so the `NativeContext` built at
                // `call_dispatch` time bakes the outer `mode`.
                vm.call_dispatch(ctor_id, receiver, args, mode)
            }
        });

        let raw = raw_result?;
        let final_val = if is_js || matches!(raw, JsValue::Object(_)) {
            raw
        } else if let Some(id) = pre_alloc_instance {
            JsValue::Object(id)
        } else {
            raw
        };
        Ok(final_val)
    }
}
