//! P0a-1 cells (`docs/plans/2026-11-vm-stack-safety-guard-p0a1.md` §6): the
//! resource-limit error's identity, the choke-point checks' placement, the
//! `Vm::eval` boundary (D-13), the catchability fixes B-1 / B-2 and the
//! internal-reaction sink (D-16).
//!
//! Each placement cell takes its `n` from `resource_limit::count` on a dry run
//! of the same body, then arms `resource_limit::inject` with it; a cell that
//! arms a body's own outermost entry arms check #1 with no dry run.
//!
//! Split by seam to keep each file under the 1000-line convention (PM 1227):
//! this file holds the shared helpers and fixtures;
//!
//! - [`entry`] — identity, CP-1 / CP-2 / CP-3, D-13, B-1 / B-2;
//! - `frame` — the question before a frame is pushed
//!   (`docs/plans/2026-12-vm-frame-depth-limit.md` §6);
//! - [`sink`] — D-16, the failed internal reaction step's owner;
//! - `boundary` — the engine boundary (D-14, D-15, async start);
//! - `handler` — an event handler's source at its first compile (D-1, D-2) and
//!   the VM dispatch loop's report (D-5);
//! - `html` — `history` and the worker scope (D-6, D-7, D-10, D-11).

use super::super::error::{report_count::count as count_reports, STACK_EXHAUSTED_MSG};
use super::super::resource_limit::{
    check_frame, count, inject, with_slot_limit, CheckKind, EntryKind, InjectAt, MAX_JS_FRAMES,
    MAX_STACK_SLOTS,
};
use super::super::value::{JsValue, ObjectId, ObjectKind, PromiseStatus, VmError, VmErrorKind};
use super::super::Vm;
use crate::bytecode::opcode::Op;
use crate::compiler::{CompileError, CompileErrorKind};

/// The string a script evaluates to.  Local, not `test_helpers::eval_str`:
/// that module is `engine`-only, and these cells also build in the
/// `default` row.
fn eval_str(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(sid) => vm.inner.strings.get_utf8(sid),
        other => panic!("expected string from {source:?}, got {other:?}"),
    }
}

fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool from {source:?}, got {other:?}"),
    }
}

fn eval_object(vm: &mut Vm, source: &str) -> ObjectId {
    match vm.eval(source).unwrap() {
        JsValue::Object(id) => id,
        other => panic!("expected object from {source:?}, got {other:?}"),
    }
}

/// The number of `kind` checks `body` performs; panics when it performs none
/// (the dry run must reach the check the cell arms).
fn dry_run(kind: CheckKind, body: impl FnOnce()) -> u32 {
    let ((), n) = count(kind, body);
    assert!(n >= 1, "the dry run performed no {kind:?} check");
    n
}

fn assert_resource_limit<T: std::fmt::Debug>(result: Result<T, VmError>, what: &str) {
    match result {
        Err(e) => assert!(
            e.is_resource_limit(),
            "{what}: expected a ResourceLimit error, got {e:?}"
        ),
        Ok(v) => panic!("{what}: expected a ResourceLimit error, got Ok({v:?})"),
    }
}

/// Run `body` against a fresh VM bound to a fresh document (unbound again on
/// return or unwind, by `with_bound_vm`'s guard).
#[cfg(feature = "engine")]
fn with_doc_vm(body: impl FnOnce(&mut Vm)) {
    super::super::test_helpers::with_bound_vm(
        |vm, session, dom, doc| {
            #[allow(unsafe_code)]
            // SAFETY: `with_bound_vm` keeps `session` / `dom` live until its
            // guard unbinds.
            unsafe {
                super::super::test_helpers::bind_vm(vm, session, dom, doc);
            }
        },
        body,
    );
}

mod entry;
mod frame;
mod sink;

#[cfg(feature = "engine")]
mod boundary;
#[cfg(feature = "engine")]
mod handler;
#[cfg(feature = "engine")]
mod html;
