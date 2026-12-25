//! Engine-independent worker-script validation + URL resolution.
//!
//! Pure algorithm extracted from the binding layer per the elidex Layering
//! mandate: URL same-origin/`blob:`/`data:` resolution (WHATWG HTML §10.2.6.3)
//! and worker-script MIME/status validation (WHATWG HTML §10.2.4, invoked by
//! "fetch a classic worker script"). No JS-runtime / VM / boa types — the VM
//! binding layer (`marshal_worker_script_error`) maps each
//! [`WorkerScriptError`] to its JS-visible form: `NotSameOrigin` → a
//! `SecurityError` DOMException, `InvalidUrl` → a JS `SyntaxError`, every other
//! variant → a JS `TypeError`. There is **no** `NetworkError` exception here:
//! fetch failures on the worker script surface as the worker's `error` event
//! carrying a `"NetworkError: …"` message string (`worker_thread`), not a
//! thrown DOMException.

use elidex_plugin::SecurityOrigin;
use url::Url;

pub use elidex_api_fetch::JS_MIME_TYPES;

/// Failure reasons for worker-script setup. The binding layer maps each to the
/// spec-mandated DOM exception (URL/origin → `SecurityError`/`TypeError`,
/// fetch → `NetworkError`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerScriptError {
    /// `new Worker("")` — the script URL argument was empty.
    EmptyUrl,
    /// The script URL failed to parse / resolve against the base URL.
    InvalidUrl(String),
    /// The resolved URL is not same origin with the creator's origin
    /// (`SecurityError`).
    NotSameOrigin {
        /// The resolved (target) URL.
        resolved: String,
        /// The serialization of the creator's origin.
        origin: String,
    },
    /// The resolved URL uses a scheme the worker runtime cannot load yet
    /// (currently `blob:` — needs a blob-URL source loader).
    UnsupportedScheme(String),
    /// `{ type: "module" }` — module workers are not yet supported.
    UnsupportedType,
    /// `{ type: ... }` with a value outside the `WorkerType` enum
    /// (`"classic"` / `"module"`) — a WebIDL enum-coercion `TypeError`.
    InvalidType(String),
    /// `{ credentials: ... }` with a value outside the allowed set.
    InvalidCredentials(String),
    /// The fetched script had a non-JavaScript MIME type.
    InvalidMimeType(String),
    /// The script fetch returned a non-2xx HTTP status.
    BadStatus {
        /// The HTTP status code returned.
        status: u16,
        /// The script URL that was fetched.
        url: String,
    },
}

impl std::fmt::Display for WorkerScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyUrl => write!(f, "Worker: script URL is required"),
            Self::InvalidUrl(e) => write!(f, "Worker: invalid URL: {e}"),
            Self::NotSameOrigin { resolved, origin } => write!(
                f,
                "Worker script URL {resolved} is not same-origin with {origin}"
            ),
            Self::UnsupportedScheme(scheme) => write!(
                f,
                "Worker: '{scheme}:' worker scripts are not supported yet"
            ),
            Self::UnsupportedType => write!(f, "Worker: type 'module' is not supported"),
            Self::InvalidType(t) => write!(
                f,
                "Worker: '{t}' is not a valid WorkerType ('classic' or 'module')"
            ),
            Self::InvalidCredentials(c) => write!(f, "Worker: invalid credentials value: {c}"),
            Self::InvalidMimeType(m) => write!(f, "Invalid MIME type for worker script: {m}"),
            Self::BadStatus { status, url } => {
                write!(
                    f,
                    "Worker script fetch failed with status {status} for {url}"
                )
            }
        }
    }
}

impl std::error::Error for WorkerScriptError {}

/// Resolve a worker script URL against a base URL and enforce the same-origin
/// restriction (WHATWG HTML §10.2.6.3 — the `Worker(scriptURL, options)`
/// constructor steps).
///
/// `base` is the URL that `url_str` is parsed against; the check is against
/// `origin`, the origin of the creator (HTML §8.1.4.2 *fetch a classic worker
/// script* step 1, "same-origin" mode).
///
/// `data:` URLs are always permitted (decoded inline); any other scheme must be
/// same origin with `origin`. `blob:` is rejected until the worker runtime gains a
/// blob-URL source loader (blocked on `URL.createObjectURL`; defer slot
/// `#11-worker-blob-script`) — accepting it here would only fail later at the
/// source-fetch step.
///
/// # Errors
/// [`WorkerScriptError::EmptyUrl`] when `url_str` is empty,
/// [`WorkerScriptError::InvalidUrl`] when it fails to resolve,
/// [`WorkerScriptError::UnsupportedScheme`] for `blob:`, and
/// [`WorkerScriptError::NotSameOrigin`] when the resolved URL is cross-origin.
pub fn resolve_worker_script_url(
    base: &Url,
    origin: &SecurityOrigin,
    url_str: &str,
) -> Result<Url, WorkerScriptError> {
    if url_str.is_empty() {
        return Err(WorkerScriptError::EmptyUrl);
    }

    let resolved = base
        .join(url_str)
        .map_err(|e| WorkerScriptError::InvalidUrl(e.to_string()))?;

    // `blob:` worker scripts need a blob-URL source loader that does not yet
    // exist (no `URL.createObjectURL` in the runtime) — reject rather than
    // accept-then-fail.
    if resolved.scheme() == "blob" {
        return Err(WorkerScriptError::UnsupportedScheme("blob".to_string()));
    }

    // `data:` is same-origin by fiat (decoded inline); everything else compares
    // the resolved origin against the creator's origin.
    let is_same_origin =
        resolved.scheme() == "data" || SecurityOrigin::from_url(&resolved) == *origin;

    if !is_same_origin {
        return Err(WorkerScriptError::NotSameOrigin {
            resolved: resolved.to_string(),
            origin: origin.serialize(),
        });
    }

    Ok(resolved)
}

