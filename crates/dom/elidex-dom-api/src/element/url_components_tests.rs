use super::*;

type Setter = fn(&mut Url, &str);

/// Run `set` on each `(url, value, expected serialization)`. Every result must also
/// be stable: parsing it again gives the same URL.
fn check(set: Setter, cases: &[(&str, &str, &str)]) {
    for &(input, value, expected) in cases {
        let mut url = Url::parse(input).unwrap();
        set(&mut url, value);
        assert_eq!(url.as_str(), expected, "{input} <- {value:?}");
        let again = Url::parse(expected).unwrap();
        for get in [host, hostname, port, pathname, search, hash] {
            assert_eq!(get(&url), get(&again), "{input} <- {value:?}");
        }
    }
}

#[test]
fn protocol_setter() {
    check(
        |url, value| set_protocol(url, value).unwrap(),
        &[
            ("https://x.test/a", "http", "http://x.test/a"),
            ("https://x.test/a", "HTTP:", "http://x.test/a"),
            ("https://x.test/a", "http::", "http://x.test/a"),
            ("https://x.test/a", "http:foo", "http://x.test/a"),
            ("https://x.test/a", "ht\ttp", "http://x.test/a"),
            // The port that is the new scheme's default becomes null.
            ("https://x.test:80/", "http", "http://x.test/"),
            // Special and non-special schemes do not change into each other.
            ("https://x.test/", "foo", "https://x.test/"),
            ("foo://h/", "https", "foo://h/"),
            ("foo://h/", "bar", "bar://h/"),
            ("foo:/.//a", "bar", "bar:/.//a"),
            ("mailto:a", "foo", "foo:a"),
            // To `file` only without credentials and port, from it only with a host.
            ("https://x.test/a", "file", "file://x.test/a"),
            ("https://u@x.test/", "file", "https://u@x.test/"),
            ("https://x.test:81/", "file", "https://x.test:81/"),
            ("file://h/a", "https", "https://h/a"),
            ("file:///a", "https", "file:///a"),
        ],
    );
}

#[test]
fn protocol_setter_reports_an_invalid_scheme() {
    for value in ["", ":", "1a", "h ttp", "ä", "a/b", "\t"] {
        let mut url = Url::parse("https://x.test/").unwrap();
        assert_eq!(set_protocol(&mut url, value), Err(InvalidScheme), "{value}");
        assert_eq!(url.as_str(), "https://x.test/");
    }
}

/// The other components stay. (Parsing `file://localhost/a` gives an empty host.)
#[test]
fn protocol_setter_to_file_keeps_the_host() {
    let mut url = Url::parse("https://localhost/a?q#f").unwrap();
    set_protocol(&mut url, "file").unwrap();
    assert_eq!(url.as_str(), "file://localhost/a?q#f");
    assert_eq!(
        (hostname(&url).as_str(), pathname(&url).as_str()),
        ("localhost", "/a")
    );
}

#[test]
fn protocol_setter_after_an_emptied_file_host() {
    let mut url = Url::parse("file://h/a").unwrap();
    set_host(&mut url, "");
    set_protocol(&mut url, "https").unwrap();
    assert_eq!(url.as_str(), "file:///a");
}

#[test]
fn username_and_password_setters() {
    check(
        |url, value| {
            set_username(url, value);
        },
        &[
            ("https://x.test/", "a b", "https://a%20b@x.test/"),
            ("https://u:p@x.test/", "", "https://:p@x.test/"),
            ("https://u@x.test/", "", "https://x.test/"),
            ("file://h/", "u", "file://h/"),
            ("foo:///p", "u", "foo:///p"),
            ("mailto:a", "u", "mailto:a"),
        ],
    );
    check(
        |url, value| {
            set_password(url, value);
        },
        &[
            ("https://x.test/", "a:b", "https://:a%3Ab@x.test/"),
            ("https://u:p@x.test/", "", "https://u@x.test/"),
            ("file://h/", "p", "file://h/"),
            ("mailto:a", "p", "mailto:a"),
        ],
    );
}

