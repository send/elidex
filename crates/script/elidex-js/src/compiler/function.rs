//! Per-function compilation state and bytecode emit helpers.

use std::hash::{BuildHasher, RandomState};

use hashbrown::{hash_table::Entry, HashTable};

use crate::arena::NodeId;
use crate::ast::{Program, Stmt};
use crate::bytecode::compiled::{
    CompiledFunction, Constant, ExceptionHandler, FunctionName, UpvalueDesc,
};
use crate::bytecode::control::{displacement, NO_HANDLER};
use crate::bytecode::opcode::{Op, ThisEnvRead};
use crate::bytecode::source_map::SourceMap;
use crate::scope::{BindingKind, ScopeAnalysis, ScopePart};
use crate::span::Span;

use super::expr_function::instantiate_functions;
use super::legacy::Lowering;
use super::resolve::FunctionScope;
use super::{CompileError, CompileErrorKind};

fn checked_length(len: usize) -> Result<u32, CompileError> {
    u32::try_from(len).map_err(|_| CompileError {
        kind: CompileErrorKind::ResourceLimit,
        message: "function bytecode exceeds the 32-bit PC range".into(),
    })
}

/// Only numbers and strings share constant slots. Compare exact bits and
/// code units, including signed zero, NaN payloads and lone surrogates.
#[derive(PartialEq, Eq, Hash)]
enum ConstantKey<'a> {
    Number(u64),
    String(&'a [u16]),
}

fn constant_key(value: &Constant) -> Option<ConstantKey<'_>> {
    match value {
        Constant::Number(n) => Some(ConstantKey::Number(n.to_bits())),
        Constant::Wtf16(units) => Some(ConstantKey::String(units)),
        _ => None,
    }
}

/// Per-function compilation state.
#[allow(clippy::struct_excessive_bools)]
pub struct FunctionCompiler {
    /// Bytecode being built.
    bytecode: Vec<u8>,
    /// Constant pool being built.
    constants: Vec<Constant>,
    /// Index into the append-only pool. Strings live only in the pool.
    constant_slots: HashTable<u32>,
    constant_hasher: RandomState,
    /// Source map entries.
    pub source_map: SourceMap,
    /// Exception handler entries.
    pub exception_handlers: Vec<ExceptionHandler>,
    pub(super) regions: Vec<super::exit::Region>,
    /// Function metadata.
    pub name: FunctionName,
    pub is_async: bool,
    pub is_generator: bool,
    pub is_arrow: bool,
    pub is_strict: bool,
    pub needs_arguments: bool,
    /// `true` for class constructor bodies — both user-written and
    /// synthesized default base / derived ctors (D-17b §3.1). Drives
    /// `CompiledFunction::is_class_ctor` so `push_js_call_frame` can
    /// thread `CallFrame::home_class` for `super()` resolution.
    pub is_class_ctor: bool,
    /// Reference to the function scope (local slot assignments).
    pub func_scope_idx: usize,
    /// Current lexical scope index for block-scope-aware resolution.
    /// Starts at the function's root scope; only `in_scope` changes it.
    pub current_scope_idx: usize,
    /// Number of property IC slots allocated so far.
    pub ic_slot_count: u32,
    /// Number of call IC slots allocated so far.
    pub call_ic_slot_count: u32,
    /// Whether an op emitted into this function reads the this-environment
    /// record, directly or through an arrow child (`push_op`).  Copied into
    /// `CompiledFunction::observes_this_environment` for arrows only.
    observes_this_environment: bool,
    /// What the compile lowers; a nested function takes its parent's.
    pub(super) lowering: Lowering,
}

impl FunctionCompiler {
    /// Create a new function compiler.
    ///
    /// `initial_scope_idx` is the scope index (in `ScopeAnalysis.scopes`) for
    /// the function's root scope. For the top-level script this is `0`.
    pub(super) fn new(
        func_scope_idx: usize,
        initial_scope_idx: usize,
        is_strict: bool,
        lowering: Lowering,
    ) -> Self {
        Self {
            bytecode: Vec::new(),
            constants: Vec::new(),
            constant_slots: HashTable::new(),
            constant_hasher: RandomState::new(),
            source_map: SourceMap::new(),
            exception_handlers: Vec::new(),
            regions: Vec::new(),
            name: FunctionName::default(),
            is_async: false,
            is_generator: false,
            is_arrow: false,
            is_strict,
            needs_arguments: false,
            is_class_ctor: false,
            func_scope_idx,
            current_scope_idx: initial_scope_idx,
            ic_slot_count: 0,
            call_ic_slot_count: 0,
            observes_this_environment: false,
            lowering,
        }
    }

