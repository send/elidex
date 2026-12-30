//! Security origin types and computations (WHATWG HTML §7.1.1).
//!
//! Provides [`SecurityOrigin`] for same-origin policy enforcement. The
//! `<iframe sandbox>` flag set and its capability predicates live in
//! [`crate::sandbox`].

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};

/// Maximum nesting depth for iframes.
///
/// Prevents runaway recursion from `<iframe>` nesting. Typical browser
/// implementations cap at 10–500; 128 is a safe middle ground.
pub const MAX_IFRAME_DEPTH: usize = 128;

/// Counter for generating unique opaque origin IDs.
static OPAQUE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Security origin per WHATWG HTML §7.1.1.
///
/// Used for same-origin policy enforcement on `<iframe>` boundaries.
/// Distinct from `elidex_css::Origin` (cascade origin: UserAgent/Author).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum SecurityOrigin {
    /// Tuple origin for http/https URLs: (scheme, host, port).
    Tuple {
        scheme: String,
        host: String,
        port: u16,
    },
    /// Opaque origin for sandboxed iframes, data: URLs, file: URLs, etc.
    /// Each opaque origin is globally unique (even from the same sandbox).
    Opaque(u64),
}

impl SecurityOrigin {
    /// Derive a security origin from a URL.
    ///
    /// - `http`/`https` → `Tuple { scheme, host, port }` (default ports: 80/443)
    /// - `blob` → the origin of its path-serialized inner URL when that is
    ///   http/https/file, else `Opaque` (URL Standard "origin of a URL", blob
    ///   steps; no blob URL store (defer slot `#11-worker-blob-script`), so the
    ///   blob-URL-entry origin branch is N/A)
    /// - `file` → `Opaque` (URL Standard §4.7 "Origin" leaves file: origins
    ///   implementation-defined; elidex uses a new opaque origin)
    /// - `data` → `Opaque` (URL Standard §4.7 "Origin": data: URLs get a new opaque origin)
    /// - Other schemes → `Opaque`
    #[must_use]
    pub fn from_url(url: &url::Url) -> Self {
        match url.scheme() {
            "http" | "https" => {
                let host = url.host_str().unwrap_or("").to_string();
                let port = url.port_or_known_default().unwrap_or(0);
                Self::Tuple {
                    scheme: url.scheme().to_string(),
                    host,
                    port,
                }
            }
            // blob: URLs adopt their *inner* URL's origin (URL Standard "origin
            // of a URL" <https://url.spec.whatwg.org/#concept-url-origin>, blob
            // steps): parse the path-serialized URL and return its origin when
            // the inner scheme is http/https/file, otherwise a new opaque
            // origin. We have no blob URL store (defer slot
            // `#11-worker-blob-script`), so the blob-URL-entry
            // environment-origin branch (step 1) is not applicable. Example:
            // `blob:https://example.com/uuid` → `("https", "example.com")`.
            // Without this, the migrated settings-origin readers (postMessage
            // origin, WebSocket/EventSource `Origin`, storage partition) would
            // report `"null"` for an unsandboxed blob: document.
            "blob" => match url::Url::parse(url.path()) {
                Ok(inner) if matches!(inner.scheme(), "http" | "https" | "file") => {
                    Self::from_url(&inner)
                }
                _ => Self::opaque(),
            },
            // file:// origins are implementation-defined (URL Standard §4.7); elidex
            // uses a new opaque origin.  data: URLs get a new opaque origin per §4.7.
            // Any other scheme is opaque as the safe default.
            _ => Self::opaque(),
        }
    }

    /// Same-origin per WHATWG HTML §7.1.1 ("same origin"): an opaque origin is
    /// same-origin only with itself.
    ///
    /// True iff this origin is same-origin with `url`'s origin. An opaque origin
    /// never matches a tuple origin (opaque is same-origin with nothing but itself).
    pub fn same_origin_with_url(&self, url: &url::Url) -> bool {
        *self == Self::from_url(url)
    }

