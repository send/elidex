//! The encoding of the node document in the `href` of `a`, `area` and `base`.

use elidex_ecs::{Attributes, DocumentEncoding, EcsDom, Entity};
use url::Url;

use super::document_base::{document_base_url, finish_parsed_document, url_environment};
use super::href_accessor::{
    href_url_component, href_url_set_component, href_value_or_raw, HyperlinkSearchSet,
};
use super::parser_bases::ParserBases;
use super::url_components;

fn page() -> Url {
    Url::parse("https://page.example/dir/page").unwrap()
}

/// A document in Shift_JIS with a `<tag href>`, and the element.
fn page_with(dom: &mut EcsDom, tag: &str, href: &str) -> (Entity, Entity) {
    let doc = dom.create_document_node();
    let encoding = DocumentEncoding::from_label("shift_jis").unwrap();
    dom.world_mut().insert_one(doc, encoding).unwrap();
    let owner = dom.node_document_for_new_nodes(doc);
    let mut attributes = Attributes::default();
    attributes.set("href", href);
    let element = dom.create_element_with_owner(tag, attributes, owner);
    assert!(dom.append_child(doc, element));
    (doc, element)
}

fn href(dom: &EcsDom, element: Entity) -> String {
    href_value_or_raw(element, dom).unwrap()
}

#[test]
fn a_hyperlink_gives_the_query_in_the_encoding_of_its_document() {
    for tag in ["a", "area"] {
        for (written, expected) in [
            ("https://a.test/?あ", "https://a.test/?%82%A0"),
            ("?あ", "https://page.example/dir/page?%82%A0"),
        ] {
            let mut dom = EcsDom::new();
            let (doc, link) = page_with(&mut dom, tag, written);
            finish_parsed_document(&mut dom, doc, Some(page()), &page());
            assert_eq!(href(&dom, link), expected, "{tag} {written}");
            let search = href_url_component(link, &dom, url_components::search);
            assert_eq!(search.unwrap(), "?%82%A0", "{tag} {written}");
        }
    }
}

#[test]
fn a_component_setter_keeps_the_query_and_search_sets_utf_8() {
    use elidex_plugin::JsValue;
    use elidex_script_session::{DomApiHandler, SessionCore};
    let mut dom = EcsDom::new();
    let mut session = SessionCore::new();
    let (_, link) = page_with(&mut dom, "a", "https://a.test/?あ");
    let to_b = |url: &mut Url| url.set_host(Some("b.test")).is_ok();
    href_url_set_component(link, &mut dom, &mut session, to_b).unwrap();
    assert_eq!(href(&dom, link), "https://b.test/?%82%A0");
    let value = [JsValue::String("?あ".into())];
    HyperlinkSearchSet
        .invoke(link, &value, &mut session, &mut dom)
        .unwrap();
    assert_eq!(href(&dom, link), "https://b.test/?%E3%81%82");
}

#[test]
fn a_base_is_frozen_and_read_in_the_encoding_of_its_document() {
    let mut dom = EcsDom::new();
    let (doc, base) = page_with(&mut dom, "base", "b?あ");
    finish_parsed_document(&mut dom, doc, Some(page()), &page());
    let expected = "https://page.example/dir/b?%82%A0";
    assert_eq!(document_base_url(&dom, doc).as_str(), expected);
    assert_eq!(href(&dom, base), expected);
}

#[test]
fn the_environments_of_a_document_have_its_encoding() {
    let mut dom = EcsDom::new();
    let (doc, base) = page_with(&mut dom, "base", "/b/");
    let _ = dom
        .world_mut()
        .insert_one(base, elidex_ecs::CreatedBeforeBase);
    finish_parsed_document(&mut dom, doc, None, &page());
    let bases = ParserBases::new(&dom, doc, &page());
    let before = bases.for_element(&dom, base).parse("?あ").unwrap();
    assert_eq!(
        before.as_url().as_str(),
        "https://page.example/dir/page?%82%A0"
    );
    let after = bases.for_element(&dom, doc).parse("?あ").unwrap();
    assert_eq!(after.as_url().as_str(), "https://page.example/b/?%82%A0");
    let window = url_environment(&dom, doc, &page()).parse("?あ").unwrap();
    assert_eq!(window, after);
}

#[test]
fn an_adopted_link_takes_the_encoding_of_its_new_document() {
    let mut dom = EcsDom::new();
    let (doc, link) = page_with(&mut dom, "a", "https://a.test/?あ");
    let owner = dom.node_document_for_new_nodes(doc);
    let mut pairs = Vec::new();
    dom.clone_subtree(doc, &mut pairs, owner).unwrap();
    let (_, copy) = pairs[1];

    let other = dom.create_document_node();
    assert!(dom.adopt(link, other));
    assert_eq!(href(&dom, link), "https://a.test/?%E3%81%82");
    assert_eq!(href(&dom, copy), "https://a.test/?%82%A0");
}