    /// Module evaluation cannot suspend yet (VM slice M).
    pub(super) fn reject_unsupported_await(&mut self) -> Result<bool, CompileError> {
        if self.is_async {
            return Ok(false);
        }
        super::expr_assign::emit_unsupported(self, "top-level await is not supported")?;
        Ok(true)
    }

    fn allocate_cache(count: &mut u32) -> Result<u32, CompileError> {
        let index = *count;
        *count = index
            .checked_add(1)
            .ok_or_else(|| CompileError::limit("inline cache count"))?;
        Ok(index)
    }

    pub fn alloc_ic_slot(&mut self) -> Result<u32, CompileError> {
        Self::allocate_cache(&mut self.ic_slot_count)
    }

    pub fn alloc_call_ic_slot(&mut self) -> Result<u32, CompileError> {
        Self::allocate_cache(&mut self.call_ic_slot_count)
    }

    /// Current bytecode offset (program counter).
    #[must_use]
    pub fn pc(&self) -> u32 {
        // Emission is append-only. Never wrap an oversized PC back into
        // earlier code. finish rejects the entire function in that case.
        u32::try_from(self.bytecode.len()).unwrap_or(u32::MAX)
    }

    // ── Emit helpers ────────────────────────────────────────────────

    /// Write one op byte; every emit helper writes its op through here.
    /// Records whether the op reads the this-environment record
    /// ([`Op::reads_this_environment`]): `Reads` sets the flag; for
    /// `ByChildConstant` (`Closure`) the flag is set iff the child function
    /// `operand` names observes the record — and also when `operand` is
    /// `None` or names no function (unknown -> capture).  Only an arrow
    /// child carries the flag, so propagation stops at the nearest
    /// non-arrow function.
    fn push_op(&mut self, op: Op, operand: Option<u32>) {
        let reads = match op.reads_this_environment() {
            ThisEnvRead::Reads => true,
            ThisEnvRead::No => false,
            ThisEnvRead::ByChildConstant => {
                match operand.and_then(|idx| self.constants.get(idx as usize)) {
                    Some(Constant::Function(child)) => child.observes_this_environment,
                    _ => true,
                }
            }
        };
        if reads {
            self.observes_this_environment = true;
        }
        self.bytecode.push(op.to_byte());
    }

    /// Emit a zero-operand opcode.
    pub fn emit(&mut self, op: Op) {
        self.push_op(op, None);
    }

    /// Emit an opcode with source span tracking.
    pub fn emit_span(&mut self, op: Op, span: Span) {
        self.source_map.add(self.pc(), span);
        self.emit(op);
    }

    /// [`Self::emit_u32`] with source span tracking.
    pub fn emit_u32_span(&mut self, op: Op, val: u32, span: Span) {
        self.source_map.add(self.pc(), span);
        self.emit_u32(op, val);
    }

    /// Emit an opcode with a u8 operand.
    pub fn emit_u8(&mut self, op: Op, val: u8) {
        self.push_op(op, None);
        self.bytecode.push(val);
    }

    pub fn emit_u16(&mut self, op: Op, val: u16) {
        self.push_op(op, None);
        self.bytecode.extend_from_slice(&val.to_le_bytes());
    }

    pub fn emit_u16_u8(&mut self, op: Op, slot: u16, flag: u8) {
        self.emit_u16(op, slot);
        self.bytecode.push(flag);
    }

    pub fn emit_u32(&mut self, op: Op, val: u32) {
        self.push_op(op, Some(val));
        self.bytecode.extend_from_slice(&val.to_le_bytes());
    }

    pub fn emit_u32_u8(&mut self, op: Op, name: u32, flag: u8) {
        self.emit_u32(op, name);
        self.bytecode.push(flag);
    }

    pub fn emit_u8_u32(&mut self, op: Op, argc: u8, ic: u32) {
        self.emit_u8(op, argc);
        self.bytecode.extend_from_slice(&ic.to_le_bytes());
    }

    pub fn emit_u32_u32(&mut self, op: Op, name: u32, ic: u32) {
        self.emit_u32(op, name);
        self.bytecode.extend_from_slice(&ic.to_le_bytes());
    }

    pub fn emit_u32_u32_u8(&mut self, op: Op, name: u32, ic: u32, flag: u8) {
        self.emit_u32_u32(op, name, ic);
        self.bytecode.push(flag);
    }

