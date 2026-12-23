//! `Body` mixin (WHATWG Fetch §5 Body, minimal Phase 2 form).
//!
//! Provides the four consumer methods shared by `Request` and
//! `Response`:
//!
//! - `.text()` → `Promise<string>` — UTF-8 decode (lossy).
//! - `.json()` → `Promise<any>` — decode as UTF-8 then feed to
//!   `JSON.parse`; parse error bubbles through the returned
//!   Promise's reject path.
//! - `.arrayBuffer()` → `Promise<ArrayBuffer>` — new ArrayBuffer
//!   owning a fresh `Vec<u8>` snapshot of the body bytes.
//! - `.blob()` → `Promise<Blob>` — new Blob whose `type` defaults
//!   from the receiver's `Content-Type` header (or `""` if
//!   absent).
//!
//! ## Contracts
//!
//! - The body owns a byte vector until its stream is exposed.
//!   Thereafter reads, cancellation and locking belong to that stream.
//! - Promise settlement is synchronous (uses
//!   [`super::blob::resolve_promise_sync`] /
//!   [`super::blob::reject_promise_sync`]).  Body bytes live in
//!   memory — the spec models reads as async, but a resolved
//!   promise with in-memory data matches observable behaviour
//!   once `await` has run a microtask cycle.
//! - A null body supplies empty bytes repeatedly. A present empty body
//!   is still consumed by its first read.

#![cfg(feature = "engine")]

use super::super::VmInner;
use super::readable_stream as streams;
use std::sync::Arc;

use super::super::natives_promise::create_promise;
use super::super::value::{JsValue, NativeContext, ObjectId, ObjectKind, VmError};
use super::blob::{create_blob_from_bytes, reject_promise_sync, resolve_promise_sync};

