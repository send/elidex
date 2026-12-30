//! Content Security Policy (CSP3).

use crate::origin::{default_port, SecurityOrigin};

/// A source in a CSP `frame-ancestors` directive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameAncestorSource {
    /// `'self'` — matches the document's own origin.
    SelfOrigin,
    /// `*` — matches all origins.
    All,
    /// Host source in lower case (e.g. `"example.com"`, `"https://*.example.com:8443"`).
    Host(String),
    /// Scheme source in lower case (e.g. `"https"`). Stored without trailing colon.
    Scheme(String),
}

/// Parsed CSP `frame-ancestors` directive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameAncestorsPolicy {
    /// `frame-ancestors 'none'` — deny all framing.
    Deny,
    /// `frame-ancestors <source-list>` — allow framing from listed sources.
    AllowList(Vec<FrameAncestorSource>),
}

/// Parse the `frame-ancestors` directive of one serialized CSP policy.
///
/// Extracts the `frame-ancestors` directive value and parses its source list.
/// A directive without a value matches no URL (CSP3 §6.7.2.7 step 2).
/// Returns `None` if the policy doesn't contain a `frame-ancestors` directive.
#[must_use]
pub fn parse_frame_ancestors(csp_header: &str) -> Option<FrameAncestorsPolicy> {
    // CSP directives are `;`-separated.
    // Directive names are case-insensitive (CSP3 §2.2.1).
    for directive in csp_header.split(';') {
        let trimmed = directive.trim();
        let lower = trimmed.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("frame-ancestors") {
            // Verify word boundary: next char must be whitespace or end-of-string.
            // This prevents matching "frame-ancestors-foo" as "frame-ancestors".
            if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
                continue;
            }
            let value = rest.trim();
            if value.is_empty() || value == "'none'" {
                return Some(FrameAncestorsPolicy::Deny);
            }
            let mut sources = Vec::new();
            for token in value.split_ascii_whitespace() {
                if token == "'self'" {
                    sources.push(FrameAncestorSource::SelfOrigin);
                } else if token == "*" {
                    sources.push(FrameAncestorSource::All);
                } else if token.ends_with(':') {
                    // Strip trailing colon: "https:" → "https"
                    sources.push(FrameAncestorSource::Scheme(
                        token.trim_end_matches(':').to_string(),
                    ));
                } else {
                    sources.push(FrameAncestorSource::Host(token.to_string()));
                }
            }
            return Some(FrameAncestorsPolicy::AllowList(sources));
        }
    }
    None
}

/// Check whether a parent origin is allowed to frame a document
/// according to the document's `frame-ancestors` policy.
///
/// Returns `true` if framing is allowed, `false` if blocked.
#[must_use]
pub fn is_framing_allowed(
    policy: &FrameAncestorsPolicy,
    parent_origin: &SecurityOrigin,
    document_origin: &SecurityOrigin,
) -> bool {
    let FrameAncestorsPolicy::AllowList(sources) = policy else {
        return false;
    };
    sources.iter().any(|source| match source {
        FrameAncestorSource::SelfOrigin => parent_origin == document_origin,
        FrameAncestorSource::All => true,
        FrameAncestorSource::Host(expression) => {
            host_source_matches(expression, parent_origin, document_origin)
        }
        FrameAncestorSource::Scheme(scheme_part) => match parent_origin {
            SecurityOrigin::Tuple { scheme, .. } => scheme_part_matches(scheme_part, scheme),
            SecurityOrigin::Opaque(_) => false,
        },
    })
}

