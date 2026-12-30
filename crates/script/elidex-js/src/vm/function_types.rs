//! Types of functions and calls.
//!
//! Split from `value.rs`, which re-exports everything here, so
//! `vm::value::X` paths resolve to these types.

use std::sync::Arc;

use super::frame::ThisEnvId;
use super::value::{FuncId, JsValue, ObjectId, StringId, UpvalueId, VmError};

/// A compiled JS function with captured upvalues.
pub struct FunctionObject {
    /// Index into `Vm::compiled_functions`.
    pub func_id: FuncId,
    /// Captured upvalue handles (shared via `Arc` to avoid clone overhead).
    pub upvalue_ids: Arc<[UpvalueId]>,
    /// How `this` is resolved.
    pub this_mode: ThisMode,
    /// For an arrow that observes the this-environment (the compiler's
    /// `CompiledFunction::observes_this_environment`): the handle of the
    /// enclosing function's record, boxed at closure creation and shared
    /// with that frame.  `None` for every other function.
    pub this_env: Option<ThisEnvId>,
    /// A class constructor's public instance fields; `None` if it has none.
    pub(crate) instance_elements: Option<Box<super::instance_elements::InstanceElements>>,
}

/// How `this` is bound for a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThisMode {
    /// Arrow function: inherits `this` from enclosing scope.
    Lexical,
    /// Every other function: `this` is exactly what was passed, as in strict
    /// code.  A function that is not strict is the same here, until
    /// `#11-vm-legacy-this-coercion`.
    Strict,
}

/// How the active call frame was invoked: `[[Call]]` mode (plain
/// `F(...)`) or `[[Construct]]` mode (`new F(...)`), with `new.target`
/// carried inside the `Construct` variant per ECMA-262 §10.2.2 step 4
/// (`[[Construct]]` threads `newTarget` through `PrepareForOrdinaryCall`).
///
/// Single SoT for per-frame construct discipline: the `Construct`
/// variant's `new_target` field is the spec-level constructor function
/// (the outermost-invoked class on a `new` chain, propagated unchanged
/// through nested `super()` per §13.3.7.1 step 1). Encoding it inside
/// the enum makes the "construct iff new.target is set" invariant
/// type-level — `Call` cannot carry a new_target by construction.
///
/// Frame-level field on `CallFrame::mode`; mirrored on `NativeContext::mode`
/// (baked at the construct-time of the context via
/// `NativeContext::new_call` / `new_construct` helpers) so native
/// builtins observe the same construct/call discipline a JS callee
/// frame would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallMode {
    /// `[[Call]]` mode — invoked without `new`. `NewTarget` is
    /// undefined per §9.4.5 `GetNewTarget`.
    Call,
    /// `[[Construct]]` mode — invoked via `new F(...)` /
    /// `super(...)` / a native ctor branch. `new_target` is the
    /// outermost-invoked constructor (§10.2.2 step 4).
    Construct {
        /// The `new.target` value for this construct chain
        /// (§13.3.7.1 step 1 — propagated unchanged through nested
        /// `super()` invocations).
        new_target: ObjectId,
    },
}

impl CallMode {
    /// Returns `Some(new_target)` for `Construct`, `None` for `Call`.
    /// Matches the pre-CallMode `Option<ObjectId>` surface so callers
    /// that only need the new_target ObjectId stay terse.
    #[inline]
    pub fn new_target(self) -> Option<ObjectId> {
        match self {
            CallMode::Construct { new_target } => Some(new_target),
            CallMode::Call => None,
        }
    }

    /// Returns `true` when invoked via `[[Construct]]`.
    #[inline]
    pub fn is_construct(self) -> bool {
        matches!(self, CallMode::Construct { .. })
    }
}

/// Extracted callee info for JS function calls via the single dispatcher.
/// Produced by `extract_js_callee`, consumed by `push_js_call_frame`.
pub struct JsCalleeInfo {
    pub func_id: FuncId,
    pub upvalue_ids: Arc<[UpvalueId]>,
    pub this_mode: ThisMode,
    pub this_env: Option<ThisEnvId>,
    /// The closure JS object being invoked. Carried so
    /// `push_js_call_frame` can derive `CallFrame::home_class` from
    /// the closure's `is_class_ctor` flag without an extra trailing
    /// parameter at every call site (D-17b §3.1(c) home_class
    /// threading).
    pub callee_obj_id: ObjectId,
}