    /// Whether the last emitted op is a return (`Return` / `ReturnUndefined`).
    pub fn ends_with_return(&self) -> bool {
        matches!(
            self.bytecode.last(),
            Some(&b) if b == Op::Return as u8 || b == Op::ReturnUndefined as u8
        )
    }

    // ── Jump helpers ────────────────────────────────────────────────

    /// Emit a jump opcode with a placeholder offset. Returns the
    /// bytecode position of the offset bytes for later patching.
    pub fn emit_jump(&mut self, op: Op) -> u32 {
        self.push_op(op, None);
        let patch_pos = self.pc();
        self.bytecode.extend_from_slice(&0i32.to_le_bytes());
        patch_pos
    }

    /// Patch a previously emitted jump offset to point to the current PC.
    pub fn patch_jump(&mut self, patch_pos: u32) {
        self.patch_jump_to(patch_pos, self.pc());
    }

    /// Patch a previously emitted jump offset to point to `target`.
    pub fn patch_jump_to(&mut self, patch_pos: u32, target: u32) {
        let Some(end) = patch_pos.checked_add(4) else {
            // The reserved operand already exceeds the limit checked by finish.
            return;
        };
        self.bytecode[patch_pos as usize..end as usize]
            .copy_from_slice(&displacement(end, target).to_le_bytes());
    }

    /// Reserve two absolute PCs and return the first operand position.
    pub fn emit_exception_handler(&mut self) -> u32 {
        self.push_op(Op::PushExceptionHandler, None);
        let patch = self.pc();
        self.bytecode.extend_from_slice(&[0; 8]);
        patch
    }

    pub fn patch_exception_handler(
        &mut self,
        patch_pos: u32,
        catch_ip: Option<u32>,
        finally_ip: Option<u32>,
    ) {
        let Some(end) = patch_pos.checked_add(8) else {
            return; // finish rejects this function.
        };
        let slots = &mut self.bytecode[patch_pos as usize..end as usize];
        slots[..4].copy_from_slice(&catch_ip.unwrap_or(NO_HANDLER).to_le_bytes());
        slots[4..].copy_from_slice(&finally_ip.unwrap_or(NO_HANDLER).to_le_bytes());
    }

    /// Emit a backward jump to `target`.
    pub fn emit_jump_to(&mut self, op: Op, target: u32) {
        let patch_pos = self.emit_jump(op);
        self.patch_jump_to(patch_pos, target);
    }

    // ── Constant pool ───────────────────────────────────────────────

    /// Add a constant to the pool, returning its index.
    /// Deduplicates numbers and strings.
    pub fn add_constant(&mut self, constant: Constant) -> Result<u32, CompileError> {
        let key = constant_key(&constant);
        let index = if key.is_some() {
            let pool = &self.constants;
            let hasher = &self.constant_hasher;
            match self.constant_slots.entry(
                hasher.hash_one(&key),
                |&i| constant_key(&pool[i as usize]) == key,
                |&i| hasher.hash_one(constant_key(&pool[i as usize])),
            ) {
                Entry::Occupied(entry) => return Ok(*entry.get()),
                Entry::Vacant(entry) => {
                    let index = Self::constant_index(pool.len())?;
                    entry.insert(index);
                    index
                }
            }
        } else {
            Self::constant_index(self.constants.len())?
        };
        self.constants.push(constant);
        Ok(index)
    }

    fn constant_index(index: usize) -> Result<u32, CompileError> {
        u32::try_from(index).map_err(|_| CompileError::limit("constant index"))
    }

    /// Add a name (identifier) constant from a UTF-8 `&str` and return its index.
    pub fn add_name(&mut self, name: &str) -> Result<u32, CompileError> {
        let units: Vec<u16> = name.encode_utf16().collect();
        self.add_constant(Constant::Wtf16(units))
    }

    /// Add a name (identifier) constant from a WTF-16 `&[u16]` and return its index.
    pub fn add_name_u16(&mut self, name: &[u16]) -> Result<u32, CompileError> {
        self.add_constant(Constant::Wtf16(name.to_vec()))
    }

    // ── Finalization ────────────────────────────────────────────────

