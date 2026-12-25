//! `fetch(input, init?)` host global (WHATWG Fetch §5.1).
//!
//! Routes a JS-level fetch request through the embedding-supplied
//! [`elidex_net::broker::NetworkHandle`] (see
//! `Vm::install_network_handle`) and returns a Promise that
//! settles when the broker reply lands on a subsequent
//! [`super::super::Vm::tick_network`] call.
//!
//! ## Async lifecycle (M4-12 PR5-async-fetch)
//!
//! 1. [`native_fetch`] parses arguments, builds an
//!    [`elidex_net::Request`], and calls
//!    [`elidex_net::broker::NetworkHandle::fetch_async`] which
//!    returns a `elidex_net::FetchId` immediately.
//! 2. The Promise is created Pending and stored in
//!    [`super::super::VmInner::pending_fetches`] keyed by `FetchId`.
//!    If `init.signal` is set, the fetch_id is also pushed to
//!    [`super::super::VmInner::fetch_abort_observers`]`[signal_id]`
//!    and a reverse entry written to
//!    [`super::super::VmInner::fetch_signal_back_refs`] for O(1)
//!    prune on broker reply.
//! 3. The shell event loop later calls `vm.tick_network()`, which
//!    drains [`elidex_net::broker::NetworkHandle::drain_events`].
//!    For each `FetchResponse(id, result)`, the matching entry is
//!    removed from `pending_fetches`; the Promise is fulfilled with
//!    a fresh `Response` (success path) or rejected with a
//!    `TypeError("Failed to fetch: ...")` (broker error / abort).
//! 4. Mid-flight `controller.abort()` settles the Promise
//!    synchronously via [`super::abort::abort_signal`] (see that
//!    module for the fan-out).  The eventual broker reply for
//!    that fetch is silently dropped because its `pending_fetches`
//!    entry was already removed.
//!
//! ## Phase 2 scope (preserved)
//!
//! - Request construction follows the same path as `new Request`.
//!   The fetch binding also converts init.signal and checks for abort.
//! - Errors map per WHATWG §5.2: network failures / missing
//!   handle / bad URL / bad body all reject with **`TypeError`**
//!   (not `DOMException`).  Spec-prescribed text is
//!   `"Failed to fetch"`; the broker's error message is appended
//!   for diagnostics.
//! - Response is converted via the VM's existing Response
//!   scaffolding: new `ObjectKind::Response`, companion `Headers`
//!   with `Immutable` guard, body bytes in the shared
//!   `body_data` map.  `response_type` is `Basic` for successful
//!   responses (CORS classification lands with PR5-cors).
//!
//! ## File layout
//!
//! Originally a single `fetch.rs` (~1140 LoC); split out into the
//! project's standard 1000-line file convention as part of M4-12
//! PR-file-split-b (slot #10.5b):
//!
//! - this `mod.rs` — registration + [`native_fetch`] entry +
//!   the pre-flight abort check after shared Request construction.
//! - [`dispatch`] — [`elidex_net::Request`] construction
//!   (`build_net_request` + the auto-attached
//!   header helpers).
//! - [`response_install`] — broker reply → VM `Response` object
//!   ([`create_response_from_net`]).

#![cfg(feature = "engine")]

mod dispatch;
mod response_install;

pub(super) use response_install::create_response_from_net;

use super::super::shape::PropertyAttrs;
use super::super::value::{JsValue, NativeContext, VmError};
use super::super::VmInner;
use super::blob::reject_promise_sync;
use super::request_response::{prepare_request, Operation};
use dispatch::build_net_request;
use elidex_dom_api::abort::AbortSignalGraph;

// ---------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------

