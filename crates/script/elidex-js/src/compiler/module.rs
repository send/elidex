//! The code of a module: its declarations and its two functions (ECMA-262
//! §16.2.1.7.1 ParseModule, §16.2.1.7.3.1 InitializeEnvironment).
//!
//! A binding of the module's root is a slot, whose position is its index in the
//! root scope's list. The instantiation function makes the function objects of
//! the top-level function declarations, when the module is linked; the body
//! evaluates everything else.

use std::collections::HashMap;

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::atom::Atom;
use crate::bytecode::compiled::{CompiledFunction, Constant, FunctionName};
use crate::bytecode::module::{
    CompiledModule, ImportEntry, ImportName, IndirectExport, LocalExport, ModuleDeclarations,
    ModuleRequest, NameId, SlotDeclaration, SlotKind,
};
use crate::bytecode::opcode::Op;
use crate::parser::Parser;
use crate::scope::{BindingKind, ScopeAnalysis};
use crate::vm::CompileOptions;

use super::expr::compile_expr;
use super::expr_class_field::{compile_value_named_by_key, is_anonymous_definition};
use super::expr_function::{compile_nested_function, FunctionCreation};
use super::function::FunctionCompiler;
use super::legacy::Lowering;
use super::resolve::{build_function_scopes, module_index, FunctionScope};
use super::stmt::{compile_class_declaration, compile_stmt};
use super::{refuse_errors, CompileError, CompileErrorKind};

/// Compile the source text of a module.
///
/// It takes no options: module code is strict (ECMA-262 §11.2.2) and has no
/// HTML-like comments, so nothing that a realm installs applies to it.
pub fn compile_module(source: &str) -> Result<CompiledModule, CompileError> {
    #[cfg(test)]
    crate::vm::resource_limit::compile_hook()?;
    let output = crate::parse_module(source);
    refuse_errors("parse", &output.errors)?;
    let prog = &output.program;
    let analysis = crate::analyze_scopes(prog);
    refuse_errors("scope", &analysis.errors)?;
    let mut func_scopes = build_function_scopes(&analysis)?;
    let declarations = declarations(prog, &analysis)?;
    let instantiation = instantiation(prog, &analysis, &mut func_scopes)?;
    let body = body(prog, &analysis, &mut func_scopes)?;
    Ok(CompiledModule {
        body,
        instantiation,
        source: source.into(),
        declarations,
    })
}

/// The slot of `name`, a binding of the root.
fn root_slot(analysis: &ScopeAnalysis, name: Atom) -> Result<u16, CompileError> {
    module_index(analysis.scopes[0].binding_index[&name])
}

// ── The declarations ───────────────────────────────────────────────

/// [`ModuleDeclarations`] while they are made.
struct Table<'a> {
    prog: &'a Program,
    analysis: &'a ScopeAnalysis,
    names: HashMap<Atom, NameId>,
    requests: HashMap<Atom, u32>,
    /// What the slot of each import takes, and from which request.
    imported: HashMap<u16, (u32, ImportName)>,
    out: ModuleDeclarations,
}

/// The declarations of the module: its slots, then the requests and imports,
/// then the exports, which can name an import that follows them.
fn declarations(
    prog: &Program,
    analysis: &ScopeAnalysis,
) -> Result<ModuleDeclarations, CompileError> {
    let mut table = Table {
        prog,
        analysis,
        names: HashMap::new(),
        requests: HashMap::new(),
        imported: HashMap::new(),
        out: ModuleDeclarations {
            has_top_level_await: prog.has_top_level_await,
            ..ModuleDeclarations::default()
        },
    };
    table.slots()?;
    for &stmt_id in prog.body.iter() {
        match &prog.stmts.get(stmt_id).kind {
            StmtKind::ImportDeclaration(decl) => table.import(decl)?,
            StmtKind::ExportDeclaration(decl) => table.export_request(decl)?,
            _ => {}
        }
    }
    for &stmt_id in prog.body.iter() {
        if let StmtKind::ExportDeclaration(decl) = &prog.stmts.get(stmt_id).kind {
            table.export(decl)?;
        }
    }
    Ok(table.out)
}

