//! [`elidex_net::Request`] construction for `fetch(input, init?)`.
//!
//! Converts a JS-side `(input, init)` pair into the broker-level
//! Request shape, layering `init.*` overrides on top of either a
//! source [`elidex_net::Request`] instance or a URL string.
//! Auto-attaches the WHATWG-mandated `Origin` and `Referer`
//! headers; injects the `init.cache` mode's spec
//! `Cache-Control` / `Pragma` defaults.

use bytes::Bytes;
use elidex_plugin::SecurityOrigin;
use url::Url;

use super::super::super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, PropertyKey, VmError,
};
use super::super::request_response::{
    extract_body_bytes, parse_request_cache, parse_request_credentials, parse_request_mode,
    parse_request_redirect, parse_url, RedirectMode, RequestCache, RequestCredentials, RequestMode,
};

/// Build an [`elidex_net::Request`] from `fetch()`'s arguments.
///
/// Two input shapes:
/// - **Request instance** — start with `method` / `url` / `headers`
///   / `body` from the Request's VM state; any member present in
///   `init` overrides the corresponding field (WHATWG Fetch §5.1
///   step 12, §5.3 Request ctor).
/// - **URL string** — parse against `navigation.current_url`;
///   `init.method` / `init.headers` / `init.body` supply the
///   remaining fields, defaulting to `GET` / empty / empty.
///
/// In both cases `init` is parsed via [`parse_init_overrides`],
/// which returns `None` for each field that the caller's `init`
/// did not explicitly set — `None` preserves the base, `Some`
/// replaces it.
///
/// Returns the broker `Request` plus a
/// [`super::super::cors::FetchCorsMeta`] snapshot so the
/// settlement step can run the CORS classifier without re-deriving
/// any of these values.
pub(super) fn build_net_request(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
) -> Result<(elidex_net::Request, super::super::cors::FetchCorsMeta), VmError> {
    // `native_fetch` rejects the empty-args case with a synchronous
    // `VmError::type_error` before calling us (R19.1 — WebIDL
    // binding "not enough arguments").  An empty slice here would
    // mean a future caller bypassed that gate; prefer a clear
    // panic in that hypothetical over silent index-out-of-bounds.
    debug_assert!(
        !args.is_empty(),
        "build_net_request called with empty args — native_fetch must reject earlier",
    );
    let input = args[0];
    let init = args.get(1).copied().unwrap_or(JsValue::Undefined);

    let overrides = parse_init_overrides(ctx, init)?;

    // Case 1: input is a Request instance — start with its state.
    if let JsValue::Object(obj_id) = input {
        if matches!(ctx.vm.get_object(obj_id).kind, ObjectKind::Request) {
            let (mut method, url, mut headers, base_state) = request_base_from_vm(ctx, obj_id)?;
            if let Some(m) = overrides.method {
                method = m;
            }
            if let Some(h) = overrides.headers {
                headers = h;
            }
            // Fetch #dom-global-fetch step 2 invokes #dom-request steps 34–41.
            let has_input = super::super::body_mixin::has_body(ctx.vm, obj_id);
            reject_get_head_with_body(&method, overrides.body.is_some() || has_input)?;
            let final_body = match overrides.body {
                None if has_input => Some(Bytes::from(super::super::body_mixin::take_bytes(
                    ctx.vm, obj_id,
                )?)),
                other => other,
            };
            apply_default_content_type(&mut headers, overrides.body_ct_default.as_deref());
            let mode = overrides.mode.unwrap_or(base_state.mode);
            let credentials = overrides.credentials.unwrap_or(base_state.credentials);
            let redirect = overrides.redirect.unwrap_or(base_state.redirect);
            let cache = overrides.cache.unwrap_or(base_state.cache);
            apply_cache_mode_headers(&mut headers, cache);
            let doc_origin = fetch_request_origin(ctx);
            reject_same_origin_cross_origin(&doc_origin, &url, mode)?;
            let cors_meta = super::super::cors::FetchCorsMeta {
                request_url: url.clone(),
                request_origin: Some(doc_origin.clone()),
                request_mode: mode,
                credentials,
                redirect_mode: redirect,
            };
            let mut request = elidex_net::Request {
                method,
                url,
                headers,
                body: final_body.unwrap_or_default(),
                origin: Some(doc_origin),
                redirect,
                credentials,
                mode,
            };
            attach_default_origin(&mut request);
            attach_default_referer(ctx.vm.referrer_source().as_ref(), &mut request);
            return Ok((request, cors_meta));
        }
    }

    // Case 2: input is a URL string (or ToString-coerced).
    let url_sid = super::super::super::coerce::to_string(ctx.vm, input)?;
    let raw_url_owned = ctx.vm.strings.get_utf8(url_sid);
    let url = parse_url(ctx.vm, &raw_url_owned).map_err(|_| {
        VmError::type_error(format!(
            "Failed to execute 'fetch': Invalid URL '{raw_url_owned}'"
        ))
    })?;
    let method = overrides.method.unwrap_or_else(|| "GET".to_string());
    let final_body = overrides.body;
    reject_get_head_with_body(&method, final_body.is_some())?;
    let mut headers = overrides.headers.unwrap_or_default();
    apply_default_content_type(&mut headers, overrides.body_ct_default.as_deref());
    // URL-input path: spec defaults for the four enums unless
    // `init.*` overrides them.
    let mode = overrides.mode.unwrap_or(RequestMode::Cors);
    let credentials = overrides
        .credentials
        .unwrap_or(RequestCredentials::SameOrigin);
    let redirect = overrides.redirect.unwrap_or(RedirectMode::Follow);
    let cache = overrides.cache.unwrap_or(RequestCache::Default);
    apply_cache_mode_headers(&mut headers, cache);
    let doc_origin = fetch_request_origin(ctx);
    reject_same_origin_cross_origin(&doc_origin, &url, mode)?;
    let cors_meta = super::super::cors::FetchCorsMeta {
        request_url: url.clone(),
        request_origin: Some(doc_origin.clone()),
        request_mode: mode,
        credentials,
        redirect_mode: redirect,
    };
    let mut request = elidex_net::Request {
        method,
        url,
        headers,
        body: final_body.unwrap_or_default(),
        origin: Some(doc_origin),
        redirect,
        credentials,
        mode,
    };
    attach_default_origin(&mut request);
    attach_default_referer(ctx.vm.referrer_source().as_ref(), &mut request);
    Ok((request, cors_meta))
}

