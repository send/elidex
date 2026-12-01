//! Range mutating methods + Phase-A stubs (WHATWG DOM §5.6 "Interface Range").
//!
//! Split from sibling [`super::range_proto`] (Copilot R3 MIN — 1000-line
//! convention) to keep that module focused on the constructor /
//! accessors / non-mutating methods.  All natives here are wired
//! into `Range.prototype` from `register_range_global` in
//! `range_proto.rs`.
//!
//! `deleteContents` and `extractContents` commit their snapshot boundaries after
//! mutation. `insertNode` retains the registered boundaries updated by hooks.
//! `cloneContents`, `surroundContents`, and `createContextualFragment` are stubs
//! tracked by `#11-range-full-impl`.

#![cfg(feature = "engine")]

use elidex_dom_api::{Range, RangeId};

use super::super::value::{JsValue, NativeContext, VmError};

use super::range_proto::{arg_node, detached_range_error, require_range_receiver};

/// Copy the engine’s post-delete or post-extract boundaries to the registered range.
/// For cross-container operations it collapses to the original start, which can differ
/// from the boundary DOM §5.6 computes (`#11-range-delete-extract-new-boundary`).
fn commit_range_after_mutation(
    ctx: &mut NativeContext<'_>,
    id: RangeId,
    method: &'static str,
    mutated: &Range,
) -> Result<(), VmError> {
    // Caller has already gated entry on `host_if_bound`, but the
    // engine-indep mutation (`delete_contents` / etc.) routes
    // through `dom.remove_child` etc. which is a no-op if the VM
    // got unbound mid-operation (no realistic concurrent path).
    // Re-gate defensively.
    if ctx.host_if_bound().is_none() {
        return Err(detached_range_error(ctx, method));
    }
    let host = ctx.host();
    let (dom, registry) = host.split_dom_and_live_ranges();
    let applied = registry.with_range_mut(id, dom, |r, _| {
        r.start_container = mutated.start_container;
        r.start_offset = mutated.start_offset;
        r.end_container = mutated.end_container;
        r.end_offset = mutated.end_offset;
    });
    if applied.is_none() {
        return Err(detached_range_error(ctx, method));
    }
    Ok(())
}

pub(super) fn native_range_delete_contents(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_range_receiver(ctx, this, "deleteContents")?;
    // Mutating Range methods need `&mut EcsDom` + `&mut LiveRangeRegistry`
    // — the with_range_mut split gives `&EcsDom` only.  Snapshot the
    // Range, run the deletion through `&mut EcsDom`, then commit the
    // post-op boundary state back to the registry (Copilot R1).
    // Copilot R6: post-`Vm::unbind()` `split_dom_and_live_ranges`
    // asserts on null `dom_ptr`; gate on `host_if_bound`.
    if ctx.host_if_bound().is_none() {
        return Err(detached_range_error(ctx, "deleteContents"));
    }
    let mut range = {
        let host = ctx.host();
        let (dom, registry) = host.split_dom_and_live_ranges();
        registry
            .with_range(id, dom, |r, _| r.clone())
            .ok_or_else(|| detached_range_error(ctx, "deleteContents"))?
    };
    let records = {
        let host = ctx.host();
        let dom = host.dom();
        range.delete_contents(dom)
    };
    // Single delivery mechanism: push the childList records into the session
    // and drain them through `queue_mutation_record` as one indivisible step
    // (plan §4 F1 — an un-drained scratch is silently cleared at flush).
    ctx.vm.commit_notify_records(records);
    commit_range_after_mutation(ctx, id, "deleteContents", &range)?;
    Ok(JsValue::Undefined)
}