impl Table<'_> {
    fn name(&mut self, atom: Atom) -> Result<NameId, CompileError> {
        if let Some(&id) = self.names.get(&atom) {
            return Ok(id);
        }
        let id = NameId::try_from(self.out.names.len()).map_err(|_| CompileError::limit("name"))?;
        self.out.names.push(self.prog.interner.get(atom).to_vec());
        self.names.insert(atom, id);
        Ok(id)
    }

    /// The request of `specifier`, a new one at its first occurrence
    /// (ECMA-262 §16.2.1.4 ModuleRequests).
    fn request(&mut self, specifier: Atom) -> Result<u32, CompileError> {
        if let Some(&index) = self.requests.get(&specifier) {
            return Ok(index);
        }
        let index = u32::try_from(self.out.requests.len())
            .map_err(|_| CompileError::limit("module request"))?;
        self.out.requests.push(ModuleRequest {
            specifier: self.prog.interner.get(specifier).to_vec(),
        });
        self.requests.insert(specifier, index);
        Ok(index)
    }

    fn slots(&mut self) -> Result<(), CompileError> {
        let analysis = self.analysis;
        for (position, binding) in analysis.scopes[0].bindings.iter().enumerate() {
            module_index(position)?;
            let kind = match binding.kind {
                BindingKind::Var => SlotKind::Var,
                BindingKind::Function => SlotKind::Function,
                BindingKind::Let => SlotKind::Let,
                BindingKind::Const => SlotKind::Const,
                BindingKind::Class => SlotKind::Class,
                BindingKind::Import => SlotKind::Import,
                BindingKind::Param
                | BindingKind::CatchParam
                | BindingKind::Implicit
                | BindingKind::PrivateName { .. }
                | BindingKind::PrivateBrand
                | BindingKind::PrivateSetter => {
                    return Err(CompileError {
                        kind: CompileErrorKind::Syntax,
                        message: format!("{:?} binding at a module root", binding.kind),
                    });
                }
            };
            let name = self.name(binding.name)?;
            self.out.slots.push(SlotDeclaration { name, kind });
        }
        Ok(())
    }

    /// ECMA-262 §16.2.2.3 ImportEntriesForModule.
    fn import(&mut self, decl: &ImportDecl) -> Result<(), CompileError> {
        let request = self.request(decl.source)?;
        for specifier in &decl.specifiers {
            let (local, import_name) = match specifier {
                ImportSpecifier::Default(local, _) => {
                    let default = self.name(self.prog.atoms.default)?;
                    (*local, ImportName::Name(default))
                }
                ImportSpecifier::Namespace(local, _) => (*local, ImportName::Namespace),
                ImportSpecifier::Named {
                    imported, local, ..
                } => (*local, ImportName::Name(self.name(*imported)?)),
            };
            let slot = root_slot(self.analysis, local)?;
            self.out.imports.push(ImportEntry {
                request,
                import_name,
                slot,
            });
            self.imported.insert(slot, (request, import_name));
        }
        Ok(())
    }

    /// The request of an `export … from`, in its place among those of the
    /// imports.
    fn export_request(&mut self, decl: &ExportDecl) -> Result<(), CompileError> {
        match &decl.kind {
            ExportKind::Named {
                source: Some(source),
                ..
            }
            | ExportKind::AllFrom { source }
            | ExportKind::NamespaceFrom { source, .. } => {
                self.request(*source)?;
            }
            ExportKind::Named { source: None, .. }
            | ExportKind::Default(_)
            | ExportKind::DefaultFunction(_)
            | ExportKind::DefaultClass(_)
            | ExportKind::Declaration(_) => {}
        }
        Ok(())
    }

    /// ECMA-262 §16.2.3.4 ExportEntries and §16.2.3.5
    /// ExportEntriesForModule, sorted as ParseModule step 10 does.
    fn export(&mut self, decl: &ExportDecl) -> Result<(), CompileError> {
        let default_binding = self.prog.atoms.default_binding;
        match &decl.kind {
            ExportKind::AllFrom { source } => {
                let request = self.request(*source)?;
                self.out.star_exports.push(request);
            }
            ExportKind::NamespaceFrom { exported, source } => {
                let request = self.request(*source)?;
                self.indirect(request, ImportName::Namespace, *exported)?;
            }
            ExportKind::Named {
                specifiers,
                source: Some(source),
            } => {
                let request = self.request(*source)?;
                for specifier in specifiers {
                    let import_name = ImportName::Name(self.name(specifier.local)?);
                    self.indirect(request, import_name, specifier.exported)?;
                }
            }
            ExportKind::Named {
                specifiers,
                source: None,
            } => {
                for specifier in specifiers {
                    let slot = root_slot(self.analysis, specifier.local)?;
                    // Step 10.a.ii: an exported import is an indirect export
                    // of what it imports.
                    if let Some(&(request, import_name)) = self.imported.get(&slot) {
                        self.indirect(request, import_name, specifier.exported)?;
                    } else {
                        self.local(specifier.local, specifier.exported)?;
                    }
                }
            }
            ExportKind::Declaration(stmt) => {
                for name in declared_names(self.prog, *stmt) {
                    self.local(name, name)?;
                }
            }
            ExportKind::Default(_) => {
                self.local(default_binding, self.prog.atoms.default)?;
            }
            ExportKind::DefaultFunction(function) => {
                let binding = function.name.unwrap_or(default_binding);
                self.local(binding, self.prog.atoms.default)?;
            }
            ExportKind::DefaultClass(class) => {
                let binding = class.name.unwrap_or(default_binding);
                self.local(binding, self.prog.atoms.default)?;
            }
        }
        Ok(())
    }

    fn local(&mut self, binding: Atom, exported: Atom) -> Result<(), CompileError> {
        let slot = root_slot(self.analysis, binding)?;
        let export_name = self.name(exported)?;
        self.out
            .local_exports
            .push(LocalExport { slot, export_name });
        Ok(())
    }

    fn indirect(
        &mut self,
        request: u32,
        import_name: ImportName,
        exported: Atom,
    ) -> Result<(), CompileError> {
        let export_name = self.name(exported)?;
        self.out.indirect_exports.push(IndirectExport {
            request,
            import_name,
            export_name,
        });
        Ok(())
    }
}

