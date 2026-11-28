//! P0a-1 cells (`docs/plans/2026-11-vm-stack-safety-guard-p0a1.md` §6): the
//! resource-limit error's identity, the choke-point checks' placement, the
//! `Vm::eval` boundary (D-13), the catchability fixes B-1 / B-2 and the
//! internal-reaction sink (D-16).
//!
//! Each placement cell takes its `n` from `resource_limit::count` on a dry run
//! of the same body, then arms `resource_limit::inject` with it.
//!
//! Split by seam to keep each file under the 1000-line convention (PM 1227):
//! this file holds the shared helpers and fixtures;
//!
//! - [`entry`] — identity, CP-1 / CP-2 / CP-3, D-13, B-1 / B-2;
//! - [`sink`] — D-16, the failed internal reaction step's owner;
//! - `boundary` — the engine boundary (D-14, D-15, async start).

use super::super::error::STACK_EXHAUSTED_MSG;
use super::super::resource_limit::{count, inject, CheckKind, EntryKind, InjectAt};
use super::super::value::{JsValue, ObjectId, VmError, VmErrorKind};
use super::super::Vm;
use crate::compiler::{CompileError, CompileErrorKind};

fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool from {source:?}, got {other:?}"),
    }
}

fn eval_string(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(sid) => vm.inner.strings.get_utf8(sid),
        other => panic!("expected string from {source:?}, got {other:?}"),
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

/// A VM bound to a fresh session and document (boxed, so the bound
/// pointers stay put while the tuple moves).
#[cfg(feature = "engine")]
fn bound_vm() -> (
    Vm,
    Box<elidex_script_session::SessionCore>,
    Box<elidex_ecs::EcsDom>,
    elidex_ecs::Entity,
) {
    let mut vm = Vm::new();
    let mut session = Box::new(elidex_script_session::SessionCore::new());
    let mut dom = Box::new(elidex_ecs::EcsDom::new());
    let doc = dom.create_document_root();
    #[allow(unsafe_code)]
    unsafe {
        super::super::test_helpers::bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    (vm, session, dom, doc)
}

mod entry;
mod sink;

#[cfg(feature = "engine")]
mod boundary;