/// Brand-check `this` against `Request` / `Response`.  Returns
/// the `ObjectId` for downstream body lookup.  Non-Body receivers
/// yield `TypeError` (WebIDL §3.2 brand checks).  The error
/// message names `Request`/`Response` rather than a fictional
/// `Body` prototype because the Body mixin is installed directly
/// on the two concrete prototypes — there is no script-visible
/// `Body` interface.
fn require_body_this(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<ObjectId, VmError> {
    let JsValue::Object(id) = this else {
        return Err(body_illegal_invocation(method));
    };
    match ctx.vm.get_object(id).kind {
        ObjectKind::Request | ObjectKind::Response => Ok(id),
        _ => Err(body_illegal_invocation(method)),
    }
}

/// Shared "brand check failed" error for the Body mixin methods.
/// Uses the same `"Failed to execute '{method}' on '{Interface}':
/// Illegal invocation"` shape as `event_target::require_receiver`
/// and the WebIDL brand checks on Request / Response / Headers,
/// so user-facing error messages stay uniform across built-ins.
/// There is no script-visible `Body` interface, so the `{Interface}`
/// slot names the two concrete interfaces that expose the mixin
/// (R28.1).
fn body_illegal_invocation(method: &str) -> VmError {
    VmError::type_error(format!(
        "Failed to execute '{method}' on 'Request or Response': Illegal invocation"
    ))
}

/// Produce a `TypeError` `JsValue` suitable for rejecting a
/// settle_promise-returned capability.  Uses the same `vm_error_to_thrown`
/// mechanism as the runtime's other throwers so `.catch(e => e)`
/// receives a real Error instance.
fn thrown_type_error(ctx: &mut NativeContext<'_>, msg: &str) -> JsValue {
    let err = VmError::type_error(msg);
    ctx.vm.vm_error_to_thrown(&err)
}

/// The object whose identity carries the bytes and disturbed flag.
/// A missing body has neither. Only publication changes the owner.
#[derive(Clone, Copy)]
enum Body {
    Null,
    Stored(ObjectId),
    Stream(ObjectId),
}

impl Body {
    fn of(vm: &VmInner, id: ObjectId) -> Self {
        if let Some(stream) = vm.body_streams.get(&id) {
            Self::Stream(*stream)
        } else if vm.body_data.contains_key(&id) {
            Self::Stored(id)
        } else {
            Self::Null
        }
    }

    fn used(self, vm: &VmInner) -> bool {
        match self {
            Self::Null => false,
            Self::Stored(id) | Self::Stream(id) => vm.disturbed.contains(&id),
        }
    }

    fn unusable(self, vm: &VmInner) -> bool {
        self.used(vm)
            || matches!(self, Self::Stream(s) if streams::stream_state(vm,s).reader_id.is_some())
    }

    fn bytes(self, vm: &VmInner) -> Option<&[u8]> {
        match self {
            Self::Null => None,
            Self::Stored(id) => vm.body_data.get(&id).map(Vec::as_slice),
            Self::Stream(s) => Some(streams::body_bytes(vm, s)),
        }
    }
}

pub(super) fn has_body(vm: &VmInner, id: ObjectId) -> bool {
    !matches!(Body::of(vm, id), Body::Null)
}

pub(super) fn used(vm: &VmInner, id: ObjectId) -> bool {
    Body::of(vm, id).used(vm)
}

pub(super) fn unusable(vm: &VmInner, id: ObjectId) -> bool {
    Body::of(vm, id).unusable(vm)
}

/// Fetch #dom-body-body. Preserve a preceding mixin read, including its
/// internal reader lock, when publishing an already consumed body.
pub(super) fn stream(vm: &mut VmInner, id: ObjectId) -> Result<JsValue, VmError> {
    match Body::of(vm, id) {
        Body::Null => Ok(JsValue::Null),
        Body::Stream(s) => Ok(JsValue::Object(s)),
        Body::Stored(owner) => {
            let bytes = vm.body_data.remove(&owner).expect("stored body");
            let s = streams::create_body_backed_stream(vm, bytes);
            vm.body_streams.insert(id, s);
            if vm.disturbed.remove(&owner) {
                streams::drain_body(vm, s)?;
            }
            Ok(JsValue::Object(s))
        }
    }
}

/// Fetch #concept-body-clone. For a buffered body, tee needs just one
/// copy. Both branches start unpublished. A retained old stream stays
/// locked to the tee reader and cannot deliver the original bytes again.
pub(super) fn clone_body(vm: &mut VmInner, id: ObjectId, target: ObjectId) -> Result<(), VmError> {
    let owner = Body::of(vm, id);
    let Some(source) = owner.bytes(vm) else {
        return Ok(());
    };
    // Allocate the new branch and reserve both map slots before taking
    // bytes from the original. Reader acquisition also precedes the move.
    let mut copy = Vec::new();
    copy.try_reserve_exact(source.len())
        .map_err(|_| VmError::range_error("Body clone allocation failed"))?;
    copy.extend_from_slice(source);
    let mut roots = vm.push_temp_root(JsValue::Object(target));
    roots
        .body_data
        .try_reserve(2)
        .map_err(|_| VmError::range_error("Body clone allocation failed"))?;
    if let Body::Stream(s) = owner {
        if streams::stream_state(&roots, s).state == streams::ReadableStreamStateKind::Errored {
            return Err(VmError::range_error("Cannot clone errored body"));
        }
        let original = streams::drain_body(&mut roots, s)?;
        roots.body_streams.remove(&id);
        roots.body_data.insert(id, original);
    }
    roots.body_data.insert(target, copy);
    Ok(())
}

/// Return the receiver's companion-Headers `Content-Type` value,
/// or the empty `StringId` if absent.  Used by `.blob()` to seed
/// the new Blob's `type`.
///
/// Multi-valued `Content-Type` headers are combined with `", "`
/// so the returned string matches what
/// `resp.headers.get('content-type')` would produce (WHATWG
/// Fetch §5.2 "get").  Without this, `resp.headers.get` and
/// `(await resp.blob()).type` could disagree on the same
/// Response — a consumer-observable inconsistency.
fn content_type_of(ctx: &mut NativeContext<'_>, id: ObjectId) -> super::super::value::StringId {
    let headers_id = match ctx.vm.get_object(id).kind {
        ObjectKind::Request => ctx.vm.request_states.get(&id).map(|s| s.headers_id),
        ObjectKind::Response => ctx.vm.response_states.get(&id).map(|s| s.headers_id),
        _ => None,
    };
    let empty = ctx.vm.well_known.empty;
    let ct_name = ctx.vm.well_known.content_type;
    let Some(headers_id) = headers_id else {
        return empty;
    };
    // Collect every matching value in insertion order.  Typical
    // responses have 0 or 1 `Content-Type` so the Vec allocation
    // rarely grows.
    let values: Vec<super::super::value::StringId> = ctx
        .vm
        .headers_states
        .get(&headers_id)
        .map(|state| {
            state
                .list()
                .iter()
                .filter(|(n, _)| *n == ct_name)
                .map(|(_, v)| *v)
                .collect()
        })
        .unwrap_or_default();
    if values.is_empty() {
        return empty;
    }
    // Share the exact algorithm `Headers.get` uses so the two
    // surfaces cannot drift (WHATWG §5.2 combine).
    super::headers::join_values_comma_space(ctx.vm, &values)
}

// ---------------------------------------------------------------------------
// Native methods
// ---------------------------------------------------------------------------

pub(super) enum BodyReadCheck {
    AlreadyUsed,
    Errored(JsValue),
    Ready { owner_id: ObjectId, bytes: Vec<u8> },
}

/// Fetch #concept-body-consume-body. Reading a null body supplies an
/// empty sequence repeatedly. An unexposed body needs no stream objects.
fn check_body(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<BodyReadCheck, VmError> {
    let id = require_body_this(ctx, this, method)?;
    hand_over(ctx.vm, id)
}

/// Move the buffered bytes once. A stored body retains its empty slot so
/// publishing the stream later materializes the same disturbed, locked state.
pub(super) fn hand_over(vm: &mut VmInner, id: ObjectId) -> Result<BodyReadCheck, VmError> {
    let body = Body::of(vm, id);
    if body.unusable(vm) {
        return Ok(BodyReadCheck::AlreadyUsed);
    }
    let bytes = match body {
        Body::Null => Vec::new(),
        Body::Stored(owner) => {
            vm.disturbed.insert(owner);
            std::mem::take(vm.body_data.get_mut(&owner).expect("stored body"))
        }
        Body::Stream(s) => {
            let bytes = streams::drain_body(vm, s)?;
            let state = streams::stream_state(vm, s);
            if state.state == streams::ReadableStreamStateKind::Errored {
                return Ok(BodyReadCheck::Errored(state.stored_error));
            }
            bytes
        }
    };
    Ok(BodyReadCheck::Ready {
        owner_id: id,
        bytes,
    })
}

/// Fetch #dom-request step 41 and Service Workers §5.4.5 steps 8–11.
pub(super) fn take_bytes(vm: &mut VmInner, id: ObjectId) -> Result<Vec<u8>, VmError> {
    match hand_over(vm, id)? {
        BodyReadCheck::Ready { bytes, .. } => Ok(bytes),
        BodyReadCheck::AlreadyUsed => Err(VmError::type_error("Body stream is already used")),
        BodyReadCheck::Errored(_) => Err(VmError::type_error("Body stream failed")),
    }
}

/// Immediately reject `promise` with the "Body stream is
/// already used" TypeError.  The caller holds the root for
/// `promise`; this helper only mutates Promise state.
fn reject_body_already_used(ctx: &mut NativeContext<'_>, promise: ObjectId) {
    let reason = thrown_type_error(ctx, "Body stream is already used");
    reject_promise_sync(ctx.vm, promise, reason);
}

pub(super) fn native_body_text(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    // Check first, then create + root the Promise
    // for the alloc-heavy settle path (R13 GC safety).
    let check = check_body(ctx, this, "text")?;
    let promise = create_promise(ctx.vm);
    let mut g = ctx.vm.push_temp_root(JsValue::Object(promise));
    let mut rooted_holder = super::super::value::NativeContext::new_call(&mut g);
    let ctx = &mut rooted_holder;
    match check {
        BodyReadCheck::AlreadyUsed => reject_body_already_used(ctx, promise),
        BodyReadCheck::Errored(reason) => reject_promise_sync(ctx.vm, promise, reason),
        BodyReadCheck::Ready { bytes, .. } => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let sid = ctx.vm.strings.intern(&text);
            resolve_promise_sync(ctx.vm, promise, JsValue::String(sid));
        }
    }
    Ok(JsValue::Object(promise))
}

pub(super) fn native_body_json(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let check = check_body(ctx, this, "json")?;
    let promise = create_promise(ctx.vm);
    let mut g = ctx.vm.push_temp_root(JsValue::Object(promise));
    let mut rooted_holder = super::super::value::NativeContext::new_call(&mut g);
    let ctx = &mut rooted_holder;
    match check {
        BodyReadCheck::AlreadyUsed => reject_body_already_used(ctx, promise),
        BodyReadCheck::Errored(reason) => reject_promise_sync(ctx.vm, promise, reason),
        BodyReadCheck::Ready { bytes, .. } => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let sid = ctx.vm.strings.intern(&text);
            // Delegate to `JSON.parse` — matches spec §5 "consume
            // body" → "parse JSON from bytes" step.  Errors
            // propagate via `vm_error_to_thrown`.
            let parse_result = super::super::natives_json::native_json_parse(
                ctx,
                JsValue::Undefined,
                &[JsValue::String(sid)],
            );
            match parse_result {
                Ok(val) => resolve_promise_sync(ctx.vm, promise, val),
                Err(err) => {
                    let reason = ctx.vm.vm_error_to_thrown(&err);
                    reject_promise_sync(ctx.vm, promise, reason);
                }
            }
        }
    }
    Ok(JsValue::Object(promise))
}

