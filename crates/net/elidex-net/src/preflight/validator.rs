//! Preflight response validation (WHATWG Fetch §4.8 CORS-preflight
//! fetch step 8 — substeps 8.1–8.10 — plus the §4.10 CORS check for
//! `Access-Control-Allow-Origin` / `-Allow-Credentials`) and the
//! cache-hit re-validator ([`validate_actual_against_allowance`]).

use std::collections::BTreeSet;
use std::time::Duration;

use super::{
    is_cors_safelisted_method, unsafe_names, PreflightAllowance, DEFAULT_MAX_AGE_SECONDS,
    MAX_AGE_CAP_SECONDS,
};
use crate::error::{NetError, NetErrorKind};
use crate::{CredentialsMode, Request, Response};

/// Validate the OPTIONS preflight response per WHATWG Fetch §4.8
/// CORS-preflight fetch step 8 (+ the §4.10 CORS check for ACAO /
/// ACAC).  Returns a [`PreflightAllowance`] on success, or
/// `NetError(CorsBlocked)` on any spec-required failure.
pub fn validate_preflight_response(
    orig: &Request,
    resp: &Response,
) -> Result<PreflightAllowance, NetError> {
    validate_with_names(orig, resp, &unsafe_names(&orig.headers))
}

pub(super) fn validate_with_names(
    orig: &Request,
    resp: &Response,
    names: &BTreeSet<String>,
) -> Result<PreflightAllowance, NetError> {
    if !(200..300).contains(&resp.status) {
        return Err(NetError::new(
            NetErrorKind::CorsBlocked,
            format!("preflight: status {} is not 2xx", resp.status),
        ));
    }

    let credentialed = orig.credentials == CredentialsMode::Include;

    let request_origin = orig.origin.as_ref().ok_or_else(|| {
        NetError::new(
            NetErrorKind::CorsBlocked,
            "preflight: missing request origin",
        )
    })?;
    crate::cors::cors_check(&request_origin.serialize(), &resp.headers, credentialed)?;

    // Max-Age (single-valued integer, extracted per WHATWG Fetch
    // §4.8 step 7.8 "extracting header list values").  elidex fails
    // closed — duplicate / comma-list / malformed → network error —
    // rather than applying the step 7.9 "failure or null → 5"
    // default (Copilot R4 + R5 PR #134).
    let max_age_raw =
        extract_single_header_or_fail_closed(&resp.headers, "access-control-max-age")?;
    let max_age_raw = match max_age_raw {
        None => None,
        Some(raw) if raw.contains(',') => {
            return Err(NetError::new(
                NetErrorKind::CorsBlocked,
                "preflight: malformed Access-Control-Max-Age (comma-list)",
            ));
        }
        Some(raw) => Some(raw),
    };
    let max_age = parse_max_age(max_age_raw.as_deref());

    let allowance = PreflightAllowance {
        allowed_methods: parse_allow_list(&resp.headers, "access-control-allow-methods")?,
        allowed_headers: parse_allow_list(&resp.headers, "access-control-allow-headers")?,
        allow_credentials: credentialed,
        max_age,
    };
    check_allowance(orig, &allowance, names)?;
    Ok(allowance)
}

/// Check the request against a [`PreflightAllowance`]. A mismatch with
/// a cached allowance triggers OPTIONS (Fetch §4.4 step 4.1). A mismatch
/// with the fresh response fails the preflight (§4.8).
pub fn validate_actual_against_allowance(
    orig: &Request,
    allowance: &PreflightAllowance,
) -> Result<(), NetError> {
    check_allowance(orig, allowance, &unsafe_names(&orig.headers))
}

pub(super) fn check_allowance(
    orig: &Request,
    allowance: &PreflightAllowance,
    names: &BTreeSet<String>,
) -> Result<(), NetError> {
    if !allowance.matches_credentials(orig.credentials) {
        return Err(NetError::new(
            NetErrorKind::CorsBlocked,
            "preflight cache: entry does not cover Include credentials mode",
        ));
    }
    let expand = orig.credentials != CredentialsMode::Include;
    method_must_be_allowed(&orig.method, &allowance.allowed_methods, expand)?;
    headers_must_be_allowed(names, &allowance.allowed_headers, expand)
}

/// Look up a header by name, returning the trimmed field-value.
///
/// Returns `None` when the header is absent **or** when more
/// than one occurrence of the name is present in the response.
/// The §4.10 CORS check separately combines repeated field values.
pub(super) fn header_value(headers: &[(String, String)], name: &str) -> Option<String> {
    let mut matches = headers.iter().filter(|(k, _)| k.eq_ignore_ascii_case(name));
    let value = matches.next()?.1.trim().to_string();
    if matches.next().is_some() {
        return None;
    }
    Some(value)
}

