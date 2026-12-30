//! Basic and CORS filtered responses (Fetch §2.2.6).

/// Select the response headers exposed by a CORS filtered response.
/// `include` denotes the request credentials mode "include" (Fetch §4.1,
/// steps 14.1.1–3). Preserve the order and case of retained fields.
pub fn filter_headers_for_cors_response(
    include: bool,
    headers: Vec<(String, String)>,
) -> Vec<(String, String)> {
    let exposed: std::collections::HashSet<String> = headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("access-control-expose-headers"))
        .flat_map(|(_, value)| value.split(','))
        .map(|tok| tok.trim_matches([' ', '\t']))
        .filter(|tok| !tok.is_empty())
        // Fetch §§2.2.2 and 4.1 step 14.1: extraction fails for the whole list.
        .map(|tok| elidex_plugin::is_http_token(tok).then(|| tok.to_ascii_lowercase()))
        .collect::<Option<_>>()
        .unwrap_or_default();
    // Fetch §4.1 steps 14.1.1–3. With Include, * is a literal field name.
    let has_star = exposed.contains("*");
    let expand = has_star && !include;
    headers
        .into_iter()
        .filter(|(name, _)| {
            let lower = name.to_ascii_lowercase();
            // Fetch §2.2.2 and §2.2.6 exclude forbidden response-header names.
            if is_forbidden_response_header(&lower) {
                return false;
            }
            if is_cors_safelisted_response_header(&lower) {
                return true;
            }
            // Preserve the existing Authorization exclusion on lists containing *.
            if has_star && lower == "authorization" {
                return false;
            }
            expand || exposed.contains(&lower)
        })
        .collect()
}

/// Match the forbidden response-header names from WHATWG Fetch §2.2.2.
#[must_use]
pub fn is_forbidden_response_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("set-cookie") || name.eq_ignore_ascii_case("set-cookie2")
}

/// Fetch §2.2.2, CORS-safelisted response-header names.
fn is_cors_safelisted_response_header(name_lowercase: &str) -> bool {
    matches!(
        name_lowercase,
        "cache-control"
            | "content-language"
            | "content-length"
            | "content-type"
            | "expires"
            | "last-modified"
            | "pragma"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_field_lists() {
        for (first, second, visible) in [
            ("X-Example", " \tX-Other\t", true),
            ("*", "bad name", false),
            ("X-Example", "X-Other, bad/name", false),
            ("*, bad name", "X-Example", false),
        ] {
            let headers = vec![
                ("Access-Control-Expose-Headers".into(), first.into()),
                ("access-control-expose-headers".into(), second.into()),
                ("x-example".into(), "one".into()),
                ("content-type".into(), "text/plain".into()),
            ];
            let filtered = filter_headers_for_cors_response(false, headers);
            assert!(filtered.iter().any(|(name, _)| name == "content-type"));
            assert_eq!(
                filtered.iter().any(|(name, _)| name == "x-example"),
                visible
            );
        }
    }

    #[test]
    fn filter_drops_non_safelisted_when_no_expose_header() {
        let headers = vec![
            ("content-type".to_string(), "application/json".to_string()),
            ("x-custom".to_string(), "secret".to_string()),
        ];
        let filtered = filter_headers_for_cors_response(false, headers);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].0, "content-type");
    }

    #[test]
    fn filter_keeps_explicitly_exposed_headers() {
        let headers = vec![
            (
                "Access-Control-Expose-Headers".to_string(),
                "X-Custom, X-Another".to_string(),
            ),
            ("x-custom".to_string(), "ok".to_string()),
            ("x-other".to_string(), "drop".to_string()),
        ];
        let filtered = filter_headers_for_cors_response(false, headers);
        let names: Vec<_> = filtered.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"x-custom"));
        assert!(!names.contains(&"x-other"));
    }

    #[test]
    fn filter_include_matches_literal_header_names() {
        for expose in ["*", "*, Authorization"] {
            let headers = vec![
                ("Access-Control-Expose-Headers".into(), expose.into()),
                ("*".into(), "literal".into()),
                ("Authorization".into(), "example".into()),
                ("X-Custom".into(), "other".into()),
            ];
            let filtered = filter_headers_for_cors_response(true, headers);
            assert_eq!(filtered, vec![("*".to_owned(), "literal".to_owned())]);
        }
    }

    #[test]
    fn filter_wildcard_expose_keeps_all_except_authorization() {
        let headers = vec![
            ("Access-Control-Expose-Headers".to_string(), "*".to_string()),
            ("x-custom".to_string(), "ok".to_string()),
            ("authorization".to_string(), "Bearer t".to_string()),
        ];
        let filtered = filter_headers_for_cors_response(false, headers);
        let names: Vec<_> = filtered.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"x-custom"));
        assert!(!names.contains(&"authorization"));
    }

    #[test]
    fn filter_drops_set_cookie_even_when_explicitly_exposed() {
        let headers = vec![
            (
                "Access-Control-Expose-Headers".to_string(),
                "Set-Cookie, Set-Cookie2, X-Custom".to_string(),
            ),
            (
                "set-cookie".to_string(),
                "session=abc; HttpOnly".to_string(),
            ),
            ("set-cookie2".to_string(), "legacy=def".to_string()),
            ("x-custom".to_string(), "visible".to_string()),
        ];
        let filtered = filter_headers_for_cors_response(false, headers);
        let names: Vec<_> = filtered.iter().map(|(n, _)| n.as_str()).collect();
        assert!(!names.contains(&"set-cookie"), "Set-Cookie must be dropped");
        assert!(
            !names.contains(&"set-cookie2"),
            "Set-Cookie2 must be dropped"
        );
        assert!(names.contains(&"x-custom"), "non-forbidden expose passes");
    }

    #[test]
    fn filter_wildcard_expose_still_drops_set_cookie() {
        let headers = vec![
            ("Access-Control-Expose-Headers".to_string(), "*".to_string()),
            (
                "set-cookie".to_string(),
                "session=abc; HttpOnly".to_string(),
            ),
            ("x-custom".to_string(), "visible".to_string()),
        ];
        let filtered = filter_headers_for_cors_response(false, headers);
        let names: Vec<_> = filtered.iter().map(|(n, _)| n.as_str()).collect();
        assert!(!names.contains(&"set-cookie"));
        assert!(names.contains(&"x-custom"));
    }
}
