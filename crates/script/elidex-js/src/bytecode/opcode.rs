//! Bytecode opcodes for the elidex-js stack-based VM.
//!
//! Each opcode documents its stack effect as `[inputs -- outputs]` and
//! its operand encoding. All multi-byte operands are little-endian.

/// Bytecode instruction opcodes.
///
/// Operand notation:
/// - No suffix: zero operands (1-byte instruction)
/// - `u8`: one byte operand
/// - `u16`: two-byte operand (little-endian)
/// - `i32`: relative branch offset, `u32`: index, count or absolute handler position
/// - `Wide` prefix: reserved
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Op {
    // ── Stack manipulation ──────────────────────────────────────────
    /// `[ -- undefined]`
    PushUndefined = 0,
    /// `[ -- null]`
    PushNull,
    /// `[ -- true]`
    PushTrue,
    /// `[ -- false]`
    PushFalse,
    /// Operand: i8. `[ -- Number]`
    PushI8,
    /// Operand: u32 (constant index). `[ -- value]`
    PushConst,
    /// `[v -- v v]`
    Dup,
    /// `[v -- ]` Discard the top of the stack.
    ///
    /// A pure stack operation: it does **not** touch `completion_value`. Use
    /// [`Op::PopCompletion`] for the one discard whose value is observable.
    Pop,
    /// `[v -- ]` Discard the top of the stack and record it as the script's
    /// completion value.
    ///
    /// Emitted for an `ExpressionStatement` only — ECMA-262 §14.5.1 makes its
    /// expression's value the statement's completion, and §16.1.6 steps 13.a +
    /// 13.b.i + 17 / §19.2.1.1 steps 29.a + 30.a + 33 surface the script's or
    /// `eval`'s last such value (13.b.i / 30.a normalise an empty completion to
    /// `undefined`).
    /// The dispatch arm writes `completion_value` only from the entry frame and
    /// only when its kind is `FrameKind::Eval`.
    ///
    /// Splitting this out of [`Op::Pop`] is what keeps internal stack
    /// housekeeping — reference cleanup, hoisting stores, destructuring
    /// scratch — from writing a completion value it does not own: `var x = 5;`
    /// evaluated to `5` instead of `undefined` because the declaration's store
    /// discarded through the recording opcode.
    ///
    /// ⚠ This is the only site that records an **expression's** value, which is
    /// not the same as being the only legitimate writer. §14.2.2 threads
    /// completions through `UpdateEmpty` (AO §6.2.4.4), and several statements
    /// yield a *non-empty* `undefined` that must overwrite the accumulated value
    /// — §14.6.2 step 3 / step 5 for `if`, and likewise iteration, `switch`,
    /// labelled and `try` statements. The VM has no `UpdateEmpty` equivalent, so
    /// the register is sticky across them and `42; if (false) {}` yields `42`
    /// where the spec says `undefined`. Carved as
    /// `#11-vm-statement-completion-updateempty`, pinned by
    /// `statement_completion_is_sticky_known_divergence`.
    PopCompletion,
    /// `[a b -- b a]`
    Swap,
    /// Operand: u8 (count `n`). `[a1 … an v -- v]` Discard `n` slots from
    /// **beneath** the top, keeping the top.
    ///
    /// Emitted to drop a member target's reference slots when a logical
    /// assignment short-circuits: `obj[key] ??= v` keeps the old value and must
    /// leave the `[object key]` pair behind.
    ///
    /// One instruction for the whole cleanup: `Swap; Pop` repeated `n` times is
    /// an emulation of it, and interleaving a swap dance with the pops is how the
    /// short-circuit tail's stack effect went wrong twice before. `n` is the
    /// target's reference-slot count (0 identifier / 1 named member / 2 computed
    /// member), so the retained value ends up alone on the stack whatever shape
    /// the target had.
    PopUnder,

    // ── Local variable access ───────────────────────────────────────
    /// Operand: u16 (local index). `[ -- value]`
    GetLocal,
    /// Operand: u16 (local index). `[value -- value]`
    SetLocal,

    // ── Temporal Dead Zone ──────────────────────────────────────────
    /// Operand: u16 (local index). `[ -- ]` Throws ReferenceError if TDZ.
    CheckTdz,
    /// Operand: u16 (local index). `[ -- ]` Marks local as initialized.
    InitLocal,

    // ── Upvalue (closure) access ────────────────────────────────────
    /// Operand: u16 (upvalue index). `[ -- value]`
    GetUpvalue,
    /// Operand: u16 (upvalue index). `[value -- value]`
    SetUpvalue,

    // ── Global access ───────────────────────────────────────────────
    /// Operands: u32 (constant index for name), u32 (inline cache slot). `[ -- value]`
    GetGlobal,
    /// Operands: u32 (constant index for name), u32 (inline cache slot).
    /// `[value -- value]`
    SetGlobal,
    /// Operands: u32 (constant index for name), u32 (inline cache slot).
    /// `[ -- reference]`  Evaluate the left side of an assignment to a global
    /// name (ECMA-262 §9.4.2 ResolveBinding), before the value. It does not
    /// throw for a name that nothing binds. The reference is for the
    /// instruction that writes through it; no script can read it.
    ResolveGlobal,
    /// Operands: u32 (constant index for name), u32 (inline cache slot).
    /// `[reference value -- value]`  PutValue (§6.2.5.6) through what
    /// `ResolveGlobal` answered, with `[[Strict]]` true. The forms that
    /// LegacySemantics does not lower use it in code of either strictness.
    SetGlobalRef,
    /// Operand: u32 (constant index for name). `[value -- value]`  ECMA-262
    /// §9.1.1.4.4 InitializeBinding for a top-level `let`, `const` or `class`.
    /// It runs once for each declaration, so it has no inline cache.
    InitializeGlobalBinding,
    /// Operand: u32 (constant index of a `GlobalDeclarations`).
    /// `[function... -- ]`  ECMA-262 §16.1.7 GlobalDeclarationInstantiation;
    /// the function objects are in the order of the table's names.
    GlobalDeclarationInstantiation,

    // ── Property access ─────────────────────────────────────────────
    /// Operand: u32 (constant index for name), u32 (property IC index). `[object -- value]`
    GetProp,
    /// Operand: u32 (constant index for name), u32 (property IC index). `[object value -- value]`
    SetProp,
    /// `[object key -- value]`
    GetElem,
    /// `[object key -- object key' value]` Load through a computed member
    /// reference, keeping the reference for a following store.
    ///
    /// Emitted for compound and logical assignment to a computed member
    /// (`obj[key] += v`, `obj[key] ??= v`). Both read-modify-write ECMA-262
    /// §13.15.2 productions evaluate the LeftHandSideExpression **once** and
    /// reuse that reference for both `GetValue` and `PutValue`, so the operand
    /// expressions are not re-emitted — a side-effecting *key expression* runs
    /// once. The step indices are per-production: `LHS AssignmentOperator
    /// AssignmentExpression` is steps 1 / 3 / 9, while the logical forms
    /// (`&&=` `||=` `??=`) are steps 1 / 2 / 6.  (Simple `=` is not one of
    /// them: its production evaluates `leftRef` at step 1.a and `PutValue`s at
    /// step 1.e with no `GetValue`, so it needs no reference-preserving opcode.)
    ///
    /// `key'` is the **converted** key: §6.2.5.5 GetValue step 3.c.i writes
    /// `ToPropertyKey`'s result back into the Reference Record, so a later
    /// `PutValue` through the same reference does not re-run user
    /// `toString`/`@@toPrimitive`. Emitting the conversion here rather than at a
    /// separate site also preserves step 3.a's ordering — base coercion throws
    /// before the key is converted (`null[k] += 1` must be a `TypeError` even
    /// when `k.toString()` also throws).
    GetElemRef,
    /// `[object key value -- value]`
    SetElem,
    /// Operand: u32 (constant index). `[object -- bool]`
    DeleteProp,
    /// `[object key -- bool]`
    DeleteElem,
    /// `[object name -- value]`  PrivateGet (ECMA-262 §7.3.30); `name` is the
    /// cell of a private name.
    GetPrivate,
    /// `[object name value -- value]`  PrivateSet (ECMA-262 §7.3.31).
    SetPrivate,
    /// `[object name -- bool]`  `#x in object` (ECMA-262 §13.10.1).
    PrivateIn,
    /// Operand: u32 (constant index for name). `[ -- value]`
    GetSuperProp,
    /// Operand: u32 (constant index for name). `[value -- value]`
    SetSuperProp,
    /// `[key -- value]`
    GetSuperElem,

    // ── Arithmetic ──────────────────────────────────────────────────
    /// `[a b -- a+b]`
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Exp,

    // ── Bitwise ─────────────────────────────────────────────────────
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    UShr,

    // ── Comparison ──────────────────────────────────────────────────
    Eq,
    NotEq,
    StrictEq,
    StrictNotEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Instanceof,
    In,

    // ── Unary ───────────────────────────────────────────────────────
    /// `[a -- -a]`
    Neg,
    /// `[a -- +a]` (ToNumber)
    Pos,
    /// `[a -- !a]`
    Not,
    /// `[a -- ~a]`
    BitNot,
    /// `[a -- string]`
    TypeOf,
    /// Operand: u32 (constant index for name). `[ -- string]`
    /// Does NOT throw on unresolved globals.
    TypeOfGlobal,
    /// `[a -- undefined]`
    Void,

    // ── Update ──────────────────────────────────────────────────────
    /// Operand: u16 (local index), u8 (0=postfix, 1=prefix). `[ -- value]`
    IncLocal,
    DecLocal,
    /// Operands: u32 (name constant), u32 (inline cache slot), u8 (prefix
    /// flag). `[ -- value]`
    IncGlobal,
    DecGlobal,
    /// Operand: u32 (name constant), u8 (prefix flag). `[object -- value]`
    IncProp,
    DecProp,
    /// Operand: u8 (prefix flag). `[object key -- value]`
    IncElem,
    DecElem,

    // ── Control flow ────────────────────────────────────────────────
    /// Operand: i32 (relative offset). Unconditional jump.
    Jump,
    /// Operand: i32. `[cond -- ]` Jump if falsy (pops).
    JumpIfFalse,
    /// Operand: i32. `[cond -- ]` Jump if truthy (pops).
    JumpIfTrue,
    /// Operand: i32. `[val -- val]` Jump if nullish (does NOT pop).
    JumpIfNullish,
    /// Operand: i32. `[val -- val]` Jump if NOT nullish (does NOT pop).
    JumpIfNotNullish,

    // ── Function operations ─────────────────────────────────────────
    /// Operand: u8 (argc), u32 (call IC index). `[callee arg0..argN -- result]`
    Call,
    /// Operand: u8 (argc), u32 (call IC index). `[receiver callee arg0..argN -- result]`
    CallMethod,
    /// Operand: u8 (argc). `[constructor arg0..argN -- instance]`
    New,
    /// `[callee args_array -- result]`
    CallSpread,
    /// `[receiver callee args_array -- result]`
    CallMethodSpread,
    /// `[constructor args_array -- instance]`
    NewSpread,
    /// `[value -- ]` Return TOS from function.
    Return,
    /// `[ -- ]` Return undefined from function.
    ReturnUndefined,
    /// `[ -- this]`
    PushThis,
    /// Operand: u32 (constant index → CompiledFunction). `[ -- closure]`
    /// Followed by N upvalue descriptors.
    Closure,

    // ── Object/Array creation ───────────────────────────────────────
    /// `[ -- obj]`
    CreateObject,
    /// Operand: u32 (constant index for name). `[object value -- object]`
    DefineProperty,
    /// `[object key value -- object]`
    DefineComputedProperty,
    /// Like DefineComputedProperty but non-enumerable (for class methods). `[object key value -- object]`
    DefineComputedMethod,
    /// Operand: u32 (constant index for name), u8 (flags: bit 0 = enumerable).
    /// `[object closure -- object]`
    DefineGetter,
    /// Operand: u32 (constant index for name), u8 (flags: bit 0 = enumerable).
    /// `[object closure -- object]`
    DefineSetter,
    /// Computed-key getter: `[object key closure -- object]`. Operand: u8 (bit 0 = enumerable).
    DefineComputedGetter,
    /// Computed-key setter: `[object key closure -- object]`. Operand: u8 (bit 0 = enumerable).
    DefineComputedSetter,
    /// §7.1.21 ToPropertyKey. `[value -- string_or_symbol]`.
    ToPropertyKey,
    /// §10.2.9 SetFunctionName with no prefix, for NamedEvaluation (§8.4.5)
    /// of an anonymous function or class: names `fn` after the property key
    /// `key` beneath it. `[key fn -- key fn]`.
    SetFunctionName,
    /// Operand: u16 excluded key count. `[object source keys... -- object]`
    SpreadObject,
    /// `[ -- array]`
    CreateArray,
    /// `[array value -- array]`
    ArrayPush,
    /// `[array iterable -- array]`
    ArraySpread,
    /// `[array -- array]`
    ArrayHole,

    // ── Template literals ───────────────────────────────────────────
    /// Operand: u32 (count). `[s0..sN -- result]`
    TemplateConcat,
    /// Operand: u8 (expr count). `[tag template_obj e0..eN -- result]`
    TaggedTemplate,

    // ── Destructuring ───────────────────────────────────────────────
    /// `[iterable -- record]`
    GetIterator,
    /// `[record -- value]` on completion. Suspends with the record on the stack.
    YieldStar,
    /// `[record -- record value done]`
    IteratorNext,
    /// IteratorStep: `next` without reading `value`, for an elision.
    /// `[record -- record]`
    IteratorSkip,
    /// Throws a TypeError for null and undefined. `[value -- value]`
    RequireObjectCoercible,
    /// `[record -- ]`
    IteratorClose,
    /// The close under a throw, which an active finally holds. `[record -- ]`
    IteratorCloseThrow,
    // Async iteration (§14.7.5.7). Await remains a separate suspension point.
    GetAsyncIterator,
    AsyncIteratorNext,
    UnpackAsyncStep,
    AsyncIteratorReturn,
    CheckIteratorReturn,

    /// Marks the record done, then collects what is left of its iterator.
    /// `[record -- record array]`
    IteratorRest,

    // ── Exception handling ──────────────────────────────────────────
    /// Operand: u32 catch PC, u32 finally PC (u32::MAX = absent).
    PushExceptionHandler,
    /// `[ -- ]`
    PopExceptionHandler,
    /// `[value -- ]`
    Throw,
    /// Operand: u32 (constant index of the message). `[ -- ]` Always throws a
    /// `TypeError` carrying that message; control never falls through.
    ///
    /// Used for reached immutable writes and scoped runtime rejections.
    ThrowTypeError,
    /// `[ -- exception]`
    PushException,
    /// Normal entry to a finally body. Abrupt entry supplies its own completion.
    BeginFinally,
    /// Resume the completion held by the innermost active finally.
    EndFinally,

    // ── Class operations ────────────────────────────────────────────
    /// Operand: u32 (constant index → class descriptor). `[super_or_undefined -- class]`
    CreateClass,
    /// Operand: u32 (name constant), u8 (flags: static|kind). `[class closure -- class]`
    DefineMethod,
    /// §7.3.6 CreateDataPropertyOrThrow (a field's definition, §7.3.32
    /// DefineField step 6.b). `[object key value -- object]`
    DefineField,
    /// Operand: u16 (N, the number of computed keys). Record a class's public
    /// instance fields on its constructor (ECMA-262 §15.7.14
    /// ClassDefinitionEvaluation step 30). `[ctor key1..keyN init -- ctor]`
    SetInstanceElements,
    /// Add the active class constructor's instance elements to its `this`
    /// (ECMA-262 §7.3.33 InitializeInstanceElements): the brand that
    /// `SetInstanceBrand` recorded, then the fields, by calling the function
    /// `SetInstanceElements` recorded.  Does nothing for a class without
    /// either. `[ -- undefined]`
    InitializeFields,
    /// Operand: u8 (argc). `[arg0..argN -- this]`
    ///
    /// `new.target` is NOT a stack operand — the dispatcher reads it
    /// from the active [`super::super::vm::frame::CallFrame::mode`]
    /// (a [`super::super::vm::value::CallMode::Construct`] variant
    /// carries the `new_target`; threaded through
    /// `construct_synchronous`); the super class is resolved via
    /// [`super::super::vm::frame::CallFrame::home_class`]'s
    /// `[[Prototype]]` per ECMA-262 §13.3.7.2 GetSuperConstructor.
    SuperCall,
    /// `[args_array -- this]`
    ///
    /// As [`Self::SuperCall`]: `new.target` / super constructor come
    /// from the call frame, not the operand stack.
    SuperCallSpread,
    /// `[child parent -- child]` Set `child.[[Prototype]] = parent`.
    /// `parent` must be Object or Null; otherwise throws TypeError.
    /// Used by class-chain setup (\[C16\] ClassDefinitionEvaluation
    /// constructorParent / protoParent wiring).
    SetPrototype,
    /// `[literal value -- literal]` Install an object or null prototype,
    /// ignoring other values (ECMA-262 §13.2.5.6 step 7).
    SetLiteralPrototype,
    /// `[value -- ]` Pop `value`; throw TypeError if it is not a
    /// constructor. Used by class-heritage validation (ECMA-262
    /// §15.7.14 ClassDefinitionEvaluation step 8.g) to reject
    /// `class B extends Symbol {}` / `class B extends BigInt {}` —
    /// callable natives that lack `[[Construct]]` — at definition
    /// time, before any prototype splice fires.
    AssertConstructor,

    /// Create the `arguments` object from the current frame's actual args. `[ -- arguments_obj]`
    CreateArguments,

    // ── Generator / Async ───────────────────────────────────────────
    /// `[value -- resumed_value]`
    Yield,
    /// `[promise -- resolved_value]`
    Await,

    // ── Misc ────────────────────────────────────────────────────────
    /// `[ -- new.target_or_undefined]`
    NewTarget,
    /// `[ -- import.meta_object]`; the one object of the running module
    /// (ECMA-262 §13.3.12.1).
    ImportMeta,
    /// `[specifier options -- promise]`; `options` is undefined when the
    /// call has one argument (ECMA-262 EvaluateImportCall).
    DynamicImport,
    /// No-op in production.
    Debugger,
    /// Operand: u16 (position in the module's slots). `[ -- value]`
    /// GetBindingValue of a module environment (ECMA-262 §9.1.1.5.1).  The
    /// module is that of the frame, for the two other instructions on a slot
    /// too; in a frame without one, each of the three is an internal error.
    GetModuleVar,
    /// Operand: u32 (jump table constant index). `[discriminant -- ]`
    SwitchJump,
    /// `[object -- for_in_iterator]`
    ForInIterator,
    /// `[for_in_iterator -- for_in_iterator key done]`
    ForInNext,
    /// `[value -- numeric]` ToNumeric followed by addition of a same-type unit.
    IncrementNumeric,
    /// `[value -- numeric]` ToNumeric followed by subtraction of a same-type unit.
    DecrementNumeric,
    /// Operand: u16 (local slot). `[ -- ]` Closes the frame's cell for the
    /// slot, if closures share one, and stops tracking it: a later capture
    /// gets a new cell.  The value and the TDZ state stay.
    CloseLocal,
    /// Operand: u16 (local slot). `[ -- ]` `CloseLocal`, then the slot is
    /// uninitialized again.  The value stays.
    FreshLocal,
    /// Next opcode uses 32-bit operands instead of 16-bit.
    Wide,
    /// `[value -- numeric]` ToNumeric.
    ToNumeric,
    /// Save the exception as the throw completion of an active finally, which
    /// `EndFinally` resumes with its script. The first instruction of a `catch`
    /// target that is not a page's `catch`. `[ -- ]`
    HoldException,
    /// Operand: u32 (constant index, the description). `[ -- name]`  A new
    /// private name (ECMA-262 §15.7.14 step 6).
    NewPrivateName,
    /// `[object name value -- object]`  PrivateFieldAdd (ECMA-262 §7.3.27).
    DefinePrivateField,
    /// `[object name -- object name value]`  A read that keeps the reference,
    /// for a write to it.
    GetPrivateRef,
    /// Operand: u8 (1 for prefix). `[object name -- numeric]`
    IncPrivate,
    /// Operand: u8 (1 for prefix). `[object name -- numeric]`
    DecPrivate,
    /// `[ctor brand -- ctor]`  Record on a class's constructor the brand that
    /// its instances get (ECMA-262 §15.7.14 ClassDefinitionEvaluation step
    /// 29).
    SetInstanceBrand,
    /// `[object brand -- object]`  PrivateMethodOrAccessorAdd (ECMA-262
    /// §7.3.28); `brand` is the name cell of a brand, one element for all the
    /// methods and accessors of a class and placement.
    AddPrivateBrand,
    /// Operand: u32 (constant index, the private name). `[object brand --
    /// object]`  TypeError unless the object has the brand (PrivateGet,
    /// ECMA-262 §7.3.30 steps 1-2).
    CheckPrivateBrand,
    /// Operand: u32 (constant index, the private name). `[object brand --
    /// object brand object]`  The same check, for a read before a write.
    CheckPrivateBrandRef,
    /// Operand: u32 (constant index, the private name). `[object brand value
    /// setter -- value]`  PrivateSet of an accessor (ECMA-262 §7.3.31).
    SetPrivateAccessor,
    /// Operand: u16 (position in the module's slots). `[value -- value]`
    /// SetMutableBinding (ECMA-262 §9.1.1.1.5) of a module slot, strict.
    SetModuleVar,
    /// Operand: u16 (position in the module's slots). `[value -- value]`
    /// InitializeBinding (ECMA-262 §9.1.1.1.4) of a module slot.
    InitModuleVar,
    /// Operands: u16 (position in the module's slots), u8 (prefix flag).
    /// `[ -- value]`
    IncModuleVar,
    DecModuleVar,
    /// Operands: u32 (constant index for name), u32 (inline cache slot).
    /// `[reference value -- value]`  PutValue (ECMA-262 §6.2.5.6) through what
    /// `ResolveGlobal` answered, for a reference that is not strict. An
    /// instruction of LegacySemantics, after every core one.
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    LegacySetGlobalRef,
}

