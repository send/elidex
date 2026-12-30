//! JavaScript engine for elidex (ES2020+, pure Rust).
//!
//! The parser produces an arena-allocated AST with byte-offset spans on every
//! node; the compiler turns it into bytecode that the VM runs.
//!
//! # Features
//! - Byte-oriented lexer + recursive descent + Pratt expression parser
//! - ES2020+ baseline, with the syntax of strict mode
//! - Error recovery: partial AST returned even on syntax errors
//! - Arena allocation with typed `NodeId` references
//! - Post-parse scope analysis
//!
//! # Design Policy: strict mode syntax
//!
//! The parser takes the syntax of strict mode. Of what ECMA-262 has beyond it,
//! `with`, legacy octal literals and octal escapes in string literals, and the
//! legacy hoisting of function declarations in blocks belong to
//! LegacySemantics; the Annex B features (HTML-like comments, the
//! `Object.prototype.__proto__` accessor, relaxed `RegExp` syntax in non-unicode
//! mode) belong to AnnexB. The comments are read in `lexer/annex_b.rs`. The
//! lowering of LegacySemantics is in `compiler/legacy.rs` and the bodies of its
//! instructions are in `vm/legacy/`.
//! See `docs/design` for rationale.

// Source positions are always < 4GB in a JS parser.
#![allow(clippy::cast_possible_truncation)]

pub mod arena;
pub mod ast;
pub mod atom;
pub mod bytecode;
pub mod compiler;
pub mod error;
pub mod regexp;
pub mod span;
mod stack_guard;
pub mod token;
pub mod wtf16;
// Native functions share a fixed `fn(...) -> Result<JsValue, VmError>` pointer
// signature even when infallible, so wraps are inherent to the design.
#[allow(clippy::unnecessary_wraps)]
pub mod vm;

#[cfg(feature = "engine")]
mod engine;
#[cfg(feature = "engine")]
pub use engine::ElidexJsEngine;

#[cfg(test)]
#[cfg(feature = "engine")]
mod tests_call_listener;
#[cfg(test)]
#[cfg(feature = "engine")]
mod tests_dispatch_integration;
#[cfg(test)]
#[cfg(feature = "engine")]
mod tests_engine_common;
#[cfg(test)]
#[cfg(feature = "engine")]
mod tests_engine_s1a;
#[cfg(test)]
#[cfg(feature = "engine")]
mod tests_engine_s1b;
#[cfg(test)]
#[cfg(feature = "engine")]
mod tests_engine_s1c;
#[cfg(test)]
#[cfg(feature = "engine")]
mod tests_engine_s1d;

#[cfg(test)]
#[cfg(feature = "engine")]
mod tests_engine_s2;

#[cfg(test)]
#[cfg(feature = "engine")]
mod tests_engine_s6a;

#[cfg(test)]
#[cfg(feature = "engine")]
mod tests_webapi_gate;

mod lexer;
mod parser;
mod scope;

pub use arena::{Arena, NodeId};
pub use ast::{Program, ProgramKind};
pub use atom::{Atom, StringInterner};
pub use error::{JsParseError, JsParseErrorKind, ParseOutput};
pub use scope::{Binding, BindingKind, PrivateKind, Scope, ScopeAnalysis, ScopeKind, ScopePart};
pub use span::Span;

/// Parse source as a Script of a realm with `options`. Always returns a
/// `Program` (possibly with Error nodes).
pub(crate) fn parse_script_with(source: &str, options: vm::CompileOptions) -> ParseOutput {
    parser::Parser::new(source, ProgramKind::Script, options).parse()
}

/// [`parse_script_with`] with nothing installed, for tests.
#[cfg(test)]
pub(crate) fn parse_script(source: &str) -> ParseOutput {
    parse_script_with(source, vm::CompileOptions::not_installed())
}

/// Parse source as a Module, for tests: nothing loads one yet. Always returns a
/// `Program` (possibly with Error nodes).
#[cfg(test)]
pub(crate) fn parse_module(source: &str) -> ParseOutput {
    parser::Parser::new(
        source,
        ProgramKind::Module,
        vm::CompileOptions::not_installed(),
    )
    .parse()
}

/// Post-parse scope analysis. Skips Error nodes gracefully.
#[must_use]
pub fn analyze_scopes(program: &Program) -> ScopeAnalysis {
    scope::analyze(program)
}