    /// Finalize into a `CompiledFunction`.
    pub fn finish(self, func_scope: &FunctionScope) -> Result<CompiledFunction, CompileError> {
        checked_length(self.bytecode.len())?;
        Ok(CompiledFunction {
            bytecode: self.bytecode,
            constants: self.constants,
            local_count: func_scope.next_local,
            param_count: 0, // set by caller
            length: 0,      // set by caller
            upvalues: func_scope
                .upvalues
                .iter()
                .map(|uv| UpvalueDesc {
                    is_local: uv.is_local,
                    index: uv.index,
                    one_binding: uv.one_binding,
                })
                .collect(),
            source_map: self.source_map,
            name: self.name,
            span: Span::empty(0), // set by caller
            exception_handlers: self.exception_handlers,
            is_async: self.is_async,
            is_generator: self.is_generator,
            is_arrow: self.is_arrow,
            is_strict: self.is_strict,
            needs_arguments: self.needs_arguments,
            has_rest_param: false, // set by caller after compile completes
            is_class_ctor: self.is_class_ctor,
            is_derived_ctor: false,
            has_construct: false, // set by `compile_nested_function` from its `FunctionCreation`
            observes_this_environment: self.is_arrow && self.observes_this_environment,
            ic_slots: vec![None; self.ic_slot_count as usize],
            call_ic_slots: vec![None; self.call_ic_slot_count as usize],
        })
    }
}

/// Compile in `scope_idx`, a scope inside the function's root scope, and
/// leave it again whether or not that succeeds.  Each time the code gets
/// here, the scope's bindings are new ones.
pub(super) fn in_scope(
    fc: &mut FunctionCompiler,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    scope_idx: usize,
    compile: impl FnOnce(&mut FunctionCompiler, &mut [FunctionScope]) -> Result<(), CompileError>,
) -> Result<(), CompileError> {
    if analysis.scope_to_func.get(scope_idx) != Some(&fc.func_scope_idx) {
        return Err(CompileError {
            kind: CompileErrorKind::Syntax,
            message: format!(
                "scope of another function found at {:?}",
                analysis.scopes.get(scope_idx).map(|scope| scope.span)
            ),
        });
    }
    debug_assert_ne!(analysis.function_roots[fc.func_scope_idx], scope_idx);

    let saved_scope_idx = fc.current_scope_idx;
    fc.current_scope_idx = scope_idx;
    emit_scope_entry(fc, analysis, func_scopes);
    let result = compile(fc, func_scopes);
    fc.current_scope_idx = saved_scope_idx;
    result
}

/// A new entry of the current scope: detach the cells of the scope's own
/// bindings, and make those that start uninitialized uninitialized again.
/// Only a captured binding can have a cell, so a function or catch parameter
/// that is not captured needs nothing.  Temporaries and the slots of other
/// scopes are never named.
pub(super) fn emit_scope_entry(
    fc: &mut FunctionCompiler,
    analysis: &ScopeAnalysis,
    func_scopes: &[FunctionScope],
) {
    let scope_idx = fc.current_scope_idx;
    let locals = &func_scopes[fc.func_scope_idx].locals;
    let scope = &analysis.scopes[scope_idx];
    for binding in &scope.bindings {
        let op = match binding.kind {
            BindingKind::Let | BindingKind::Const | BindingKind::Class => Op::FreshLocal,
            BindingKind::Function | BindingKind::CatchParam => {
                if !scope.is_captured(binding.name) {
                    continue;
                }
                Op::CloseLocal
            }
            BindingKind::Var | BindingKind::Param | BindingKind::Implicit | BindingKind::Import => {
                debug_assert!(false, "{:?} binding below a root scope", binding.kind);
                continue;
            }
        };
        if let Some(info) = locals.get(&(scope_idx, binding.name)) {
            fc.emit_u16(op, info.slot);
        }
    }
}

/// Compile in the scope that the analysis made for a part of a statement, and
/// leave it again whether or not that succeeds.
///
/// Once the scope is entered, `bind` stores the value that the caller has for
/// bindings of it (a catch parameter), then the function declarations among
/// `functions` are initialized, then `compile` runs.
#[allow(clippy::too_many_arguments)]
pub(super) fn with_scope(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    (stmt, part): (NodeId<Stmt>, ScopePart),
    bind: impl FnOnce(&mut FunctionCompiler, &mut [FunctionScope]) -> Result<(), CompileError>,
    functions: &[NodeId<Stmt>],
    compile: impl FnOnce(&mut FunctionCompiler, &mut [FunctionScope]) -> Result<(), CompileError>,
) -> Result<(), CompileError> {
    let fail = |problem: &str| CompileError {
        kind: CompileErrorKind::Syntax,
        message: format!(
            "{problem} for {part:?} of the statement at {:?}",
            prog.stmts.get(stmt).span
        ),
    };
    let scope_idx = *analysis
        .stmt_scopes
        .get(&(stmt, part))
        .ok_or_else(|| fail("no scope found"))?;

    in_scope(fc, analysis, func_scopes, scope_idx, |fc, func_scopes| {
        bind(fc, func_scopes)?;
        instantiate_functions(fc, prog, analysis, func_scopes, functions)?;
        compile(fc, func_scopes)
    })
}

