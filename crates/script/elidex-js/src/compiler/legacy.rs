//! The lowering of LegacySemantics: the one place that emits its instructions.
//! The compiler asks it at each kind of site, and it either emits what the site
//! means in code that is not strict, or declines and the core instruction is
//! emitted.

use crate::scope::ScopeAnalysis;
use crate::vm::CompileOptions;

use super::expr_assign::WriteForm;
use super::function::FunctionCompiler;

/// Whether [`Lowering`] has emitted the code of a site.
#[must_use]
#[derive(PartialEq, Eq)]
pub(super) enum Lowered {
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    Emitted,
    Declined,
}

/// What a compile lowers, from its options. A build without LegacySemantics has
/// no fact in them, and every question is declined.
#[derive(Clone, Copy)]
pub(super) struct Lowering(CompileOptions);

impl Lowering {
    pub(super) fn new(options: CompileOptions) -> Self {
        Self(options)
    }

    /// For tests that build a function compiler by hand.
    #[cfg(test)]
    pub(super) fn declines() -> Self {
        Self(CompileOptions::not_installed())
    }
}

#[cfg(all(feature = "engine", feature = "compat-webapi"))]
impl Lowering {
    /// Whether a site is lowered: LegacySemantics is installed and the code
    /// there is not strict. What decides is the scope of the site, not the
    /// function around it.
    fn applies(self, fc: &FunctionCompiler, analysis: &ScopeAnalysis) -> bool {
        self.0.installs_legacy_semantics() && !analysis.scopes[fc.current_scope_idx].is_strict
    }

    /// `[reference value -- value]`: the write of a plain `=` to a global name
    /// in code that is not strict.
    pub(super) fn store_global_name(
        self,
        fc: &mut FunctionCompiler,
        analysis: &ScopeAnalysis,
        name: u32,
        ic: u32,
        form: WriteForm,
    ) -> Lowered {
        if form == WriteForm::PlainAssignment && self.applies(fc, analysis) {
            fc.emit_u32_u32(crate::bytecode::opcode::Op::LegacySetGlobalRef, name, ic);
            Lowered::Emitted
        } else {
            Lowered::Declined
        }
    }
}

#[cfg(not(all(feature = "engine", feature = "compat-webapi")))]
impl Lowering {
    #[allow(clippy::unused_self)] // The other rows read the fact it holds.
    pub(super) fn store_global_name(
        self,
        _fc: &mut FunctionCompiler,
        _analysis: &ScopeAnalysis,
        _name: u32,
        _ic: u32,
        _form: WriteForm,
    ) -> Lowered {
        Lowered::Declined
    }
}