/// Reject a cross-origin fetch when `mode = "same-origin"`
/// (WHATWG Fetch §5.1 main-fetch step "If request's mode is
/// 'same-origin' and request's origin is not same origin with
/// request's URL, then return a network error.").  Returns
/// `Ok(())` when the request is same-origin or when `mode` is
/// not `SameOrigin`.  The synchronous `TypeError` is funnelled
/// through the caller's `reject_promise_sync` so observable
/// shape is a rejected Promise.
///
/// `source` is the initiator document's [`SecurityOrigin`] (see
/// [`fetch_request_origin`]).  A sandboxed document's origin is
/// opaque and equals no tuple origin, so a `mode: "same-origin"`
/// request from such a document is always rejected — the isolation
/// falls out of the type-level equality, not a scheme special-case.
fn reject_same_origin_cross_origin(
    source: &SecurityOrigin,
    target: &Url,
    mode: RequestMode,
) -> Result<(), VmError> {
    if mode != RequestMode::SameOrigin {
        return Ok(());
    }
    if source.same_origin_with_url(target) {
        return Ok(());
    }
    Err(VmError::type_error(
        "Failed to fetch: cross-origin request blocked by mode='same-origin'",
    ))
}

/// The origin threaded to the broker as `request.origin` for a
/// script-initiated `fetch()` — the initiator document's
/// [`SecurityOrigin`], resolved through the VM's canonical
/// `document_origin()` settings-object-origin resolver (the resolver
/// the Window and Service Worker realms' sibling readers also use:
/// postMessage / WebSocket / EventSource `Origin` / storage
/// partition).  Used by the cookie-attach gate (WHATWG Fetch §4.6
/// "HTTP-network-or-cache fetch" step 21.1, `Append a request Cookie
/// header`) and the Stage-4 `response_type` CORS classifier.
///
/// **Dedicated-worker exception**: `run_worker_with_source` never
/// seeds `navigation.current_url` (unlike `sw_thread`), so a
/// dedicated worker's fetch here carries the `about:blank` opaque
/// `"null"` origin, not its script origin (pre-existing, deferred →
/// slot `#11-dedicated-worker-settings-origin-seed`).
///
/// For a sandboxed iframe (or `data:` / `about:blank`) the
/// document origin is opaque, so the request serialises `Origin:
/// null`, runs the all-cross-origin CORS path, and strips
/// `SameOrigin` credentials — the isolation is structural (opaque
/// equals no tuple), not a scheme special-case.  `document_origin()`
/// is identity-stable, so two fetches from the same document carry
/// the same `Opaque(_)` (S5-4d).
///
/// **Navigation staleness** (shared with every settings-object-origin
/// reader, deferred → `#11-vm-navigation-origin-resync`):
/// `document_origin()` prefers a load-time origin override that the
/// shell's `set_current_url` does not resync on a same-navigable
/// navigation, so a post-navigation fetch could read the prior
/// document's origin.  Dormant at HEAD (`current_url` is not
/// shell-driven on a persistent VM until the S5-6 flip); re-keying
/// fetch onto `document_origin()` makes it *consistent* with the other
/// readers rather than introducing a fetch-unique hazard.
///
/// The broker's `Request.origin = None` is reserved for
/// **embedder-driven callers** that bypass the VM-side fetch path
/// (initial document load, favicon prefetch) — those genuinely
/// have no script-origin context and set `origin: None` via
/// `..Default::default()`.  This VM path is never one of them, so
/// it always yields `Some` (the caller wraps this value).
fn fetch_request_origin(ctx: &NativeContext<'_>) -> SecurityOrigin {
    ctx.vm.document_origin()
}