/// The names that the declaration of an `export` declares, in source order.
fn declared_names(prog: &Program, stmt: NodeId<Stmt>) -> Vec<Atom> {
    match &prog.stmts.get(stmt).kind {
        StmtKind::VariableDeclaration { declarators, .. } => {
            let mut names = Vec::new();
            for declarator in declarators {
                let start = names.len();
                Parser::collect_binding_names(&prog.patterns, declarator.pattern, &mut names);
                // The walk gives the names of one pattern from the last.
                names[start..].reverse();
            }
            names
        }
        StmtKind::FunctionDeclaration(function) => function.name.into_iter().collect(),
        StmtKind::ClassDeclaration(class) => class.name.into_iter().collect(),
        _ => Vec::new(),
    }
}

// ── The two functions ──────────────────────────────────────────────

/// A compiler of the root of the module.
fn root_compiler(analysis: &ScopeAnalysis) -> FunctionCompiler {
    let lowering = Lowering::new(CompileOptions::for_module());
    FunctionCompiler::new(0, 0, analysis.scopes[0].is_strict, lowering)
}

/// The function declaration that a module item is, or that it exports.
fn top_level_function<'a>(prog: &'a Program, stmt: &'a Stmt) -> Option<&'a Function> {
    match &stmt.kind {
        StmtKind::FunctionDeclaration(function) => Some(function),
        StmtKind::ExportDeclaration(decl) => match &decl.kind {
            ExportKind::DefaultFunction(function) => Some(function),
            ExportKind::Declaration(inner) => match &prog.stmts.get(*inner).kind {
                StmtKind::FunctionDeclaration(function) => Some(function),
                _ => None,
            },
            ExportKind::Named { .. }
            | ExportKind::Default(_)
            | ExportKind::DefaultClass(_)
            | ExportKind::AllFrom { .. }
            | ExportKind::NamespaceFrom { .. } => None,
        },
        _ => None,
    }
}

