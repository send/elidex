//! What a module compiles to: its two functions and the declarations that
//! linking reads (ECMA-262 §16.2.1.7.1 ParseModule).
//!
//! Strings are held as UTF-16 units. A name is in [`ModuleDeclarations::names`]
//! once, and every entry that needs one holds its [`NameId`].

use super::compiled::CompiledFunction;

/// A compiled module, from which `Vm::parse_module` makes a module record. The
/// record takes the requests; nothing runs the two functions, which do not leave
/// the crate.
#[derive(Debug)]
pub struct CompiledModule {
    /// What the module evaluates.
    pub(crate) body: CompiledFunction,
    /// Creates the function objects of the top-level function declarations
    /// and stores each in its slot.
    pub(crate) instantiation: CompiledFunction,
    pub declarations: ModuleDeclarations,
}

/// An index into [`ModuleDeclarations::names`].
pub type NameId = u32;

/// The declarations of a module. A `slot` is a position in `slots`, a
/// `request` an index into `requests`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ModuleDeclarations {
    /// Each name once.
    pub names: Vec<Vec<u16>>,
    /// The bindings of the module's environment, in the order of their
    /// positions, which the instructions on a module slot take.
    pub slots: Vec<SlotDeclaration>,
    /// The specifiers the module asks for, each once, in the order of their
    /// first occurrence.
    pub requests: Vec<ModuleRequest>,
    pub imports: Vec<ImportEntry>,
    pub local_exports: Vec<LocalExport>,
    pub indirect_exports: Vec<IndirectExport>,
    /// The requests of `export * from`.
    pub star_exports: Vec<u32>,
    /// Whether the top level has an `await` or a `for await` (`HasTLA`).
    pub has_top_level_await: bool,
}

/// One binding of the module's environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotDeclaration {
    pub name: NameId,
    pub kind: SlotKind,
}

/// How the binding of a slot is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    Var,
    Function,
    Let,
    Const,
    Class,
    Import,
}

/// A module that another asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleRequest {
    pub specifier: Vec<u16>,
}

/// What an import or an indirect export takes from the requested module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportName {
    /// The export of this name.
    Name(NameId),
    /// The namespace object.
    Namespace,
}

/// A binding that the module imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportEntry {
    pub request: u32,
    pub import_name: ImportName,
    pub slot: u16,
}

/// An export of a binding of the module itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalExport {
    pub slot: u16,
    pub export_name: NameId,
}

/// An export of something that another module exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndirectExport {
    pub request: u32,
    pub import_name: ImportName,
    pub export_name: NameId,
}