/// How an op relates to the this-environment record
/// ([`Op::reads_this_environment`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThisEnvRead {
    /// The op reads the record (a GetThisEnvironment consumer).
    Reads,
    /// The op does not read it.
    No,
    /// `Op::Closure`: reads iff the child function its constant operand
    /// names observes the record.
    ByChildConstant,
}

// The first instruction of LegacySemantics follows the last core one, so a core
// instruction added without moving [`Op::LAST_CORE`] does not compile.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
const _: () = assert!(Op::LegacySetGlobalRef as u8 == Op::LAST_CORE as u8 + 1);

impl Op {
    /// The core instruction with the largest number, named here for every build.
    const LAST_CORE: Self = Self::DecModuleVar;
    /// The instruction with the largest number.
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    const LAST: Self = Self::LegacySetGlobalRef;
    #[cfg(not(all(feature = "engine", feature = "compat-webapi")))]
    const LAST: Self = Self::LAST_CORE;

    /// Decode a byte into an opcode, if valid.
    #[must_use]
    #[allow(unsafe_code)]
    pub fn from_byte(byte: u8) -> Option<Self> {
        if byte <= Self::LAST as u8 {
            // SAFETY: All values 0..=LAST are valid repr(u8) discriminants
            // with no gaps (enum variants are sequential from 0).
            Some(unsafe { std::mem::transmute::<u8, Self>(byte) })
        } else {
            None
        }
    }

