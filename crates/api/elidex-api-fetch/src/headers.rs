//! HTTP header validation and guard types (WHATWG Fetch §2.2, §5.1).

/// Unconditionally forbidden request header names (Fetch §2.2.2 step 1).
///
/// These headers cannot be set programmatically on a Request with
/// `"request"` guard.
pub const FORBIDDEN_REQUEST_HEADERS: &[&str] = &[
    "accept-charset",
    "accept-encoding",
    "access-control-request-headers",
    "access-control-request-method",
    "connection",
    "content-length",
    "cookie",
    "cookie2",
    "date",
    "dnt",
    "expect",
    "host",
    "keep-alive",
    "origin",
    "referer",
    "set-cookie",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "via",
];

/// Fetch §2.2.1, normalize a method. Other methods are case-sensitive.
#[must_use]
pub fn normalize_method(method: &str) -> &str {
    ["DELETE", "GET", "HEAD", "OPTIONS", "POST", "PUT"]
        .into_iter()
        .find(|token| method.eq_ignore_ascii_case(token))
        .unwrap_or(method)
}

/// Fetch §2.2.1, forbidden method.
#[must_use]
pub fn is_forbidden_method(method: &str) -> bool {
    ["CONNECT", "TRACE", "TRACK"]
        .iter()
        .any(|token| method.eq_ignore_ascii_case(token))
}

/// Fetch §2.2.2, forbidden request-header. The name is already ASCII-lowercase.
/// Read the value lazily so bindings only decode it for method overrides.
#[must_use]
pub fn is_forbidden_request_header<V: AsRef<str>>(
    lower_name: &str,
    value: impl FnOnce() -> V,
) -> bool {
    FORBIDDEN_REQUEST_HEADERS.contains(&lower_name)
        || lower_name.starts_with("proxy-")
        || lower_name.starts_with("sec-")
        || (matches!(
            lower_name,
            "x-http-method" | "x-http-method-override" | "x-method-override"
        ) && contains_forbidden_method(value().as_ref()))
}

pub use elidex_plugin::split_header_value;

fn contains_forbidden_method(value: &str) -> bool {
    split_header_value(value).any(is_forbidden_method)
}

/// JavaScript MIME types accepted for worker scripts (WHATWG HTML §8.1.4.2 —
/// "fetch a classic worker script", essence check against the JavaScript MIME
/// type set defined in MIME Sniffing §4.6 — the full essence list, incl. the
/// `ecmascript` / `x-` family and the legacy `text/javascript1.x` essences).
pub const JS_MIME_TYPES: &[&str] = &[
    "application/ecmascript",
    "application/javascript",
    "application/x-ecmascript",
    "application/x-javascript",
    "text/ecmascript",
    "text/javascript",
    "text/javascript1.0",
    "text/javascript1.1",
    "text/javascript1.2",
    "text/javascript1.3",
    "text/javascript1.4",
    "text/javascript1.5",
    "text/jscript",
    "text/livescript",
    "text/x-ecmascript",
    "text/x-javascript",
];

/// Fetch §3.5, extract a MIME type, steps 4–6. Only the essence
/// matters here. Parameters do not affect JavaScript classification.
#[must_use]
pub fn script_mime_essence(content_type: &str) -> Option<String> {
    elidex_plugin::MimeType::extract([content_type]).map(|mime| mime.essence().to_owned())
}

/// MIME Sniffing, JavaScript MIME type, compared by essence.
#[must_use]
pub fn is_javascript_mime_essence(essence: &str) -> bool {
    JS_MIME_TYPES
        .iter()
        .any(|js| js.eq_ignore_ascii_case(essence))
}

/// Headers guard controlling mutation rules (WHATWG Fetch §5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderGuard {
    /// No restrictions on mutation.
    None,
    /// Request headers — rejects forbidden header names and `proxy-`/`sec-` prefixes.
    Request,
    /// Request (no-cors) — stub: currently allows all (CORS-safelisted restriction TODO).
    RequestNoCors,
    /// Response — no extra restrictions (standard response guard).
    Response,
    /// Immutable — all mutations rejected (e.g., Response headers from fetch).
    Immutable,
}

impl HeaderGuard {
    /// Check whether setting the given header name is allowed under this guard.
    ///
    /// Checks an empty value. For method overrides with a value, use
    /// [`is_forbidden_request_header`].
    #[must_use]
    pub fn allows_set(&self, name: &str) -> bool {
        match self {
            Self::Immutable => false,
            Self::Request => {
                let lower = name.to_ascii_lowercase();
                !is_forbidden_request_header(&lower, || "")
            }
            Self::None | Self::Response | Self::RequestNoCors => true,
        }
    }
}

/// Validate a header name: Fetch §2.2.2 *header name*, the `field-name` production of RFC 9110's field names
/// (`field-name = token`), whose `token` is RFC 9110 §5.6.2. It must not be empty.
#[must_use]
pub fn is_valid_header_name(name: &str) -> bool {
    elidex_plugin::is_http_token(name)
}

/// Validate a header value per Fetch spec §2.2.2.
///
/// Header values must not contain NUL (`\0`), LF (`\n`), or CR (`\r`).
#[must_use]
pub fn is_valid_header_value(value: &str) -> bool {
    value.bytes().all(|b| b != 0 && b != b'\n' && b != b'\r')
}