/// Validate the `type` worker option against the WebIDL `WorkerType` enum
/// (`"classic"` / `"module"`, WHATWG HTML §10.2.6.3). Absent / `"classic"` is
/// accepted; `"module"` is a recognized-but-unsupported value; any other string
/// is an invalid enum value (WebIDL §3.10 enum coercion → `TypeError`).
///
/// # Errors
/// [`WorkerScriptError::UnsupportedType`] for `"module"`;
/// [`WorkerScriptError::InvalidType`] for a value outside the enum.
pub fn validate_worker_type(type_opt: Option<&str>) -> Result<(), WorkerScriptError> {
    match type_opt {
        None | Some("classic") => Ok(()),
        Some("module") => Err(WorkerScriptError::UnsupportedType),
        Some(other) => Err(WorkerScriptError::InvalidType(other.to_string())),
    }
}

/// Validate the `credentials` worker option, returning the effective value
/// (default `"same-origin"`). Allowed: `"omit"`, `"same-origin"`, `"include"`
/// (WHATWG HTML §10.2.6.3).
///
/// # Errors
/// [`WorkerScriptError::InvalidCredentials`] for any other value.
pub fn validate_credentials(cred_opt: Option<&str>) -> Result<String, WorkerScriptError> {
    let cred = cred_opt.unwrap_or("same-origin");
    if !["omit", "same-origin", "include"].contains(&cred) {
        return Err(WorkerScriptError::InvalidCredentials(cred.to_string()));
    }
    Ok(cred.to_string())
}

/// Which classic script fetch produced a response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptKind {
    /// HTML, fetch a classic worker script, response step 3.
    Dedicated,
    /// Service Workers, Update, processResponse step 7.
    Service,
    /// HTML, fetch a classic worker-imported script, step 7.
    Imported,
}

/// Validate a dedicated worker script with an already combined Content-Type.
///
/// # Errors
/// Returns a status or MIME error for an unusable response.
pub fn validate_worker_script_response(
    content_type: Option<&str>,
    status: u16,
    body: &[u8],
    url: &Url,
) -> Result<String, WorkerScriptError> {
    validate_script(
        ScriptKind::Dedicated,
        content_type.unwrap_or_default(),
        status,
        body,
        url,
    )
}

