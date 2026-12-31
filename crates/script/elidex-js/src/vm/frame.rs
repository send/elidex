//! Interpreter frame state: upvalues, call frames, frame kinds and
//! exception-handler entries.
//!
//! The state is created elsewhere: call frames are pushed in
//! `vm/interpreter_call.rs` (`call_internal`, `push_js_call_frame`; a
//! suspended generator frame is re-pushed in `vm/natives_generator.rs`),
//! and upvalues are allocated by `VmInner::alloc_upvalue` (`vm/shape_ops.rs`).
//!
//! The this-environment record (`ThisEnvironment`, its handle `ThisEnvId`,
//! the frame's view `FrameThisEnv`) is made here and only here: every
//! field is private to this module, and the one `impl VmInner` block below
//! holds its allocation (`box_this_environment`) and its accessors
//! (`docs/plans/2026-11-vm-native-construct-r-js.md` §1.3.1, §1.3.3).

use std::sync::Arc;

use super::coroutine_types::FrameCompletion;
use super::module::ModuleId;
use super::shape;
use super::value::{
    CallMode, FuncId, JsValue, Object, ObjectId, ObjectKind, PropertyStorage, UpvalueId, VmError,
};
use super::VmInner;

// ---------------------------------------------------------------------------
// Upvalue
// ---------------------------------------------------------------------------

/// An upvalue: a captured variable that may still be on the stack (Open)
/// or has been moved to the heap (Closed) when its frame was popped.
#[derive(Clone, Debug)]
pub struct Upvalue {
    pub state: UpvalueState,
}

/// Whether an upvalue refers to a live stack slot or a captured value.
#[derive(Clone, Debug)]
pub enum UpvalueState {
    /// The variable is still on the stack at `stack[frame_base + slot]`.
    Open { frame_base: usize, slot: u16 },
    /// The variable was captured when the frame was popped.
    Closed(JsValue),
}

// ---------------------------------------------------------------------------
// This-environment record
// ---------------------------------------------------------------------------

/// The non-lexical part of a Function Environment Record's
/// \[\[ThisBindingStatus\]\] together with its \[\[ThisValue\]\]
/// (ECMA-262 Function Environment Records, Table 17). Derived constructors
/// carry a pre-allocated receiver until super() initializes the binding.
/// GetThisBinding (§9.1.1.3.3 step 2) throws before that transition.
/// Arrows share the enclosing record, including while a parent is running.
#[derive(Clone, Copy)]
enum ThisBinding {
    /// The first SuperCall consumes the preallocation before entering the
    /// parent. None also covers a parent that threw before binding this.
    Uninitialized(Option<JsValue>),
    /// \[\[ThisBindingStatus\]\] is `initialized`; the value is \[\[ThisValue\]\].
    Initialized(JsValue),
}

/// The this-part of a Function Environment Record: the record
/// GetThisEnvironment lands on.  Held inline by a non-arrow call frame
/// until an arrow that observes it is created in that frame, then boxed
/// into an `ObjectKind::ThisEnvironment` cell shared by the frame and every
/// observing arrow (`VmInner::box_this_environment`).
///
/// The script / eval entry frame (`run_function`) holds one too, standing
/// in for the global or module this-binding (ECMA-262 Global / Module
/// Environment Records, which GetThisEnvironment also lands on): one record
/// type for every environment whose HasThisBinding is true is VM-defined.
///
/// Its field is private and the type has no `Clone`, `Default` or
/// constructor outside this module, so every record is made here.
pub struct ThisEnvironment {
    binding: ThisBinding,
}

impl ThisEnvironment {
    /// The value the collector traces from a boxed record (read only).
    pub(in crate::vm) fn traced_value(&self) -> Option<JsValue> {
        match &self.binding {
            ThisBinding::Initialized(v) => Some(*v),
            ThisBinding::Uninitialized(v) => *v,
        }
    }
}

/// Handle to a boxed this-environment record: the `ObjectId` of an
/// `ObjectKind::ThisEnvironment` object.  Built only by
/// `VmInner::box_this_environment` (the field is private to this module).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThisEnvId(ObjectId);

impl ThisEnvId {
    /// The handle's one way out, for the collector (`vm/gc/`) only.
    pub(in crate::vm) fn object_id(self) -> ObjectId {
        self.0
    }
}

/// Storage of a frame's this-environment (private: no code outside this
/// module builds or matches it).
enum FrameThisRepr {
    /// A non-arrow frame's own record, not observed by any arrow yet.
    Inline(ThisEnvironment),
    /// A boxed record: a non-arrow frame after an observing arrow was
    /// created in it, or an observing arrow's frame (its closure's handle).
    Cell(ThisEnvId),
    /// An arrow frame whose body has no op that reads the record (the
    /// compiler's emission rule): reading it is a VM invariant violation.
    Unobserved,
}