/// Reject duplicate single-valued Max-Age fields.
fn extract_single_header_or_fail_closed(
    headers: &[(String, String)],
    name: &str,
) -> Result<Option<String>, NetError> {
    let present = headers.iter().any(|(k, _)| k.eq_ignore_ascii_case(name));
    if !present {
        return Ok(None);
    }
    match header_value(headers, name) {
        Some(v) => Ok(Some(v)),
        None => Err(NetError::new(
            NetErrorKind::CorsBlocked,
            format!("preflight: duplicate {name}"),
        )),
    }
}

/// Fetch §4.8 steps 8.1–8.3. Combine list fields and check every token
/// before matching. Ignore empty list elements per RFC 9110 §5.6.1.2.
fn parse_allow_list(headers: &[(String, String)], name: &str) -> Result<Vec<String>, NetError> {
    headers
        .iter()
        .filter(|(field, _)| field.eq_ignore_ascii_case(name))
        .flat_map(|(_, value)| value.split(','))
        .map(|item| item.trim_matches([' ', '\t']))
        .filter(|item| !item.is_empty())
        .map(|item| {
            if elidex_plugin::is_http_token(item) {
                Ok(item.to_owned())
            } else {
                Err(NetError::new(
                    NetErrorKind::CorsBlocked,
                    format!("preflight: invalid token in {name}"),
                ))
            }
        })
        .collect()
}

/// Fetch §4.8 step 8.5.
fn method_must_be_allowed(
    method: &str,
    allowed_methods: &[String],
    expand: bool,
) -> Result<(), NetError> {
    if is_cors_safelisted_method(method)
        || allowed_methods
            .iter()
            .any(|m| m == method || (expand && m == "*"))
    {
        return Ok(());
    }
    Err(NetError::new(
        NetErrorKind::CorsBlocked,
        format!("preflight: method '{method}' not in Access-Control-Allow-Methods"),
    ))
}

/// Fetch §4.8 steps 8.6–8.7. A CORS non-wildcard request-header
/// name requires an explicit match, including on cache reuse.
fn headers_must_be_allowed(
    names: &BTreeSet<String>,
    allowed_headers: &[String],
    expand: bool,
) -> Result<(), NetError> {
    for name in names {
        let wildcard = expand && !name.eq_ignore_ascii_case("authorization");
        let allowed = allowed_headers
            .iter()
            .any(|h| h.eq_ignore_ascii_case(name) || (wildcard && h == "*"));
        if !allowed {
            return Err(NetError::new(
                NetErrorKind::CorsBlocked,
                format!("preflight: header '{name}' not in Access-Control-Allow-Headers"),
            ));
        }
    }
    Ok(())
}

/// Parse `Access-Control-Max-Age` per §4.8 steps 7.8–7.10.
///
/// - Missing → [`DEFAULT_MAX_AGE_SECONDS`]
/// - Negative or non-numeric → `Duration::ZERO` (don't cache)
/// - Capped to [`MAX_AGE_CAP_SECONDS`]
fn parse_max_age(raw: Option<&str>) -> Duration {
    let Some(raw) = raw else {
        return Duration::from_secs(DEFAULT_MAX_AGE_SECONDS);
    };
    let trimmed = raw.trim();
    // Reject if not a non-negative integer (negatives + floats +
    // empty all become "don't cache").
    let secs = match trimmed.parse::<i64>() {
        Ok(n) if n > 0 => n.cast_unsigned(),
        _ => return Duration::ZERO,
    };
    Duration::from_secs(secs.min(MAX_AGE_CAP_SECONDS))
}

#[cfg(test)]
mod tests {
    use super::super::req_with;
    use super::*;
    use bytes::Bytes;

    fn resp(status: u16, headers: Vec<(&str, &str)>) -> Response {
        let url = url::Url::parse("https://api.other.com/").unwrap();
        Response {
            status,
            headers: headers
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            body: Bytes::new(),
            url: url.clone(),
            version: crate::HttpVersion::H1,
            url_list: vec![url],
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(&[]),
            is_redirect_tainted: false,
            checked_cors: None,
        }
    }