    /// Create a new unique opaque origin.
    ///
    /// Each call returns a distinct opaque origin, matching WHATWG §7.1.1
    /// which requires every opaque origin to be globally unique.
    #[must_use]
    pub fn opaque() -> Self {
        Self::Opaque(OPAQUE_COUNTER.fetch_add(1, Ordering::Relaxed))
    }

    /// Whether this origin is *potentially trustworthy* (W3C Secure Contexts
    /// §3.1 "is origin potentially trustworthy") for the reachable subset:
    /// a `https`/`wss` (secure-transport) tuple, OR a tuple whose host is
    /// loopback (`127.0.0.0/8`, IPv6 `::1`, or `localhost`/`*.localhost`).
    /// Opaque origins are never potentially trustworthy here.
    ///
    /// `SecurityOrigin::from_url` only mints tuple origins for `http`/`https`,
    /// so the `wss` arm is dormant on today's inputs but kept for algorithmic
    /// fidelity. This is the shared primitive the Referrer Policy TLS-downgrade
    /// check keys on (a secure referrer source navigating a non-potentially-
    /// trustworthy request URL sends no referrer); routing through it means a
    /// loopback-`http` child is correctly treated as secure rather than as a
    /// downgrade.
    #[must_use]
    pub fn is_potentially_trustworthy(&self) -> bool {
        match self {
            Self::Tuple { scheme, host, .. } => {
                scheme == "https" || scheme == "wss" || host_is_loopback(host)
            }
            Self::Opaque(_) => false,
        }
    }

    /// Returns the origin as a serialized string (WHATWG §7.1.1).
    ///
    /// Tuple origins serialize as `"scheme://host:port"`.
    /// Opaque origins serialize as `"null"`.
    #[must_use]
    pub fn serialize(&self) -> String {
        match self {
            Self::Tuple { scheme, host, port } => {
                if default_port(scheme) == Some(*port) {
                    format!("{scheme}://{host}")
                } else {
                    format!("{scheme}://{host}:{port}")
                }
            }
            Self::Opaque(_) => "null".to_string(),
        }
    }
}

/// The default port of the scheme of a tuple origin.
pub(crate) fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "http" => Some(80),
        "https" => Some(443),
        _ => None,
    }
}

/// Whether an origin host is a loopback identifier per W3C Secure Contexts
/// §3.1 "is origin potentially trustworthy" (the `127.0.0.0/8` block, IPv6
/// `::1`, and the `localhost` / `*.localhost` names). The host is the raw
/// `SecurityOrigin` host string (IPv6 hosts arrive bracketed, e.g. `[::1]`).
fn host_is_loopback(host: &str) -> bool {
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    let bare = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    match bare.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(v4)) => v4.octets()[0] == 127, // 127.0.0.0/8
        Ok(std::net::IpAddr::V6(v6)) => v6.is_loopback(),      // ::1
        Err(_) => false,
    }
}

impl std::fmt::Display for SecurityOrigin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.serialize())
    }
}

/// Check the values of the `X-Frame-Options` header (HTML §7.7 steps 4 to 10).
///
/// `values` is the result of getting, decoding, and splitting the header, and
/// is empty when the response has no such header.
///
/// Returns `true` if framing is allowed, `false` if blocked.
#[must_use]
pub fn check_x_frame_options(
    values: &[&str],
    parent_origin: &SecurityOrigin,
    document_origin: &SecurityOrigin,
) -> bool {
    let options: BTreeSet<String> = values.iter().map(|v| v.to_ascii_lowercase()).collect();
    if options.len() > 1 {
        return !["deny", "allowall", "sameorigin"]
            .iter()
            .any(|known| options.contains(*known));
    }
    match options.first().map(String::as_str) {
        Some("deny") => false,
        Some("sameorigin") => parent_origin == document_origin,
        _ => true,
    }
}