#[test]
fn host_setter() {
    check(
        |url, value| {
            set_host(url, value);
        },
        &[
            ("https://x.test:81/p", "y.test", "https://y.test:81/p"),
            ("https://x.test:81/p", "y.test:82", "https://y.test:82/p"),
            ("https://x.test:81/p", "y.test:443", "https://y.test/p"),
            // The port state ends at the first code point that is not a digit.
            ("https://x.test:81/", "y.test:82abc", "https://y.test:82/"),
            ("https://x.test:81/", "y.test:1:2", "https://y.test:1/"),
            // No port, or an invalid one: the host is already set.
            ("https://x.test:81/", "y.test:", "https://y.test:81/"),
            ("https://x.test:81/", "y.test:no", "https://y.test:81/"),
            ("https://x.test:81/", "y.test:99999", "https://y.test:81/"),
            // The host ends at a path, query or fragment.
            ("https://x.test:81/p", "y.test/q", "https://y.test:81/p"),
            ("https://x.test:81/p", "y.test\\q", "https://y.test:81/p"),
            ("https://x.test:81/p", "y.test:82?q", "https://y.test:82/p"),
            ("https://x.test:81/p", "y\t.test#f", "https://y.test:81/p"),
            // Failures.
            ("https://x.test:81/", "", "https://x.test:81/"),
            ("https://x.test:81/", ":82", "https://x.test:81/"),
            ("https://x.test:81/", "a b", "https://x.test:81/"),
            ("https://x.test:81/", "u@y.test", "https://x.test:81/"),
            // IPv6.
            ("https://x.test:81/", "[::1]", "https://[::1]:81/"),
            ("https://x.test:81/", "[::1]:82", "https://[::1]:82/"),
            ("https://x.test:81/", "[::1]a", "https://x.test:81/"),
            ("https://x.test:81/", "[::1", "https://x.test:81/"),
            // Non-special schemes.
            ("foo://h/p", "A\\b", "foo://h/p"),
            ("foo://h/p", "A:8", "foo://A:8/p"),
            ("foo://h/p", "", "foo:///p"),
            ("foo://h:1/p", "", "foo://h:1/p"),
            ("foo://u@h/p", "", "foo://u@h/p"),
            ("foo://:p@h/p", "", "foo://:p@h/p"),
            ("foo://h/p", ":", "foo://h/p"),
            ("foo://h/p", ":a", "foo://h/p"),
            ("foo:/p", "h", "foo://h/p"),
            ("foo:/.//p", "h", "foo://h//p"),
            // `file`.
            ("file:///a", "h", "file://h/a"),
            ("file://h/a", "localhost", "file:///a"),
            ("file://h/a", "", "file:///a"),
            ("file://h/a", "/x", "file:///a"),
            ("file://h/a", "g:80", "file://h/a"),
            ("file://h/a", "c:", "file://h/a"),
            ("file://h/a", "c|", "file://h/a"),
            // Opaque path.
            ("mailto:a", "h", "mailto:a"),
        ],
    );
}

#[test]
fn hostname_setter() {
    check(
        |url, value| {
            set_hostname(url, value);
        },
        &[
            // An empty host is an authority, so the path needs no `/.`.
            ("foo:/.//a", "", "foo:////a"),
            ("https://x.test:81/", "y.test", "https://y.test:81/"),
            ("https://x.test:81/", "y.test/q", "https://y.test:81/"),
            ("https://x.test:81/", "[::1]", "https://[::1]:81/"),
            ("https://x.test:81/", "y.test:82", "https://x.test:81/"),
            ("https://x.test:81/", "[::1]:82", "https://x.test:81/"),
            ("https://x.test:81/", "", "https://x.test:81/"),
            ("https://x.test:81/", "a b", "https://x.test:81/"),
            ("foo://h/p", "", "foo:///p"),
            ("foo://h:1/p", "", "foo://h:1/p"),
            ("foo://:p@h/p", "", "foo://:p@h/p"),
            ("foo:/.//p", "h", "foo://h//p"),
            ("file://h/a", "", "file:///a"),
            ("file://h/a", "c:", "file://h/a"),
            ("mailto:a", "h", "mailto:a"),
        ],
    );
}

#[test]
fn port_setter() {
    check(
        |url, value| {
            set_port(url, value);
        },
        &[
            ("https://x.test:81/", "82", "https://x.test:82/"),
            ("https://x.test:81/", "", "https://x.test/"),
            ("https://x.test:81/", "443", "https://x.test/"),
            ("https://x.test:81/", "82abc", "https://x.test:82/"),
            ("https://x.test:81/", "8\n2", "https://x.test:82/"),
            ("https://x.test:81/", "0082", "https://x.test:82/"),
            ("https://x.test:81/", "abc", "https://x.test:81/"),
            ("https://x.test:81/", "+82", "https://x.test:81/"),
            ("https://x.test:81/", "\t", "https://x.test:81/"),
            ("https://x.test:81/", "65536", "https://x.test:81/"),
            ("https://[::1]/", "82", "https://[::1]:82/"),
            ("foo://h/", "443", "foo://h:443/"),
            ("foo:///p", "80", "foo:///p"),
            ("file://h/a", "80", "file://h/a"),
            ("mailto:a", "80", "mailto:a"),
        ],
    );
}