pub(super) fn native_body_array_buffer(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let check = check_body(ctx, this, "arrayBuffer")?;
    let promise = create_promise(ctx.vm);
    let mut g = ctx.vm.push_temp_root(JsValue::Object(promise));
    let mut rooted_holder = super::super::value::NativeContext::new_call(&mut g);
    let ctx = &mut rooted_holder;
    match check {
        BodyReadCheck::AlreadyUsed => reject_body_already_used(ctx, promise),
        BodyReadCheck::Errored(reason) => reject_promise_sync(ctx.vm, promise, reason),
        BodyReadCheck::Ready { bytes, .. } => {
            let buf_id = super::array_buffer::create_array_buffer_from_bytes(ctx.vm, bytes);
            resolve_promise_sync(ctx.vm, promise, JsValue::Object(buf_id));
        }
    }
    Ok(JsValue::Object(promise))
}

pub(super) fn native_body_blob(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let check = check_body(ctx, this, "blob")?;
    let promise = create_promise(ctx.vm);
    let mut g = ctx.vm.push_temp_root(JsValue::Object(promise));
    let mut rooted_holder = super::super::value::NativeContext::new_call(&mut g);
    let ctx = &mut rooted_holder;
    match check {
        BodyReadCheck::AlreadyUsed => reject_body_already_used(ctx, promise),
        BodyReadCheck::Errored(reason) => reject_promise_sync(ctx.vm, promise, reason),
        BodyReadCheck::Ready { owner_id, bytes } => {
            let type_sid = content_type_of(ctx, owner_id);
            // BlobData stores bytes as `Arc<[u8]>` (per-spec
            // immutability), so the body Vec converts here at the
            // pool boundary.  `Arc::<[u8]>::from(Vec<u8>)` is a
            // single allocation (no intermediate `Box<[u8]>`).
            let blob_id = create_blob_from_bytes(ctx.vm, Arc::<[u8]>::from(bytes), type_sid);
            resolve_promise_sync(ctx.vm, promise, JsValue::Object(blob_id));
        }
    }
    Ok(JsValue::Object(promise))
}

