//! Content Security Policy (CSP3): the policies of a document, the matching of a
//! URL against a source list, and the directives that use them.

use std::borrow::Cow;

use percent_encoding::percent_decode_str;
use url::Url;

use crate::origin::{default_port, SecurityOrigin};

/// A CSP list (CSP3 §2.2): the policies of a document and the origin that `'self'`
/// stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CspList {
    policies: Vec<CspPolicy>,
    self_origin: SecurityOrigin,
}

/// A policy (CSP3 §2.2) with at least one directive.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CspPolicy {
    /// Each directive as its name in lower case and its value.
    directives: Vec<(String, Vec<String>)>,
    disposition: Disposition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Disposition {
    Enforce,
    Report,
}

impl CspList {
    /// A list without policies.
    #[must_use]
    pub fn new(self_origin: SecurityOrigin) -> Self {
        Self {
            policies: Vec::new(),
            self_origin,
        }
    }

    /// *Parse a response's Content Security Policies* (CSP3 §2.2.2). `url` is the
    /// URL of the response.
    #[must_use]
    pub fn of_response(headers: &[(String, String)], url: &Url) -> Self {
        let mut list = Self::new(SecurityOrigin::from_url(url));
        for (header, disposition) in [
            ("content-security-policy", Disposition::Enforce),
            ("content-security-policy-report-only", Disposition::Report),
        ] {
            let values = headers
                .iter()
                .filter(|(name, _)| name.eq_ignore_ascii_case(header))
                .flat_map(|(_, line)| line.split(','));
            list.policies
                .extend(values.filter_map(|value| CspPolicy::parse(value, disposition)));
        }
        list
    }

    /// Add the policy in the `content` attribute of a `meta` element (HTML §4.2.5,
    /// the content security policy state, steps 3 to 5).
    pub fn add_meta_policy(&mut self, content: &str) {
        let Some(mut policy) = CspPolicy::parse(content, Disposition::Enforce) else {
            return;
        };
        policy.directives.retain(|(name, _)| {
            !matches!(name.as_str(), "report-uri" | "frame-ancestors" | "sandbox")
        });
        if !policy.directives.is_empty() {
            self.policies.push(policy);
        }
    }

    /// The answer of *Is base allowed for Document?* (CSP3 §6.3.1.1).
    #[must_use]
    pub fn allows_base(&self, base: &Url) -> bool {
        self.policies
            .iter()
            .filter(|policy| policy.disposition == Disposition::Enforce)
            .filter_map(|policy| policy.directive("base-uri"))
            .all(|sources| url_matches_source_list(base, sources, &self.self_origin))
    }
}

impl CspPolicy {
    /// *Parse a serialized CSP* (CSP3 §2.2.1). `None` if there is no directive.
    fn parse(serialized: &str, disposition: Disposition) -> Option<Self> {
        let mut directives: Vec<(String, Vec<String>)> = Vec::new();
        for token in serialized.split(';').filter(|token| token.is_ascii()) {
            let mut pieces = token.split_ascii_whitespace();
            let Some(name) = pieces.next().map(str::to_ascii_lowercase) else {
                continue;
            };
            if directives.iter().all(|(known, _)| *known != name) {
                directives.push((name, pieces.map(str::to_owned).collect()));
            }
        }
        (!directives.is_empty()).then_some(Self {
            directives,
            disposition,
        })
    }

    fn directive(&self, name: &str) -> Option<&[String]> {
        self.directives
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, value)| value.as_slice())
    }
}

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
fn is_empty_source_list(sources: &[impl AsRef<str>]) -> bool {
    match sources {
        [] => true,
        [only] => only.as_ref().eq_ignore_ascii_case("'none'"),
        _ => false,
    }
}

/// *Does url match source list in origin with redirect count?* (CSP3 §6.7.2.7),
/// with the count 0.
fn url_matches_source_list(url: &Url, sources: &[String], origin: &SecurityOrigin) -> bool {
    !is_empty_source_list(sources)
        && sources
            .iter()
            .any(|source| url_matches_expression(url, source, origin))
}

