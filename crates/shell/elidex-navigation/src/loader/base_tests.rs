//! The document base URL right after the parse, before a cascade or a script.

use super::*;
use elidex_ecs::{BaseFrozenUrl, DocumentBaseUrl};

fn publish(html: &'static [u8]) -> LoadedDocument {
    let response = DocumentResponse {
        status: 200,
        url: url::Url::parse("https://example.test/dir/p").unwrap(),
        redirected: false,
        headers: vec![("Content-Type".into(), "text/html".into())],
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