/// Inject the spec-prescribed `Cache-Control` / `Pragma`
/// headers based on `init.cache` (WHATWG Fetch §5.3 step 30
/// onward).  Existing user-set entries are left untouched —
/// per spec the cache-mode injection only fires when the same
/// header is not already present, mirroring the
/// `Content-Type` default path.
///
/// - `Default`: no-op.
/// - `NoStore`: append `Cache-Control: no-store`.
/// - `Reload`: append `Cache-Control: no-cache` + `Pragma:
///   no-cache` (Fetch HTTP-network-or-cache fetch step 8.18, which
///   covers `no-store` too; the `NoStore` arm above differs).
/// - `NoCache`: append `Cache-Control: max-age=0` (forces
///   server validation).
/// - `ForceCache` / `OnlyIfCached`: documented gap.  These
///   modes require an HTTP cache layer that isn't yet
///   implemented in elidex-net; the broker treats them as
///   `Default`.  Future work: wire to a dedicated
///   `PR-http-cache` slot once a cache backend lands.
fn apply_cache_mode_headers(headers: &mut Vec<(String, String)>, cache: RequestCache) {
    let already_set = |needle: &str, hs: &[(String, String)]| {
        hs.iter().any(|(name, _)| name.eq_ignore_ascii_case(needle))
    };
    match cache {
        RequestCache::Default | RequestCache::ForceCache | RequestCache::OnlyIfCached => {}
        RequestCache::NoStore => {
            if !already_set("cache-control", headers) {
                headers.push(("Cache-Control".to_string(), "no-store".to_string()));
            }
        }
        RequestCache::Reload => {
            if !already_set("cache-control", headers) {
                headers.push(("Cache-Control".to_string(), "no-cache".to_string()));
            }
            if !already_set("pragma", headers) {
                headers.push(("Pragma".to_string(), "no-cache".to_string()));
            }
        }
        RequestCache::NoCache => {
            if !already_set("cache-control", headers) {
                headers.push(("Cache-Control".to_string(), "max-age=0".to_string()));
            }
        }
    }
}

