//! Fetch §4.8 step 8 and §4.10 CORS checks for an OPTIONS response.
use super::{is_cors_safelisted_method, unsafe_names};
use crate::error::{NetError, NetErrorKind};
use crate::{CredentialsMode, Request, Response};
use std::collections::BTreeSet;

/// Validate the OPTIONS preflight response per WHATWG Fetch §4.8
/// CORS-preflight fetch step 8 (+ the §4.10 CORS check for ACAO /
/// ACAC).
pub fn validate_preflight_response(orig: &Request, resp: &Response) -> Result<(), NetError> {
    validate_with_names(orig, resp, &unsafe_names(&orig.headers))
}

pub(super) fn validate_with_names(
    orig: &Request,
    resp: &Response,
    names: &BTreeSet<String>,
) -> Result<(), NetError> {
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

    // Fetch §4.8 steps 8.1–8.7, 8.11. Validate both lists before matching.
    let methods = parse_allow_list(&resp.headers, "access-control-allow-methods")?;
    let headers = parse_allow_list(&resp.headers, "access-control-allow-headers")?;
    // Fetch §4.8 step 8.4 applies only to a missing field.
    let methods = match methods.as_deref() {
        Some(list) => list,
        None if orig.use_cors_preflight => std::slice::from_ref(&orig.method),
        None => &[],
    };
    method_must_be_allowed(&orig.method, methods, !credentialed)?;
    headers_must_be_allowed(names, headers.as_deref().unwrap_or_default(), !credentialed)
}

/// Fetch §4.8 steps 8.1–8.3. Combine list fields and check every token
/// before matching. Ignore empty list elements per RFC 9110 §5.6.1.2.
fn parse_allow_list(
    headers: &[(String, String)],
    name: &str,
) -> Result<Option<Vec<String>>, NetError> {
    let mut fields = headers
        .iter()
        .filter(|(field, _)| field.eq_ignore_ascii_case(name))
        .peekable();
    if fields.peek().is_none() {
        return Ok(None);
    }
    fields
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
        .collect::<Result<_, _>>()
        .map(Some)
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
/// name requires an explicit match, even with a wildcard.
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
    fn request_preflight_permissions() {
        let origin = "https://example.com";
        let mut r = req_with("PUT", "https://api.other.com/", origin, vec![]);
        let check = |r: &Request, methods: Option<&str>| {
            let mut fields = vec![
                ("Access-Control-Allow-Origin", origin),
                ("Access-Control-Allow-Credentials", "true"),
                ("Access-Control-Allow-Headers", "*"),
            ];
            if let Some(value) = methods {
                fields.push(("Access-Control-Allow-Methods", value));
            }
            validate_preflight_response(r, &resp(204, fields)).is_ok()
        };
        assert!(!check(&r, None));
        r.use_cors_preflight = true;
        assert!(check(&r, None));
        for value in ["", ",", "GET", "put", "PUT, bad token"] {
            assert!(!check(&r, Some(value)));
        }
        assert!(check(&r, Some("*")));
        r.credentials = CredentialsMode::Include;
        assert!(!check(&r, Some("*")));
        assert!(check(&r, None));
        r.method = "POST".into();
        assert!(check(&r, Some("GET")));
        assert!(!check(&r, Some("bad token")));
        r.credentials = CredentialsMode::Omit;
        r.headers.push(("Authorization".into(), "test".into()));
        assert!(!check(&r, None));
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
        validate_preflight_response(&r, &response).unwrap();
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
        validate_preflight_response(&r, &response).unwrap();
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

    #[test]
    fn combine_repeated_allow_lists() {
        let r = req_with(
            "PUT",
            "https://api.other.com/",
            "https://example.com/",
            vec![
                ("X-Custom".into(), "v".into()),
                ("X-Other".into(), "v".into()),
            ],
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
        validate_preflight_response(&r, &response).unwrap();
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
    fn fetch_method_matching_in_response() {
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
            validate_preflight_response(&expected, &response).unwrap();
            let other = request(if method == "PATCH" { "patch" } else { "PATCH" });
            assert_eq!(
                validate_preflight_response(&other, &response)
                    .unwrap_err()
                    .kind,
                NetErrorKind::CorsBlocked
            );
        }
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
            validate_preflight_response(&request, &reply(names)).unwrap();
        }
        let mut ordinary = request.clone();
        ordinary.headers = vec![("X-Custom".into(), "ok".into())];
        let wildcard = reply("*");
        validate_preflight_response(&ordinary, &wildcard).unwrap();
        let fresh = validate_preflight_response(&request, &wildcard);
        assert!(fresh.is_err());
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
        validate_preflight_response(&request, &mixed).unwrap();
        request.headers = vec![("X-Custom".into(), "v".into())];
        assert!(validate_preflight_response(&request, &reply("PUT", "*")).is_err());
        assert!(validate_preflight_response(&request, &mixed).is_err());
        request.headers[0].0 = "*".into();
        validate_preflight_response(&request, &mixed).unwrap();
        request.method = "*".into();
        validate_preflight_response(&request, &mixed).unwrap();
        request.method = "DELETE".into();
        assert!(validate_preflight_response(&request, &mixed).is_err());
        request.credentials = CredentialsMode::Omit;
        request.headers[0].0 = "X-Custom".into();
        validate_preflight_response(&request, &mixed).unwrap();
        request.headers[0].0 = "Authorization".into();
        assert!(validate_preflight_response(&request, &mixed).is_err());
    }
}
