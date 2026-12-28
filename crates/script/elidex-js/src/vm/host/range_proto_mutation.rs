//! Range mutating methods + Phase-A stubs (WHATWG DOM §5.6 "Interface Range").
//!
//! Split from sibling [`super::range_proto`] (Copilot R3 MIN — 1000-line
//! convention) to keep that module focused on the constructor /
//! accessors / non-mutating methods.  All natives here are wired
//! into `Range.prototype` from `register_range_global` in
//! `range_proto.rs`.
//!
//! Mutations operate directly on the registered live range.
//! `surroundContents` and `createContextualFragment` are stubs
//! tracked by `#11-range-full-impl`.

#![cfg(feature = "engine")]

use super::dom_bridge::dom_api_error_to_vm_error;
use elidex_dom_api::{range::LiveRangeRef, RangeId};

use super::super::value::{JsValue, NativeContext, VmError};

use super::range_proto::{arg_node, detached_range_error, require_range_receiver};

pub(super) fn live_range(
    ctx: &mut NativeContext<'_>,
    id: RangeId,
    method: &'static str,
) -> Result<LiveRangeRef, VmError> {
    ctx.host_if_bound()
        .and_then(|host| host.live_range_registry.range_ref(id))
        .ok_or_else(|| detached_range_error(ctx, method))
}

pub(super) fn native_range_delete_contents(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_range_receiver(ctx, this, "deleteContents")?;
    let range = live_range(ctx, id, "deleteContents")?;
    let records = range.delete_contents(ctx.host().dom());
    ctx.vm.commit_notify_records(records);
    Ok(JsValue::Undefined)
}

pub(super) fn native_range_extract_contents(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    contents(ctx, this, "extractContents", LiveRangeRef::extract_contents)
}

pub(super) fn native_range_clone_contents(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    contents(ctx, this, "cloneContents", LiveRangeRef::clone_contents)
}

fn contents(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &'static str,
    run: impl FnOnce(
        &LiveRangeRef,
        &mut elidex_ecs::EcsDom,
        &mut Vec<elidex_script_session::MutationRecord>,
    ) -> Result<elidex_ecs::Entity, elidex_script_session::DomApiError>,
) -> Result<JsValue, VmError> {
    let id = require_range_receiver(ctx, this, method)?;
    let range = live_range(ctx, id, method)?;
    let mut records = Vec::new();
    let result = run(&range, ctx.host().dom(), &mut records);
    ctx.vm.commit_notify_records(records);
    let fragment = result.map_err(|e| dom_api_error_to_vm_error(ctx.vm, e))?;
    Ok(JsValue::Object(ctx.vm.create_element_wrapper(fragment)))
}

pub(super) fn native_range_insert_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_range_receiver(ctx, this, "insertNode")?;
    let node = arg_node(ctx, args.first().copied(), "insertNode")?;
    let range = live_range(ctx, id, "insertNode")?;
    let records = range
        .insert_node(ctx.host().dom(), node)
        .map_err(|e| dom_api_error_to_vm_error(ctx.vm, e))?;
    ctx.vm.commit_notify_records(records);
    Ok(JsValue::Undefined)
}

/// VM-defined stub for DOM §5.6 surroundContents(). On success, steps 5–7
/// insert newParent, append the extracted fragment, and select newParent.
/// Full impl tracked at `#11-range-full-impl`.
pub(super) fn native_range_surround_contents(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let _ = require_range_receiver(ctx, this, "surroundContents")?;
    // Convert the Node argument before reporting the stub error (`#11-range-full-impl`).
    let _ = arg_node(ctx, args.first().copied(), "surroundContents")?;
    Err(VmError::dom_exception(
        ctx.vm.well_known.dom_exc_not_supported_error,
        "Failed to execute 'surroundContents' on 'Range': \
         surround-with-parent is not yet implemented.",
    ))
}

/// elidex-specific `NotSupportedError` placeholder pending parser
/// wiring. HTML §8.5.8 step 7 returns the fragment parsing result.
/// Full impl tracked at `#11-range-full-impl`.
pub(super) fn native_range_create_contextual_fragment(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let _ = require_range_receiver(ctx, this, "createContextualFragment")?;
    let _ = args.first().copied().unwrap_or(JsValue::Undefined);
    Err(VmError::dom_exception(
        ctx.vm.well_known.dom_exc_not_supported_error,
        "Failed to execute 'createContextualFragment' on 'Range': \
         HTML-parser wiring for fragment parsing is not yet implemented.",
    ))
}

#[test]
fn contents_commits_removal_before_error() {
    use crate::vm::test_helpers::{eval_str, with_page};
    use elidex_script_session::{apply_remove_child, DomApiError, DomApiErrorKind};

    with_page(|vm| {
        let fail = vm.inner.create_native_function("fail", |ctx, this, _| {
            contents(ctx, this, "extractContents", |live, dom, records| {
                let parent = live.read(dom).unwrap().start_container;
                let child = dom.get_first_child(parent).unwrap();
                records.push(apply_remove_child(dom, parent, child).unwrap());
                Err(DomApiError {
                    kind: DomApiErrorKind::InvalidStateError,
                    message: "failure after removal".into(),
                })
            })
        });
        vm.set_global("fail", JsValue::Object(fail));
        let got = eval_str(
            vm,
            r"
            var p=document.createElement('p'), i=document.createElement('i');
            p.appendChild(i);
            var r=document.createRange(); r.selectNodeContents(p);
            var observer=new MutationObserver(function(){});
            observer.observe(p,{childList:true});
            var error='';
            try {fail.call(r)} catch(e){error=e.name}
            var records=observer.takeRecords();
            [error,records.length,records.length===1 && records[0].removedNodes[0]===i].join(':')
        ",
        );
        assert_eq!(got, "InvalidStateError:1:true");
    });
}
