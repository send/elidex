//! Bytecode IR for the elidex-js engine (Stage 2).
//!
//! Defines a stack-based bytecode instruction set and compilation units
//! for ES2020+ JavaScript. The bytecode is produced by the compiler
//! (see [`crate::compiler`]) and consumed by the interpreter (M4-10).

pub mod compiled;
pub(crate) mod control;
pub mod disasm;
pub mod module;
pub mod opcode;
#[cfg(test)]
mod opcode_numbers;
pub mod source_map;

pub use compiled::{CompiledFunction, CompiledScript, Constant, ExceptionHandler, UpvalueDesc};
pub use module::{CompiledModule, ModuleDeclarations};
pub use opcode::Op;
pub use source_map::SourceMap;
