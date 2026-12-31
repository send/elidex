//! Compilation unit structures for the elidex-js bytecode.

use std::sync::Arc;

use crate::span::{SourceLocation, Span};
use crate::vm::module::ModuleId;
use crate::vm::value::StringId;

use super::source_map::SourceMap;

/// A compiled script — the top-level compilation unit of one. A module
/// compiles to a [`CompiledModule`](super::module::CompiledModule).
#[derive(Debug)]
pub struct CompiledScript {
    /// The top-level function (the script body).
    pub top_level: CompiledFunction,
    /// Original source text. A VM that registers the code keeps it for
    /// `Function.prototype.toString`, shared by all the script's functions.
    pub source: Arc<str>,
    /// Byte offsets of line starts in `source`, for line:column computation.
    pub line_starts: Vec<u32>,
}

impl CompiledScript {
    /// Compute source location from a byte offset.
    #[must_use]
    pub fn location(&self, offset: u32) -> SourceLocation {
        SourceLocation::from_offset(offset, &self.line_starts)
    }

    /// Build line_starts from source text.
    #[must_use]
    pub fn compute_line_starts(source: &str) -> Vec<u32> {
        let mut starts = vec![0];
        for (i, b) in source.bytes().enumerate() {
            if b == b'\n' {
                #[allow(clippy::cast_possible_truncation)]
                starts.push((i + 1) as u32);
            }
        }
        starts
    }
}

/// The name a function object is created with (ECMA-262 §10.2.9
/// `SetFunctionName`); empty for an unnamed function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FunctionName {
    /// As the compiler emits it.
    Source(Vec<u16>),
    /// Interned by the VM that registered the code.
    Interned(StringId),
}

impl Default for FunctionName {
    fn default() -> Self {
        Self::Source(Vec::new())
    }
}

/// A single compiled function (or script body, class initializer, eval).
///
/// Not `Clone`: once registered, its inline caches and `RegisteredFunction` ids
/// mean something only in the VM that ran it, so a copy could be registered in
/// another VM and write to the wrong global. The inline caches and the constant
/// pool are crate-private for the same reason.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct CompiledFunction {
    /// The bytecode instruction stream.
    pub bytecode: Vec<u8>,
    /// Constant pool for this function.
    pub(crate) constants: Vec<Constant>,
    /// Number of local variable slots (params + locals).
    pub local_count: u16,
    /// Number of parameters (not counting rest).
    pub param_count: u16,
    /// The `length` of the function object (ECMA-262 §15.1.5
    /// `ExpectedArgumentCount`).
    pub length: u16,
    /// Upvalue descriptors: how to capture each upvalue.
    pub upvalues: Vec<UpvalueDesc>,
    /// Source map: bytecode offset → source Span.
    pub source_map: SourceMap,
    /// The initial `name` of the function object.
    pub name: FunctionName,
    /// The module that the function is code of, from the registration of that
    /// module on. `None` for the code of a script.
    pub(crate) module: Option<ModuleId>,
    /// Where the function's source text is in its script's source (ECMA-262
    /// `[[SourceText]]`): empty for code that no script can get as a function.
    pub span: Span,
    /// Exception handler table (sorted by start offset).
    pub exception_handlers: Vec<ExceptionHandler>,
    /// Flags.
    pub is_async: bool,
    pub is_generator: bool,
    pub is_arrow: bool,
    pub is_strict: bool,
    /// Whether this function uses `arguments` (has `CreateArguments` opcode).
    pub needs_arguments: bool,
    /// Whether the last formal parameter is a rest parameter (`...args`).
    /// When true, `push_js_call_frame` packs incoming args beyond
    /// `param_count - 1` into a fresh Array stored in the rest slot.
    pub has_rest_param: bool,
    /// Whether this function is a class constructor (declared body
    /// or synthesized default — both base and derived). Frames whose
    /// callee carries this flag get `CallFrame::home_class` set to
    /// the closure's own `ObjectId`, so `Op::SuperCall` (\[C13\]
    /// SuperCall) and (future, defer slot `#11-step9-class-extras`)
    /// `Op::GetSuperProp` resolve the super
    /// class via `home_class.\[\[Prototype\]\]`. `false` for regular
    /// methods + non-class functions (CE-minimal scope, D-17b §3.1).
    pub is_class_ctor: bool,
    /// ECMA-262 §10.2.2 `[[ConstructorKind]]` for JS frame completion.
    pub is_derived_ctor: bool,
    /// Whether MakeConstructor (ECMA-262 §10.2.5) applies to the
    /// function object created from this code — step 1.c for an
    /// ECMAScript function, step 2.a for the synthesized default class
    /// constructor.  The compiler sets it from the creation path
    /// (`compiler::expr_function::FunctionCreation`); `IsConstructor`
    /// (§7.2.4) reads it for a JS function and nothing else.  Defaults
    /// to `false`, so code nobody classified is refused by `new` rather
    /// than silently constructed.
    pub has_construct: bool,
    /// Whether a closure created from this code observes the enclosing
    /// function's this-environment record: an arrow whose own bytecode
    /// contains an op that reads the record, directly or through an arrow
    /// child (`Op::reads_this_environment`, set at emission by
    /// `FunctionCompiler::push_op`).  `false` for every non-arrow function,
    /// which has its own record.  `create_closure` boxes the record for it.
    pub observes_this_environment: bool,
    /// Inline cache slots for property access (GetProp/SetProp) and the
    /// global names
    /// (GetGlobal/SetGlobal/ResolveGlobal/SetGlobalRef/LegacySetGlobalRef/
    /// IncGlobal/DecGlobal).
    /// Allocated by the compiler; populated at runtime.
    pub(crate) ic_slots: Vec<Option<crate::vm::ic::PropertyIC>>,
    /// Inline cache slots for call sites (Call/CallMethod).
    pub(crate) call_ic_slots: Vec<Option<crate::vm::ic::CallIC>>,
}