/// `CallFrame::this_env`: the record GetThisEnvironment reaches from this
/// frame.  Readers go through `VmInner::this_binding`; the collector
/// through `FrameThisEnv::gc_edge`.
pub struct FrameThisEnv(FrameThisRepr);

impl FrameThisEnv {
    /// A non-arrow frame bound at entry (OrdinaryCallBindThis, the
    /// pre-allocated receiver of a construct frame, or the script / eval
    /// entry frame's `this`, see `ThisEnvironment`): `Inline(initialized(v))`.
    pub(in crate::vm) fn bound(v: JsValue) -> Self {
        Self(FrameThisRepr::Inline(ThisEnvironment {
            binding: ThisBinding::Initialized(v),
        }))
    }

    /// ECMA-262 §10.2.2 step 6 skips OrdinaryCallBindThis for derived constructors.
    pub(super) fn for_construct(receiver: JsValue, derived: bool) -> Self {
        if derived {
            Self(FrameThisRepr::Inline(ThisEnvironment {
                binding: ThisBinding::Uninitialized(Some(receiver)),
            }))
        } else {
            Self::bound(receiver)
        }
    }

    /// An arrow frame: its closure's handle, or `Unobserved` when the
    /// arrow observes no this-environment (no handle).
    pub(in crate::vm) fn lexical(handle: Option<ThisEnvId>) -> Self {
        Self(handle.map_or(FrameThisRepr::Unobserved, FrameThisRepr::Cell))
    }

    /// The collector's classifier: what this frame keeps alive through
    /// its this-environment.
    pub(in crate::vm) fn gc_edge(&self) -> ThisEnvEdge {
        match &self.0 {
            FrameThisRepr::Inline(r) => r
                .traced_value()
                .map_or(ThisEnvEdge::Nothing, ThisEnvEdge::Value),
            FrameThisRepr::Cell(id) => ThisEnvEdge::Cell(*id),
            FrameThisRepr::Unobserved => ThisEnvEdge::Nothing,
        }
    }
}

/// What a frame's this-environment keeps alive ([`FrameThisEnv::gc_edge`]).
#[derive(Clone, Copy, Debug)]
pub(in crate::vm) enum ThisEnvEdge {
    /// An inline record's value.
    Value(JsValue),
    /// A boxed record (the cell object).
    Cell(ThisEnvId),
    /// Nothing (an unobserved arrow frame).
    Nothing,
}

impl VmInner {
    /// Box the current frame's this-environment for an arrow that observes
    /// it (called by `create_closure` only) and return the shared handle.
    ///
    /// `Inline(r)`: copy `r`'s value into a fresh record, allocate the cell,
    /// then set the frame to `Cell(id)`.  The frame stays `Inline` across
    /// the allocation (which may collect before it inserts), so it roots
    /// the value; nothing allocates between the insert and the frame
    /// write.  `Cell(id)`: reuse `id`.  `Unobserved` cannot occur: an arrow
    /// created in an arrow frame makes that frame's function observe the
    /// record too (the compiler's `ByChildConstant` propagation).
    pub(super) fn box_this_environment(&mut self) -> Result<ThisEnvId, VmError> {
        const UNOBSERVED: &str =
            "box_this_environment: an observing arrow created in an unobserved frame";
        let frame = self
            .frames
            .last()
            .ok_or_else(|| VmError::internal("box_this_environment: no frame"))?;
        let binding = match &frame.this_env.0 {
            FrameThisRepr::Cell(id) => return Ok(*id),
            FrameThisRepr::Unobserved => {
                debug_assert!(false, "{UNOBSERVED}");
                return Err(VmError::internal(UNOBSERVED));
            }
            FrameThisRepr::Inline(r) => r.binding,
        };
        // An arrow can invoke super even after its constructor has returned.
        let constructor = frame.home_class.zip(match frame.mode {
            CallMode::Construct { new_target } => Some(new_target),
            CallMode::Call => None,
        });
        let id = ThisEnvId(self.alloc_object(Object {
            kind: ObjectKind::ThisEnvironment(ThisEnvironment { binding }, constructor),
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: None,
            extensible: false,
        }));
        if let Some(frame) = self.frames.last_mut() {
            frame.this_env = FrameThisEnv(FrameThisRepr::Cell(id));
        }
        Ok(id)
    }