/// Which call modes a native function accepts.  Three-valued
/// discriminator replacing the older `constructable: bool` — the new
/// `ConstructorOnly` variant captures the WebIDL `[Constructor]`-only
/// mandate (NewTarget-required) that the bool form could not express,
/// which is what allowed the 67 per-body `if !ctx.is_construct()`
/// guards to drift independently before this refactor.
///
/// * [`CallShape::Ordinary`] — both `[[Call]]` and `[[Construct]]` are
///   accepted (ECMA-262 §10.3 built-in functions; `Array`, `Object`,
///   `Error`, etc.).
/// * [`CallShape::CallableOnly`] — VM admission rejects construction with a
///   VM-defined TypeError message. VM defect (#11-vm-symbol-bigint-class-heritage):
///   this shape also covers
///   `Symbol` and `BigInt`. Both have `[[Construct]]` (§10.3), so
///   `IsConstructor` (§7.2.4) returns true and both are valid class heritage.
///   Their constructor bodies throw for a defined NewTarget (§20.4.1.1
///   and §21.2.1.1, step 1).
/// * [`CallShape::ConstructorOnly`] — `[[Construct]]` only; `[[Call]]`
///   throws TypeError per the WebIDL §3.7.1 (Interface object) creation
///   algorithm step 1.2 ("If NewTarget is undefined, then throw a
///   TypeError").  Every Interface-object ctor that DOES declare a
///   constructor operation, plus the core-VM Promise ctor (ECMA-262
///   §27.5.3.1 step 1).
/// * [`CallShape::IllegalConstructor`] — has `[[Call]]` and
///   `[[Construct]]` (so `IsConstructor` (§7.2.4) is true and it is valid
///   class heritage); BOTH throw TypeError per the WebIDL §3.7.1
///   (Interface object) creation algorithm step 1.1 ("If I was not
///   declared with a constructor operation, then throw a TypeError" — the prose adds
///   "Interface objects whose interfaces are not declared with a
///   constructor operation will throw when called, both as a function
///   and as a constructor").  Interface objects exposed for
///   `instanceof` / prototype-chain identity but never user-
///   constructible: `Crypto`, `SubtleCrypto`, `Storage`, `Selection`,
///   `TreeWalker`, `NodeIterator`, `CustomElementRegistry`,
///   `ReadableStreamDefaultController`, `BeforeUnloadEvent`,
///   `FileList`, `DOMStringList`, `TouchList`, `DataTransferItem(List)`,
///   `CanvasRenderingContext2D`, `OffscreenCanvasRenderingContext2D`,
///   `AbortSignal` (no `constructor()` in its WebIDL — instances come
///   from `new AbortController().signal` / the static `AbortSignal.abort`
///   / `.timeout` / `.any` factories).
///   `CallableOnly` permits `[[Call]]`. On construction, VM constructor admission
///   produces the diagnostic `"<name> is not a constructor"`. The WebIDL gate
///   throws in *both* modes with the WebIDL "Illegal constructor"
///   message.  The thrown text is not spec-prescribed (§3.7.1 mandates
///   only "throw a TypeError"); the wording matches Chrome's WebIDL
///   surface.
///
/// Deliberately NOT `Default`-derived — every `NativeFunction` literal
/// site must spell out its `shape:` explicitly so an accidental
/// `..Default::default()` cannot silently fall back to a more
/// permissive variant and bypass the dispatch gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallShape {
    Ordinary,
    CallableOnly,
    ConstructorOnly,
    IllegalConstructor,
}

/// The single, shared `func` body for every [`CallShape::IllegalConstructor`]
/// native (a WebIDL interface object that declares no constructor operation).
///
/// Both gate chokepoints — `VmInner::admit_construct`
/// (`vm/construct_admission.rs`, `[[Construct]]`) and `call_dispatch`
/// (`[[Call]]`) — reject an `IllegalConstructor` native via
/// [`VmError::illegal_constructor`] (keyed on the function's own
/// [`NativeFunction::name`]) *before* its `func` is ever read, so this body
/// is unreachable. A native function's identity is its [`ObjectId`], not its
/// `func` pointer, so all 16 interface objects sharing one body is sound
/// (`Crypto !== Storage` still holds). One shared sentinel replaces what
/// would otherwise be 16 identical per-interface `unreachable!()` stubs —
/// the unification's true endpoint (see the regression trip-wire
/// `.claude/tools/native-ctor-guard-trip-wire.sh`).
#[cfg(feature = "engine")]
pub(crate) fn native_illegal_constructor_unreachable(
    _ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    unreachable!(
        "CallShape::IllegalConstructor gate throws in admit_construct / call_dispatch \
         before this body runs"
    )
}

