//! `document.cookie` and the document's origin and URL (HTML §3.1.4): a cookie-averse
//! Document answers the empty string and ignores a write, a document with an opaque
//! origin throws "SecurityError", and any other document uses the jar.

#![cfg(all(feature = "engine", feature = "compat-webapi"))]

use std::sync::Arc;

use elidex_ecs::EcsDom;
use elidex_net::CookieJar;
use elidex_plugin::SecurityOrigin;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

const PAGE: &str = "https://example.com/";

/// Reads, writes `new=1` and reads again; joins each result or exception name with `|`.
const READ_WRITE_READ: &str = "(function () { \
    function attempt(f) { \
        try { return String(f()); } \
        catch (e) { return e.name + ':' + (e instanceof DOMException); } \
    } \
    return [ \
        attempt(function () { return document.cookie; }), \
        attempt(function () { document.cookie = 'new=1'; return 'written'; }), \
        attempt(function () { return document.cookie; }) \
    ].join('|'); \
})()";

/// Runs `script` in a document at `url` with `origin` (`None`: the URL's own), over a jar
/// that holds `seed=1` for [`PAGE`]. Returns the result and the jar's cookies for `PAGE`.
#[allow(unsafe_code)]
fn run(
    url: &str,
    origin: Option<SecurityOrigin>,
    with_jar: bool,
    script: &str,
) -> (String, String) {
    let page = url::Url::parse(PAGE).unwrap();
    let jar = Arc::new(CookieJar::new());
    jar.set_cookie_from_script(&page, "seed=1");
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    // SAFETY: `session` and `dom` outlive the bind, which ends at `unbind` below.
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.inner.navigation.current_url = url::Url::parse(url).unwrap();
    let host = vm.host_data().unwrap();
    if with_jar {
        host.install_cookie_jar(Arc::clone(&jar));
    }
    if let Some(origin) = origin {
        host.set_origin(origin);
    }
    let JsValue::String(result) = vm.eval(script).unwrap() else {
        panic!("the script answers a string");
    };
    let result = vm.get_string(result);
    vm.unbind();
    (result, jar.cookies_for_script(&page))
}

#[test]
fn opaque_origin_throws_security_error() {
    for with_jar in [true, false] {
        assert_eq!(
            run(
                PAGE,
                Some(SecurityOrigin::opaque()),
                with_jar,
                READ_WRITE_READ
            ),
            (
                "SecurityError:true|SecurityError:true|SecurityError:true".to_owned(),
                "seed=1".to_owned()
            ),
            "jar: {with_jar}"
        );
    }
}

#[test]
fn tuple_origin_reads_and_writes() {
    let page = SecurityOrigin::from_url(&url::Url::parse(PAGE).unwrap());
    for origin in [None, Some(page)] {
        assert_eq!(
            run(PAGE, origin, true, READ_WRITE_READ),
            (
                "seed=1|written|seed=1; new=1".to_owned(),
                "seed=1; new=1".to_owned()
            )
        );
    }
}

/// The cookie-averse check is before the origin check: these URLs have an opaque origin.
/// `ftp:` has a host, so the scheme alone decides.
#[test]
fn url_that_is_not_http_is_cookie_averse() {
    for url in [
        "about:blank",
        "about:srcdoc",
        "data:text/html,x",
        "ftp://example.com/",
    ] {
        for origin in [None, Some(SecurityOrigin::opaque())] {
            assert_eq!(
                run(url, origin, true, READ_WRITE_READ),
                ("|written|".to_owned(), "seed=1".to_owned()),
                "{url}"
            );
        }
    }
}

/// A Document without a browsing context is cookie-averse, whatever the origin is.
#[test]
fn clone_of_a_document_with_an_opaque_origin_is_cookie_averse() {
    let script = READ_WRITE_READ.replace("document.cookie", "copy.cookie");
    assert_eq!(
        run(
            PAGE,
            Some(SecurityOrigin::opaque()),
            true,
            &format!("var copy = document.cloneNode(true); {script}")
        ),
        ("|written|".to_owned(), "seed=1".to_owned())
    );
}
