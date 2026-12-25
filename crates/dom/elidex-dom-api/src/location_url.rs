//! The URL that each `Location` attribute setter navigates to (HTML §7.2.4 "The
//! Location interface"). Each function works on a copy of the current URL and
//! returns `None` when the setter does nothing.
//!
//! As in the specification, a value that fails to parse still gives a URL, the
//! current one, except for `protocol`.

use url::Url;

use crate::element::url_components as components;
pub use crate::element::url_components::InvalidScheme;

/// `protocol` setter steps 3–6: `None` when the scheme is then not `http` or
/// `https`.
pub fn with_protocol(current: &Url, value: &str) -> Result<Option<Url>, InvalidScheme> {
    let mut copy = current.clone();
    components::set_protocol(&mut copy, value)?;
    Ok(matches!(copy.scheme(), "http" | "https").then_some(copy))
}

/// `host` setter steps 3–5: `None` for an opaque path.
#[must_use]
pub fn with_host(current: &Url, value: &str) -> Option<Url> {
    copy_with(current, value, components::set_host)
}

/// `hostname` setter steps 3–5: `None` for an opaque path.
#[must_use]
pub fn with_hostname(current: &Url, value: &str) -> Option<Url> {
    copy_with(current, value, components::set_hostname)
}

/// `port` setter steps 3–6: `None` when the URL cannot have a username, password or
/// port.
#[must_use]
pub fn with_port(current: &Url, value: &str) -> Option<Url> {
    copy_with(current, value, components::set_port)
}

/// `pathname` setter steps 3–6: `None` for an opaque path.
#[must_use]
pub fn with_pathname(current: &Url, value: &str) -> Option<Url> {
    copy_with(current, value, components::set_pathname)
}

/// `search` setter steps 3–5: never `None`.
#[must_use]
pub fn with_search(current: &Url, value: &str) -> Option<Url> {
    let mut copy = current.clone();
    components::set_search(&mut copy, value);
    Some(copy)
}

/// `hash` setter steps 3–8: `None` when the fragment does not change, where null
/// counts as empty. The empty string gives an empty fragment, not null.
#[must_use]
pub fn with_hash(current: &Url, value: &str) -> Option<Url> {
    let mut copy = current.clone();
    copy.set_fragment(Some(value.strip_prefix('#').unwrap_or(value)));
    (copy.fragment() != Some(current.fragment().unwrap_or(""))).then_some(copy)
}

fn copy_with(current: &Url, value: &str, set: fn(&mut Url, &str) -> bool) -> Option<Url> {
    let mut copy = current.clone();
    set(&mut copy, value).then_some(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(with: fn(&Url, &str) -> Option<Url>, cases: &[(&str, &str, Option<&str>)]) {
        for &(current, value, expected) in cases {
            let url = with(&Url::parse(current).unwrap(), value);
            assert_eq!(
                url.as_ref().map(Url::as_str),
                expected,
                "{current} <- {value:?}"
            );
        }
    }

    #[test]
    fn protocol() {
        let run = |current: &str, value: &str| {
            with_protocol(&Url::parse(current).unwrap(), value)
                .map(|url| url.map(|url| url.to_string()))
        };
        let https = || Ok(Some("https://x.test/".to_owned()));
        assert_eq!(run("http://x.test/", "https:"), https());
        assert_eq!(run("https://x.test/", "foo"), https());
        assert_eq!(run("https://x.test/", "ftp"), Ok(None));
        assert_eq!(run("https://x.test/", "file"), Ok(None));
        assert_eq!(run("about:blank", "https"), Ok(None));
        assert_eq!(run("https://x.test/", "a b"), Err(InvalidScheme));
        assert_eq!(run("about:blank", ""), Err(InvalidScheme));
    }

    #[test]
    fn host_hostname_port_pathname() {
        let same = Some("https://x.test:81/a");
        for with in [with_host, with_hostname] {
            check(
                with,
                &[
                    ("https://x.test:81/a", "y.test", Some("https://y.test:81/a")),
                    ("https://x.test:81/a", "", same),
                    ("about:blank", "y.test", None),
                ],
            );
        }
        check(
            with_port,
            &[
                ("https://x.test:81/a", "82", Some("https://x.test:82/a")),
                ("https://x.test:81/a", "", Some("https://x.test/a")),
                ("https://x.test:81/a", "no", same),
                ("file://h/a", "82", None),
                ("about:blank", "", None),
            ],
        );
        check(
            with_pathname,
            &[
                ("https://x.test/a?q", "b", Some("https://x.test/b?q")),
                ("https://x.test/a?q", "", Some("https://x.test/?q")),
                ("about:blank", "b", None),
            ],
        );
    }

    #[test]
    fn search() {
        check(
            with_search,
            &[
                ("https://x.test/?q#f", "?a", Some("https://x.test/?a#f")),
                ("https://x.test/?q#f", "", Some("https://x.test/#f")),
                ("https://x.test/?q#f", "?", Some("https://x.test/?#f")),
                ("https://x.test/?q", "q", Some("https://x.test/?q")),
                ("about:blank", "a", Some("about:blank?a")),
            ],
        );
    }

    #[test]
    fn hash() {
        check(
            with_hash,
            &[
                ("https://x.test/", "#a", Some("https://x.test/#a")),
                ("https://x.test/", "##a", Some("https://x.test/##a")),
                ("https://x.test/#a", "", Some("https://x.test/#")),
                ("https://x.test/#a", "a", None),
                ("https://x.test/#a%20b", "a b", None),
                ("https://x.test/", "", None),
                ("https://x.test/", "#", None),
                ("https://x.test/#", "", None),
                ("about:blank", "a", Some("about:blank#a")),
            ],
        );
    }
}