/// *Does url match expression in origin with redirect count?* (CSP3 §6.7.2.8),
/// with the count 0.
fn url_matches_expression(url: &Url, expression: &str, origin: &SecurityOrigin) -> bool {
    if expression == "*" {
        return matches!(url.scheme(), "http" | "https")
            || matches!(origin, SecurityOrigin::Tuple { scheme, .. } if scheme == url.scheme());
    }
    if expression.eq_ignore_ascii_case("'self'") {
        return url_matches_self(url, origin);
    }
    is_scheme_or_host_source(expression)
        && MatchedUrl::of_url(url).matches_scheme_or_host_source(expression, origin)
}

/// CSP3 §6.7.2.8 step 4: `'self'` is `origin`, or an upgrade of it to a secure
/// scheme.
fn url_matches_self(url: &Url, origin: &SecurityOrigin) -> bool {
    let SecurityOrigin::Tuple { scheme, host, port } = origin else {
        return false;
    };
    // The port of a URL is null where it is the default one of the scheme, so two
    // default ports are equal here too.
    let same_port = url.port() == (default_port(scheme) != Some(*port)).then_some(*port);
    // The last line has the case of the same origin too, as the scheme of a tuple
    // origin is "http" or "https". A `blob:` URL has no host.
    url.host_str() == Some(host.as_str())
        && same_port
        && (matches!(url.scheme(), "https" | "wss")
            || (scheme == "http" && matches!(url.scheme(), "http" | "ws")))
}