    /// GetThisBinding on the record `env` reaches.  Outer `Err`: a VM
    /// invariant violation (an unobserved arrow frame read, or a handle
    /// that names no record), not a spec exception; inner: GetThisBinding's
    /// own completion.  Takes the env, not a frame index, so it also reads
    /// a frame already popped.
    pub(super) fn this_binding(
        &self,
        env: &FrameThisEnv,
    ) -> Result<Result<JsValue, VmError>, VmError> {
        match self.binding_record(env)?.binding {
            ThisBinding::Initialized(v) => Ok(Ok(v)),
            ThisBinding::Uninitialized(_) => Ok(Err(VmError::reference_error(
                "Must call super() before accessing this",
            ))),
        }
    }

    /// Arrows get the constructor and new.target from their captured cell.
    pub(super) fn constructor_context(
        &self,
        frame: &CallFrame,
    ) -> Result<(ObjectId, ObjectId), VmError> {
        match &frame.this_env.0 {
            FrameThisRepr::Inline(_) => {
                let (Some(home), CallMode::Construct { new_target }) =
                    (frame.home_class, frame.mode)
                else {
                    return Err(VmError::syntax_error("'super' keyword unexpected here"));
                };
                Ok((home, new_target))
            }
            FrameThisRepr::Cell(id) => {
                let ObjectKind::ThisEnvironment(_, Some(context)) = &self.get_object(id.0).kind
                else {
                    return Err(VmError::syntax_error("'super' keyword unexpected here"));
                };
                Ok(*context)
            }
            FrameThisRepr::Unobserved => Err(VmError::internal("unobserved super call")),
        }
    }

    fn binding_record<'a>(&'a self, env: &'a FrameThisEnv) -> Result<&'a ThisEnvironment, VmError> {
        const UNOBSERVED: &str =
            "this_binding: read of an unobserved arrow frame's this-environment";
        let record = match &env.0 {
            FrameThisRepr::Inline(r) => r,
            FrameThisRepr::Cell(id) => self.this_environment_record(*id)?,
            FrameThisRepr::Unobserved => {
                debug_assert!(false, "{UNOBSERVED}");
                return Err(VmError::internal(UNOBSERVED));
            }
        };
        Ok(record)
    }

    fn binding_record_mut(&mut self, frame_idx: usize) -> Result<&mut ThisEnvironment, VmError> {
        if let FrameThisRepr::Cell(id) = self.frames[frame_idx].this_env.0 {
            return match &mut self.get_object_mut(id.0).kind {
                ObjectKind::ThisEnvironment(record, _) => Ok(record),
                _ => Err(VmError::internal(
                    "this-environment handle names no this-environment",
                )),
            };
        }
        let FrameThisRepr::Inline(record) = &mut self.frames[frame_idx].this_env.0 else {
            return Err(VmError::internal("unobserved super call"));
        };
        Ok(record)
    }

    /// ECMA-262 §13.3.7.1 step 6. A nested call must never see the
    /// receiver already handed to a running or previous constructor.
    pub(super) fn take_super_receiver(
        &mut self,
        frame_idx: usize,
    ) -> Result<Option<JsValue>, VmError> {
        Ok(match &mut self.binding_record_mut(frame_idx)?.binding {
            ThisBinding::Uninitialized(spare) => spare.take(),
            ThisBinding::Initialized(_) => None,
        })
    }

    /// ECMA-262 §9.1.1.3.1 BindThisValue, after the parent returned.
    pub(super) fn bind_this(&mut self, frame_idx: usize, v: JsValue) -> Result<(), VmError> {
        let record = self.binding_record_mut(frame_idx)?;
        if matches!(record.binding, ThisBinding::Initialized(_)) {
            return Err(VmError::reference_error(
                "Super constructor may only be called once",
            ));
        }
        record.binding = ThisBinding::Initialized(v);
        Ok(())
    }

    fn this_environment_record(&self, id: ThisEnvId) -> Result<&ThisEnvironment, VmError> {
        match &self.get_object(id.0).kind {
            ObjectKind::ThisEnvironment(r, _) => Ok(r),
            _ => Err(VmError::internal(
                "this-environment handle names no this-environment",
            )),
        }
    }
}

// ---------------------------------------------------------------------------
// CallFrame
// ---------------------------------------------------------------------------

