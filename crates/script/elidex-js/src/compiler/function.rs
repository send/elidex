//! Per-function compilation state and bytecode emit helpers.

use std::collections::HashMap;

use crate::arena::NodeId;
use crate::ast::{Program, Stmt};
use crate::atom::Atom;
use crate::bytecode::compiled::{CompiledFunction, Constant, ExceptionHandler, UpvalueDesc};
use crate::bytecode::control::{displacement, NO_HANDLER};
use crate::bytecode::opcode::{Op, ThisEnvRead};
use crate::bytecode::source_map::SourceMap;
use crate::scope::{ScopeAnalysis, ScopePart};
use crate::span::Span;

use super::expr_function::instantiate_functions;
use super::resolve::FunctionScope;
use super::{CompileError, CompileErrorKind};

fn checked_length(len: usize) -> Result<u32, CompileError> {
    u32::try_from(len).map_err(|_| CompileError {
        kind: CompileErrorKind::ResourceLimit,
        message: "function bytecode exceeds the 32-bit PC range".into(),
    })
}

/// Per-function compilation state.
#[allow(clippy::struct_excessive_bools)]
pub struct FunctionCompiler {
    /// Bytecode being built.
    bytecode: Vec<u8>,
    /// Constant pool being built.
    pub constants: Vec<Constant>,
    /// Source map entries.
    pub source_map: SourceMap,
    /// Exception handler entries.
    pub exception_handlers: Vec<ExceptionHandler>,
    /// Break/continue label targets for loops.
    pub loop_stack: Vec<LoopContext>,
    /// Label → loop stack index mapping for labeled statements.
    pub label_map: HashMap<Atom, usize>,
    /// Function metadata.
    pub name: Option<String>,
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
    /// Starts at the function's root scope; only `with_scope` changes it.
    pub current_scope_idx: usize,
    /// The `try` statements with a finalizer around the current compilation point.
    /// When `return`/`break`/`continue` is compiled inside one, the finalizers
    /// are emitted inline before the jump/return.
    pub finally_stack: Vec<NodeId<Stmt>>,
    /// Number of property IC slots allocated so far.
    pub ic_slot_count: u16,
    /// Number of call IC slots allocated so far.
    pub call_ic_slot_count: u16,
    /// Whether an op emitted into this function reads the this-environment
    /// record, directly or through an arrow child (`push_op`).  Copied into
    /// `CompiledFunction::observes_this_environment` for arrows only.
    observes_this_environment: bool,
}

/// Loop context for break/continue jump patching.
pub struct LoopContext {
    /// Bytecode offset to jump to for `continue`.
    pub continue_target: u32,
    /// Placeholder offsets that need patching for `break`.
    pub break_patches: Vec<u32>,
    /// Placeholder offsets that need patching for `continue` (used when
    /// the continue target is not yet known, e.g. do-while test, for-loop update).
    pub continue_patches: Vec<u32>,
    /// `true` for switch statements — `continue` should skip these contexts.
    pub is_switch: bool,
    /// `true` for for-of loops — `break` must emit `IteratorClose` before jumping.
    pub for_of: bool,
    /// For for-of loops: local slot storing the iterator value, used to emit
    /// `IteratorClose` on `return`/`throw` from inside the loop body.
    pub iter_local: Option<u16>,
}

impl FunctionCompiler {
    /// Create a new function compiler.
    ///
    /// `initial_scope_idx` is the scope index (in `ScopeAnalysis.scopes`) for
    /// the function's root scope. For the top-level script this is `0`.
    pub fn new(func_scope_idx: usize, initial_scope_idx: usize, is_strict: bool) -> Self {
        Self {
            bytecode: Vec::new(),
            constants: Vec::new(),
            source_map: SourceMap::new(),
            exception_handlers: Vec::new(),
            loop_stack: Vec::new(),
            label_map: HashMap::new(),
            name: None,
            is_async: false,
            is_generator: false,
            is_arrow: false,
            is_strict,
            needs_arguments: false,
            is_class_ctor: false,
            func_scope_idx,
            current_scope_idx: initial_scope_idx,
            finally_stack: Vec::new(),
            ic_slot_count: 0,
            call_ic_slot_count: 0,
            observes_this_environment: false,
        }
    }