#[cfg(test)]
mod tests {
    use super::super::compile;
    use super::super::resolve::build_function_scopes;
    use super::super::stmt::compile_stmt;
    use super::*;
    use crate::ast::StmtKind;
    use crate::vm::CompileOptions;

    fn analyze(source: &str) -> (Program, ScopeAnalysis) {
        let output = crate::parse_script(source);
        assert!(output.errors.is_empty(), "{source}: {:?}", output.errors);
        let analysis = crate::analyze_scopes(&output.program);
        assert!(
            analysis.errors.is_empty(),
            "{source}: {:?}",
            analysis.errors
        );
        (output.program, analysis)
    }

    #[test]
    fn scope_is_left_after_success_and_after_an_error() {
        let (program, analysis) = analyze("{ let x; }");
        let mut func_scopes = build_function_scopes(&analysis).unwrap();
        let block = (program.body[0], ScopePart::Body);
        for succeeds in [true, false] {
            let mut fc = FunctionCompiler::new(0, 0, true, Lowering::declines());
            let mut inside = None;
            let result = with_scope(
                &mut fc,
                &program,
                &analysis,
                &mut func_scopes,
                block,
                |_, _| Ok(()),
                &[],
                |fc, _| {
                    inside = Some(fc.current_scope_idx);
                    if succeeds {
                        Ok(())
                    } else {
                        Err(CompileError {
                            kind: CompileErrorKind::Syntax,
                            message: String::new(),
                        })
                    }
                },
            );
            assert_eq!(result.is_ok(), succeeds);
            assert_eq!(inside, Some(analysis.stmt_scopes[&block]));
            assert_eq!(fc.current_scope_idx, 0);
        }
    }

    /// The `switch` fails to compile once its scope is removed.
    #[test]
    fn scope_is_left_after_a_try_and_after_an_error_in_one() {
        for source in [
            "try { switch (0) {} } finally {}",
            "try {} catch (e) { switch (0) {} }",
            "try {} catch (e) {} finally { switch (0) {} }",
            "try {} finally { switch (0) {} }",
            "while (true) { try { break; } finally { switch (0) {} } }",
        ] {
            let (program, mut analysis) = analyze(source);
            for succeeds in [true, false] {
                if !succeeds {
                    analysis.stmt_scopes.retain(|(stmt, _), _| {
                        !matches!(program.stmts.get(*stmt).kind, StmtKind::Switch { .. })
                    });
                }
                let mut func_scopes = build_function_scopes(&analysis).unwrap();
                let mut fc = FunctionCompiler::new(0, 0, true, Lowering::declines());
                let result = compile_stmt(
                    &mut fc,
                    &program,
                    &analysis,
                    &mut func_scopes,
                    program.body[0],
                );
                assert_eq!(result.is_ok(), succeeds, "{source}: {result:?}");
                assert_eq!(fc.current_scope_idx, 0, "{source}");
            }
        }
    }

    /// The slots that the `wanted` instructions of `code` name.
    fn slots_of(code: &[u8], wanted: Op) -> Vec<u16> {
        let mut slots = Vec::new();
        let mut pc = 0;
        while pc < code.len() {
            let op = Op::from_byte(code[pc]).expect("an opcode");
            if op == wanted {
                slots.push(u16::from_le_bytes([code[pc + 1], code[pc + 2]]));
            }
            pc += 1 + op.operand_size();
        }
        slots
    }