    /// Encode as a single byte.
    #[must_use]
    pub fn to_byte(self) -> u8 {
        self as u8
    }

    /// Whether this op reads the active function's this-environment record
    /// (GetThisEnvironment), classified by the op's spec meaning, not by
    /// what its dispatch arm reads today.  Exhaustive with no wildcard arm,
    /// so a new op cannot be added unclassified; an op whose reading is
    /// uncertain is `Reads` (fail-safe: unknown -> capture).
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn reads_this_environment(self) -> ThisEnvRead {
        match self {
            // The GetThisEnvironment consumers: ResolveThisBinding (`this`),
            // GetNewTarget (`new.target`), SuperCall (steps 1 / 3 / 7:
            // GetNewTarget, GetSuperConstructor, the record step 9 binds),
            // and MakeSuperPropertyReference (`super.x` / `super[x]`; the
            // three stubs read nothing at dispatch today, but the spec
            // operation calls GetThisEnvironment; the stubs are slot
            // `#11-step9-class-extras`).  InitializeFields takes the record's
            // `this` and function (SuperCall steps 10 / 12).
            Self::PushThis
            | Self::NewTarget
            | Self::SuperCall
            | Self::SuperCallSpread
            | Self::GetSuperProp
            | Self::SetSuperProp
            | Self::GetSuperElem
            | Self::InitializeFields => ThisEnvRead::Reads,

            // Creates the child function its u32 constant names: reads iff
            // that child is an arrow that observes the record.
            Self::Closure => ThisEnvRead::ByChildConstant,

            Self::PushUndefined
            | Self::PushNull
            | Self::PushTrue
            | Self::PushFalse
            | Self::PushI8
            | Self::PushConst
            | Self::Dup
            | Self::Pop
            | Self::PopCompletion
            | Self::Swap
            | Self::PopUnder
            | Self::GetLocal
            | Self::SetLocal
            | Self::CheckTdz
            | Self::InitLocal
            | Self::GetUpvalue
            | Self::SetUpvalue
            | Self::GetGlobal
            | Self::SetGlobal
            | Self::ResolveGlobal
            | Self::SetGlobalRef
            | Self::InitializeGlobalBinding
            | Self::GlobalDeclarationInstantiation
            | Self::GetProp
            | Self::SetProp
            | Self::GetElem
            | Self::GetElemRef
            | Self::SetElem
            | Self::DeleteProp
            | Self::DeleteElem
            | Self::GetPrivate
            | Self::SetPrivate
            | Self::PrivateIn
            | Self::Add
            | Self::Sub
            | Self::Mul
            | Self::Div
            | Self::Mod
            | Self::Exp
            | Self::BitAnd
            | Self::BitOr
            | Self::BitXor
            | Self::Shl
            | Self::Shr
            | Self::UShr
            | Self::Eq
            | Self::NotEq
            | Self::StrictEq
            | Self::StrictNotEq
            | Self::Lt
            | Self::LtEq
            | Self::Gt
            | Self::GtEq
            | Self::Instanceof
            | Self::In
            | Self::Neg
            | Self::Pos
            | Self::Not
            | Self::BitNot
            | Self::TypeOf
            | Self::TypeOfGlobal
            | Self::Void
            | Self::IncLocal
            | Self::DecLocal
            | Self::IncGlobal
            | Self::DecGlobal
            | Self::IncProp
            | Self::DecProp
            | Self::IncElem
            | Self::DecElem
            | Self::Jump
            | Self::JumpIfFalse
            | Self::JumpIfTrue
            | Self::JumpIfNullish
            | Self::JumpIfNotNullish
            | Self::Call
            | Self::CallMethod
            | Self::New
            | Self::CallSpread
            | Self::CallMethodSpread
            | Self::NewSpread
            | Self::Return
            | Self::ReturnUndefined
            | Self::CreateObject
            | Self::DefineProperty
            | Self::DefineComputedProperty
            | Self::DefineComputedMethod
            | Self::DefineGetter
            | Self::DefineSetter
            | Self::DefineComputedGetter
            | Self::DefineComputedSetter
            | Self::ToPropertyKey
            | Self::SetFunctionName
            | Self::SpreadObject
            | Self::CreateArray
            | Self::ArrayPush
            | Self::ArraySpread
            | Self::ArrayHole
            | Self::TemplateConcat
            | Self::TaggedTemplate
            | Self::GetIterator
            | Self::YieldStar
            | Self::IteratorNext
            | Self::IteratorSkip
            | Self::RequireObjectCoercible
            | Self::IteratorClose
            | Self::IteratorCloseThrow
            | Self::GetAsyncIterator
            | Self::AsyncIteratorNext
            | Self::UnpackAsyncStep
            | Self::AsyncIteratorReturn
            | Self::CheckIteratorReturn
            | Self::IteratorRest
            | Self::PushExceptionHandler
            | Self::PopExceptionHandler
            | Self::Throw
            | Self::ThrowTypeError
            | Self::PushException
            | Self::BeginFinally
            | Self::EndFinally
            | Self::CreateClass
            | Self::DefineMethod
            | Self::DefineField
            | Self::SetInstanceElements
            | Self::SetPrototype
            | Self::SetLiteralPrototype
            | Self::AssertConstructor
            | Self::CreateArguments
            | Self::Yield
            | Self::Await
            | Self::ImportMeta
            | Self::DynamicImport
            | Self::Debugger
            | Self::GetModuleVar
            | Self::SwitchJump
            | Self::ForInIterator
            | Self::ForInNext
            | Self::IncrementNumeric
            | Self::DecrementNumeric
            | Self::CloseLocal
            | Self::FreshLocal
            | Self::Wide
            | Self::ToNumeric
            | Self::HoldException
            | Self::NewPrivateName
            | Self::DefinePrivateField
            | Self::GetPrivateRef
            | Self::IncPrivate
            | Self::DecPrivate
            | Self::SetInstanceBrand
            | Self::AddPrivateBrand
            | Self::CheckPrivateBrand
            | Self::CheckPrivateBrandRef
            | Self::SetPrivateAccessor
            | Self::SetModuleVar
            | Self::InitModuleVar
            | Self::IncModuleVar
            | Self::DecModuleVar => ThisEnvRead::No,
            #[cfg(all(feature = "engine", feature = "compat-webapi"))]
            Self::LegacySetGlobalRef => ThisEnvRead::No,
        }
    }