    /// Allocate a property IC slot, returning its index.
    pub fn alloc_ic_slot(&mut self) -> u16 {
        let idx = self.ic_slot_count;
        self.ic_slot_count = self
            .ic_slot_count
            .checked_add(1)
            .expect("too many property IC slots in a single function");
        idx
    }

    /// Allocate a call IC slot, returning its index.
    pub fn alloc_call_ic_slot(&mut self) -> u16 {
        let idx = self.call_ic_slot_count;
        self.call_ic_slot_count = self
            .call_ic_slot_count
            .checked_add(1)
            .expect("too many call IC slots in a single function");
        idx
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
    fn push_op(&mut self, op: Op, operand: Option<u16>) {
        let reads = match op.reads_this_environment() {
            ThisEnvRead::Reads => true,
            ThisEnvRead::No => false,
            ThisEnvRead::ByChildConstant => {
                match operand.and_then(|idx| self.constants.get(usize::from(idx))) {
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

    /// Emit an opcode with a u8 operand.
    pub fn emit_u8(&mut self, op: Op, val: u8) {
        self.push_op(op, None);
        self.bytecode.push(val);
    }

    /// Emit an opcode with a u16 operand (little-endian).
    pub fn emit_u16(&mut self, op: Op, val: u16) {
        self.push_op(op, Some(val));
        self.bytecode.extend_from_slice(&val.to_le_bytes());
    }

    /// Emit an opcode with a u16 + u8 operand.
    pub fn emit_u16_u8(&mut self, op: Op, val: u16, flag: u8) {
        self.push_op(op, Some(val));
        self.bytecode.extend_from_slice(&val.to_le_bytes());
        self.bytecode.push(flag);
    }

    /// Emit an opcode with a u8 + u16 operand (e.g., Call with argc + call_ic_idx).
    pub fn emit_u8_u16(&mut self, op: Op, val: u8, ic: u16) {
        // The u16 is a call IC index, not a constant.
        self.push_op(op, None);
        self.bytecode.push(val);
        self.bytecode.extend_from_slice(&ic.to_le_bytes());
    }

    /// Emit an opcode with two u16 operands.
    pub fn emit_u16_u16(&mut self, op: Op, a: u16, b: u16) {
        self.push_op(op, Some(a));
        self.bytecode.extend_from_slice(&a.to_le_bytes());
        self.bytecode.extend_from_slice(&b.to_le_bytes());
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
    #[allow(clippy::cast_possible_truncation)]
    pub fn add_constant(&mut self, constant: Constant) -> u16 {
        // Dedup for numbers and strings.
        match &constant {
            Constant::Number(n) => {
                for (i, c) in self.constants.iter().enumerate() {
                    if let Constant::Number(existing) = c {
                        if n.to_bits() == existing.to_bits() {
                            return i as u16;
                        }
                    }
                }
            }
            Constant::Wtf16(s) => {
                for (i, c) in self.constants.iter().enumerate() {
                    if let Constant::Wtf16(existing) = c {
                        if s == existing {
                            return i as u16;
                        }
                    }
                }
            }
            _ => {}
        }
        let idx = self.constants.len();
        self.constants.push(constant);
        idx as u16
    }

    /// Add a name (identifier) constant from a UTF-8 `&str` and return its index.
    pub fn add_name(&mut self, name: &str) -> u16 {
        let units: Vec<u16> = name.encode_utf16().collect();
        self.add_constant(Constant::Wtf16(units))
    }

    /// Add a name (identifier) constant from a WTF-16 `&[u16]` and return its index.
    pub fn add_name_u16(&mut self, name: &[u16]) -> u16 {
        self.add_constant(Constant::Wtf16(name.to_vec()))
    }

    // ── Loop management ─────────────────────────────────────────────

    /// Push a new loop context. `continue_target` is the PC for `continue`.
    pub fn push_loop(&mut self, continue_target: u32) {
        self.loop_stack.push(LoopContext {
            continue_target,
            break_patches: Vec::new(),
            continue_patches: Vec::new(),
            is_switch: false,
            for_of: false,
            iter_local: None,
        });
    }

    /// Push a for-of loop context (break emits `IteratorClose`).
    /// `iter_local` is the local slot where the iterator is saved for cleanup.
    pub fn push_for_of_loop(&mut self, continue_target: u32, iter_local: u16) {
        self.loop_stack.push(LoopContext {
            continue_target,
            break_patches: Vec::new(),
            continue_patches: Vec::new(),
            is_switch: false,
            for_of: true,
            iter_local: Some(iter_local),
        });
    }

    /// Push a switch context (supports `break` but not `continue`).
    pub fn push_switch(&mut self) {
        self.loop_stack.push(LoopContext {
            continue_target: 0,
            break_patches: Vec::new(),
            continue_patches: Vec::new(),
            is_switch: true,
            for_of: false,
            iter_local: None,
        });
    }

    /// Record a break jump that needs patching when the loop ends.
    pub fn add_break_patch(&mut self, patch_pos: u32) {
        if let Some(ctx) = self.loop_stack.last_mut() {
            ctx.break_patches.push(patch_pos);
        }
    }

    /// Record a continue jump that needs patching (target not yet known).
    /// Skips switch contexts since `continue` does not apply to them.
    pub fn add_continue_patch(&mut self, patch_pos: u32) {
        if let Some(ctx) = self.loop_stack.iter_mut().rev().find(|c| !c.is_switch) {
            ctx.continue_patches.push(patch_pos);
        }
    }

    /// Patch all pending continue jumps to the current PC.
    pub fn patch_continue_jumps(&mut self) {
        if let Some(ctx) = self.loop_stack.last_mut() {
            let patches = std::mem::take(&mut ctx.continue_patches);
            for patch in patches {
                self.patch_jump(patch);
            }
        }
    }

    /// Patch all pending continue jumps to a specific target PC.
    pub fn patch_continue_jumps_to(&mut self, target: u32) {
        let patches = self
            .loop_stack
            .last_mut()
            .map(|ctx| std::mem::take(&mut ctx.continue_patches))
            .unwrap_or_default();
        for patch_pos in patches {
            self.patch_jump_to(patch_pos, target);
        }
    }

    /// Pop the loop context and patch all break jumps to current PC.
    pub fn pop_loop(&mut self) {
        if let Some(ctx) = self.loop_stack.pop() {
            for patch in ctx.break_patches {
                self.patch_jump(patch);
            }
        }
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
            exception_handlers: self.exception_handlers,
            is_async: self.is_async,
            is_generator: self.is_generator,
            is_arrow: self.is_arrow,
            is_strict: self.is_strict,
            needs_arguments: self.needs_arguments,
            has_rest_param: false, // set by caller after compile completes
            is_class_ctor: self.is_class_ctor,
            has_construct: false, // set by `compile_nested_function` from its `FunctionCreation`
            observes_this_environment: self.is_arrow && self.observes_this_environment,
            ic_slots: vec![None; self.ic_slot_count as usize],
            call_ic_slots: vec![None; self.call_ic_slot_count as usize],
        })
    }
}

/// Compile in the scope that the analysis made for a part of a statement, and
/// leave it again whether or not that succeeds.
///
/// Once the scope is entered, `bind` stores the value that the caller has for a
/// binding of it (a catch parameter), then the function declarations among
/// `functions` are initialized, then `compile` runs.
#[allow(clippy::too_many_arguments)]
pub(super) fn with_scope(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    (stmt, part): (NodeId<Stmt>, ScopePart),
    bind: impl FnOnce(&mut FunctionCompiler, &mut [FunctionScope]),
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
    if !func_scopes[fc.func_scope_idx].owns(scope_idx) {
        return Err(fail("scope of another function found"));
    }

    let saved_scope_idx = fc.current_scope_idx;
    fc.current_scope_idx = scope_idx;
    bind(fc, func_scopes);
    let result = instantiate_functions(fc, prog, analysis, func_scopes, functions)
        .and_then(|()| compile(fc, func_scopes));
    fc.current_scope_idx = saved_scope_idx;
    result
}

#[cfg(test)]
mod tests {
    use super::super::compile;
    use super::super::resolve::build_function_scopes;
    use super::super::stmt::compile_stmt;
    use super::*;
    use crate::ast::StmtKind;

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
        let (mut func_scopes, _) = build_function_scopes(&analysis);
        let block = (program.body[0], ScopePart::Body);
        for succeeds in [true, false] {
            let mut fc = FunctionCompiler::new(0, 0, true);
            let mut inside = None;
            let result = with_scope(
                &mut fc,
                &program,
                &analysis,
                &mut func_scopes,
                block,
                |_, _| {},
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
                let (mut func_scopes, _) = build_function_scopes(&analysis);
                let mut fc = FunctionCompiler::new(0, 0, true);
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

    /// The slots that the `InitLocal` instructions of `code` name.
    fn initialized_slots(code: &[u8]) -> Vec<u16> {
        let mut slots = Vec::new();
        let mut pc = 0;
        while pc < code.len() {
            let op = Op::from_byte(code[pc]).expect("an opcode");
            if op == Op::InitLocal {
                slots.push(u16::from_le_bytes([code[pc + 1], code[pc + 2]]));
            }
            pc += 1 + op.operand_size();
        }
        slots
    }

    /// A finalizer is compiled once per way into it.  Each copy has to find `x` in the
    /// scope of the finalizer, not in the one the copy is made from.
    #[test]
    fn every_copy_of_a_finalizer_uses_its_scope() {
        for (source, copies) in [
            ("try {} finally { let x; }", 2),
            ("try {} catch (e) {} finally { let x; }", 2),
            (
                "while (a) { try { if (b) break; if (c) continue; } finally { let x; } }",
                4,
            ),
            (
                "while (a) { try { break; } catch (e) { continue; } finally { let x; } }",
                4,
            ),
            (
                "while (a) { try { try { break; } finally {} } finally { let x; } }",
                3,
            ),
        ] {
            let (program, analysis) = analyze(source);
            let (mut func_scopes, _) = build_function_scopes(&analysis);
            let x = program.interner.lookup("x");
            let slot = analysis
                .stmt_scopes
                .iter()
                .filter(|((_, part), _)| *part == ScopePart::Finalizer)
                .find_map(|(_, &scope_idx)| func_scopes[0].locals.get(&(scope_idx, x)))
                .expect("x in the scope of a finalizer")
                .slot;
            let mut fc = FunctionCompiler::new(0, 0, true);
            compile_stmt(
                &mut fc,
                &program,
                &analysis,
                &mut func_scopes,
                program.body[0],
            )
            .unwrap();
            assert_eq!(
                initialized_slots(&fc.bytecode),
                vec![slot; copies],
                "{source}"
            );
        }
    }

    #[test]
    fn functions_are_initialized_after_the_binding_of_the_caller() {
        let (program, analysis) = analyze("{ function g() {} }");
        let (mut func_scopes, _) = build_function_scopes(&analysis);
        let block = program.body[0];
        let StmtKind::Block(statements) = &program.stmts.get(block).kind else {
            panic!("not a block");
        };
        let mut fc = FunctionCompiler::new(0, 0, true);
        with_scope(
            &mut fc,
            &program,
            &analysis,
            &mut func_scopes,
            (block, ScopePart::Body),
            |fc, _| fc.emit(Op::PushTrue),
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
                Op::SetLocal as u8,
                0,
                0,
                Op::Pop as u8,
                Op::PushFalse as u8,
            ]
        );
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
            let error = compile(&program, &analysis, source).expect_err(source);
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
            let error = compile(&program, &analysis, source).expect_err(source);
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
            let (func_scopes, _) = build_function_scopes(&analysis);
            let other = func_scopes[1].scope_indices[0];
            for scope_idx in analysis.stmt_scopes.values_mut() {
                *scope_idx = other;
            }
            let error = compile(&program, &analysis, &source).expect_err(&source);
            assert!(
                error.message.contains("scope of another function"),
                "{source}: {error}"
            );
        }
    }

    #[test]
    fn emit_basic() {
        let mut fc = FunctionCompiler::new(0, 0, false);
        fc.emit(Op::PushUndefined);
        fc.emit(Op::Return);
        assert_eq!(fc.bytecode, vec![Op::PushUndefined as u8, Op::Return as u8]);
    }

    #[test]
    fn emit_u16() {
        let mut fc = FunctionCompiler::new(0, 0, false);
        fc.emit_u16(Op::PushConst, 0x0102);
        assert_eq!(fc.bytecode, vec![Op::PushConst as u8, 0x02, 0x01]);
    }

    #[test]
    fn branch_width_pc_limit() {
        assert_eq!(checked_length(u32::MAX as usize).unwrap(), u32::MAX);
        #[cfg(target_pointer_width = "64")]
        assert!(checked_length(u32::MAX as usize + 1)
            .unwrap_err()
            .is_resource_limit());
        let mut fc = FunctionCompiler::new(0, 0, false);
        fc.emit(Op::Return);
        fc.patch_jump_to(u32::MAX - 3, 0);
        fc.patch_exception_handler(u32::MAX - 7, None, None);
        assert_eq!(fc.bytecode, [Op::Return as u8]);
    }

    #[test]
    fn branch_width_operands_round_trip() {
        use crate::bytecode::control::{destination, handler_pc, word};
        let mut fc = FunctionCompiler::new(0, 0, false);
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
        let mut fc = FunctionCompiler::new(0, 0, false);
        let patch = fc.emit_jump(Op::JumpIfFalse);
        fc.emit(Op::Pop);
        fc.emit(Op::Pop);
        fc.patch_jump(patch);
        // After patching, the jump offset should skip the two Pop instructions.
        let offset = crate::bytecode::control::word(&fc.bytecode, 1).cast_signed();
        assert_eq!(offset, 2); // skip 2 bytes (2 x Pop)
    }

    #[test]
    fn constant_dedup() {
        let mut fc = FunctionCompiler::new(0, 0, false);
        let a = fc.add_constant(Constant::Number(42.0));
        let b = fc.add_constant(Constant::Number(42.0));
        assert_eq!(a, b);
        assert_eq!(fc.constants.len(), 1);

        let hello: Vec<u16> = "hello".encode_utf16().collect();
        let c = fc.add_constant(Constant::Wtf16(hello.clone()));
        let d = fc.add_constant(Constant::Wtf16(hello));
        assert_eq!(c, d);
        assert_eq!(fc.constants.len(), 2);
    }

    #[test]
    fn loop_break_patching() {
        let mut fc = FunctionCompiler::new(0, 0, false);
        fc.push_loop(0);
        let break_patch = fc.emit_jump(Op::Jump);
        fc.add_break_patch(break_patch);
        fc.emit(Op::Pop); // loop body
        fc.pop_loop(); // patches break to after Pop
        let offset = crate::bytecode::control::word(&fc.bytecode, 1).cast_signed();
        assert_eq!(offset, 1); // skip 1 byte (Pop)
    }
}