    /// Normal and abrupt runtime entry share a single body. Each inline
    /// copy for an explicit jump must use the same finalizer scope.
    #[test]
    fn every_copy_of_a_finalizer_uses_its_scope() {
        for (source, copies) in [
            ("try {} finally { let x; }", 1),
            ("try {} catch (e) {} finally { let x; }", 1),
            (
                "while (a) { try { if (b) break; if (c) continue; } finally { let x; } }",
                3,
            ),
            (
                "while (a) { try { break; } catch (e) { continue; } finally { let x; } }",
                3,
            ),
            (
                "while (a) { try { try { break; } finally {} } finally { let x; } }",
                2,
            ),
        ] {
            let (program, analysis) = analyze(source);
            let mut func_scopes = build_function_scopes(&analysis).unwrap();
            let x = program.interner.lookup("x");
            let slot = analysis
                .stmt_scopes
                .iter()
                .filter(|((_, part), _)| *part == ScopePart::Finalizer)
                .find_map(|(_, &scope_idx)| func_scopes[0].locals.get(&(scope_idx, x)))
                .expect("x in the scope of a finalizer")
                .slot;
            let mut fc = FunctionCompiler::new(0, 0, true, Lowering::declines());
            compile_stmt(
                &mut fc,
                &program,
                &analysis,
                &mut func_scopes,
                program.body[0],
            )
            .unwrap();
            for op in [Op::FreshLocal, Op::InitLocal] {
                assert_eq!(
                    slots_of(&fc.bytecode, op),
                    vec![slot; copies],
                    "{op:?}: {source}"
                );
            }
        }
    }

    #[test]
    fn an_error_of_the_binding_is_returned_and_nothing_is_compiled_after_it() {
        let (program, analysis) = analyze("{ let x; }");
        let mut func_scopes = build_function_scopes(&analysis).unwrap();
        let block = (program.body[0], ScopePart::Body);
        let mut fc = FunctionCompiler::new(0, 0, true, Lowering::declines());
        let outer = fc.current_scope_idx;
        let mut compiled = false;
        let result = with_scope(
            &mut fc,
            &program,
            &analysis,
            &mut func_scopes,
            block,
            |_, _| {
                Err(CompileError {
                    kind: CompileErrorKind::Syntax,
                    message: "from bind".into(),
                })
            },
            &[],
            |_, _| {
                compiled = true;
                Ok(())
            },
        );
        assert_eq!(result.unwrap_err().message, "from bind");
        assert!(!compiled);
        assert_eq!(fc.current_scope_idx, outer);
    }