/// Splice `Content-Type: <ct>` into a broker-bound headers list
/// when the caller did not already provide one (case-insensitive
/// match — broker headers retain their original casing, but
/// duplicate `Content-Type` entries violate WHATWG §5 "extract a
/// body" step 2).  No-op when `ct` is `None`.
fn apply_default_content_type(headers: &mut Vec<(String, String)>, ct: Option<&str>) {
    let Some(ct) = ct else {
        return;
    };
    let already_set = headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("content-type"));
    if !already_set {
        headers.push(("Content-Type".to_string(), ct.to_string()));
    }
}

/// Attach the `Origin` header for cross-origin `fetch()` requests
/// (WHATWG Fetch §3.2 / §5.4).  Always set on cross-origin
/// HTTP(S) fetches regardless of `init.mode` — the header itself
/// is informational; the response-side gate that rejects opaque
/// CORS responses without `Access-Control-Allow-Origin` is the
/// policy enforcement point and lives with PR5-cors.  Non-fetch
/// paths (navigation, WebSocket, EventSource) attach their own
/// `Origin` upstream and never reach this helper, which returns
/// early for any non-HTTP/S target.
///
/// **Source origin**: any origin is allowed.  An opaque initiator
/// (sandboxed iframe / `data:` / `about:blank` script) emits
/// `Origin: null` (the WHATWG-mandated serialisation of an opaque
/// origin per HTML §7.1.1) so a CORS-mode cross-origin fetch from
/// such a document can satisfy a server that gates ACAO on the
/// `Origin` header's presence.  Tuple origins emit the standard
/// `scheme://host[:port]` form.
///
/// Same-origin requests do not attach `Origin` — the header is
/// reserved for cross-origin disclosure per browser convention.
/// In practice the early-return on a pre-existing `Origin` entry
/// is unreachable for script-initiated fetches because
/// [`elidex_api_fetch::is_forbidden_request_header`] silently drops
/// user-set `Origin` at both the Request-guard `Headers` and the
/// URL-input init.headers snapshot step (WHATWG Fetch §4.6); the
/// guard remains as a defensive belt-and-braces in case a future
/// internal caller pre-populates `request.headers` before reaching
/// `build_net_request`.
///
/// The initiator origin is read from `request.origin` (populated by
/// [`fetch_request_origin`]) — a sandboxed document's opaque origin
/// equals no tuple, so this always takes the cross-origin branch
/// and emits `Origin: null`.  This is *serializing a request
/// origin* (Fetch §2.2.5) on the delivered surface; at dispatch the
/// redirect-taint is trivially "same-origin", so only the inner
/// opaque→`"null"` clause fires here (the redirect-taint outer
/// clause lives in the response classifier — E7).
fn attach_default_origin(request: &mut elidex_net::Request) {
    const ORIGIN: &str = "Origin";
    if request
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case(ORIGIN))
    {
        return;
    }
    if !matches!(request.url.scheme(), "http" | "https") {
        return;
    }
    let Some(source) = request.origin.as_ref() else {
        return;
    };
    if source.same_origin_with_url(&request.url) {
        return;
    }
    // Always emit Origin for cross-origin HTTP(S) targets.
    // `SecurityOrigin::serialize()` returns `"null"` for an opaque
    // origin (HTML §7.1.1) — the spec-mandated value for a
    // sandboxed / opaque-initiator CORS request.
    let serialized = source.serialize();
    request.headers.push((ORIGIN.to_string(), serialized));
}

