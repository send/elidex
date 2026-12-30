//! Content Security Policy (CSP3): the matching of a URL against a source list,
//! and the `frame-ancestors` directive.

use std::borrow::Cow;

use percent_encoding::percent_decode_str;

use crate::origin::{default_port, SecurityOrigin};

/// Parsed CSP `frame-ancestors` directive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameAncestorsPolicy {
    /// `frame-ancestors 'none'` — deny all framing.
    Deny,
    /// `frame-ancestors <source-list>` — allow framing from the listed source
    /// expressions.
    AllowList(Vec<String>),
}

/// Parse the `frame-ancestors` directive of one serialized CSP policy.
///
/// A directive without a value matches no URL (CSP3 §6.7.2.7 step 2).
/// Returns `None` if the policy doesn't contain a `frame-ancestors` directive.
///
/// N3 of `docs/plans/2026-09-ibp-sandbox.md` moves the directive to a parser of
/// whole policies (CSP3 §2.2.1).
#[must_use]
pub fn parse_frame_ancestors(csp_header: &str) -> Option<FrameAncestorsPolicy> {
    let sources: Vec<&str> = csp_header.split(';').find_map(|token| {
        let token = token.trim();
        let (name, value) = token.split_once(char::is_whitespace).unwrap_or((token, ""));
        name.eq_ignore_ascii_case("frame-ancestors")
            .then(|| value.trim().split_ascii_whitespace().collect())
    })?;
    Some(if is_empty_source_list(&sources) {
        FrameAncestorsPolicy::Deny
    } else {
        FrameAncestorsPolicy::AllowList(sources.into_iter().map(str::to_owned).collect())
    })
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
    let parent = MatchedUrl::of_origin(parent_origin);
    sources.iter().any(|source| {
        if source == "*" {
            return true;
        }
        if source.eq_ignore_ascii_case("'self'") {
            return parent_origin == document_origin;
        }
        parent
            .as_ref()
            .is_some_and(|parent| parent.matches_scheme_or_host_source(source, document_origin))
    })
}

/// Whether a source list matches no URL because it is empty or `'none'` alone
/// (CSP3 §6.7.2.7 steps 2 and 3).
fn is_empty_source_list(sources: &[&str]) -> bool {
    match sources {
        [] => true,
        [only] => only.eq_ignore_ascii_case("'none'"),
        _ => false,
    }
}

/// The parts of a URL that a source expression is compared with.
struct MatchedUrl<'a> {
    scheme: &'a str,
    /// The host if it is a domain: no other one matches a host-part (CSP3
    /// §6.7.2.10 step 1).
    domain: Option<&'a str>,
    /// The port, also when it is the default one of the scheme.
    port: Option<u16>,
    default_port: Option<u16>,
    path: &'a str,
}

impl<'a> MatchedUrl<'a> {
    /// The URL of an origin, whose path is "/". An opaque origin has none.
    fn of_origin(origin: &'a SecurityOrigin) -> Option<Self> {
        let SecurityOrigin::Tuple { scheme, host, port } = origin else {
            return None;
        };
        let is_ip = host.starts_with('[') || host.parse::<std::net::Ipv4Addr>().is_ok();
        Some(Self {
            scheme,
            domain: (!is_ip).then_some(host),
            port: Some(*port),
            default_port: default_port(scheme),
            path: "/",
        })
    }

    /// Whether a scheme-source or host-source expression matches (CSP3 §6.7.2.8
    /// steps 2 and 3). The redirect count is 0.
    fn matches_scheme_or_host_source(&self, expression: &str, origin: &SecurityOrigin) -> bool {
        if expression.ends_with(':') {
            let scheme_part = expression.trim_end_matches(':').to_ascii_lowercase();
            return scheme_part_matches(&scheme_part, self.scheme);
        }
        let (scheme_part, rest) = match expression.split_once("://") {
            Some((scheme_part, rest)) => (Cow::Owned(scheme_part.to_ascii_lowercase()), rest),
            // Without a scheme-part, the scheme of `origin` is used.
            None => match origin {
                SecurityOrigin::Tuple { scheme, .. } => (Cow::Borrowed(&**scheme), expression),
                SecurityOrigin::Opaque(_) => return false,
            },
        };
        let (authority, path_part) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let (host_part, port_part) = match authority.split_once(':') {
            Some((host_part, port_part)) => (host_part, Some(port_part)),
            None => (authority, None),
        };
        scheme_part_matches(&scheme_part, self.scheme)
            && self
                .domain
                .is_some_and(|domain| host_part_matches(host_part, domain))
            && self.port_part_matches(port_part)
            && path_part_matches(path_part, self.path)
    }

    /// CSP3 §6.7.2.11. An absent port-part matches the default port only.
    fn port_part_matches(&self, port_part: Option<&str>) -> bool {
        match port_part {
            None => self.port == self.default_port,
            Some("*") => true,
            Some(digits) => {
                digits.bytes().all(|b| b.is_ascii_digit())
                    && digits.parse().is_ok_and(|port| self.port == Some(port))
            }
        }
    }
}

/// CSP3 §6.7.2.9. Both schemes are in lower case.
fn scheme_part_matches(scheme_part: &str, scheme: &str) -> bool {
    scheme_part == scheme
        || matches!(
            (scheme_part, scheme),
            ("http" | "wss", "https") | ("ws", "wss" | "http" | "https")
        )
}

/// CSP3 §6.7.2.10 steps 2 to 5. `domain` is in lower case.
fn host_part_matches(host_part: &str, domain: &str) -> bool {
    let host_part = host_part.to_ascii_lowercase();
    match host_part.strip_prefix('*') {
        Some("") => true,
        Some(suffix) => suffix.starts_with('.') && domain.ends_with(suffix),
        None => host_part == domain,
    }
}

/// CSP3 §6.7.2.12. Case counts, and the pieces are compared percent-decoded.
fn path_part_matches(path_part: &str, path: &str) -> bool {
    if path_part.is_empty() || (path_part == "/" && path.is_empty()) {
        return true;
    }
    let (pieces, exact) = match path_part.strip_suffix('/') {
        Some(directory) => (directory, false),
        None => (path_part, true),
    };
    let mut rest = path.split('/');
    let matches = pieces.split('/').all(|piece| {
        rest.next()
            .is_some_and(|other| percent_decode_str(piece).eq(percent_decode_str(other)))
    });
    // A directory matches what is below it: at least one more piece.
    matches && rest.next().is_none() == exact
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

    /// CSP3 §6.7.2.12.
    #[test]
    fn path_parts() {
        for (path_part, path, matches) in [
            ("", "/a", true),
            ("/", "", true),
            ("/", "/", true),
            ("/", "/a", true),
            ("/a", "/a", true),
            ("/a", "/a/b", false),
            ("/a", "/A", false),
            ("/a/", "/a", false),
            ("/a/", "/a/", true),
            ("/a/", "/a/b/c", true),
            ("/a/b", "/a", false),
            ("/%61", "/a", true),
            ("/a%2Fb", "/a/b", false),
            ("/a%2Fb", "/a%2fb", true),
        ] {
            assert_eq!(
                path_part_matches(path_part, path),
                matches,
                "{path_part} on {path}"
            );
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