    #[test]
    fn functions_are_initialized_after_the_binding_of_the_caller() {
        let (program, analysis) = analyze("{ function g() {} }");
        let mut func_scopes = build_function_scopes(&analysis).unwrap();
        let block = program.body[0];
        let StmtKind::Block(statements) = &program.stmts.get(block).kind else {
            panic!("not a block");
        };
        let mut fc = FunctionCompiler::new(0, 0, true, Lowering::declines());
        with_scope(
            &mut fc,
            &program,
            &analysis,
            &mut func_scopes,
            (block, ScopePart::Body),
            |fc, _| {
                fc.emit(Op::PushTrue);
                Ok(())
            },
            statements,
            |fc, _| {
                fc.emit(Op::PushFalse);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(
            fc.bytecode,
            [
                Op::PushTrue as u8,
                Op::Closure as u8,
                0,
                0,
                0,
                0,
                Op::SetLocal as u8,
                0,
                0,
                Op::Pop as u8,
                Op::PushFalse as u8,
            ]
        );
    }

    #[test]
    fn scope_entry_names_neither_temporaries_nor_outer_slots() {
        let (program, analysis) = analyze("let outer; { outer; } { let inner; }");
        let mut func_scopes = build_function_scopes(&analysis).unwrap();
        func_scopes[0].reserve_slot().unwrap();
        let inner = program.interner.lookup("inner");
        let scope_of =
            |statement: usize| analysis.stmt_scopes[&(program.body[statement], ScopePart::Body)];
        let slot = func_scopes[0].locals[&(scope_of(2), inner)].slot;
        let [low, high] = slot.to_le_bytes();
        for (statement, expected) in [(1, vec![]), (2, vec![Op::FreshLocal as u8, low, high])] {
            let mut fc = FunctionCompiler::new(0, 0, true, Lowering::declines());
            fc.current_scope_idx = scope_of(statement);
            emit_scope_entry(&mut fc, &analysis, &func_scopes);
            assert_eq!(fc.bytecode, expected, "statement {statement}");
        }
    }

    /// Statements that have a scope to enter.
    const SCOPED: &[&str] = &[
        "{}",
        "for (;;);",
        "for (x in {});",
        "for (x of []);",
        "switch (0) {}",
        "try {} catch (e) {}",
        "try {} finally {}",
    ];

    #[test]
    fn statement_without_a_recorded_scope_is_an_error() {
        for source in SCOPED {
            let (program, mut analysis) = analyze(source);
            analysis.stmt_scopes.clear();
            let error = compile(&program, &analysis, source, CompileOptions::not_installed())
                .expect_err(source);
            assert!(
                error.message.contains("no scope found"),
                "{source}: {error}"
            );
        }
    }

    /// Every part has a scope of its own to miss.
    #[test]
    fn part_of_a_try_without_a_recorded_scope_is_an_error() {
        let source = "try {} catch (e) {} finally {}";
        for part in [ScopePart::TryBlock, ScopePart::Catch, ScopePart::Finalizer] {
            let (program, mut analysis) = analyze(source);
            analysis.stmt_scopes.remove(&(program.body[0], part));
            let error = compile(&program, &analysis, source, CompileOptions::not_installed())
                .expect_err(source);
            assert!(
                error
                    .message
                    .contains(&format!("no scope found for {part:?}")),
                "{error}"
            );
        }
    }

    #[test]
    fn scope_of_another_function_is_an_error() {
        for statement in SCOPED {
            let source = format!("{statement} function f() {{}}");
            let (program, mut analysis) = analyze(&source);
            let other = analysis.function_roots[1];
            for scope_idx in analysis.stmt_scopes.values_mut() {
                *scope_idx = other;
            }
            let error = compile(
                &program,
                &analysis,
                &source,
                CompileOptions::not_installed(),
            )
            .expect_err(&source);
            assert!(
                error.message.contains("scope of another function"),
                "{source}: {error}"
            );
        }
    }

    #[test]
    fn emit_basic() {
        let mut fc = FunctionCompiler::new(0, 0, false, Lowering::declines());
        fc.emit(Op::PushUndefined);
        fc.emit(Op::Return);
        assert_eq!(fc.bytecode, vec![Op::PushUndefined as u8, Op::Return as u8]);
    }

    #[test]
    fn emit_u32() {
        let mut fc = FunctionCompiler::new(0, 0, false, Lowering::declines());
        fc.emit_u32(Op::PushConst, 0x0102);
        assert_eq!(fc.bytecode, vec![Op::PushConst as u8, 0x02, 0x01, 0, 0]);
    }

    #[test]
    fn branch_width_pc_limit() {
        assert_eq!(checked_length(u32::MAX as usize).unwrap(), u32::MAX);
        #[cfg(target_pointer_width = "64")]
        assert!(checked_length(u32::MAX as usize + 1)
            .unwrap_err()
            .is_resource_limit());
        let mut fc = FunctionCompiler::new(0, 0, false, Lowering::declines());
        fc.emit(Op::Return);
        fc.patch_jump_to(u32::MAX - 3, 0);
        fc.patch_exception_handler(u32::MAX - 7, None, None);
        assert_eq!(fc.bytecode, [Op::Return as u8]);
    }

    #[test]
    fn branch_width_operands_round_trip() {
        use crate::bytecode::control::{destination, handler_pc, word};
        let mut fc = FunctionCompiler::new(0, 0, false, Lowering::declines());
        fc.bytecode.resize(65_536, Op::Pop as u8);
        let jump = fc.emit_jump(Op::Jump);
        let end = fc.pc();
        for offset in [
            -32_769,
            -32_768,
            -32_767,
            32_767,
            32_768,
            32_769,
            i32::MAX,
            i32::MIN,
        ] {
            let target = end.wrapping_add_signed(offset);
            fc.patch_jump_to(jump, target);
            let encoded = word(&fc.bytecode, jump as usize).cast_signed();
            assert_eq!(encoded, offset);
            assert_eq!(destination(end, encoded), target);
        }
        let patch = fc.emit_exception_handler();
        for pc in [65_534, 65_535, 65_536, u32::MAX - 1] {
            fc.patch_exception_handler(patch, Some(pc), None);
            assert_eq!(handler_pc(word(&fc.bytecode, patch as usize)), Some(pc));
            assert_eq!(handler_pc(word(&fc.bytecode, patch as usize + 4)), None);
        }
    }

    #[test]
    fn jump_patching() {
        let mut fc = FunctionCompiler::new(0, 0, false, Lowering::declines());
        let patch = fc.emit_jump(Op::JumpIfFalse);
        fc.emit(Op::Pop);
        fc.emit(Op::Pop);
        fc.patch_jump(patch);
        // After patching, the jump offset should skip the two Pop instructions.
        let offset = crate::bytecode::control::word(&fc.bytecode, 1).cast_signed();
        assert_eq!(offset, 2); // skip 2 bytes (2 x Pop)
    }

    #[test]
    fn index_width_pool_preserves_exact_keys_across_growth() {
        let mut fc = FunctionCompiler::new(0, 0, false, Lowering::declines());
        let numbers = [
            0.0,
            -0.0,
            f64::from_bits(0x7ff8_0000_0000_0001),
            f64::from_bits(0x7ff8_0000_0000_0002),
        ];
        for pass in 0..2 {
            for (i, n) in numbers.into_iter().enumerate() {
                assert_eq!(fc.add_constant(Constant::Number(n)).unwrap() as usize, i);
            }
            assert_eq!(fc.add_name_u16(&[0xd800]).unwrap(), 4);
            assert_eq!(fc.add_name_u16(&[0xfffd]).unwrap(), 5);
            for i in 0..1024 {
                assert_eq!(fc.add_name(&format!("name{i}")).unwrap(), 6 + i);
            }
            assert_eq!(
                fc.add_constant(Constant::BigInt("0".into())).unwrap(),
                1030 + pass
            );
        }
    }

    #[test]
    fn constant_dedup() {
        let mut fc = FunctionCompiler::new(0, 0, false, Lowering::declines());
        let a = fc.add_constant(Constant::Number(42.0)).unwrap();
        let b = fc.add_constant(Constant::Number(42.0)).unwrap();
        assert_eq!(a, b);
        assert_eq!(fc.constants.len(), 1);

        let hello: Vec<u16> = "hello".encode_utf16().collect();
        let c = fc.add_constant(Constant::Wtf16(hello.clone())).unwrap();
        let d = fc.add_constant(Constant::Wtf16(hello)).unwrap();
        assert_eq!(c, d);
        assert_eq!(fc.constants.len(), 2);
    }

    #[test]
    fn loop_break_patching() {
        use crate::compiler::exit::{Iteration, Region};
        let mut fc = FunctionCompiler::new(0, 0, false, Lowering::declines());
        fc.enter_loop(Iteration::Plain);
        let patch = fc.emit_jump(Op::Jump);
        let Some(Region::Loop { breaks, .. }) = fc.regions.last_mut() else {
            panic!("missing loop")
        };
        breaks.push(patch);
        fc.emit(Op::Pop); // loop body
        fc.finish_target(); // patches break to after Pop
        let offset = crate::bytecode::control::word(&fc.bytecode, 1).cast_signed();
        assert_eq!(offset, 1); // skip 1 byte (Pop)
    }

    #[test]
    fn index_width_closure_checks_the_actual_child() {
        let mut fc = FunctionCompiler::new(0, 0, false, Lowering::declines());
        fc.constants.resize_with(65_536, || Constant::Number(0.0));
        for observes in [false, true] {
            let mut child = CompiledFunction::new();
            child.is_arrow = true;
            child.observes_this_environment = observes;
            let index = fc
                .add_constant(Constant::Function(Box::new(child)))
                .unwrap();
            fc.emit_u32(Op::Closure, index);
            assert_eq!(fc.observes_this_environment, observes);
        }
    }

    #[test]
    fn index_width_cache_limit_rejects_before_increment() {
        let mut fc = FunctionCompiler::new(0, 0, false, Lowering::declines());
        fc.ic_slot_count = u32::MAX - 1;
        fc.call_ic_slot_count = u32::MAX - 1;
        assert_eq!(fc.alloc_ic_slot().unwrap(), u32::MAX - 1);
        assert_eq!(fc.alloc_call_ic_slot().unwrap(), u32::MAX - 1);
        assert!(fc.alloc_ic_slot().unwrap_err().is_resource_limit());
        assert!(fc.alloc_call_ic_slot().unwrap_err().is_resource_limit());
        assert_eq!(
            (fc.ic_slot_count, fc.call_ic_slot_count),
            (u32::MAX, u32::MAX)
        );
    }

    #[test]
    fn index_width_reuses_high_constants() {
        let mut fc = FunctionCompiler::new(0, 0, false, Lowering::declines());
        fc.constants.resize_with(65_536, || Constant::Number(0.0));
        for _ in 0..2 {
            assert_eq!(fc.add_name("high").unwrap(), 65_536);
            assert_eq!(fc.add_constant(Constant::Number(1.0)).unwrap(), 65_537);
        }
        assert_eq!(fc.constants.len(), 65_538);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn index_width_constant_overflow() {
        assert_eq!(
            FunctionCompiler::constant_index(u32::MAX as usize).unwrap(),
            u32::MAX
        );
        assert!(FunctionCompiler::constant_index(u32::MAX as usize + 1)
            .unwrap_err()
            .is_resource_limit());
    }
}