/// Fetch §2.2.2 #concept-header-value-normalize. Only ASCII HTTP
/// whitespace is removed, so the range also preserves UTF-8 boundaries.
#[must_use]
pub fn normalized_header_range(value: &[u8]) -> std::ops::Range<usize> {
    let content = |byte: &u8| !matches!(byte, b' ' | b'\t' | b'\r' | b'\n');
    let start = value.iter().position(content).unwrap_or(value.len());
    let end = value.iter().rposition(content).map_or(start, |i| i + 1);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_method_only_uppercases_the_six_fetch_methods() {
        for method in ["DELETE", "GET", "HEAD", "OPTIONS", "POST", "PUT"] {
            assert_eq!(normalize_method(&method.to_ascii_lowercase()), method);
            assert_eq!(normalize_method(method), method);
        }
        assert_eq!(normalize_method("pOsT"), "POST");
        for method in ["patch", "Patch", "PATCH", "MkCol", "trace"] {
            assert_eq!(normalize_method(method), method);
        }
    }

    #[test]
    fn script_mime_record() {
        for (header, expected) in [
            (
                "TEXT/JAVASCRIPT; charset=x, */*, bad",
                Some("text/javascript"),
            ),
            (
                "text/plain, APPLICATION/JSon;x=\"a,b\"",
                Some("application/json"),
            ),
            ("text/javascript, text /plain", Some("text/javascript")),
            ("*/*, invalid", None),
        ] {
            assert_eq!(script_mime_essence(header).as_deref(), expected, "{header}");
        }
    }

    #[test]
    fn split_preserves_empty_and_unterminated_fields() {
        let parts = |s: &'static str| split_header_value(s).collect::<Vec<_>>();
        assert_eq!(parts(""), [""]);
        assert_eq!(parts(", \t, a ,"), ["", "", "a", ""]);
        assert_eq!(parts("a, \"b,c"), ["a", "\"b,c"]);
        assert_eq!(parts("\"x,\\"), ["\"x,\\"]);
        assert_eq!(parts("a\\,b"), ["a\\", "b"]);
        assert_eq!(parts(" \"a,b\" , c"), ["\"a,b\"", "c"]);
    }

    #[test]
    fn override_method_list_preserves_quoted_pairs() {
        assert!(!contains_forbidden_method(r#""a\",TRACE,b", PATCH"#));
        assert!(contains_forbidden_method(r#""a\\", TRACK"#));
        assert!(!contains_forbidden_method(
            "\"CONNECT\", XTRACE, \u{a0}TRACK"
        ));
        assert!(contains_forbidden_method(",\ttrAce ,"));
    }

    #[test]
    fn valid_header_names() {
        assert!(is_valid_header_name("Content-Type"));
        assert!(is_valid_header_name("x-custom"));
        assert!(is_valid_header_name("Accept"));
    }

    #[test]
    fn invalid_header_names() {
        assert!(!is_valid_header_name(""));
        assert!(!is_valid_header_name("Content Type")); // space
        assert!(!is_valid_header_name("Content\tType")); // tab
        assert!(!is_valid_header_name("Content:Type")); // colon
    }

    #[test]
    fn normalized_header_boundaries() {
        for (raw, expected) in [
            (&b""[..], &b""[..]),
            (b"\r\t\n ", b""),
            (b"\t\r A \nB\n", b"A \nB"),
            (b" \x0b\xff\x0c ", b"\x0b\xff\x0c"),
        ] {
            assert_eq!(&raw[normalized_header_range(raw)], expected);
        }
        let text = "\t\u{a0}é\r";
        assert_eq!(&text[normalized_header_range(text.as_bytes())], "\u{a0}é");
    }

    #[test]
    fn valid_header_values() {
        assert!(is_valid_header_value("text/html"));
        assert!(is_valid_header_value(""));
        assert!(is_valid_header_value("value with spaces"));
    }

    #[test]
    fn invalid_header_values() {
        assert!(!is_valid_header_value("value\0nul"));
        assert!(!is_valid_header_value("value\nnewline"));
        assert!(!is_valid_header_value("value\rcarriage"));
    }

    #[test]
    fn guard_none_allows_all() {
        assert!(HeaderGuard::None.allows_set("Cookie"));
        assert!(HeaderGuard::None.allows_set("sec-fetch-mode"));
    }

    #[test]
    fn guard_immutable_rejects_all() {
        assert!(!HeaderGuard::Immutable.allows_set("Content-Type"));
        assert!(!HeaderGuard::Immutable.allows_set("x-custom"));
    }

    #[test]
    fn guard_request_rejects_forbidden() {
        assert!(!HeaderGuard::Request.allows_set("Cookie"));
        assert!(!HeaderGuard::Request.allows_set("Host"));
        assert!(!HeaderGuard::Request.allows_set("proxy-authorization"));
        assert!(!HeaderGuard::Request.allows_set("sec-fetch-mode"));
        assert!(HeaderGuard::Request.allows_set("Content-Type"));
        assert!(HeaderGuard::Request.allows_set("x-custom"));
    }
}