/// Whether `part` has the grammar of a scheme-part (CSP3 §2.3.1, RFC 3986 §3.1).
fn is_scheme_part(part: &str) -> bool {
    part.starts_with(|c: char| c.is_ascii_alphabetic())
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

/// The scheme-part of a host-source, if it has one, and the rest. A path-part can
/// contain "://" too.
fn split_scheme_part(expression: &str) -> (Option<&str>, &str) {
    match expression.split_once("://") {
        Some((scheme_part, rest)) if is_scheme_part(scheme_part) => (Some(scheme_part), rest),
        _ => (None, expression),
    }
}

/// Whether `expression` has the grammar of a scheme-source or a host-source (CSP3
/// §2.3.1).
fn is_scheme_or_host_source(expression: &str) -> bool {
    if expression.strip_suffix(':').is_some_and(is_scheme_part) {
        return true;
    }
    let (_, rest) = split_scheme_part(expression);
    let (authority, path_part) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let (host_part, port_part) = match authority.split_once(':') {
        Some((host_part, port_part)) => (host_part, port_part),
        None => (authority, "*"),
    };
    let is_label = |label: &str| {
        !label.is_empty()
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    let labels = host_part.strip_prefix("*.").unwrap_or(host_part);
    let is_host = host_part == "*"
        || labels
            .strip_suffix('.')
            .unwrap_or(labels)
            .split('.')
            .all(is_label);
    let is_port = port_part == "*"
        || (!port_part.is_empty() && port_part.bytes().all(|b| b.is_ascii_digit()));
    is_host && is_port && is_path_absolute(path_part)
}

/// Whether `path` is empty or a path-absolute (RFC 3986 §3.3) without ";" and ",".
fn is_path_absolute(path: &str) -> bool {
    !path.starts_with("//")
        && path.bytes().enumerate().all(|(at, b)| match b {
            b'%' => path
                .as_bytes()
                .get(at + 1..at + 3)
                .is_some_and(|digits| digits.iter().all(u8::is_ascii_hexdigit)),
            _ => b.is_ascii_alphanumeric() || b"/-._~!$&'()*+=:@".contains(&b),
        })
}

/// The parts of a URL that a source expression is compared with.
struct MatchedUrl<'a> {
    scheme: &'a str,
    /// The host if it is a domain: no other one matches a host-part (CSP3
    /// §6.7.2.10 step 1).
    domain: Option<&'a str>,
    /// The port, also when it is the default one of the scheme.
    port: Option<u16>,
    has_default_port: bool,
    path: &'a str,
}

impl<'a> MatchedUrl<'a> {
    fn of_url(url: &'a Url) -> Self {
        // The host of a scheme that is not special is opaque, so it is no domain.
        let special = matches!(
            url.scheme(),
            "http" | "https" | "ws" | "wss" | "ftp" | "file"
        );
        Self {
            scheme: url.scheme(),
            domain: url.domain().filter(|_| special),
            port: url.port_or_known_default(),
            has_default_port: url.port().is_none(),
            path: url.path(),
        }
    }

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
            has_default_port: default_port(scheme) == Some(*port),
            path: "/",
        })
    }

    /// Whether a scheme-source or host-source expression matches (CSP3 §6.7.2.8
    /// steps 2 and 3). The redirect count is 0.
    fn matches_scheme_or_host_source(&self, expression: &str, origin: &SecurityOrigin) -> bool {
        let scheme_source = expression.trim_end_matches(':');
        if scheme_source.len() < expression.len() && is_scheme_part(scheme_source) {
            return scheme_part_matches(&scheme_source.to_ascii_lowercase(), self.scheme);
        }
        let (scheme_part, rest) = split_scheme_part(expression);
        let scheme_part = match (scheme_part, origin) {
            (Some(scheme_part), _) => Cow::Owned(scheme_part.to_ascii_lowercase()),
            // Without a scheme-part, the scheme of `origin` is used.
            (None, SecurityOrigin::Tuple { scheme, .. }) => Cow::Borrowed(&**scheme),
            (None, SecurityOrigin::Opaque(_)) => return false,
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
            None => self.has_default_port,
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

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    /// The list of a response at `https://d.test/p` with these header lines.
    fn list(headers: &[(&str, &str)]) -> CspList {
        let headers: Vec<_> = headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        CspList::of_response(&headers, &url("https://d.test/p"))
    }

    fn directives(list: &CspList) -> Vec<Vec<(&str, Vec<&str>)>> {
        list.policies
            .iter()
            .map(|policy| {
                policy
                    .directives
                    .iter()
                    .map(|(name, value)| {
                        (name.as_str(), value.iter().map(String::as_str).collect())
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_response_gives_a_policy_for_each_line_and_each_part_of_one() {
        let list = list(&[
            (
                "Content-Security-Policy",
                " Base-URI\tHTTPS://A.test/P 'self' ;; base-uri 'none'; new-one , ,;, img-src *",
            ),
            ("Content-Security-Policy-Report-Only", "base-uri 'none'"),
            (
                "content-security-policy",
                "a \u{e9}; b \u{e9}, c d; e\u{a0}f",
            ),
            ("X-Other", "base-uri 'none'"),
        ]);
        assert_eq!(
            directives(&list),
            [
                vec![
                    ("base-uri", vec!["HTTPS://A.test/P", "'self'"]),
                    ("new-one", vec![]),
                ],
                vec![("img-src", vec!["*"])],
                vec![("c", vec!["d"])],
                vec![("base-uri", vec!["'none'"])],
            ]
        );
        let dispositions: Vec<_> = list.policies.iter().map(|p| p.disposition).collect();
        assert_eq!(dispositions[..3], [Disposition::Enforce; 3]);
        assert_eq!(dispositions[3..], [Disposition::Report]);
    }

    #[test]
    fn a_meta_element_gives_one_policy_without_three_directives() {
        let mut list = list(&[]);
        list.add_meta_policy("report-uri /r; Sandbox; frame-ancestors 'none'");
        list.add_meta_policy("");
        assert!(list.policies.is_empty());
        list.add_meta_policy("sandbox; base-uri https://a.test, https://b.test; img-src *");
        assert_eq!(
            directives(&list),
            [vec![
                ("base-uri", vec!["https://a.test,", "https://b.test"]),
                ("img-src", vec!["*"]),
            ]]
        );
    }

    #[test]
    fn every_enforced_policy_with_base_uri_must_allow_a_base() {
        let base = url("https://a.test/");
        let enforce = "content-security-policy";
        let report = "content-security-policy-report-only";
        for (headers, allowed) in [
            (&[][..], true),
            (&[(enforce, "default-src 'none'")], true),
            (&[(enforce, "base-uri 'none'")], false),
            (&[(report, "base-uri 'none'")], true),
            (&[(enforce, "base-uri a.test, base-uri *.test")], true),
            (&[(enforce, "base-uri a.test, base-uri b.test")], false),
            (
                &[(enforce, "base-uri a.test"), (enforce, "base-uri 'self'")],
                false,
            ),
        ] {
            assert_eq!(list(headers).allows_base(&base), allowed, "{headers:?}");
        }
    }

    /// CSP3 §6.7.2.7 to §6.7.2.12, through `base-uri`.
    #[test]
    fn base_uri_source_matching() {
        const HTTPS: &str = "https://d.test/p";
        // (source list, base, URL of the document, allowed)
        let rows = [
            ("", "https://d.test/", HTTPS, false),
            ("'none'", "https://d.test/", HTTPS, false),
            ("'NONE'", "https://d.test/", HTTPS, false),
            ("'none' https://a.test", "https://a.test/", HTTPS, true),
            ("'unsafe-inline'", "https://d.test/", HTTPS, false),
            // `*` is every HTTP(S) URL, also one with an IP address.
            ("*", "http://127.0.0.1/", HTTPS, true),
            ("*", "ftp://a.test/", HTTPS, false),
            ("https://*", "https://127.0.0.1/", HTTPS, false),
            ("https:", "https://127.0.0.1/", HTTPS, true),
            ("ftp:", "ftp://a.test/", HTTPS, true),
            ("HTTPS://A.Test", "https://a.test/", HTTPS, true),
            ("*.a.test", "https://b.a.test/", HTTPS, true),
            ("*.a.test", "https://a.test/", HTTPS, false),
            ("x://a.test", "x://a.test/", HTTPS, false),
            ("file://a.test", "file://a.test/b", HTTPS, true),
            ("file://a.test", "file:///b", HTTPS, false),
            ("file://*", "file:///b", HTTPS, false),
            // Ports.
            ("http://a.test:80", "http://a.test/", HTTPS, true),
            ("http://a.test", "http://a.test:80/", HTTPS, true),
            ("http://a.test:80", "https://a.test/", HTTPS, false),
            ("a.test", "https://a.test:8443/", HTTPS, false),
            ("a.test:*", "https://a.test:8443/", HTTPS, true),
            // Paths.
            ("https://a.test/", "https://a.test/b", HTTPS, true),
            ("https://a.test/b", "https://a.test/b", HTTPS, true),
            ("https://a.test/b", "https://a.test/b?q", HTTPS, true),
            ("https://a.test/b", "https://a.test/b/", HTTPS, false),
            ("https://a.test/b", "https://a.test/B", HTTPS, false),
            ("https://a.test/b/", "https://a.test/b/c", HTTPS, true),
            ("https://a.test/b/", "https://a.test/b", HTTPS, false),
            ("https://a.test/%62", "https://a.test/b", HTTPS, true),
            ("https://a.test/b%2Fc", "https://a.test/b/c", HTTPS, false),
            ("https://a.test/b%2Fc", "https://a.test/b%2fc", HTTPS, true),
            ("a.test/x://y", "https://a.test/x://y", HTTPS, true),
            ("a.test/x:", "https://a.test/x:", HTTPS, true),
            // `'self'`.
            ("'self'", "https://d.test/x", HTTPS, true),
            ("'Self'", "https://d.test/x", HTTPS, true),
            ("'self'", "http://d.test/x", HTTPS, false),
            ("'self'", "https://d.test:8443/", HTTPS, false),
            ("'self'", "https://e.test/", HTTPS, false),
            ("'self'", "https://d.test/", "http://d.test/p", true),
            (
                "'self'",
                "https://d.test:8080/",
                "http://d.test:8080/",
                true,
            ),
            ("'self'", "https://d.test/", "http://d.test:8080/", false),
            ("'self'", "https://d.test:80/", "http://d.test/", false),
            ("'self'", "https://d.test/", "http://d.test:443/", false),
            ("'self'", "blob:https://d.test/x", HTTPS, false),
            ("'self'", "data:,", "data:,", false),
            ("a.test", "https://a.test/", "data:,", false),
            // Not a source expression.
            ("https://a_b.test", "https://a_b.test/", HTTPS, false),
            ("https://a.test/%zz", "https://a.test/%zz", HTTPS, false),
            ("https::", "https://a.test/", HTTPS, false),
        ];
        for (sources, base, document, allowed) in rows {
            let mut list = CspList::new(SecurityOrigin::from_url(&url(document)));
            list.add_meta_policy(&format!("base-uri {sources}"));
            assert_eq!(
                list.allows_base(&url(base)),
                allowed,
                "{base} for {sources:?} in {document}"
            );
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
        // A "/" begins the path-part (CSP3 §2.3.1), so this is the host "a". No URL has
        // the origin in question.
        let slash = tuple("a/b", "x", 443);
        assert!(!allowed("frame-ancestors a/b://x:443", &slash, &https));
    }
}