    /// Number of operand bytes following this opcode (excluding Wide prefix).
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn operand_size(self) -> usize {
        match self {
            // Zero operands
            Self::PushUndefined
            | Self::PushNull
            | Self::PushTrue
            | Self::PushFalse
            | Self::Dup
            | Self::Pop
            | Self::PopCompletion
            | Self::Swap
            | Self::GetElem
            | Self::GetElemRef
            | Self::SetElem
            | Self::DeleteElem
            | Self::GetSuperElem
            | Self::Add
            | Self::Sub
            | Self::Mul
            | Self::Div
            | Self::Mod
            | Self::Exp
            | Self::BitAnd
            | Self::BitOr
            | Self::BitXor
            | Self::Shl
            | Self::Shr
            | Self::UShr
            | Self::Eq
            | Self::NotEq
            | Self::StrictEq
            | Self::StrictNotEq
            | Self::Lt
            | Self::LtEq
            | Self::Gt
            | Self::GtEq
            | Self::Instanceof
            | Self::In
            | Self::Neg
            | Self::Pos
            | Self::Not
            | Self::BitNot
            | Self::TypeOf
            | Self::Void
            | Self::Return
            | Self::ReturnUndefined
            | Self::PushThis
            | Self::CreateObject
            | Self::DefineComputedProperty
            | Self::DefineComputedMethod
            | Self::ToPropertyKey
            | Self::SetFunctionName
            | Self::DefineField
            | Self::CreateArray
            | Self::ArrayPush
            | Self::ArraySpread
            | Self::ArrayHole
            | Self::GetIterator
            | Self::YieldStar
            | Self::IteratorNext
            | Self::IteratorSkip
            | Self::RequireObjectCoercible
            | Self::IteratorClose
            | Self::IteratorCloseThrow
            | Self::GetAsyncIterator
            | Self::AsyncIteratorNext
            | Self::UnpackAsyncStep
            | Self::AsyncIteratorReturn
            | Self::CheckIteratorReturn
            | Self::IteratorRest
            | Self::PopExceptionHandler
            | Self::Throw
            | Self::PushException
            | Self::BeginFinally
            | Self::EndFinally
            | Self::Yield
            | Self::Await
            | Self::NewTarget
            | Self::ImportMeta
            | Self::DynamicImport
            | Self::Debugger
            | Self::CallSpread
            | Self::CallMethodSpread
            | Self::NewSpread
            | Self::SuperCallSpread
            | Self::ForInIterator
            | Self::ForInNext
            | Self::CreateArguments
            | Self::InitializeFields
            | Self::SetPrototype
            | Self::SetLiteralPrototype
            | Self::AssertConstructor
            | Self::IncrementNumeric
            | Self::DecrementNumeric
            | Self::Wide
            | Self::ToNumeric
            | Self::HoldException
            | Self::GetPrivate
            | Self::SetPrivate
            | Self::PrivateIn
            | Self::DefinePrivateField
            | Self::GetPrivateRef
            | Self::SetInstanceBrand
            | Self::AddPrivateBrand => 0,

            // 1-byte operand (u8 or i8)
            Self::PushI8
            | Self::DefineComputedGetter
            | Self::DefineComputedSetter
            | Self::PopUnder
            | Self::New
            | Self::SuperCall
            | Self::TaggedTemplate
            | Self::IncElem
            | Self::DecElem
            | Self::IncPrivate
            | Self::DecPrivate => 1,

            // 2-byte operand (u16)
            Self::SpreadObject
            | Self::GetLocal
            | Self::SetLocal
            | Self::CheckTdz
            | Self::InitLocal
            | Self::GetUpvalue
            | Self::SetUpvalue
            | Self::GetModuleVar
            | Self::SetModuleVar
            | Self::InitModuleVar
            | Self::SetInstanceElements
            | Self::CloseLocal
            | Self::FreshLocal => 2,
            Self::IncLocal | Self::DecLocal | Self::IncModuleVar | Self::DecModuleVar => 3,
            Self::PushConst
            | Self::InitializeGlobalBinding
            | Self::GlobalDeclarationInstantiation
            | Self::DeleteProp
            | Self::NewPrivateName
            | Self::CheckPrivateBrand
            | Self::CheckPrivateBrandRef
            | Self::SetPrivateAccessor
            | Self::GetSuperProp
            | Self::SetSuperProp
            | Self::TypeOfGlobal
            | Self::Closure
            | Self::DefineProperty
            | Self::TemplateConcat
            | Self::CreateClass
            | Self::ThrowTypeError
            | Self::SwitchJump
            | Self::Jump
            | Self::JumpIfFalse
            | Self::JumpIfTrue
            | Self::JumpIfNullish
            | Self::JumpIfNotNullish => 4,
            Self::Call
            | Self::CallMethod
            | Self::IncProp
            | Self::DecProp
            | Self::DefineMethod
            | Self::DefineGetter
            | Self::DefineSetter => 5,
            Self::GetGlobal
            | Self::SetGlobal
            | Self::ResolveGlobal
            | Self::SetGlobalRef
            | Self::GetProp
            | Self::SetProp
            | Self::PushExceptionHandler => 8,
            #[cfg(all(feature = "engine", feature = "compat-webapi"))]
            Self::LegacySetGlobalRef => 8,
            Self::IncGlobal | Self::DecGlobal => 9,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        for byte in 0..=Op::LAST as u8 {
            let op = Op::from_byte(byte).unwrap();
            assert_eq!(op.to_byte(), byte);
        }
    }

    #[test]
    fn invalid_byte() {
        assert!(Op::from_byte(255).is_none());
    }

    #[test]
    fn push_undefined_is_zero() {
        assert_eq!(Op::PushUndefined as u8, 0);
    }
}