/// Whether a host-source expression matches the URL of `origin` (CSP3 §6.7.2.8
/// steps 2 and 3). An opaque origin has no URL.
fn host_source_matches(
    expression: &str,
    origin: &SecurityOrigin,
    document_origin: &SecurityOrigin,
) -> bool {
    let SecurityOrigin::Tuple { scheme, host, port } = origin else {
        return false;
    };
    let (scheme_part, rest) = match expression.split_once("://") {
        Some((scheme_part, rest)) => (Some(scheme_part), rest),
        None => (None, expression),
    };
    // Without a scheme-part, the scheme of the document's own origin is used.
    let scheme_part = match (scheme_part, document_origin) {
        (Some(scheme_part), _) => scheme_part,
        (None, SecurityOrigin::Tuple { scheme, .. }) => scheme,
        (None, SecurityOrigin::Opaque(_)) => return false,
    };
    // The path of an origin's URL is "/". Only an absent path-part and "/" match it
    // (CSP3 §6.7.2.12).
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if authority.contains('/') {
        return false;
    }
    let (host_part, port_part) = match authority.split_once(':') {
        Some((host_part, port_part)) => (host_part, Some(port_part)),
        None => (authority, None),
    };
    scheme_part_matches(scheme_part, scheme)
        && host_part_matches(host_part, host)
        && port_part_matches(port_part, scheme, *port)
}

/// CSP3 §6.7.2.9. Both schemes are in lower case.
fn scheme_part_matches(scheme_part: &str, scheme: &str) -> bool {
    scheme_part == scheme
        || matches!(
            (scheme_part, scheme),
            ("http" | "wss", "https") | ("ws", "wss" | "http" | "https")
        )
}

/// CSP3 §6.7.2.10. Both hosts are in lower case. An IP address is not a domain.
fn host_part_matches(host_part: &str, host: &str) -> bool {
    if host.starts_with('[') || host.parse::<std::net::Ipv4Addr>().is_ok() {
        return false;
    }
    match host_part.strip_prefix('*') {
        Some("") => true,
        Some(suffix) => suffix.starts_with('.') && host.ends_with(suffix),
        None => host_part == host,
    }
}