// ---------------------------------------------------------------------------
// Permissions-Policy framework (WHATWG §6.9)
// ---------------------------------------------------------------------------

/// Allow-list for a Permissions-Policy feature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AllowList {
    /// `*` — allow all origins.
    All,
    /// `()` — deny all origins.
    None,
    /// `(self)` — allow only the document's own origin.
    SelfOnly,
    /// Explicit origin list.
    Origins(Vec<SecurityOrigin>),
}

/// Permissions-Policy for a document (WHATWG HTML §6.9, 08-security-model.md §8.4).
///
/// Framework type only — actual enforcement is deferred to individual Web API
/// implementations that call [`PermissionsPolicy::is_feature_allowed`].
#[derive(Clone, Debug, Default)]
pub struct PermissionsPolicy {
    /// Feature name → allow-list mapping.
    policies: std::collections::HashMap<String, AllowList>,
}

impl PermissionsPolicy {
    /// Create an empty policy (all features use default behavior).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the allow-list for a feature.
    pub fn set_feature(&mut self, feature: impl Into<String>, allow_list: AllowList) {
        self.policies.insert(feature.into(), allow_list);
    }

    /// Check whether a feature is allowed for a given origin.
    ///
    /// `origin` is the origin requesting the feature.
    /// `document_origin` is the document's own origin (used for `SelfOnly` check).
    /// If no policy is set for the feature, returns `true` (default allow).
    #[must_use]
    pub fn is_feature_allowed(
        &self,
        feature: &str,
        origin: &SecurityOrigin,
        document_origin: &SecurityOrigin,
    ) -> bool {
        let Some(allow_list) = self.policies.get(feature) else {
            return true; // No policy = default allow.
        };
        match allow_list {
            AllowList::All => true,
            AllowList::None => false,
            AllowList::SelfOnly => origin == document_origin,
            AllowList::Origins(origins) => origins.iter().any(|o| o == origin),
        }
    }
}

/// Parse the `<iframe allow>` attribute value into a `PermissionsPolicy`.
///
/// Format: `"camera; fullscreen 'src'"` → feature names with optional allowlist.
/// Simplified: each semicolon-separated feature is allowed for `SelfOnly`.
#[must_use]
pub fn parse_iframe_allow_attribute(value: &str) -> PermissionsPolicy {
    let mut policy = PermissionsPolicy::new();
    for token in value.split(';') {
        let feature = token.trim().split_ascii_whitespace().next();
        if let Some(name) = feature {
            if !name.is_empty() {
                policy.set_feature(name, AllowList::SelfOnly);
            }
        }
    }
    policy
}

