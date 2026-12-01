//! The failure half of an engine-facing boundary's result.

/// The step failed, and the engine has already surfaced the error on the
/// trigger's channel (a throw into the running script, a rejection, or a
/// report), or on the caller's own channel (for `eval` / `drain_timers`, the
/// message in `EvalResult::error`).
///
/// Each boundary keeps its own success type and returns
/// `Result<T, ScriptFailure>`. The type carries no value (a JS value does not
/// cross into an engine-independent crate) and no kind: no caller across the
/// boundary reads one. A caller that receives it does nothing further to
/// surface the error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptFailure;