// ---------------------------------------------------------------------------
// Prototype install helper
// ---------------------------------------------------------------------------

impl super::super::VmInner {
    /// Install the four Body-mixin methods (`text` / `json` /
    /// `arrayBuffer` / `blob`) on a given prototype.  Called
    /// separately for `Request.prototype` and `Response.prototype`
    /// during `register_globals` — the two interfaces share the
    /// same method bodies so we can't just copy one prototype's
    /// property table into the other without a second install
    /// pass.
    pub(in crate::vm) fn install_body_mixin_methods(&mut self, proto_id: ObjectId) {
        // The `.blob()` method name is lowercase `"blob"` —
        // distinct from the ctor global `"Blob"` (which uses
        // `blob_global`).  Every call site re-interns "blob"
        // against the dedup-ing pool, so the extra intern is
        // effectively free after the first install.
        let blob_method_sid = self.strings.intern("blob");
        let method_sids: [super::super::value::StringId; 4] = [
            self.well_known.text,
            self.well_known.json,
            self.well_known.array_buffer,
            blob_method_sid,
        ];
        let method_fns: [super::super::NativeFn; 4] = [
            native_body_text,
            native_body_json,
            native_body_array_buffer,
            native_body_blob,
        ];
        for (name_sid, func) in method_sids.into_iter().zip(method_fns) {
            self.install_native_method(
                proto_id,
                name_sid,
                func,
                super::super::shape::PropertyAttrs::METHOD,
            );
        }
    }
}