pub(super) fn native_range_extract_contents(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_range_receiver(ctx, this, "extractContents")?;
    if ctx.host_if_bound().is_none() {
        return Err(detached_range_error(ctx, "extractContents"));
    }
    let mut range = {
        let host = ctx.host();
        let (dom, registry) = host.split_dom_and_live_ranges();
        registry
            .with_range(id, dom, |r, _| r.clone())
            .ok_or_else(|| detached_range_error(ctx, "extractContents"))?
    };
    let (fragment, records) = {
        let host = ctx.host();
        let dom = host.dom();
        range.extract_contents(dom)
    };
    ctx.vm.commit_notify_records(records);
    commit_range_after_mutation(ctx, id, "extractContents", &range)?;
    Ok(JsValue::Object(ctx.vm.create_element_wrapper(fragment)))
}

pub(super) fn native_range_insert_node(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_range_receiver(ctx, this, "insertNode")?;
    let node = arg_node(ctx, args.first().copied(), "insertNode")?;
    if ctx.host_if_bound().is_none() {
        return Err(detached_range_error(ctx, "insertNode"));
    }
    // Copilot R13 (#2): read only the fields needed for the
    // engine-indep call; the snapshot+commit pattern is unsafe for
    // `insertNode` because the DOM ops fire `after_split_text` /
    // `after_insert` hooks that adjust the **registered** range, and
    // a clone-and-commit would overwrite those adjustments.
    let snapshot = {
        let host = ctx.host();
        let (dom, registry) = host.split_dom_and_live_ranges();
        registry
            .with_range(id, dom, |r, _| {
                (r.start_container, r.start_offset, r.collapsed())
            })
            .ok_or_else(|| detached_range_error(ctx, "insertNode"))?
    };
    let (start_container, start_offset, was_collapsed) = snapshot;

    // Build a transient `Range` purely as the argument carrier — the
    // engine-indep `insert_node` takes `&self` and reads only
    // `start_container` / `start_offset` from it.
    let mut transient = Range::new(start_container);
    transient.set_start(start_container, start_offset);
    transient.set_end(start_container, start_offset);

    let host = ctx.host();
    let dom = host.dom();
    let outcome = transient.insert_node(dom, node);

    match outcome {
        None => {
            // Map insertion failure to HierarchyRequestError. The engine implements only
            // part of DOM §5.6 “insert” step 6 (`#11-range-insert-node-validity`).
            Err(VmError::dom_exception(
                ctx.vm.well_known.dom_exc_hierarchy_request_error,
                "Failed to execute 'insertNode' on 'Range': \
                 the node could not be inserted at the start boundary \
                 (cycle, missing reference node, or orphan parent).",
            ))
        }
        Some((parent, new_offset, records)) => {
            // Single delivery mechanism: deliver the childList insertion
            // record(s) before the step-13 boundary commit. The drain is
            // bound to the push (plan §4 F1).
            ctx.vm.commit_notify_records(records);
            // DOM §5.6 “insert” step 13 tests whether the range is collapsed after
            // pre-insertion. This check uses the pre-call state
            // (`#11-range-insert-node-step13-timing`). Keep the hook-adjusted start.
            if was_collapsed {
                let host = ctx.host();
                let (dom, registry) = host.split_dom_and_live_ranges();
                let applied = registry.with_range_mut(id, dom, |r, _| {
                    r.end_container = parent;
                    r.end_offset = new_offset;
                });
                if applied.is_none() {
                    return Err(detached_range_error(ctx, "insertNode"));
                }
            }
            Ok(JsValue::Undefined)
        }
    }
}

// ---------------------------------------------------------------------------
// Stubs: cloneContents / surroundContents / createContextualFragment
// ---------------------------------------------------------------------------

/// VM-defined stub for DOM §5.6 cloneContents(), which returns the result
/// of cloning the range contents into a DocumentFragment.
/// Full impl tracked at `#11-range-full-impl`.
pub(super) fn native_range_clone_contents(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let _ = require_range_receiver(ctx, this, "cloneContents")?;
    Err(VmError::dom_exception(
        ctx.vm.well_known.dom_exc_not_supported_error,
        "Failed to execute 'cloneContents' on 'Range': \
         deep-clone of Range contents is not yet implemented.",
    ))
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