/// Attach the `Referer` header that WHATWG Fetch's default referrer
/// policy (`strict-origin-when-cross-origin`) would produce.
/// Script-initiated fetches no longer reach the early-return branch
/// because §2.2.2 forbidden-header enforcement strips user-set
/// `Referer` upstream — see [`attach_default_origin`] for the
/// matching analysis.  The pre-existing-entry guard is retained as
/// a belt-and-braces for future internal callers that pre-populate
/// `request.headers`.
///
/// Policy `strict-origin-when-cross-origin` (Fetch §3.2.5):
///
/// - Same-origin → full URL with fragment + userinfo stripped.
/// - Cross-origin without TLS downgrade → origin only.
/// - HTTPS → HTTP (TLS downgrade) → no header.
/// - Non-HTTP/HTTPS source or target → no header.
///
/// `source` is the request's referrer source (Referrer Policy §8.3 *Determine
/// request's Referrer* step 3, "client"; `VmInner::referrer_source`): in a
/// Window whose Document has an opaque origin there is none (step 2.2), and an
/// iframe `srcdoc` document gives the URL of its nearest container document
/// that is not `srcdoc` (steps 2.3 and 2.4). Of step 8, one policy is applied
/// here; the others are `#11-referrer-policy`'s.
fn attach_default_referer(source: Option<&Url>, request: &mut elidex_net::Request) {
    const REFERER: &str = "Referer";
    let already_set = request
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case(REFERER));
    if already_set {
        return;
    }
    if let Some(value) = source.and_then(|source| compute_default_referer(source, &request.url)) {
        request.headers.push((REFERER.to_string(), value));
    }
}

fn compute_default_referer(source: &Url, target: &Url) -> Option<String> {
    if !matches!(source.scheme(), "http" | "https") {
        return None;
    }
    if !matches!(target.scheme(), "http" | "https") {
        return None;
    }
    if source.scheme() == "https" && target.scheme() == "http" {
        // TLS downgrade — strict-origin-when-cross-origin strips.
        return None;
    }
    if source.origin() == target.origin() {
        // Same-origin: strip fragment + userinfo and serialise the
        // full URL.  The clones cannot fail because the `set_*`
        // calls all clear data without re-parsing.
        let mut clean = source.clone();
        clean.set_fragment(None);
        let _ = clean.set_username("");
        let _ = clean.set_password(None);
        Some(clean.to_string())
    } else {
        // Cross-origin: serialise the source's origin only.  Opaque
        // origins (would be unreachable here because we filtered
        // schemes above, but defensive in case of future
        // refactoring) cannot produce a tuple serialisation.
        let origin = source.origin();
        origin.is_tuple().then(|| origin.ascii_serialization())
    }
}

/// WHATWG Fetch §5.3 step 40: if method is `GET` / `HEAD` and the
/// final Request has a body, throw `TypeError`.  Shared between
/// the Request-input and URL-input `build_net_request` paths
/// (R25.1 / R25.2).  `fetch()` routes the resulting error through
/// `reject_promise_sync`, so the observable shape is a rejected
/// Promise — matching how `new Request(url, {method:'GET', body:
/// 'x'})` throws synchronously while `fetch(url, {method:'GET',
/// body:'x'})` rejects.
fn reject_get_head_with_body(method: &str, has_body: bool) -> Result<(), VmError> {
    if has_body && (method == "GET" || method == "HEAD") {
        return Err(VmError::type_error(format!(
            "Failed to execute 'fetch': Request with {method} method cannot have body"
        )));
    }
    Ok(())
}

/// Snapshot Request metadata. Its body is transferred only after validation.
#[allow(clippy::type_complexity)] // tuple is private return shape; refactoring would not improve clarity
fn request_base_from_vm(
    ctx: &NativeContext<'_>,
    obj_id: ObjectId,
) -> Result<(String, Url, Vec<(String, String)>, BaseState), VmError> {
    let state = ctx
        .vm
        .request_states
        .get(&obj_id)
        .expect("Request without request_states entry");

    let method = ctx.vm.strings.get_utf8(state.method_sid);
    let url_str = ctx.vm.strings.get_utf8(state.url_sid);
    let url = Url::parse(&url_str).map_err(|_| {
        VmError::type_error(format!(
            "Failed to execute 'fetch': Request URL '{url_str}' did not re-parse"
        ))
    })?;

    let base_state = BaseState {
        mode: state.mode,
        credentials: state.credentials,
        redirect: state.redirect,
        cache: state.cache,
    };

    let headers: Vec<(String, String)> = ctx
        .vm
        .headers_states
        .get(&state.headers_id)
        .map(|hs| {
            hs.list()
                .iter()
                .map(|(n, v)| (ctx.vm.strings.get_utf8(*n), ctx.vm.strings.get_utf8(*v)))
                .collect()
        })
        .unwrap_or_default();

    Ok((method, url, headers, base_state))
}

