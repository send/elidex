//! The script element processing model (WHATWG HTML §4.12.1.1).
//!
//! [`prepare()`] decides whether a script element runs, from what source, and
//! when. It reads the tree and keeps its state in
//! [`ScriptState`](elidex_ecs::ScriptState) on the element; it neither
//! fetches nor runs anything. The caller does both.

mod consumer;
mod encoding;
mod execute;
mod external;
pub mod loading;
pub use external::{
    response_mime, retire_scripts, script_text, settle, CrossOrigin, ParserAsync, ScriptOptions,
};
mod prepare;
mod script_type;

pub use consumer::{handle_mutation, is_async, run_insertions, Insertions};
pub use execute::{
    current_script, execute_ready, queue_load_if_ready, ClassicScript, ReadyScript, ScriptHost,
    ScriptResult,
};
pub use prepare::{prepare, ActiveDocument, PreparedScript, ScriptSchedule, ScriptSource};

/// The encoding captured during preparation for use by the script loader.
pub use encoding::ScriptEncoding;

#[cfg(test)]
mod tests;