    #[test]
    fn validate_response_status_must_be_2xx() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(403, vec![]);
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    #[test]
    fn validate_response_acao_match() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "PUT, DELETE"),
            ],
        );
        let allowance = validate_preflight_response(&r, &response).unwrap();
        assert_eq!(allowance.allowed_methods, ["PUT", "DELETE"]);
    }

    #[test]
    fn validate_response_acao_mismatch_fails() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![("Access-Control-Allow-Origin", "https://attacker.com")],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    #[test]
    fn validate_response_acao_wildcard_credentialed_fails() {
        let mut r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        r.credentials = CredentialsMode::Include;
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "*"),
                ("Access-Control-Allow-Credentials", "true"),
                ("Access-Control-Allow-Methods", "PUT"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    #[test]
    fn validate_response_credentialed_requires_acac_true() {
        let mut r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        r.credentials = CredentialsMode::Include;
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "PUT"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
        assert!(err.message.contains("Access-Control-Allow-Credentials"));
    }

    #[test]
    fn validate_response_method_not_allowed_fails() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "DELETE"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    #[test]
    fn validate_response_method_wildcard_non_credentialed_passes() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "*"),
            ],
        );
        let allowance = validate_preflight_response(&r, &response).unwrap();
        assert_eq!(allowance.allowed_methods, ["*"]);
    }

    #[test]
    fn validate_response_header_not_allowed_fails() {
        let r = req_with(
            "GET",
            "https://api.other.com/",
            "https://example.com/",
            vec![("X-Custom".into(), "1".into())],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Headers", "x-other"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    #[test]
    fn validate_response_header_allowed_passes() {
        let r = req_with(
            "GET",
            "https://api.other.com/",
            "https://example.com/",
            vec![("X-Custom".into(), "1".into())],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Headers", "x-custom, x-other"),
            ],
        );
        assert!(validate_preflight_response(&r, &response).is_ok());
    }

    /// Regression for Copilot R1 finding 2: ACAH validation must
    /// skip broker-injected headers (`Origin` / `Referer` etc.)
    /// — compliant servers don't echo those names in ACAH and we
    /// must not reject them.
    #[test]
    fn validate_response_skips_broker_injected_in_acah_check() {
        let r = req_with(
            "GET",
            "https://api.other.com/",
            "https://example.com/",
            vec![
                ("Origin".into(), "https://example.com".into()),
                ("Referer".into(), "https://example.com/page".into()),
                ("X-Custom".into(), "1".into()),
            ],
        );
        // Server lists only "x-custom" — Origin/Referer must
        // not cause rejection.
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Headers", "x-custom"),
            ],
        );
        assert!(validate_preflight_response(&r, &response).is_ok());
    }

    #[test]
    fn preflight_acao_rejects_case_difference() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://EXAMPLE.com"),
                ("Access-Control-Allow-Methods", "PUT"),
            ],
        );
        assert_eq!(
            validate_preflight_response(&r, &response).unwrap_err().kind,
            NetErrorKind::CorsBlocked
        );
    }

    #[test]
    fn preflight_acac_requires_exact_true() {
        let mut r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        r.credentials = CredentialsMode::Include;
        for value in ["TRUE", "True", "true ", "\ttrue"] {
            let response = resp(
                204,
                vec![
                    ("Access-Control-Allow-Origin", "https://example.com"),
                    ("Access-Control-Allow-Credentials", value),
                    ("Access-Control-Allow-Methods", "PUT"),
                ],
            );
            assert_eq!(
                validate_preflight_response(&r, &response).unwrap_err().kind,
                NetErrorKind::CorsBlocked,
                "{value:?}"
            );
        }
    }

    /// Regression for Copilot R2 finding 2: duplicate ACAO →
    /// fail closed (the spec defines ACAO as single-valued; a
    /// server emitting it twice is misconfigured / suspicious
    /// and must not be silently accepted via first-match
    /// semantics).
    #[test]
    fn validate_response_duplicate_acao_fails_closed() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Origin", "https://attacker.com"),
                ("Access-Control-Allow-Methods", "PUT"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    /// ACAO with comma-separated value must fail closed —
    /// single-valued header per spec.
    #[test]
    fn validate_response_acao_comma_list_fails_closed() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![
                (
                    "Access-Control-Allow-Origin",
                    "https://example.com,https://attacker.com",
                ),
                ("Access-Control-Allow-Methods", "PUT"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    /// Duplicate ACAC (single-valued) must fail closed for
    /// credentialed requests.
    #[test]
    fn validate_response_duplicate_acac_fails_closed() {
        let mut r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        r.credentials = CredentialsMode::Include;
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Credentials", "true"),
                ("Access-Control-Allow-Credentials", "true"),
                ("Access-Control-Allow-Methods", "PUT"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    /// Regression for Copilot R4 finding 2: a duplicate occurrence
    /// of the single-valued `Access-Control-Max-Age` makes the §4.8
    /// step 7.8 "extracting header list values" step return failure.
    /// Fetch step 7.9 would map that to the 5s default; elidex
    /// instead **fails closed** with a network error (an elidex
    /// extension, not a Fetch requirement) — NOT silently falling
    /// back to 5s.
    /// The earlier R3 fix only renamed the test; R4 requires
    /// the actual behaviour to fail closed.
    #[test]
    fn validate_response_duplicate_max_age_fails_closed() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "PUT"),
                ("Access-Control-Max-Age", "60"),
                ("Access-Control-Max-Age", "120"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    #[test]
    fn malformed_method_list_with_safelisted_method_fails_closed() {
        // GET + custom header → preflight needed.
        let r = req_with(
            "GET",
            "https://api.other.com/",
            "https://example.com/",
            vec![("X-Custom".into(), "1".into())],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "GET"),
                ("Access-Control-Allow-Methods", "bad method"),
                ("Access-Control-Allow-Headers", "x-custom"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    #[test]
    fn malformed_header_list_with_safelisted_headers_fails_closed() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![("Accept".into(), "text/plain".into())],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "PUT"),
                ("Access-Control-Allow-Headers", "x-custom"),
                ("Access-Control-Allow-Headers", "x-other, bad/name"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    /// Comma-list Max-Age (single-valued) must also fail closed.
    #[test]
    fn validate_response_max_age_comma_list_fails_closed() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "PUT"),
                ("Access-Control-Max-Age", "60,120"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    #[test]
    fn combine_repeated_allow_lists() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![("X-Other".into(), "v".into())],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "GET"),
                ("Access-Control-Allow-Methods", "PUT, DELETE"),
                ("Access-Control-Allow-Headers", "x-custom"),
                ("Access-Control-Allow-Headers", "x-other"),
            ],
        );
        let allowance = validate_preflight_response(&r, &response).unwrap();
        assert_eq!(allowance.allowed_methods, ["GET", "PUT", "DELETE"]);
        assert_eq!(allowance.allowed_headers, ["x-custom", "x-other"]);
    }

    /// Sentinel: non-"true" values still fail (e.g. "false",
    /// "yes") for credentialed requests.
    #[test]
    fn validate_response_acac_non_true_rejects_credentialed() {
        let mut r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        r.credentials = CredentialsMode::Include;
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Credentials", "yes"),
                ("Access-Control-Allow-Methods", "PUT"),
            ],
        );
        let err = validate_preflight_response(&r, &response).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::CorsBlocked);
    }

    #[test]
    fn validate_response_max_age_capped() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "PUT"),
                ("Access-Control-Max-Age", "999999"),
            ],
        );
        let allowance = validate_preflight_response(&r, &response).unwrap();
        assert_eq!(allowance.max_age, Duration::from_secs(MAX_AGE_CAP_SECONDS));
    }

    #[test]
    fn validate_response_max_age_negative_zero() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "PUT"),
                ("Access-Control-Max-Age", "-5"),
            ],
        );
        let allowance = validate_preflight_response(&r, &response).unwrap();
        assert_eq!(allowance.max_age, Duration::ZERO);
    }

    #[test]
    fn validate_response_max_age_default_when_missing() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let response = resp(
            204,
            vec![
                ("Access-Control-Allow-Origin", "https://example.com"),
                ("Access-Control-Allow-Methods", "PUT"),
            ],
        );
        let allowance = validate_preflight_response(&r, &response).unwrap();
        assert_eq!(
            allowance.max_age,
            Duration::from_secs(DEFAULT_MAX_AGE_SECONDS)
        );
    }

    #[test]
    fn validate_actual_against_allowance_include_requires_credentialed_entry() {
        let mut r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        r.credentials = CredentialsMode::Include;
        let allowance = PreflightAllowance {
            allowed_methods: vec!["PUT".into()],
            allowed_headers: Vec::new(),
            allow_credentials: false,
            max_age: Duration::from_mins(1),
        };
        assert!(validate_actual_against_allowance(&r, &allowance).is_err());
    }

    #[test]
    fn fetch_method_matching_in_response_and_cache() {
        let request = |method| {
            req_with(
                method,
                "https://api.other.com/",
                "https://example.com/",
                vec![],
            )
        };
        for method in ["PATCH", "patch"] {
            let response = resp(
                204,
                vec![
                    ("Access-Control-Allow-Origin", "*"),
                    ("Access-Control-Allow-Methods", method),
                ],
            );
            let expected = request(method);
            let allowance = validate_preflight_response(&expected, &response).unwrap();
            assert!(validate_actual_against_allowance(&expected, &allowance).is_ok());
            let other = request(if method == "PATCH" { "patch" } else { "PATCH" });
            assert_eq!(
                validate_preflight_response(&other, &response)
                    .unwrap_err()
                    .kind,
                NetErrorKind::CorsBlocked
            );
            assert_eq!(
                validate_actual_against_allowance(&other, &allowance)
                    .unwrap_err()
                    .kind,
                NetErrorKind::CorsBlocked
            );
        }
    }

    #[test]
    fn validate_actual_against_allowance_method_must_match() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        let allowance = PreflightAllowance {
            allowed_methods: vec!["DELETE".into()],
            allowed_headers: Vec::new(),
            allow_credentials: false,
            max_age: Duration::from_mins(1),
        };
        assert!(validate_actual_against_allowance(&r, &allowance).is_err());
    }

    #[test]
    fn validate_actual_against_allowance_safelisted_method_always_allowed() {
        let r = req_with(
            "GET",
            "https://api.other.com/",
            "https://example.com/",
            vec![("X-Custom".into(), "1".into())],
        );
        let allowance = PreflightAllowance {
            allowed_methods: Vec::new(),
            allowed_headers: vec!["x-custom".into()],
            allow_credentials: false,
            max_age: Duration::from_mins(1),
        };
        assert!(validate_actual_against_allowance(&r, &allowance).is_ok());
    }

    #[test]
    fn fetch_filter_non_wildcard_name_requires_explicit_entry() {
        let request = req_with(
            "GET",
            "https://api.other.com/",
            "https://example.com/",
            vec![("aUtHoRiZaTiOn".into(), "example".into())],
        );
        let reply = |allowed| {
            resp(
                204,
                vec![
                    ("Access-Control-Allow-Origin", "https://example.com"),
                    ("Access-Control-Allow-Headers", allowed),
                ],
            )
        };
        for names in ["Authorization", "*, AUTHORIZATION"] {
            let entry = validate_preflight_response(&request, &reply(names)).unwrap();
            validate_actual_against_allowance(&request, &entry).unwrap();
        }
        let mut ordinary = request.clone();
        ordinary.headers = vec![("X-Custom".into(), "ok".into())];
        let wildcard = reply("*");
        let entry = validate_preflight_response(&ordinary, &wildcard).unwrap();
        validate_actual_against_allowance(&ordinary, &entry).unwrap();
        let fresh = validate_preflight_response(&request, &wildcard);
        let cached = validate_actual_against_allowance(&request, &entry);
        assert_eq!((fresh.is_err(), cached.is_err()), (true, true));
    }

    #[test]
    fn fetch_redirect_preflight_list_matching() {
        let mut request = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![],
        );
        request.credentials = CredentialsMode::Include;
        let reply = |methods, names| {
            resp(
                204,
                vec![
                    ("Access-Control-Allow-Origin", "https://example.com"),
                    ("Access-Control-Allow-Credentials", "true"),
                    ("Access-Control-Allow-Methods", methods),
                    ("Access-Control-Allow-Headers", names),
                ],
            )
        };
        assert!(validate_preflight_response(&request, &reply("*", "*")).is_err());
        let mixed = reply("PUT, *", "X-Other, *");
        let entry = validate_preflight_response(&request, &mixed).unwrap();
        request.headers = vec![("X-Custom".into(), "v".into())];
        assert!(validate_preflight_response(&request, &reply("PUT", "*")).is_err());
        assert!(validate_actual_against_allowance(&request, &entry).is_err());
        request.headers[0].0 = "*".into();
        validate_preflight_response(&request, &mixed).unwrap();
        validate_actual_against_allowance(&request, &entry).unwrap();
        request.method = "DELETE".into();
        assert!(validate_actual_against_allowance(&request, &entry).is_err());
        request.credentials = CredentialsMode::Omit;
        request.headers[0].0 = "X-Custom".into();
        validate_preflight_response(&request, &mixed).unwrap();
        validate_actual_against_allowance(&request, &entry).unwrap();
        request.headers[0].0 = "Authorization".into();
        assert!(validate_preflight_response(&request, &mixed).is_err());
        assert!(validate_actual_against_allowance(&request, &entry).is_err());
    }
}