impl CompiledFunction {
    /// Create a new empty compiled function.
    #[must_use]
    pub fn new() -> Self {
        Self {
            bytecode: Vec::new(),
            constants: Vec::new(),
            local_count: 0,
            param_count: 0,
            length: 0,
            upvalues: Vec::new(),
            source_map: SourceMap::new(),
            name: FunctionName::default(),
            module: None,
            span: Span::empty(0),
            exception_handlers: Vec::new(),
            is_async: false,
            is_generator: false,
            is_arrow: false,
            is_strict: false,
            needs_arguments: false,
            has_rest_param: false,
            is_class_ctor: false,
            is_derived_ctor: false,
            has_construct: false,
            observes_this_environment: false,
            ic_slots: Vec::new(),
            call_ic_slots: Vec::new(),
        }
    }
}

impl Default for CompiledFunction {
    fn default() -> Self {
        Self::new()
    }
}

/// The names that a script declares in the global environment, for
/// `Op::GlobalDeclarationInstantiation`.
#[derive(Debug, Default)]
pub struct GlobalDeclarations {
    /// The names of funcsToInitialize, in its order (ECMA-262 §16.1.7 step 8):
    /// each name once, at the place of its last declaration.
    pub functions: Vec<Vec<u16>>,
    /// declaredVariableNames (step 10): each name once, in source order,
    /// without those of `functions`.
    pub vars: Vec<Vec<u16>>,
    /// LexicallyDeclaredNames (step 1) in source order, each with
    /// IsConstantDeclaration (step 15), which is true for `const` only.
    pub lexical: Vec<(Vec<u16>, bool)>,
}

/// Constant pool entry.
#[derive(Debug)]
pub enum Constant {
    /// f64 number literal.
    Number(f64),
    /// WTF-16 string value (identifier names, string literals).
    Wtf16(Vec<u16>),
    /// BigInt literal (string representation, parsed lazily by VM).
    BigInt(String),
    /// Nested compiled function (for closures, class methods), as the compiler
    /// emits it.  Registration replaces it with [`Self::RegisteredFunction`].
    Function(Box<CompiledFunction>),
    /// A nested function the VM has registered: every closure evaluated from
    /// this constant shares that one code.
    RegisteredFunction(crate::vm::value::FuncId),
    /// RegExp pattern + flags.
    RegExp { pattern: String, flags: String },
    /// Template object (cooked + raw arrays for tagged templates).
    TemplateObject {
        cooked: Vec<Option<Vec<u16>>>,
        raw: Vec<Vec<u16>>,
    },
    /// Operand of `Op::GlobalDeclarationInstantiation`.
    GlobalDeclarations(Box<GlobalDeclarations>),
}

/// Describes how an upvalue is captured.
#[derive(Debug, Clone, Copy)]
pub struct UpvalueDesc {
    /// If true, captures from the immediately enclosing function's locals.
    /// If false, captures from the enclosing function's upvalues (transitive).
    pub is_local: bool,
    /// Index into either the parent's locals or parent's upvalues.
    pub index: u16,
    /// Whether the slot holds one binding until the entry of its scope is
    /// closed (`CloseLocal` / `FreshLocal`), so that every closure made until
    /// then captures the same one.
    pub one_binding: bool,
}

/// Exception handler entry (try/catch/finally).
#[derive(Debug, Clone)]
pub struct ExceptionHandler {
    /// Bytecode range this handler covers `[start, end)`.
    pub start: u32,
    pub end: u32,
    /// Bytecode offset of catch block (`u32::MAX` if no catch).
    pub catch_offset: u32,
    /// Bytecode offset of finally block (`u32::MAX` if no finally).
    pub finally_offset: u32,
    /// Local slot for the catch parameter (if catch has a binding).
    pub catch_binding: Option<u16>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_starts() {
        let source = "hello\nworld\nfoo";
        let starts = CompiledScript::compute_line_starts(source);
        assert_eq!(starts, vec![0, 6, 12]);
    }

    #[test]
    fn location_first_line() {
        let script = CompiledScript {
            top_level: CompiledFunction::new(),
            source: "hello\nworld".into(),
            line_starts: vec![0, 6],
        };
        let loc = script.location(0);
        assert_eq!(loc.line, 1);
        assert_eq!(loc.column, 0);
        let loc = script.location(4);
        assert_eq!(loc.line, 1);
        assert_eq!(loc.column, 4);
    }

    #[test]
    fn location_second_line() {
        let script = CompiledScript {
            top_level: CompiledFunction::new(),
            source: "hello\nworld".into(),
            line_starts: vec![0, 6],
        };
        let loc = script.location(6);
        assert_eq!(loc.line, 2);
        assert_eq!(loc.column, 0);
        let loc = script.location(9);
        assert_eq!(loc.line, 2);
        assert_eq!(loc.column, 3);
    }

    #[test]
    fn compiled_function_default() {
        let f = CompiledFunction::new();
        assert!(f.bytecode.is_empty());
        assert!(f.constants.is_empty());
        assert_eq!(f.local_count, 0);
        assert!(!f.is_async);
    }

    #[test]
    fn upvalue_desc() {
        let uv = UpvalueDesc {
            is_local: true,
            index: 42,
            one_binding: true,
        };
        assert!(uv.is_local);
        assert_eq!(uv.index, 42);
    }
}