/// WHATWG HTML "a Document `document` can have its URL rewritten to a URL
/// `target`" — the `history.pushState`/`replaceState` same-document gate
/// (HTML §7.2.5 step 6.3, dfn `#can-have-its-url-rewritten`).
///
/// This is a **document-URL** comparison, NOT an origin comparison: the two
/// diverge for an inherited-origin `about:blank`/`srcdoc` document, whose URL is
/// `about:blank` — so a rewrite to the inherited tuple origin's URL fails the
/// scheme/host check even though the origins match (the spec notes the document
/// URL can mismatch the origin for inherited-origin and sandbox cases).  For an
/// ordinary http(s) document it still rejects cross-origin rewrites
/// (scheme/host/port differ).
#[must_use]
pub fn can_have_url_rewritten(document_url: &url::Url, target: &url::Url) -> bool {
    // Step 2: differ in scheme / username / password / host / port → false.
    if document_url.scheme() != target.scheme()
        || document_url.username() != target.username()
        || document_url.password() != target.password()
        || document_url.host_str() != target.host_str()
        || document_url.port() != target.port()
    {
        return false;
    }
    // Step 3: HTTP(S) scheme → true (path/query/fragment differences allowed).
    if matches!(target.scheme(), "http" | "https") {
        return true;
    }
    // Step 4: file: → only the path must match (query/fragment allowed).
    if target.scheme() == "file" {
        return document_url.path() == target.path();
    }
    // Step 5: other schemes → path and query must match (only fragment differs).
    document_url.path() == target.path() && document_url.query() == target.query()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_rewrite_same_document_http() {
        let doc = url::Url::parse("http://site.example/p#frag").unwrap();
        // Same scheme/host/port, http → path/query/fragment may differ.
        let same = url::Url::parse("http://site.example/other?x=1").unwrap();
        assert!(can_have_url_rewritten(&doc, &same));
        // Cross-origin (host differs) → false.
        let cross = url::Url::parse("http://evil.example/p").unwrap();
        assert!(!can_have_url_rewritten(&doc, &cross));
        // Scheme differs (https vs http) → false.
        let scheme = url::Url::parse("https://site.example/p").unwrap();
        assert!(!can_have_url_rewritten(&doc, &scheme));
    }

    #[test]
    fn can_rewrite_about_blank_only_to_itself() {
        // An `about:blank` document (the inherited-origin case): it cannot be
        // rewritten to an http(s) URL (scheme differs) even if the origins match,
        // but can be rewritten to `about:blank` itself.
        let doc = url::Url::parse("about:blank").unwrap();
        let inherited = url::Url::parse("https://parent.example/x").unwrap();
        assert!(!can_have_url_rewritten(&doc, &inherited));
        assert!(can_have_url_rewritten(&doc, &doc.clone()));
    }

    #[test]
    fn same_origin_http() {
        let a = SecurityOrigin::from_url(&url::Url::parse("http://example.com/page").unwrap());
        let b = SecurityOrigin::from_url(&url::Url::parse("http://example.com/other").unwrap());
        assert_eq!(a, b);
    }

    #[test]
    fn cross_origin_different_scheme() {
        let a = SecurityOrigin::from_url(&url::Url::parse("http://example.com").unwrap());
        let b = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert_ne!(a, b);
    }

    #[test]
    fn cross_origin_different_port() {
        let a = SecurityOrigin::from_url(&url::Url::parse("http://example.com").unwrap());
        let b = SecurityOrigin::from_url(&url::Url::parse("http://example.com:8080").unwrap());
        assert_ne!(a, b);
    }

    #[test]
    fn cross_origin_different_host() {
        let a = SecurityOrigin::from_url(&url::Url::parse("https://a.com").unwrap());
        let b = SecurityOrigin::from_url(&url::Url::parse("https://b.com").unwrap());
        assert_ne!(a, b);
    }

    #[test]
    fn default_port_normalization() {
        let a = SecurityOrigin::from_url(&url::Url::parse("http://example.com").unwrap());
        let b = SecurityOrigin::from_url(&url::Url::parse("http://example.com:80").unwrap());
        assert_eq!(a, b);

        let c = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let d = SecurityOrigin::from_url(&url::Url::parse("https://example.com:443").unwrap());
        assert_eq!(c, d);
    }

    #[test]
    fn opaque_origins_same_id_matches() {
        let a = SecurityOrigin::opaque();
        let b = SecurityOrigin::opaque();
        // Different opaque origins (different IDs) are not same-origin.
        assert_ne!(a, b);
        // Same opaque origin (same ID) IS same-origin.
        assert_eq!(a, a);
    }

    #[test]
    fn opaque_ids_are_unique() {
        let a = SecurityOrigin::opaque();
        let b = SecurityOrigin::opaque();
        match (&a, &b) {
            (SecurityOrigin::Opaque(id_a), SecurityOrigin::Opaque(id_b)) => {
                assert_ne!(id_a, id_b);
            }
            _ => panic!("expected Opaque variants"),
        }
    }

    #[test]
    fn file_url_is_opaque() {
        let origin = SecurityOrigin::from_url(&url::Url::parse("file:///tmp/test.html").unwrap());
        assert!(matches!(origin, SecurityOrigin::Opaque(_)));
    }

    #[test]
    fn data_url_is_opaque() {
        let origin =
            SecurityOrigin::from_url(&url::Url::parse("data:text/html,<h1>Hi</h1>").unwrap());
        assert!(matches!(origin, SecurityOrigin::Opaque(_)));
    }

    #[test]
    fn blob_url_adopts_inner_https_origin() {
        // URL Standard "origin of a URL", blob steps: the path-serialized
        // inner URL's origin is adopted for http/https/file. Mirrors the
        // spec's own example (blob:https://whatwg.org/<uuid>).
        let origin = SecurityOrigin::from_url(
            &url::Url::parse("blob:https://example.com/550e8400-e29b-41d4-a716-446655440000")
                .unwrap(),
        );
        assert_eq!(
            origin,
            SecurityOrigin::Tuple {
                scheme: "https".into(),
                host: "example.com".into(),
                port: 443,
            }
        );
        assert_eq!(origin.serialize(), "https://example.com");
    }

    #[test]
    fn blob_url_preserves_inner_explicit_port() {
        let origin = SecurityOrigin::from_url(
            &url::Url::parse("blob:http://example.com:8080/uuid").unwrap(),
        );
        assert_eq!(origin.serialize(), "http://example.com:8080");
    }

    #[test]
    fn blob_url_with_non_tuple_inner_is_opaque() {
        // Inner scheme not http/https/file → opaque (blob step 5).
        let origin = SecurityOrigin::from_url(&url::Url::parse("blob:data:text/plain,hi").unwrap());
        assert!(matches!(origin, SecurityOrigin::Opaque(_)));
    }

    #[test]
    fn ipv6_host_origin_preserves_brackets() {
        // `url::Url::host_str()` keeps the IPv6 brackets, so the tuple origin
        // serializes with them — byte-identical to `Origin::ascii_serialization()`.
        // The migrated settings-origin readers (postMessage / WS+SSE `Origin` /
        // storage) must agree for `targetOrigin` matching, so guard against a
        // host_str-without-brackets regression that would emit `http://::1`.
        let origin = SecurityOrigin::from_url(&url::Url::parse("http://[::1]/").unwrap());
        assert_eq!(origin.serialize(), "http://[::1]");
        let with_port =
            SecurityOrigin::from_url(&url::Url::parse("https://[2001:db8::1]:8443/x").unwrap());
        assert_eq!(with_port.serialize(), "https://[2001:db8::1]:8443");
    }

    #[test]
    fn serialize_tuple_origin() {
        let origin =
            SecurityOrigin::from_url(&url::Url::parse("https://example.com/page").unwrap());
        assert_eq!(origin.serialize(), "https://example.com");

        let origin_port =
            SecurityOrigin::from_url(&url::Url::parse("http://example.com:8080").unwrap());
        assert_eq!(origin_port.serialize(), "http://example.com:8080");
    }

    #[test]
    fn serialize_opaque_origin() {
        assert_eq!(SecurityOrigin::opaque().serialize(), "null");
    }

    #[test]
    fn potentially_trustworthy_secure_and_loopback() {
        let of = |s: &str| SecurityOrigin::from_url(&url::Url::parse(s).unwrap());
        // Secure transport.
        assert!(of("https://example.com/").is_potentially_trustworthy());
        // Loopback http is trustworthy despite the insecure scheme.
        assert!(of("http://localhost/").is_potentially_trustworthy());
        assert!(of("http://sub.localhost/").is_potentially_trustworthy());
        assert!(of("http://127.0.0.1/").is_potentially_trustworthy());
        assert!(of("http://127.9.9.9/").is_potentially_trustworthy());
        assert!(of("http://[::1]/").is_potentially_trustworthy());
        // Plain public http is NOT trustworthy.
        assert!(!of("http://example.com/").is_potentially_trustworthy());
        assert!(!of("http://192.168.0.1/").is_potentially_trustworthy());
        // Opaque origins are never trustworthy.
        assert!(!SecurityOrigin::opaque().is_potentially_trustworthy());
    }

    #[test]
    fn x_frame_options_deny() {
        let parent = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert!(!check_x_frame_options(&["DENY"], &parent, &doc));
    }

    #[test]
    fn x_frame_options_sameorigin() {
        let same = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert!(check_x_frame_options(&["SAMEORIGIN"], &same, &doc));

        let cross = SecurityOrigin::from_url(&url::Url::parse("https://other.com").unwrap());
        assert!(!check_x_frame_options(&["SAMEORIGIN"], &cross, &doc));
    }

    // --- Permissions-Policy tests ---

    #[test]
    fn permissions_policy_default_allow() {
        let policy = PermissionsPolicy::new();
        let origin = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert!(policy.is_feature_allowed("camera", &origin, &origin));
    }

    #[test]
    fn permissions_policy_deny_feature() {
        let mut policy = PermissionsPolicy::new();
        policy.set_feature("camera", AllowList::None);
        let origin = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert!(!policy.is_feature_allowed("camera", &origin, &origin));
        assert!(policy.is_feature_allowed("fullscreen", &origin, &origin)); // Not set = allow.
    }

    #[test]
    fn parse_iframe_allow() {
        let policy = parse_iframe_allow_attribute("camera; fullscreen");
        let origin = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let other = SecurityOrigin::from_url(&url::Url::parse("https://other.com").unwrap());
        // SelfOnly allows when origin matches document origin.
        assert!(policy.is_feature_allowed("camera", &origin, &origin));
        // SelfOnly denies when origin differs from document origin.
        assert!(!policy.is_feature_allowed("camera", &other, &origin));
        // Features not in the policy default to allow.
        assert!(policy.is_feature_allowed("geolocation", &origin, &origin));
    }

    #[test]
    fn x_frame_options_comma_separated() {
        let parent = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        // Several values with a known one among them refuse.
        assert!(!check_x_frame_options(
            &["DENY", "SAMEORIGIN"],
            &parent,
            &doc
        ));
    }

    #[test]
    fn x_frame_options_case_insensitive() {
        let parent = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert!(!check_x_frame_options(&["deny"], &parent, &doc));
        assert!(check_x_frame_options(&["sameorigin"], &parent, &doc));
    }

    #[test]
    fn x_frame_options_unknown_allows() {
        let parent = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert!(check_x_frame_options(&["ALLOWALL"], &parent, &doc));
    }

    #[test]
    fn permissions_policy_self_only_allows_own_origin() {
        let mut policy = PermissionsPolicy::new();
        policy.set_feature("camera", AllowList::SelfOnly);
        let origin = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        // SelfOnly allows when origin == document origin
        assert!(policy.is_feature_allowed("camera", &origin, &origin));
        let other = SecurityOrigin::from_url(&url::Url::parse("https://other.com").unwrap());
        assert!(!policy.is_feature_allowed("camera", &other, &origin));
    }

    #[test]
    fn permissions_policy_all_allows_any() {
        let mut policy = PermissionsPolicy::new();
        policy.set_feature("fullscreen", AllowList::All);
        let origin = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let doc_origin = SecurityOrigin::from_url(&url::Url::parse("https://other.com").unwrap());
        assert!(policy.is_feature_allowed("fullscreen", &origin, &doc_origin));
    }

    #[test]
    fn permissions_policy_origins_list() {
        let mut policy = PermissionsPolicy::new();
        let allowed = SecurityOrigin::from_url(&url::Url::parse("https://trusted.com").unwrap());
        policy.set_feature("camera", AllowList::Origins(vec![allowed.clone()]));
        let doc_origin = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert!(policy.is_feature_allowed("camera", &allowed, &doc_origin));
        let other = SecurityOrigin::from_url(&url::Url::parse("https://other.com").unwrap());
        assert!(!policy.is_feature_allowed("camera", &other, &doc_origin));
    }
}