/// CSP3 §6.7.2.11. `port` is the origin's port, also when it is the default one of
/// `scheme`, which is the only one that an absent port-part matches.
fn port_part_matches(port_part: Option<&str>, scheme: &str, port: u16) -> bool {
    match port_part {
        None => default_port(scheme) == Some(port),
        Some("*") => true,
        Some(digits) => digits.bytes().all(|b| b.is_ascii_digit()) && digits.parse() == Ok(port),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_ancestors_none() {
        let policy = parse_frame_ancestors("frame-ancestors 'none'").unwrap();
        assert_eq!(policy, FrameAncestorsPolicy::Deny);

        let parent = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert!(!is_framing_allowed(&policy, &parent, &doc));
    }

    #[test]
    fn frame_ancestors_self() {
        let policy = parse_frame_ancestors("frame-ancestors 'self'").unwrap();
        let same = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert!(is_framing_allowed(&policy, &same, &doc));

        let cross = SecurityOrigin::from_url(&url::Url::parse("https://evil.com").unwrap());
        assert!(!is_framing_allowed(&policy, &cross, &doc));
    }

    #[test]
    fn frame_ancestors_host() {
        let csp = "default-src 'self'; frame-ancestors https://trusted.com *.example.com";
        let policy = parse_frame_ancestors(csp).unwrap();

        let trusted = SecurityOrigin::from_url(&url::Url::parse("https://trusted.com").unwrap());
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://target.com").unwrap());
        assert!(is_framing_allowed(&policy, &trusted, &doc));

        let sub = SecurityOrigin::from_url(&url::Url::parse("https://sub.example.com").unwrap());
        assert!(is_framing_allowed(&policy, &sub, &doc));

        let evil = SecurityOrigin::from_url(&url::Url::parse("https://evil.com").unwrap());
        assert!(!is_framing_allowed(&policy, &evil, &doc));
    }

    #[test]
    fn frame_ancestors_wildcard_does_not_match_apex() {
        // W3C CSP L3: *.example.com must NOT match example.com (apex domain).
        let csp = "frame-ancestors *.example.com";
        let policy = parse_frame_ancestors(csp).unwrap();
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://target.com").unwrap());

        let apex = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert!(
            !is_framing_allowed(&policy, &apex, &doc),
            "apex must NOT match"
        );

        let sub = SecurityOrigin::from_url(&url::Url::parse("https://sub.example.com").unwrap());
        assert!(
            is_framing_allowed(&policy, &sub, &doc),
            "subdomain must match"
        );
    }

    #[test]
    fn frame_ancestors_case_insensitive() {
        // CSP directive names are case-insensitive per W3C CSP L3 §2.1.
        let policy = parse_frame_ancestors("Frame-Ancestors 'self'").unwrap();
        let same = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        assert!(is_framing_allowed(&policy, &same, &doc));

        let upper = parse_frame_ancestors("FRAME-ANCESTORS 'none'").unwrap();
        assert_eq!(upper, FrameAncestorsPolicy::Deny);
    }

    #[test]
    fn frame_ancestors_not_present() {
        let policy = parse_frame_ancestors("default-src 'self'");
        assert!(policy.is_none());
    }

    #[test]
    fn frame_ancestors_star_allows_all() {
        let policy = parse_frame_ancestors("frame-ancestors *").unwrap();
        let parent = SecurityOrigin::from_url(&url::Url::parse("https://evil.com").unwrap());
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://target.com").unwrap());
        assert!(is_framing_allowed(&policy, &parent, &doc));
    }

    #[test]
    fn frame_ancestors_scheme_source() {
        let policy = parse_frame_ancestors("frame-ancestors https:").unwrap();
        let secure = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://target.com").unwrap());
        assert!(is_framing_allowed(&policy, &secure, &doc));

        let insecure = SecurityOrigin::from_url(&url::Url::parse("http://example.com").unwrap());
        assert!(!is_framing_allowed(&policy, &insecure, &doc));
    }

    #[test]
    fn frame_ancestors_host_with_port() {
        let policy = parse_frame_ancestors("frame-ancestors example.com:8080").unwrap();
        let matching = SecurityOrigin::Tuple {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 8080,
        };
        let doc = SecurityOrigin::from_url(&url::Url::parse("https://target.com").unwrap());
        assert!(is_framing_allowed(&policy, &matching, &doc));

        let wrong_port = SecurityOrigin::Tuple {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        assert!(!is_framing_allowed(&policy, &wrong_port, &doc));
    }

    /// Host-source and scheme-source matching (CSP3 §6.7.2.8 to §6.7.2.12).
    #[test]
    fn frame_ancestors_source_matching() {
        const DOC: &str = "https://d.test";
        let origin = |url: &str| SecurityOrigin::from_url(&url::Url::parse(url).unwrap());
        // (source expression, parent, document, allowed)
        let rows = [
            // An absent port-part is the default port of the parent's scheme.
            ("https://a.test", "https://a.test", DOC, true),
            ("https://a.test", "https://a.test:8443", DOC, false),
            ("a.test", "https://a.test:8443", DOC, false),
            ("a.test:443", "https://a.test", DOC, true),
            ("http://a.test:80", "https://a.test", DOC, false),
            ("a.test:*", "https://a.test:8443", DOC, true),
            ("a.test:+443", "https://a.test", DOC, false),
            ("a.test:x", "https://a.test", DOC, false),
            ("a.test:65979", "https://a.test", DOC, false),
            // "http" also matches "https", not the other way round.
            ("http://a.test", "https://a.test", DOC, true),
            ("https://a.test", "http://a.test", DOC, false),
            ("http:", "https://a.test", DOC, true),
            ("https:", "http://a.test", DOC, false),
            ("ftp://a.test", "https://a.test", DOC, false),
            ("ws://a.test", "https://a.test", DOC, true),
            ("ws:", "http://a.test", DOC, true),
            ("wss://a.test", "https://a.test", DOC, true),
            ("wss://a.test", "http://a.test", DOC, false),
            // Without a scheme-part, the document's scheme decides.
            ("a.test", "http://a.test", DOC, false),
            ("a.test", "https://a.test", "http://d.test", true),
            ("a.test", "http://a.test", "http://d.test", true),
            ("a.test", "https://a.test", "data:,", false),
            ("https://a.test", "https://a.test", "data:,", true),
            // Hosts.
            ("https://*", "https://a.test", DOC, true),
            ("https://*.a.test", "https://b.a.test", DOC, true),
            ("https://*.a.test", "https://a.test", DOC, false),
            ("*a.test", "https://ba.test", DOC, false),
            ("https://127.0.0.1", "https://127.0.0.1", DOC, false),
            ("https://[::1]", "https://[::1]", DOC, false),
            ("https://*", "https://[::1]", DOC, false),
            ("https://*", "data:,", DOC, false),
            ("https://a.test", "blob:https://a.test/x", DOC, true),
            ("a.test", "https://a.test", "blob:https://d.test/x", true),
            // "'none'" beside another source matches nothing itself.
            ("'none' https://a.test", "https://a.test", DOC, true),
            ("'none' https://a.test", "https://b.test", DOC, false),
            // The path of an origin's URL is "/".
            ("https://a.test/", "https://a.test", DOC, true),
            ("https://a.test/b", "https://a.test", DOC, false),
            ("https://a.test/b/", "https://a.test", DOC, false),
        ];
        for (source, parent, document, allowed) in rows {
            let policy = parse_frame_ancestors(&format!("frame-ancestors {source}")).unwrap();
            assert_eq!(
                is_framing_allowed(&policy, &origin(parent), &origin(document)),
                allowed,
                "{source} in {document}, framed by {parent}"
            );
        }
    }

    #[test]
    fn frame_ancestors_word_boundary() {
        // "frame-ancestors-foo" should NOT match as "frame-ancestors"
        let policy = parse_frame_ancestors("frame-ancestors-foo 'none'");
        assert!(policy.is_none());
    }

    #[test]
    fn frame_ancestors_without_value_refuses() {
        let origin = SecurityOrigin::from_url(&url::Url::parse("https://example.com").unwrap());
        for csp in ["frame-ancestors", "frame-ancestors   ; default-src 'self'"] {
            let policy = parse_frame_ancestors(csp).unwrap();
            assert!(!is_framing_allowed(&policy, &origin, &origin), "{csp:?}");
        }
    }

    /// Source lists and origins (CSP3 §6.7.2.7).
    #[test]
    fn frame_ancestors_source_cases() {
        let origin = |url: &str| SecurityOrigin::from_url(&url::Url::parse(url).unwrap());
        let tuple = |scheme: &str, host: &str, port| SecurityOrigin::Tuple {
            scheme: scheme.into(),
            host: host.into(),
            port,
        };
        let https = origin("https://d.test");
        let http = origin("http://d.test");
        let host = origin("https://a_b.test");
        let opaque = SecurityOrigin::opaque();
        let allowed = |csp: &str, parent: &SecurityOrigin, document: &SecurityOrigin| {
            is_framing_allowed(&parse_frame_ancestors(csp).unwrap(), parent, document)
        };
        assert!(!allowed("frame-ancestors 'self'", &https, &http));
        assert!(allowed("frame-ancestors 'self'", &opaque, &opaque));
        assert!(allowed("frame-ancestors *", &opaque, &https));
        assert!(allowed("frame-ancestors https://a_b.test", &host, &https));
        assert!(allowed("frame-ancestors \u{e9} 'self'", &https, &https));
        assert!(!allowed("frame-ancestors\u{a0}'none'", &https, &https));
        assert!(allowed("frame-ancestors https::", &https, &https));
        assert!(allowed("frame-ancestors HTTPS://D.TEST/", &https, &https));
        assert!(!allowed("frame-ancestors d.test/http://x", &https, &https));
        let upper = tuple("HTTP", "d.test", 80);
        assert!(!allowed("frame-ancestors d.test", &https, &upper));
        let slash = tuple("a/b", "x", 443);
        assert!(allowed("frame-ancestors a/b://x:443", &slash, &https));
    }
}
