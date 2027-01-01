//! The document base URL right after the parse, before a cascade or a script.

use super::*;
use elidex_ecs::{BaseFrozenUrl, DocumentBaseUrl};

fn publish(html: &'static [u8]) -> LoadedDocument {
    publish_with_policy("img-src *", html)
}

fn publish_with_policy(policy: &str, html: &'static [u8]) -> LoadedDocument {
    publish_on(&NetworkHandle::disconnected(), policy, html)
}

fn publish_on(network: &NetworkHandle, policy: &str, html: &'static [u8]) -> LoadedDocument {
    let response = DocumentResponse {
        status: 200,
        url: url::Url::parse("https://example.test/dir/p").unwrap(),
        redirected: false,
        headers: vec![
            ("Content-Type".into(), "text/html".into()),
            ("Content-Security-Policy".into(), policy.into()),
        ],
        body: bytes::Bytes::from_static(html),
    };
    let origin = SecurityOrigin::from_url(&response.url);
    publish_document(
        response.accept(Embedding::TopLevel).unwrap().unwrap(),
        network,
        SandboxingFlagSet::unsandboxed(),
        &origin,
        crate::AsyncScriptFetch::BeforePublication,
    )
}

fn base_of(page: &LoadedDocument) -> String {
    let base = page.dom.world().get::<&DocumentBaseUrl>(page.document);
    base.unwrap().0.to_string()
}

#[test]
fn the_parse_freezes_the_first_base_alone() {
    let page = publish(b"<!doctype html><base id=a href=b/><base id=c href=d/>");
    assert_eq!(base_of(&page), "https://example.test/dir/b/");
    let frozen = |id: &str| {
        let element = page.dom.find_by_id(page.document, id).unwrap();
        let url = page.dom.world().get::<&BaseFrozenUrl>(element);
        url.ok().map(|url| url.0.to_string())
    };
    assert_eq!(frozen("a").as_deref(), Some("https://example.test/dir/b/"));
    assert_eq!(frozen("c"), None);
}

#[test]
fn a_page_without_a_base_keeps_no_base_of_its_own() {
    let page = publish(b"<!doctype html><p>text</p>");
    assert_eq!(base_of(&page), "about:blank");
}

#[test]
fn the_policies_of_the_response_and_of_the_markup_check_the_base() {
    const PAGE: &str = "https://example.test/dir/p";
    const BASE: &str = "https://example.test/b/";
    for (policy, html, expected) in [
        ("base-uri 'none'", &b"<base href=/b/>"[..], PAGE),
        ("base-uri 'self'", b"<base href=/b/>", BASE),
        ("base-uri 'self'", b"<base href=https://a.test/>", PAGE),
        (
            "img-src *",
            b"<meta http-equiv=content-security-policy content=\"base-uri 'none'\"><base href=/b/>",
            PAGE,
        ),
        (
            "img-src *",
            b"<base href=/b/><meta http-equiv=content-security-policy content=\"base-uri 'none'\">",
            BASE,
        ),
        (
            "img-src *",
            b"<template><meta http-equiv=content-security-policy content=\"base-uri 'none'\"></template><base href=/b/>",
            BASE,
        ),
        (
            "img-src *",
            b"<body><p><meta http-equiv=content-security-policy content=\"base-uri 'none'\"><base href=/b/>",
            BASE,
        ),
    ] {
        let shown = String::from_utf8_lossy(html);
        assert_eq!(base_of(&publish_with_policy(policy, html)), expected, "{policy} {shown}");
    }
}

/// The URLs that the page asks for, each answered with an error, and its manifest URL.
fn requests(html: &'static [u8]) -> (Vec<String>, Option<String>) {
    let network = NetworkHandle::mock_with_responses(Vec::new());
    let page = publish_on(&network, "img-src *", html);
    let requests = network.drain_recorded_requests();
    (
        requests.iter().map(|r| r.url.to_string()).collect(),
        page.manifest_url.map(|url| url.to_string()),
    )
}

