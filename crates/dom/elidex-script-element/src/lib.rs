//! The script element processing model (WHATWG HTML §4.12.1.1).
//!
//! [`prepare()`] decides whether a script element runs, from what source, and
//! when. It reads the tree and keeps its state in
//! [`ScriptState`](elidex_ecs::ScriptState) on the element; it neither
//! fetches nor runs anything. The caller does both.

mod consumer;
mod execute;
mod prepare;
mod script_type;

pub use consumer::{clear_force_async, handle_mutation, is_async};
pub use execute::{current_script, ResolvedScript, ScriptHost, ScriptResult};
pub use prepare::{prepare, PreparedScript, ScriptSchedule, ScriptSource};

#[cfg(test)]
mod tests;
