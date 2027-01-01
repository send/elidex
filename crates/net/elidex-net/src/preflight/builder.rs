//! OPTIONS preflight request construction (WHATWG Fetch §4.8
//! CORS-preflight fetch steps 1-6).

use bytes::Bytes;

use crate::{CredentialsMode, RedirectMode, Request, RequestMode};
use std::collections::BTreeSet;

/// Build the OPTIONS preflight request for an actual cross-origin
/// CORS request (WHATWG Fetch §4.8 steps 1-6).
///
/// The preflight is always:
/// - method = `OPTIONS`
/// - URL = a clone of the current URL, including any fragment. Fetch
///   §4.8 step 2 clones the URL list. This builder carries its last URL.
///   The HTTP target excludes the fragment (RFC 9110 §7.1).
/// - body = empty
/// - mode = `NoCors` (the preflight is internal — never itself
///   subject to CORS gating)
/// - credentials = `Omit` (preflight is never credentialed; the
///   `Access-Control-Allow-Credentials: true` response header
///   gates the **actual** request)
/// - redirect = `Error` (3xx responses to a preflight fail the
///   §4.8 step 8 ok-status requirement → step 9 network error)
/// - headers = `Accept: */*` + `Access-Control-Request-Method` (ACRM) +
///   `Access-Control-Request-Headers` (ACRH, lowercased + sorted
///   non-safelisted header names) + `Origin`
pub fn build_preflight_request(orig: &Request) -> Request {
    build_with_names(orig, &super::unsafe_names(&orig.headers))
}

pub(super) fn build_with_names(orig: &Request, names: &BTreeSet<String>) -> Request {
    // Fetch §4.8 step 3.
    let mut headers = vec![
        ("Accept".to_string(), "*/*".to_string()),
        (
            "Access-Control-Request-Method".to_string(),
            orig.method.clone(),
        ),
    ];

    let acrh = names
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(",");
    if !acrh.is_empty() {
        headers.push(("Access-Control-Request-Headers".to_string(), acrh));
    }

    if let Some(origin) = &orig.origin {
        headers.push(("Origin".to_string(), origin.serialize()));
    }

    Request {
        method: "OPTIONS".to_string(),
        url: orig.url.clone(),
        headers,
        body: Bytes::new(),
        origin: orig.origin.clone(),
        redirect: RedirectMode::Error,
        cache: crate::RequestCache::Default,
        use_cors_preflight: false,
        credentials: CredentialsMode::Omit,
        mode: RequestMode::NoCors,
    }
}

#[cfg(test)]
mod tests {
    use super::super::req_with;
    use super::*;

    fn header_value(headers: &[(String, String)], name: &str) -> Option<String> {
        let mut matches = headers.iter().filter(|(k, _)| k.eq_ignore_ascii_case(name));
        let value = matches.next()?.1.trim().to_string();
        if matches.next().is_some() {
            return None;
        }
        Some(value)
    }

    #[test]
    fn request_preflight_options() {
        let mut r = req_with(
            "POST",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        r.use_cors_preflight = true;
        r.body = Bytes::from_static(b"text");
        let p = build_preflight_request(&r);
        assert!(!p.use_cors_preflight);
        assert!(p.body.is_empty());
        assert_eq!(
            header_value(&p.headers, "access-control-request-method").as_deref(),
            Some("POST")
        );
        assert!(header_value(&p.headers, "access-control-request-headers").is_none());
    }

    #[test]
    fn build_preflight_uses_options_method_and_omit_credentials() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![("X-Custom".into(), "1".into())],
        );
        let p = build_preflight_request(&r);
        assert_eq!(p.method, "OPTIONS");
        assert_eq!(header_value(&p.headers, "accept").as_deref(), Some("*/*"));
        assert_eq!(p.credentials, CredentialsMode::Omit);
        assert_eq!(p.redirect, RedirectMode::Error);
        assert_eq!(p.mode, RequestMode::NoCors);
        assert!(p.body.is_empty());
    }

    #[test]
    fn build_preflight_includes_acrm() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let p = build_preflight_request(&r);
        let acrm = header_value(&p.headers, "access-control-request-method").unwrap();
        assert_eq!(acrm, "PUT");
    }

    #[test]
    fn build_preflight_acrh_lowercase_sorted() {
        let r = req_with(
            "POST",
            "https://api.other.com/",
            "https://example.com/",
            vec![
                ("X-Zebra".into(), "1".into()),
                ("X-Alpha".into(), "1".into()),
                ("x-alpha".into(), "2".into()),
                ("Authorization".into(), "Bearer t".into()),
            ],
        );
        let p = build_preflight_request(&r);
        let acrh = header_value(&p.headers, "access-control-request-headers").unwrap();
        assert_eq!(acrh, "authorization,x-alpha,x-zebra");
    }

    #[test]
    fn build_preflight_acrh_omits_safelisted_names() {
        let r = req_with(
            "POST",
            "https://api.other.com/",
            "https://example.com/",
            vec![
                ("Accept".into(), "text/plain".into()),
                ("Content-Type".into(), "text/plain".into()),
                ("X-Custom".into(), "1".into()),
            ],
        );
        let p = build_preflight_request(&r);
        let acrh = header_value(&p.headers, "access-control-request-headers").unwrap();
        assert_eq!(acrh, "x-custom");
    }

    /// Regression for Copilot R1 finding 1: ACRH must omit
    /// broker-injected headers like `Origin` / `Referer`,
    /// otherwise compliant servers that don't list those names in
    /// `Access-Control-Allow-Headers` would reject the preflight.
    #[test]
    fn build_preflight_acrh_omits_broker_injected_origin_and_referer() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![
                ("Origin".into(), "https://example.com".into()),
                ("Referer".into(), "https://example.com/page".into()),
                ("X-Custom".into(), "1".into()),
            ],
        );
        let p = build_preflight_request(&r);
        let acrh = header_value(&p.headers, "access-control-request-headers").unwrap();
        assert_eq!(acrh, "x-custom");
    }

    #[test]
    fn build_preflight_skips_acrh_when_no_unsafe_headers() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![("Accept".into(), "text/plain".into())],
        );
        let p = build_preflight_request(&r);
        assert!(header_value(&p.headers, "access-control-request-headers").is_none());
    }

    #[test]
    fn build_preflight_includes_origin_header() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/page",
            vec![],
        );
        let p = build_preflight_request(&r);
        let origin = header_value(&p.headers, "origin").unwrap();
        assert_eq!(origin, "https://example.com");
    }

    /// S5-4d: an opaque initiator origin serialises the preflight
    /// `Origin` header as `"null"` (HTML §7.1.1) — the value a
    /// sandboxed document sends on its CORS preflight, produced by
    /// the `SecurityOrigin::serialize()` swap (was
    /// `url::Origin::ascii_serialization`).
    #[test]
    fn build_preflight_opaque_origin_serializes_null() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "data:text/plain,x", // opaque initiator origin
            vec![],
        );
        let p = build_preflight_request(&r);
        let origin = header_value(&p.headers, "origin").unwrap();
        assert_eq!(origin, "null");
    }
}