/// The function that makes the function objects of the module's top-level
/// function declarations and initializes their slots (ECMA-262
/// §16.2.1.7.3.1 InitializeEnvironment step 24.a.iii). It has no locals.
fn instantiation(
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
) -> Result<CompiledFunction, CompileError> {
    let mut fc = root_compiler(analysis);
    for &stmt_id in prog.body.iter() {
        let stmt = prog.stmts.get(stmt_id);
        let Some(function) = top_level_function(prog, stmt) else {
            continue;
        };
        let mut compiled = compile_nested_function(
            &mut fc,
            prog,
            analysis,
            func_scopes,
            function,
            FunctionCreation::Ordinary,
        )?;
        // §15.2.4 step 3 of the production without a name.
        if function.name.is_none() {
            compiled.name = FunctionName::Source("default".encode_utf16().collect());
        }
        let binding = function.name.unwrap_or(prog.atoms.default_binding);
        let slot = root_slot(analysis, binding)?;
        debug_assert!(compiled.upvalues.is_empty());
        let constant = fc.add_constant(Constant::Function(Box::new(compiled)))?;
        fc.emit_u32_span(Op::Closure, constant, stmt.span);
        fc.emit_u16(Op::InitModuleVar, slot);
        fc.emit(Op::Pop);
    }
    fc.emit(Op::ReturnUndefined);
    fc.finish(&FunctionScope::new(0))
}

/// What the module evaluates: every item, in source order.
fn body(
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
) -> Result<CompiledFunction, CompileError> {
    let mut fc = root_compiler(analysis);
    for &stmt_id in prog.body.iter() {
        compile_stmt(&mut fc, prog, analysis, func_scopes, stmt_id)?;
    }
    if !fc.ends_with_return() {
        fc.emit(Op::ReturnUndefined);
    }
    fc.finish(&func_scopes[0])
}

// ── Module items ───────────────────────────────────────────────────

/// The evaluation of an export declaration (ECMA-262 §16.2.3.7).
pub(super) fn compile_export(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    decl: &ExportDecl,
) -> Result<(), CompileError> {
    match &decl.kind {
        // A function declaration is made by the instantiation function.
        ExportKind::Named { .. }
        | ExportKind::AllFrom { .. }
        | ExportKind::NamespaceFrom { .. }
        | ExportKind::DefaultFunction(_) => Ok(()),
        ExportKind::Declaration(stmt) => compile_stmt(fc, prog, analysis, func_scopes, *stmt),
        ExportKind::DefaultClass(class) => {
            compile_class_declaration(fc, prog, analysis, func_scopes, class)
        }
        ExportKind::Default(value) => {
            let value = *value;
            if is_anonymous_definition(prog, value) {
                initialize_default_named(fc, prog, analysis, |fc| {
                    compile_value_named_by_key(fc, prog, analysis, func_scopes, value)
                })
            } else {
                let slot = root_slot(analysis, prog.atoms.default_binding)?;
                compile_expr(fc, prog, analysis, func_scopes, value)?;
                fc.emit_u16(Op::InitModuleVar, slot);
                fc.emit(Op::Pop);
                Ok(())
            }
        }
    }
}

/// Initialize `*default*` with an anonymous function or class that is named
/// `default` (ECMA-262 §16.2.3.7). `value` compiles it with that key below it,
/// so a class has the name before its static elements run.
pub(super) fn initialize_default_named(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    value: impl FnOnce(&mut FunctionCompiler) -> Result<(), CompileError>,
) -> Result<(), CompileError> {
    let slot = root_slot(analysis, prog.atoms.default_binding)?;
    let key = fc.add_name("default")?;
    fc.emit_u32(Op::PushConst, key);
    value(fc)?;
    fc.emit_u8(Op::PopUnder, 1);
    fc.emit_u16(Op::InitModuleVar, slot);
    fc.emit(Op::Pop);
    Ok(())
}
