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

use super::super::super::value::{NativeContext, VmError};
use super::super::request_response::{PreparedRequest, RequestCache, RequestMode};

/// Translate the result of Fetch §5.4 into a broker request.
pub(super) fn build_net_request(
    ctx: &NativeContext<'_>,
    prepared: PreparedRequest,
) -> Result<(elidex_net::Request, super::super::cors::FetchCorsMeta), VmError> {
    let PreparedRequest {
        url,
        method,
        headers,
        body,
        mode,
        credentials,
        redirect,
        cache,
        ..
    } = prepared;
    let method = ctx.vm.strings.get_utf8(method);
    let mut headers = headers
        .into_iter()
        .map(|(n, v)| (ctx.vm.strings.get_utf8(n), ctx.vm.strings.get_utf8(v)))
        .collect();
    apply_cache_mode_headers(&mut headers, cache);
    let request = elidex_net::Request {
        method,
        url,
        headers,
        body: body.map(Bytes::from).unwrap_or_default(),
        origin: None,
        redirect,
        credentials,
        mode,
    };
    prepare_delivery(ctx, request)
}

/// Fetch §4.1. Capture the policy inputs from the same request we submit.
fn prepare_delivery(
    ctx: &NativeContext<'_>,
    mut request: elidex_net::Request,
) -> Result<(elidex_net::Request, super::super::cors::FetchCorsMeta), VmError> {
    let doc_origin = fetch_request_origin(ctx);
    reject_same_origin_cross_origin(&doc_origin, &request.url, request.mode)?;
    request.origin = Some(doc_origin);
    let cors_meta = super::super::cors::FetchCorsMeta {
        request_url: request.url.clone(),
        request_origin: request.origin.clone(),
        request_mode: request.mode,
        credentials: request.credentials,
        redirect_mode: request.redirect,
    };
    attach_default_origin(&mut request);
    attach_default_referer(ctx.vm.referrer_source().as_ref(), &mut request);
    Ok((request, cors_meta))
}

/// Register both entries together. Submission errors from a disconnected
/// broker arrive on a later tick, unlike an absent handle.
pub(super) fn submit(
    vm: &mut super::VmInner,
    request: elidex_net::Request,
    meta: super::super::cors::FetchCorsMeta,
    destination: super::FetchDestination,
) -> Result<elidex_net::broker::FetchId, VmError> {
    let handle = vm.network_handle.as_ref().ok_or_else(|| {
        VmError::type_error("Failed to fetch: no NetworkHandle installed on this VM")
    })?;
    let id = handle.fetch_async(request);
    vm.pending_fetches.insert(id, destination);
    vm.pending_fetch_cors.insert(id, meta);
    Ok(id)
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