/// `mode` / `credentials` / `redirect` / `cache` carried over
/// from a source `Request` into [`build_net_request`]'s
/// Request-input path.  Returned alongside the URL/method/
/// headers tuple from [`request_base_from_vm`] so the
/// caller can layer `init.*` overrides on top.
struct BaseState {
    mode: RequestMode,
    credentials: RequestCredentials,
    redirect: RedirectMode,
    cache: RequestCache,
}

/// Returned by [`parse_init_overrides`].
///
/// Method and headers are plain `Option<_>` — `None` means absent,
/// `Some(_)` means explicit.
///
/// Only non-null body initializers override the input (Fetch #dom-request step 38).
///
/// `body_ct_default` is the optional default `Content-Type`
/// derived from the body type (WHATWG Fetch §5 "extract a body"
/// step 4 / §5.3 step 38).  `None` when no default applies (e.g.
/// ArrayBuffer / clone path) or when `init.body` was not
/// present.  The fetch-call path splices this header before
/// relaying to the broker so a `fetch(..., {body: new FormData()})`
/// request goes out with the boundary-bearing
/// `multipart/form-data` Content-Type.
///
/// The four enum overrides — `mode` / `credentials` / `redirect`
/// / `cache` — are `None` when `init` did not set the member,
/// allowing the Request-input path to preserve the source's
/// values.  The URL-input path falls back to spec defaults
/// (`Cors` / `SameOrigin` / `Follow` / `Default`).
///
/// `build_net_request` enforces these values end-to-end:
/// - `mode = SameOrigin` rejects cross-origin URLs synchronously
///   with `TypeError` (Stage 3).
/// - `credentials` is threaded into the broker `Request` so
///   `should_attach_cookies` gates Cookie attach + storage;
///   classifier uses it to enforce the credentialed-CORS
///   strict ACAO/ACAC rules (Stage 4 + Copilot R3).
/// - `redirect` is threaded so the broker's `follow_redirects`
///   honours Error / Manual modes (Stage 2).
/// - `cache` triggers `apply_cache_mode_headers` to inject the
///   spec `Cache-Control` / `Pragma` headers (Stage 5).
/// - `mode` also drives `response_type` classification at
///   settlement time (Stage 4 — `host/cors.rs`).
struct InitOverrides {
    method: Option<String>,
    headers: Option<Vec<(String, String)>>,
    body: Option<Bytes>,
    body_ct_default: Option<String>,
    mode: Option<RequestMode>,
    credentials: Option<RequestCredentials>,
    redirect: Option<RedirectMode>,
    cache: Option<RequestCache>,
}