impl VmInner {
    /// Install the `fetch` global.  Runs during `register_globals()`
    /// after `register_response_global` (so `response_prototype` is
    /// populated when the first fetch response is constructed).
    pub(in crate::vm) fn register_fetch_global(&mut self) {
        self.register_scope_function("fetch", native_fetch, PropertyAttrs::DATA);
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

/// Fetch #dom-global-fetch. Web IDL #dfn-create-operation-function,
/// exception step 1, rejects the promise for argument errors too.
fn native_fetch(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let promise = super::super::natives_promise::create_promise(ctx.vm);

    // Root `promise` across every subsequent allocation.
    // `alloc_object` contract requires callers to root any
    // `ObjectId` reachable only through a Rust local whenever a
    // later alloc could trigger GC (see `vm/mod.rs::alloc_object`
    // and `vm/temp_root.rs`'s contract docs).  The guard below pushes the
    // Promise onto the VM stack; `temp_holder` + shadowed `ctx`
    // reborrow the guard so the rest of the function reads and
    // writes vm state through the rooted path without touching
    // the original outer `ctx` (whose `&mut vm` is borrowed by
    // the guard and thus frozen until the guard drops).
    //
    // Current runtime has `gc_enabled = false` inside every
    // native call, so the racy alloc-during-GC path this guards
    // against is unreachable today — but matching the invariant
    // elsewhere in the VM (`wrap_in_array_iterator`, event
    // constructors) keeps the codebase uniform and protects
    // against future refactors that relax the gate.
    let mut g = ctx.vm.push_temp_root(JsValue::Object(promise));
    let mut temp_holder = super::super::value::NativeContext::new_call(&mut g);
    let ctx = &mut temp_holder;

    // Fetch #dom-global-fetch steps 2–4. Construct before checking abort.
    let prepared = match prepare_request(ctx, args, Operation::Fetch) {
        Ok(request) => request,
        Err(err) => {
            let reason = ctx.vm.vm_error_to_thrown(&err);
            reject_promise_sync(ctx.vm, promise, reason);
            return Ok(JsValue::Object(promise));
        }
    };

    let signal = prepared.signal;
    if let Some(signal_id) = signal {
        if let Some(reason) = ctx.vm.abort_reason(signal_id) {
            reject_promise_sync(ctx.vm, promise, reason);
            return Ok(JsValue::Object(promise));
        }
    }

    // Build the broker-level Request.  Any validation failure
    // settles the Promise directly — no synchronous throw.
    let (request, cors_meta) = match build_net_request(ctx, prepared) {
        Ok(pair) => pair,
        Err(err) => {
            let reason = ctx.vm.vm_error_to_thrown(&err);
            reject_promise_sync(ctx.vm, promise, reason);
            return Ok(JsValue::Object(promise));
        }
    };

    // No handle installed → reject immediately.  Matches
    // `NetworkHandle::disconnected()` semantics for callers that
    // never wired up a broker.
    let Some(handle) = ctx.vm.network_handle.clone() else {
        let err = VmError::type_error("Failed to fetch: no NetworkHandle installed on this VM");
        let reason = ctx.vm.vm_error_to_thrown(&err);
        reject_promise_sync(ctx.vm, promise, reason);
        return Ok(JsValue::Object(promise));
    };

    // Async broker dispatch.  Returns a `FetchId` immediately; the
    // reply lands on a future `vm.tick_network()` invocation.  The
    // pending Promise is registered in `pending_fetches` so the
    // tick handler can find it; if `signal` was supplied, the
    // fetch_id is also added to the abort fan-out so a
    // `controller.abort()` can route a CancelFetch to the broker
    // and reject the Promise synchronously.
    let fetch_id = handle.fetch_async(request);
    ctx.vm.pending_fetches.insert(fetch_id, promise);
    ctx.vm.pending_fetch_cors.insert(fetch_id, cors_meta);
    if let Some(signal_id) = signal {
        ctx.vm
            .fetch_abort_observers
            .entry(signal_id)
            .or_default()
            .push(fetch_id);
        ctx.vm.fetch_signal_back_refs.insert(fetch_id, signal_id);
    }

    Ok(JsValue::Object(promise))
}
