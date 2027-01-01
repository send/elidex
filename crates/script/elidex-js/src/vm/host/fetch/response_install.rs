//! Materialise a [`FilteredResponse`] into a VM
//! `Response` object.  Called from
//! `super::super::fetch_tick::settle_fetch` once the broker
//! reply lands during `vm.tick_network()`.

use super::super::super::value::{JsValue, Object, ObjectId, ObjectKind, PropertyStorage, VmError};
use super::super::super::{shape, VmInner};
use super::super::headers::HeadersGuard;
use super::super::request_response::ResponseState;
use super::delivery::FilteredResponse;

/// Install a Fetch §5.5 Response with immutable Headers.
pub(in crate::vm::host) fn create_response_from_net(
    vm: &mut VmInner,
    response: FilteredResponse,
) -> Result<ObjectId, VmError> {
    // Web IDL ByteString maps each byte to one code unit.
    let units: Vec<_> = response
        .status_message
        .iter()
        .copied()
        .map(u16::from)
        .collect();
    let status_text_sid = super::super::request_response::intern_status_text(vm, &units)?;
    let proto = vm.response_prototype;
    let inst_id = vm.alloc_object(Object {
        kind: ObjectKind::Response,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });

    // Root the freshly-allocated Response across the next two
    // allocations (the companion `create_headers` + the per-name
    // / per-value `intern` calls).  Before `response_states`
    // stores `inst_id` near the end of this function, the new
    // Response is reachable only through this Rust local — per
    // `alloc_object`'s contract, any subsequent alloc that
    // triggers GC would reclaim it.  Same defensive invariant
    // as `wrap_in_array_iterator` (R10) and `native_fetch`
    // (R13).
    let mut g = vm.push_temp_root(JsValue::Object(inst_id));

    // Companion Headers — allocate mutable, splice, then flip
    // to Immutable (matches `new Response(...)` contract).
    //
    // `headers_id` is also rooted across the header-splice work.
    // `headers_states` is **not** itself a GC root (see
    // `gc::mark_roots` — the entry is reached only via
    // `response_states[inst_id].headers_id`), so until
    // `response_states.insert(...)` links the Headers into the
    // Response, `headers_id` is reachable only through this
    // Rust local.  Route every subsequent allocation through `g2`
    // to keep both `inst_id` and `headers_id` rooted across the
    // `strings.intern` / `body_data.insert` / `response_states
    // .insert` sequence below (R18.2).
    let headers_id = g.create_headers(HeadersGuard::None);
    let mut g2 = g.push_temp_root(JsValue::Object(headers_id));
    {
        // Route each broker-delivered header through the shared
        // `validate_and_normalise` helper so the resulting
        // `HeadersState` carries the **same** invariants as a
        // script-constructed `Headers` instance: lowercased
        // name, RFC 7230 token-valid name, CR/LF/NUL-free value,
        // HTTP-whitespace-trimmed value.  Malformed entries
        // (broker-side bug, not user input) are silently
        // skipped — defensive, preserves the invariant even if
        // the network layer later relaxes its own filters.
        for (name, value) in response.headers {
            let name_sid = g2.strings.intern(&name);
            let value_sid = g2.strings.intern(&value);
            if let Ok((nn, nv)) = super::super::headers::validate_and_normalise(
                &mut g2, name_sid, value_sid, "response",
            ) {
                if let Some(state) = g2.headers_states.get_mut(&headers_id) {
                    state.list_mut().push((nn, nv));
                }
            }
        }
        if let Some(state) = g2.headers_states.get_mut(&headers_id) {
            state.guard = HeadersGuard::Immutable;
        }
    }

    // Typed array writes need the VM's own mutable byte storage.
    if let Some(bytes) = response.body {
        g2.body_data.insert(inst_id, bytes.to_vec());
    }
    let url_sid = response
        .url
        .as_ref()
        .map_or(g2.well_known.empty, |url| g2.strings.intern(url.as_str()));
    g2.response_states.insert(
        inst_id,
        ResponseState {
            status: response.status,
            status_text_sid,
            url_sid,
            headers_id,
            response_type: response.response_type,
            redirected: response.redirected,
        },
    );
    drop(g2);
    // `inst_id` is now referenced from `response_states` (and
    // `headers_id` is referenced from its ResponseState field),
    // so dropping the root is safe.
    drop(g);
    Ok(inst_id)
}