/// Frame-level discriminator separating script/`eval` completion-value
/// semantics (ECMA-262 §16.1.6 ScriptEvaluation step 13.a + 13.b + 17 /
/// §19.2.1.1 PerformEval step 29.a + 30.a + 33) from function/ctor body
/// return semantics (§10.2.1 `[[Call]]` steps 8–10 / §10.2.2 `[[Construct]]`
/// steps 10–17, with the body completion modeled by §10.2.1.4
/// OrdinaryCallEvaluateBody + §15.2.3 EvaluateFunctionBody step 4
/// `ReturnCompletion(undefined)`).
///
/// Frames with `kind = Eval` write the last ExpressionStatement value to
/// `VmInner::completion_value` via the entry-gated `Op::PopCompletion` arm and
/// return that value on implicit fall-through; frames with
/// `kind = Function` never touch `completion_value` (Op::PopCompletion discards,
/// Op::ReturnUndefined returns literal Undefined). The type-level split
/// dissolves the pre-D-17b-r2 `is_class_ctor` carve-out and the
/// `CallFrame::saved_completion` save/restore plumbing.
///
/// Generators and async function bodies remain `Function` — their
/// machinery consumes the body's completion elsewhere (§27.8.3.1
/// GeneratorStart step 4.i-4.l / §27.10.5.2 AsyncBlockStart step
/// 1.f-1.h) and does not observe `completion_value`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameKind {
    /// Top-level script body or `eval` body — the entry-gated `Op::PopCompletion`
    /// captures the last ExpressionStatement value into
    /// `completion_value`, returned on implicit fall-through.
    Eval,
    /// Function / method / class-ctor / generator / async body —
    /// `completion_value` is invariant across the frame's run.
    Function,
}

/// A single call frame on the VM's call stack.
pub struct CallFrame {
    /// The compiled function being executed.
    pub func_id: FuncId,
    /// The module of that function: `Op::GetModuleVar` and the other
    /// instructions on a module slot act on its environment.
    pub(crate) module: Option<ModuleId>,
    /// Instruction pointer (byte offset into bytecode).
    pub ip: usize,
    /// Stack base: `stack[base..base+local_count]` are this frame's locals.
    pub base: usize,
    /// Upvalue handles for this invocation (shared via `Arc`).
    pub upvalue_ids: Arc<[UpvalueId]>,
    /// Open cells over this frame's local slots that no later capture
    /// shares (closed when the frame ends).  A shared cell is in
    /// `shared_upvalues` instead: each open cell is in one of the two.
    pub local_upvalue_ids: Vec<UpvalueId>,
    /// Open cells over this frame's local slots that later closures share,
    /// indexed by local slot (shorter than the frame's slots when the rest
    /// has none).  Closed when the frame ends, or by `close_local`.
    pub shared_upvalues: Vec<Option<UpvalueId>>,
    /// The this-environment record GetThisEnvironment reaches from this
    /// frame: inline for a non-arrow frame until an arrow observes it, a
    /// shared cell after that and for an observing arrow's frame (see
    /// [`FrameThisEnv`]).
    pub this_env: FrameThisEnv,
    /// Active exception handlers (try/catch/finally).
    pub exception_handlers: Vec<HandlerEntry>,
    /// Bit-packed TDZ tracking. Bit N set = slot N is uninitialized (in TDZ).
    /// Inline word covers slots 0–63 with no heap allocation.
    pub tdz_bits: u64,
    /// Extended TDZ bits for functions with > 64 locals.  An empty
    /// `Box<[u64]>` (no backing allocation) when local_count ≤ 64.
    pub tdz_overflow: Box<[u64]>,
    /// Actual arguments passed to this call (for `arguments` object creation).
    /// Only populated when the compiled function has a `CreateArguments` opcode,
    /// which takes the list before any script of the call runs.
    pub actual_args: Option<Vec<JsValue>>,
    /// Stack position to truncate to on return (accounts for callee/receiver
    /// slots below `base` that the caller left on the stack).
    pub cleanup_base: usize,
    /// Base receiver. Derived returns read the shared this-environment.
    pub new_instance: Option<ObjectId>,
    /// `[[Call]]` vs `[[Construct]]` discipline for this frame
    /// (ECMA-262 §10.2.1 / §10.2.2). Replaces the pre-D-17b-r1
    /// `new_target: Option<ObjectId>` field: encoding
    /// "construct iff new_target is set" inside [`CallMode::Construct`]'s
    /// data makes the invariant type-level. Propagated unchanged
    /// through nested `super()` invocations so `Op::NewTarget` always
    /// reads the outermost-invoked class (\[C13\] §13.3.7.1 step 1).
    /// Distinct from `new_instance`: `new_instance` is the
    /// pre-allocated receiver hint; `mode`'s `Construct.new_target`
    /// is the spec-level constructor function.
    pub mode: CallMode,
    /// Enclosing class for `super()` resolution (\[C13\] §13.3.7.2
    /// GetSuperConstructor — `super.[[Prototype]]` is the super
    /// class) and for its instance fields (`Op::InitializeFields`).
    /// Set on class-ctor frames only; `None` for ordinary
    /// function frames and non-ctor methods (CE-minimal scope per
    /// D-17b §3.4 — `Op::GetSuperProp` support is Step-9-deferred,
    /// defer slot `#11-step9-class-extras`). The CE-minimal contract is
    /// fail-closed-by-construction: a non-ctor method frame has
    /// `home_class = None`, so any future super-property reader
    /// trips a SyntaxError fallback rather than consuming wrong data.
    pub home_class: Option<ObjectId>,
    /// Frame-kind discriminator (Eval / Function); see [`FrameKind`].
    /// Drives the entry-frame `Op::PopCompletion` gate and `Op::ReturnUndefined`
    /// branch so script/`eval` completion-value semantics stay confined
    /// to `Eval` frames; the only `Eval` push site is the private
    /// `VmInner::run_function`, reached via the public `Vm::eval` /
    /// `Vm::run_script` host entry points. elidex-js core does not
    /// expose a JS-level `eval()` global (per design doc §14.1
    /// strict-only baseline at `docs/design/ja/14-script-engines-webapi.md`),
    /// so all `FrameKind::Eval` frames originate at the Rust-level
    /// host boundary; sloppy direct-eval is LegacySemantics compat-
    /// plugin territory and would not need its own `FrameKind`
    /// variant (same dispatch shape, plugin-level scope injection).
    pub kind: FrameKind,
    /// If set, this frame belongs to a generator; `Op::Yield` suspends
    /// into this generator object instead of completing normally.  `None`
    /// for ordinary (non-generator) frames.
    pub generator: Option<ObjectId>,
}