/// Validate a fetched script using its final URL and all Content-Type fields.
///
/// # Errors
/// Returns a status or MIME error for an unusable response.
pub fn validate_fetched_script(
    kind: ScriptKind,
    headers: &[(String, String)],
    status: u16,
    body: &[u8],
    url: &Url,
) -> Result<String, WorkerScriptError> {
    // Fetch §2.2.2, get a header value before splitting quoted fields.
    let combined = headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        .map(|(_, value)| value.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    validate_script(kind, &combined, status, body, url)
}

fn validate_script(
    kind: ScriptKind,
    content_type: &str,
    status: u16,
    body: &[u8],
    url: &Url,
) -> Result<String, WorkerScriptError> {
    if !(200..300).contains(&status) {
        return Err(WorkerScriptError::BadStatus {
            status,
            url: url.to_string(),
        });
    }

    // Only the top-level classic worker algorithm exempts non-HTTP(S) URLs.
    if kind != ScriptKind::Dedicated || matches!(url.scheme(), "http" | "https") {
        let essence = elidex_api_fetch::script_mime_essence(content_type).unwrap_or_default();
        if !elidex_api_fetch::is_javascript_mime_essence(essence) {
            return Err(WorkerScriptError::InvalidMimeType(
                essence.to_ascii_lowercase(),
            ));
        }
    }
    Ok(String::from_utf8_lossy(body).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Url {
        Url::parse("https://example.com/app/index.html").expect("valid base")
    }

    fn origin() -> SecurityOrigin {
        SecurityOrigin::from_url(&base())
    }

    #[test]
    fn resolves_relative_same_origin() {
        let resolved =
            resolve_worker_script_url(&base(), &origin(), "worker.js").expect("same-origin");
        assert_eq!(resolved.as_str(), "https://example.com/app/worker.js");
    }

    #[test]
    fn rejects_empty_url() {
        assert_eq!(
            resolve_worker_script_url(&base(), &origin(), ""),
            Err(WorkerScriptError::EmptyUrl)
        );
    }

    #[test]
    fn rejects_cross_origin() {
        let err = resolve_worker_script_url(&base(), &origin(), "https://evil.example/w.js")
            .expect_err("cross-origin");
        assert!(matches!(err, WorkerScriptError::NotSameOrigin { .. }));
    }

    #[test]
    fn allows_data_url() {
        let resolved =
            resolve_worker_script_url(&base(), &origin(), "data:text/javascript,close()")
                .expect("data: ok");
        assert_eq!(resolved.scheme(), "data");
    }

    #[test]
    fn blob_rejected_until_loader_exists() {
        // `blob:` needs a blob-URL source loader the runtime lacks (no
        // `URL.createObjectURL`) — reject rather than accept-then-fail
        // (defer slot `#11-worker-blob-script`).
        let err =
            resolve_worker_script_url(&base(), &origin(), "blob:https://example.com/uuid-123")
                .expect_err("blob: unsupported");
        assert!(matches!(err, WorkerScriptError::UnsupportedScheme(s) if s == "blob"));
    }

    #[test]
    fn module_type_rejected() {
        assert_eq!(
            validate_worker_type(Some("module")),
            Err(WorkerScriptError::UnsupportedType)
        );
        assert_eq!(validate_worker_type(Some("classic")), Ok(()));
        assert_eq!(validate_worker_type(None), Ok(()));
    }

    #[test]
    fn invalid_worker_type_rejected() {
        // WebIDL `WorkerType` enum: anything outside classic/module is a
        // coercion error, not silently treated as classic.
        assert_eq!(
            validate_worker_type(Some("bogus")),
            Err(WorkerScriptError::InvalidType("bogus".to_string()))
        );
        assert_eq!(
            validate_worker_type(Some("")),
            Err(WorkerScriptError::InvalidType(String::new()))
        );
    }

    #[test]
    fn ecmascript_mime_essences_accepted() {
        let url = base();
        for mime in [
            "application/ecmascript",
            "text/ecmascript",
            "application/x-ecmascript",
            "text/x-javascript",
            "text/javascript1.5",
        ] {
            assert!(
                validate_worker_script_response(Some(mime), 200, b"1", &url).is_ok(),
                "{mime} is a JavaScript MIME essence and must be accepted"
            );
        }
    }

    #[test]
    fn credentials_validated() {
        assert_eq!(validate_credentials(None).as_deref(), Ok("same-origin"));
        assert_eq!(validate_credentials(Some("omit")).as_deref(), Ok("omit"));
        assert!(validate_credentials(Some("bogus")).is_err());
    }

    #[test]
    fn classic_worker_data_url_skips_mime_check() {
        let url = Url::parse("data:text/plain,1").unwrap();
        assert_eq!(
            validate_worker_script_response(Some("text/plain"), 200, b"1", &url),
            Ok("1".to_string())
        );
    }

    #[test]
    fn script_kind_and_combined_content_type() {
        let data = Url::parse("data:text/plain,1").unwrap();
        for kind in [ScriptKind::Service, ScriptKind::Imported] {
            assert!(matches!(
                validate_fetched_script(kind, &[], 200, b"1", &data),
                Err(WorkerScriptError::InvalidMimeType(_))
            ));
        }
        let mut headers = vec![
            ("Content-Type".into(), "text/plain".into()),
            (
                "CONTENT-TYPE".into(),
                r#"TEXT/JAVASCRIPT;p="a,text/plain,b", */*, bad"#.into(),
            ),
        ];
        for kind in [
            ScriptKind::Dedicated,
            ScriptKind::Service,
            ScriptKind::Imported,
        ] {
            assert!(validate_fetched_script(kind, &headers, 200, b"1", &base()).is_ok());
        }
        headers.push(("content-type".into(), "text/html".into()));
        assert!(matches!(
            validate_fetched_script(ScriptKind::Dedicated, &headers, 200, b"1", &base()),
            Err(WorkerScriptError::InvalidMimeType(_))
        ));
    }

    #[test]
    fn response_mime_and_status() {
        let url = base();
        assert_eq!(
            validate_worker_script_response(Some("text/javascript"), 200, b"close()", &url),
            Ok("close()".to_string())
        );
        // charset parameter stripped before essence check.
        assert!(validate_worker_script_response(
            Some("application/javascript; charset=utf-8"),
            200,
            b"1",
            &url
        )
        .is_ok());
        for missing in [None, Some(""), Some("  "), Some("; charset=utf-8")] {
            assert!(
                matches!(
                    validate_worker_script_response(missing, 200, b"1", &url),
                    Err(WorkerScriptError::InvalidMimeType(_))
                ),
                "{missing:?}"
            );
        }
        // wrong MIME rejected.
        assert!(matches!(
            validate_worker_script_response(Some("text/html"), 200, b"1", &url),
            Err(WorkerScriptError::InvalidMimeType(_))
        ));
        // non-2xx rejected.
        assert!(matches!(
            validate_worker_script_response(Some("text/javascript"), 404, b"1", &url),
            Err(WorkerScriptError::BadStatus { status: 404, .. })
        ));
    }
}
