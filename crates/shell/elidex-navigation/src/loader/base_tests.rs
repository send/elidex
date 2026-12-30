//! The document base URL right after the parse, before a cascade or a script.

use super::*;
use elidex_ecs::{BaseFrozenUrl, DocumentBaseUrl};

fn publish(html: &'static [u8]) -> LoadedDocument {
    publish_with_policy("img-src *", html)
}

fn publish_with_policy(policy: &str, html: &'static [u8]) -> LoadedDocument {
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
        &NetworkHandle::disconnected(),
        SandboxingFlagSet::unsandboxed(),
        &origin,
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