#[test]
fn pathname_setter() {
    check(
        |url, value| {
            set_pathname(url, value);
        },
        &[
            ("https://x.test/a?q#f", "/b", "https://x.test/b?q#f"),
            ("https://x.test/a?q#f", "b", "https://x.test/b?q#f"),
            ("https://x.test/a?q#f", "", "https://x.test/?q#f"),
            ("https://x.test/a", "\\b", "https://x.test/b"),
            ("https://x.test/a", "\t/b", "https://x.test/b"),
            ("https://x.test/a", "//b", "https://x.test//b"),
            ("https://x.test/a", "b?c#d", "https://x.test/b%3Fc%23d"),
            ("https://x.test/a/b", "../c", "https://x.test/c"),
            ("foo://h/a?q", "", "foo://h?q"),
            ("foo://h/a", "\\b", "foo://h/\\b"),
            ("foo://h/a", "?b", "foo://h/%3Fb"),
            // An empty host.
            ("foo:///a", "b", "foo:///b"),
            ("foo:///a?q#f", "", "foo://?q#f"),
            ("foo:///a", "//b", "foo:////b"),
            // A null host.
            ("foo:/a", "", "foo:/"),
            ("foo:/a", "b", "foo:/b"),
            ("foo:/a?q#f", "//b", "foo:/.//b?q#f"),
            ("foo:/.//a", "b", "foo:/b"),
            ("file:///a", "c|/b", "file:///c:/b"),
            ("mailto:a", "/b", "mailto:a"),
        ],
    );
}

#[test]
fn search_and_hash_setters() {
    check(
        set_search,
        &[
            ("https://x.test/?q#f", "a", "https://x.test/?a#f"),
            ("https://x.test/?q#f", "?a", "https://x.test/?a#f"),
            ("https://x.test/?q#f", "??a", "https://x.test/??a#f"),
            (
                "https://x.test/?q#f",
                "a b#c",
                "https://x.test/?a%20b%23c#f",
            ),
            ("https://x.test/?q#f", "", "https://x.test/#f"),
            ("https://x.test/?q#f", "?", "https://x.test/?#f"),
            ("https://x.test/", "a'b", "https://x.test/?a%27b"),
            ("foo://h/", "a'b", "foo://h/?a'b"),
            ("mailto:a", "b", "mailto:a?b"),
        ],
    );
    check(
        set_hash,
        &[
            ("https://x.test/?q#f", "a", "https://x.test/?q#a"),
            ("https://x.test/?q#f", "#a", "https://x.test/?q#a"),
            ("https://x.test/?q#f", "##a", "https://x.test/?q##a"),
            ("https://x.test/?q#f", "a b", "https://x.test/?q#a%20b"),
            ("https://x.test/?q#f", "", "https://x.test/?q"),
            ("https://x.test/?q#f", "#", "https://x.test/?q#"),
            ("mailto:a", "b", "mailto:a#b"),
        ],
    );
}

/// `false` only when the steps end before the parse; a failed parse gives `true`.
#[test]
fn setters_report_a_url_that_cannot_have_the_component() {
    let run = |input: &str, set: fn(&mut Url, &str) -> bool, value: &str| {
        set(&mut Url::parse(input).unwrap(), value)
    };
    for set in [set_host, set_hostname, set_pathname] {
        assert!(!run("mailto:a", set, "h"));
        assert!(run("https://x.test/", set, ""));
        assert!(run("file:///a", set, "h"));
    }
    for set in [set_username, set_password, set_port] {
        assert!(run("https://x.test/", set, "a"));
        for input in ["mailto:a", "file://h/", "foo:///p", "foo:/p"] {
            assert!(!run(input, set, "8"), "{input}");
        }
    }
}

#[test]
fn getters() {
    let all = |input: &str| {
        let url = Url::parse(input).unwrap();
        [
            protocol, username, password, host, hostname, port, pathname, search, hash, origin,
        ]
        .map(|get| get(&url))
    };
    assert_eq!(
        all("https://u:p@x.test:81/a?q#f"),
        [
            "https:",
            "u",
            "p",
            "x.test:81",
            "x.test",
            "81",
            "/a",
            "?q",
            "#f",
            "https://x.test:81"
        ]
    );
    // The default port is null; an empty query and fragment give the empty string.
    assert_eq!(
        all("https://b\u{fc}cher.test:443/?#"),
        [
            "https:",
            "",
            "",
            "xn--bcher-kva.test",
            "xn--bcher-kva.test",
            "",
            "/",
            "",
            "",
            "https://xn--bcher-kva.test"
        ]
    );
    assert_eq!(
        all("mailto:a"),
        ["mailto:", "", "", "", "", "", "a", "", "", "null"]
    );
    assert_eq!(all("foo:/.//a")[3..7], ["", "", "", "//a"]);
}