#[test]
fn the_resources_after_a_base_resolve_against_it() {
    let html = |base| {
        match base {
        "b/" => &b"<!doctype html><base href=b/><link rel=manifest href=m><link rel=stylesheet href=c><script src=s></script><img src=i>"[..],
        "https://o.test/b/" => b"<!doctype html><base href=https://o.test/b/><link rel=manifest href=m><link rel=stylesheet href=c><script src=s></script><img src=i>",
        _ => b"<!doctype html><link rel=manifest href=m><link rel=stylesheet href=c><script src=s></script><img src=i>",
    }
    };
    for (base, resolved) in [
        ("", "https://example.test/dir/"),
        ("b/", "https://example.test/dir/b/"),
        ("https://o.test/b/", "https://o.test/b/"),
    ] {
        let (requests, manifest) = requests(html(base));
        let below = |name| format!("{resolved}{name}");
        assert_eq!(requests, ["c", "s", "i"].map(below), "{base}");
        assert_eq!(manifest, Some(below("m")), "{base}");
    }
}

#[test]
fn a_base_does_not_count_for_the_resources_before_it() {
    let (requests, manifest) = requests(
        b"<!doctype html><link rel=manifest href=m><link rel=stylesheet href=c><script src=s></script>\
          <base target=_top><img src=i><base href=/b/><base href=/z/>\
          <link rel=stylesheet href=c><script src=s></script><img src=i>",
    );
    let page = "https://example.test/dir/";
    let base = "https://example.test/b/";
    let expected: Vec<_> = ["c", "s", "i"]
        .iter()
        .flat_map(|name| [page, base].map(|at| format!("{at}{name}")))
        .collect();
    assert_eq!(requests, expected);
    assert_eq!(manifest.as_deref(), Some("https://example.test/b/m"));
}

/// HTML §4.2.3, set the frozen base URL, step 3.
#[test]
fn a_base_frozen_to_the_fallback_gives_the_fallback() {
    let (requests, manifest) =
        requests(b"<!doctype html><base href='https://['><link rel=manifest href=m><img src=i>");
    assert_eq!(requests, ["https://example.test/dir/i"]);
    assert_eq!(manifest.as_deref(), Some("https://example.test/dir/m"));
}

/// HTML §4.8.4.3.5 resolves an image in a microtask (steps 8 and 14), and the end tag of
/// the script after it performs a microtask checkpoint.
#[test]
fn an_image_does_not_take_a_base_that_was_created_after_it() {
    let (requests, _) = requests(
        b"<table><tr><td><img src=i><script></script></td></tr>\
          <div><base href=https://o.test/></div><tr><td><img src=i></table>",
    );
    assert_eq!(requests, ["https://example.test/dir/i", "https://o.test/i"]);
}

#[test]
fn a_script_in_a_shadow_tree_takes_the_base_of_its_own_time() {
    let (requests, _) = requests(
        b"<!doctype html><body><div><template shadowrootmode=open><script src=s></script></template></div>\
          <base href=/b/><div><template shadowrootmode=open><script src=s></script></template></div>",
    );
    assert_eq!(
        requests,
        ["https://example.test/dir/s", "https://example.test/b/s"]
    );
}

/// One URL is one request, and one failure for all, with or without the same base.
#[test]
fn images_on_two_bases_with_one_url_share_the_request() {
    let html: &[u8] =
        b"<!doctype html><img id=a src=b/i><base href=b/><img id=b src=i><img id=c src=b/i>";
    let network = NetworkHandle::mock_with_responses(Vec::new());
    let page = publish_on(&network, "img-src *", html);
    let urls: Vec<_> = network
        .drain_recorded_requests()
        .iter()
        .map(|request| request.url.to_string())
        .collect();
    assert_eq!(
        urls,
        [
            "https://example.test/dir/b/i",
            "https://example.test/dir/b/b/i"
        ]
    );
    for id in ["a", "b", "c"] {
        let image = page.dom.find_by_id(page.document, id).unwrap();
        assert!(page.dom.world().get::<&elidex_ecs::ImageRef>(image).is_ok());
        assert!(page.dom.image_dimensions(image).is_none());
    }
}

#[test]
fn the_manifest_url_takes_the_encoding_of_the_document() {
    for (html, expected) in [
        (
            &b"<!doctype html><meta charset=shift_jis><link rel=manifest href='m?\x82\xa0'><base href=/b/>"[..],
            "https://example.test/b/m?%82%A0",
        ),
        (
            b"<!doctype html><meta charset=shift_jis><base href=/b/><link rel=manifest href='m?\x82\xa0'>",
            "https://example.test/b/m?%82%A0",
        ),
        (
            b"<!doctype html><meta charset=euc-jp><base href=/b/><link rel=manifest href='m?\xa4\xa2'>",
            "https://example.test/b/m?%A4%A2",
        ),
    ] {
        assert_eq!(requests(html).1.as_deref(), Some(expected));
    }
}
