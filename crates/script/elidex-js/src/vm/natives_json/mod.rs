//! `JSON.stringify` and `JSON.parse` (ECMA-262 §25.5).
//!
//! Split along the module's natural seam — the serializer and the parser share
//! nothing but the depth cap below — so neither half carries the other's weight
//! (CLAUDE.md 1000-line touch-time split; Codex R7). The re-exports keep every
//! call site's path unchanged.

use super::value::VmError;

mod parse;
mod stringify;

pub(in crate::vm) use parse::native_json_parse;
#[cfg(feature = "engine")]
pub(in crate::vm) use parse::parse_json_str;
pub(in crate::vm) use stringify::native_json_stringify;
#[cfg(feature = "engine")]
pub(in crate::vm) use stringify::{
    stringify_data_graph, stringify_for_structured_shortcut, stringify_to_string,
};

/// Maximum nesting depth shared by the three recursive JSON walkers:
/// `JSON.parse`'s parser (`parse_array` / `parse_object`), `JSON.stringify`'s
/// serializer, and the reviver walk `internalize` (a reviver can install
/// cyclic or arbitrarily deep graphs after the parser's own cap has passed).
/// Exceeding it is a catchable `RangeError` ([`depth_exceeded`]) rather than a
/// Rust-stack-overflow abort. This bounds each walker's *own* recursion only.
/// Recursion through re-entry is not bounded here: a reviver that calls
/// `JSON.parse` again with itself starts a fresh walk at depth 0. That is
/// native -> JS -> native recursion, the same class as any recursive callback
/// into JS (the VM has no call-depth guard: `#11-vm-call-depth-guard`), and out of scope for this constant.
///
/// Release matches V8's ~1000 and was verified to hold for all three walkers
/// (depth 990 passes, 1000+ throws).
///
/// Debug builds use 600. The value applies to every consumer of the walkers:
/// the parser, `JSON.stringify`, the reviver walk, and through them (among others)
/// `stringify_for_structured_shortcut` (postMessage / history.state) and the
/// Body mixin's `JSON.parse`. Debug and release therefore diverge at 600 vs
/// 1000 for all of them. The binding constraint is `internalize`: measured
/// 2026-11-05 at `c3965fdc` (re-measure by varying the `chain_reviver` depth in
/// `tests_json.rs`) on a 2 MiB thread (the smallest stack the VM runs on: a
/// thread Rust starts by default, where the unit tests run; page script gets
/// more), its debug frames use about 2.7 KiB/level: 760 levels pass, 770
/// overflow. `stringify` passed 790 and the parser 800 on the same thread.
/// 600 = 760 less >= 20% (608), rounded down to a multiple of 50. The
/// `parse_reviver_*` cells in `tests_json.rs` (cap - 10 must pass) ratchet
/// this against frame growth. An iterative `internalize` would remove the
/// constraint; iterative walks for all three are `#11-vm-json-walkers-iterative`.
///
/// Thread survey: every thread that runs page script (a tab's content thread, a
/// cross-origin iframe, a dedicated worker, a service worker) is started by
/// `elidex_plugin::spawn_script_thread` with `SCRIPT_THREAD_STACK_SIZE`; the
/// event-loop main thread runs no content VM except the test-only inline
/// `build_pipeline` path. Re-check when this goes stale:
/// `git grep -n 'thread::spawn\|stack_size\|RUST_MIN_STACK' -- crates`.
#[cfg(debug_assertions)]
pub(in crate::vm) const MAX_JSON_DEPTH: usize = 600;
#[cfg(not(debug_assertions))]
pub(in crate::vm) const MAX_JSON_DEPTH: usize = 1000;

/// Message of the depth-cap `RangeError` (see [`depth_exceeded`]).
pub(in crate::vm) const DEPTH_EXCEEDED_MSG: &str = "Maximum JSON nesting depth exceeded";

/// The single error every walker raises past [`MAX_JSON_DEPTH`].
pub(in crate::vm) fn depth_exceeded() -> VmError {
    VmError::range_error(DEPTH_EXCEEDED_MSG)
}
