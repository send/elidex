use super::extract_manifest_url;
use crate::resource::{extract_image_sources, extract_style_sources};
use elidex_ecs::{Attributes, EcsDom};

#[test]
fn l2_l3_l5_resources_after_wide_prefix() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    assert!(dom.append_child(doc, html));
    for tag in ["head", "body"] {
        let p = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(html, p));
        for _ in 0..10_000 {
            let child = if tag == "head" {
                dom.create_comment_ownerless_fixture("")
            } else {
                dom.create_element_ownerless_fixture("i", Attributes::default())
            };
            assert!(dom.append_child(p, child));
        }
        let mut attrs = Attributes::default();
        attrs.set(
            "rel",
            if tag == "head" {
                "manifest"
            } else {
                "stylesheet"
            },
        );
        attrs.set("href", "file");
        let link = dom.create_element_ownerless_fixture("link", attrs);
        assert!(dom.append_child(p, link));
        if tag == "body" {
            let mut image = Attributes::default();
            image.set("src", "photo");
            let img = dom.create_element_ownerless_fixture("img", image);
            assert!(dom.append_child(p, img));
        }
    }
    let environment = super::tests::utf_8("https://example.org/");
    assert_eq!(
        (
            extract_style_sources(&dom, doc).len(),
            extract_image_sources(&dom, doc).len(),
            extract_manifest_url(&dom, doc, &environment)
        ),
        (1, 1, Some(environment.base().join("file").unwrap()))
    );
}