/// A native function callable from JS.
///
/// The signature takes `&mut Vm` (via a wrapper in `interpreter_call.rs`) so that
/// native functions can allocate objects, intern strings, etc.
/// The `this` argument and positional args are passed as `JsValue`.
pub struct NativeFunction {
    pub name: StringId,
    pub func: fn(&mut NativeContext<'_>, JsValue, &[JsValue]) -> Result<JsValue, VmError>,
    /// Which call modes are accepted (see [`CallShape`]).  `[[Call]]` /
    /// `[[Construct]]` mismatches are detected and rejected at the
    /// `vm/interpreter_call.rs::call_dispatch` NativeFunction arm, so per-ctor
    /// bodies never need an entry-guard for the WebIDL §3.7.1 step 1.2
    /// mandate.
    pub shape: CallShape,
    /// Key bound to this native accessor (e.g. the handler-name SID for an
    /// event-handler IDL attribute). The native call path stages it into the
    /// VM (`active_bound_key`) so a single shared backend fn recovers which
    /// property it serves, instead of one monomorphized fn per property.
    /// `None` for ordinary natives. WebIDL §3.7.6 (Attributes).
    pub bound_key: Option<StringId>,
    /// Set on a getter that only answers one object of the realm: a read may
    /// take that answer without the call (`VmInner::call_getter`).
    #[cfg(feature = "engine")]
    pub(crate) realm_object: Option<super::host::window::RealmObject>,
}

/// Context passed to native functions, providing mutable access to the VM.
/// Defined here, implemented in `mod.rs`.
///
/// `mode` is baked at construction time (via `NativeContext::new_call`
/// or `NativeContext::new_construct` — both `pub(crate)`) so the
/// public `is_construct` / `new_target` reads do not depend on an
/// out-of-band side channel — the same construct discipline that
/// drives [`super::frame::CallFrame::mode`] is mirrored here for native builtins.
/// Sub-contexts spawned by callbacks default to [`CallMode::Call`]
/// (re-entrant native body lives in its own scope; the outer construct
/// context belongs to the entry frame the dispatcher set up).
pub struct NativeContext<'a> {
    pub(crate) vm: &'a mut super::VmInner,
    pub(crate) mode: CallMode,
}

impl<'a> NativeContext<'a> {
    /// Build a `NativeContext` in `[[Call]]` mode — the default for
    /// re-entrant callbacks the dispatcher spawns inside a native body
    /// (the construct context belongs to the entry frame, not to a
    /// nested helper).
    ///
    /// **Pre-D-17b-r1 vs post-r1**: pre-r1 sub-contexts implicitly
    /// inherited the outer construct mode via `native_construct_stack.last()`
    /// top-of-stack read at observation time. Post-r1 this default is
    /// a deliberate semantic narrowing matching ECMA-262 §10.2.1 — a
    /// callback fired from inside a `[[Construct]]`-mode native body
    /// is itself a fresh `[[Call]]`, not `[[Construct]]`. Only the
    /// primary native-dispatch site (`call_dispatch`'s NativeFunction
    /// arm) bakes the outer mode via [`Self::new_construct`]; every
    /// other sub-context site (~70) uses this `Call` default.
    #[inline]
    pub(crate) fn new_call(vm: &'a mut super::VmInner) -> Self {
        Self {
            vm,
            mode: CallMode::Call,
        }
    }

    /// Build a `NativeContext` in `[[Construct]]` mode — used by the
    /// primary native-dispatch site when the outer `with_call_mode`
    /// boundary supplied `CallMode::Construct { new_target }`.
    #[inline]
    pub(crate) fn new_construct(vm: &'a mut super::VmInner, new_target: ObjectId) -> Self {
        Self {
            vm,
            mode: CallMode::Construct { new_target },
        }
    }
}