impl CallFrame {
    /// The ids of all the cells this frame tracks as open.
    pub(crate) fn open_upvalue_ids(&self) -> impl Iterator<Item = UpvalueId> + '_ {
        let shared = self.shared_upvalues.iter().flatten();
        self.local_upvalue_ids.iter().chain(shared).copied()
    }

    /// Initialize TDZ bits for `local_count` locals (all slots start in TDZ).
    pub fn tdz_init(local_count: usize) -> (u64, Box<[u64]>) {
        let bits = if local_count == 0 {
            0
        } else if local_count >= 64 {
            u64::MAX
        } else {
            (1u64 << local_count) - 1
        };
        let overflow = if local_count <= 64 {
            Box::default()
        } else {
            let overflow_bits = local_count - 64;
            let mut v = vec![u64::MAX; overflow_bits.div_ceil(64)];
            let remainder = overflow_bits % 64;
            if remainder != 0 {
                let last = v.len() - 1;
                v[last] = (1u64 << remainder) - 1;
            }
            v.into_boxed_slice()
        };
        (bits, overflow)
    }

    /// Check whether `slot` is in the temporal dead zone.
    #[inline]
    pub fn is_in_tdz(&self, slot: usize) -> bool {
        if slot < 64 {
            self.tdz_bits & (1u64 << slot) != 0
        } else {
            let adj = slot - 64;
            self.tdz_overflow
                .get(adj / 64)
                .is_some_and(|w| w & (1u64 << (adj % 64)) != 0)
        }
    }

    /// Set the TDZ flag for `slot` (mark as uninitialized).
    #[inline]
    pub fn set_tdz(&mut self, slot: usize) {
        if slot < 64 {
            self.tdz_bits |= 1u64 << slot;
        } else {
            let adj = slot - 64;
            if let Some(w) = self.tdz_overflow.get_mut(adj / 64) {
                *w |= 1u64 << (adj % 64);
            }
        }
    }

    /// Clear the TDZ flag for `slot` (mark as initialized).
    #[inline]
    pub fn clear_tdz(&mut self, slot: usize) {
        if slot < 64 {
            self.tdz_bits &= !(1u64 << slot);
        } else {
            let adj = slot - 64;
            if let Some(w) = self.tdz_overflow.get_mut(adj / 64) {
                *w &= !(1u64 << (adj % 64));
            }
        }
    }
}

/// A protected region becomes an active cleanup when its finally runs.
/// Both stay on the same unwind stack across yield and await.
#[derive(Clone, Debug)]
pub enum HandlerEntry {
    Protected {
        catch_ip: Option<u32>,
        finally_ip: Option<u32>,
        stack_depth: usize,
    },
    Finally(FrameCompletion),
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<HandlerEntry>() == 32);