/// Parse the `init` dict.  Every field is `Option<_>`; a present
/// value means `init` explicitly set it.  `undefined` (including
/// the field being absent entirely) always maps to `None`.
fn parse_init_overrides(
    ctx: &mut NativeContext<'_>,
    init: JsValue,
) -> Result<InitOverrides, VmError> {
    match init {
        JsValue::Undefined | JsValue::Null => Ok(InitOverrides {
            method: None,
            headers: None,
            body: None,
            body_ct_default: None,
            mode: None,
            credentials: None,
            redirect: None,
            cache: None,
        }),
        JsValue::Object(opts_id) => {
            let method_sid_key = PropertyKey::String(ctx.vm.well_known.method);
            let headers_key = PropertyKey::String(ctx.vm.well_known.headers);
            let body_key = PropertyKey::String(ctx.vm.well_known.body);
            let mode_key = PropertyKey::String(ctx.vm.well_known.mode);
            let credentials_key = PropertyKey::String(ctx.vm.well_known.credentials);
            let redirect_key = PropertyKey::String(ctx.vm.well_known.redirect);
            let cache_key = PropertyKey::String(ctx.vm.well_known.cache);

            let method_val = ctx.get_property_value(opts_id, method_sid_key)?;
            let headers_val = ctx.get_property_value(opts_id, headers_key)?;
            let body_val = ctx.get_property_value(opts_id, body_key)?;
            let mode_val = ctx.get_property_value(opts_id, mode_key)?;
            let credentials_val = ctx.get_property_value(opts_id, credentials_key)?;
            let redirect_val = ctx.get_property_value(opts_id, redirect_key)?;
            let cache_val = ctx.get_property_value(opts_id, cache_key)?;

            let mode_override = parse_request_mode(ctx, mode_val, "Failed to execute 'fetch'")?;
            let credentials_override =
                parse_request_credentials(ctx, credentials_val, "Failed to execute 'fetch'")?;
            let redirect_override =
                parse_request_redirect(ctx, redirect_val, "Failed to execute 'fetch'")?;
            let cache_override = parse_request_cache(ctx, cache_val, "Failed to execute 'fetch'")?;

            // Method — shared forbidden-method filter with
            // `Request`'s ctor.
            let method_override = if matches!(method_val, JsValue::Undefined) {
                None
            } else {
                let sid = super::super::super::coerce::to_string(ctx.vm, method_val)?;
                let raw = ctx.vm.strings.get_utf8(sid);
                Some(super::super::request_response::validate_http_method(
                    &raw,
                    "Failed to execute 'fetch'",
                )?)
            };

            // Headers — reuse the shared `new Headers(init)`
            // algorithm (lowercasing / validation /
            // Array-of-pairs / Record paths converge on the same
            // code) via `parse_headers_init_entries`, which
            // returns the parsed entries directly as
            // `Vec<(StringId, StringId)>` without allocating a
            // throwaway `Headers` JS object (R8.2).
            //
            // An absent or undefined member leaves the base headers in place.
            let headers_override = if matches!(headers_val, JsValue::Undefined) {
                None
            } else {
                let entries = super::super::headers::parse_headers_init_entries(
                    ctx,
                    headers_val,
                    "Failed to execute 'fetch'",
                )?;
                // WHATWG Fetch §2.2.2 forbidden-request-header
                // filter applies to the URL-input path too.
                // The Request-input path filters via the
                // companion Headers' `Request` guard during
                // ctor; this path has no companion, so the
                // filter happens here at snapshot time.
                let snapshot: Vec<(String, String)> = entries
                    .into_iter()
                    .filter_map(|(n, v)| {
                        let name = ctx.vm.strings.get_utf8(n);
                        let value = ctx.vm.strings.get_utf8(v);
                        if elidex_api_fetch::is_forbidden_request_header(&name, || &value) {
                            None
                        } else {
                            Some((name, value))
                        }
                    })
                    .collect();
                Some(snapshot)
            };

            let (body_override, body_ct_default) = match body_val {
                JsValue::Undefined | JsValue::Null => (None, None),
                _ => match extract_body_bytes(ctx, body_val)? {
                    None => (None, None),
                    Some((bytes, Some(ct_override))) => {
                        let ct = ctx.vm.strings.get_utf8(ct_override);
                        (Some(Bytes::from_owner(bytes)), Some(ct))
                    }
                    Some((bytes, None)) => {
                        let ct_default =
                            super::super::request_response::content_type_for_body(ctx, body_val)
                                .map(|sid| ctx.vm.strings.get_utf8(sid));
                        (Some(Bytes::from_owner(bytes)), ct_default)
                    }
                },
            };

            Ok(InitOverrides {
                method: method_override,
                headers: headers_override,
                body: body_override,
                body_ct_default,
                mode: mode_override,
                credentials: credentials_override,
                redirect: redirect_override,
                cache: cache_override,
            })
        }
        _ => Err(VmError::type_error(
            "Failed to execute 'fetch': init must be an object",
        )),
    }
}
