//! Extract sub-resource sources from the DOM tree.
//!
//! Walks the DOM in document order to collect `<style>`, `<link rel="stylesheet">`,
//! and `<img>` elements, producing lists of resources to fetch or inline.

use elidex_ecs::{Attributes, EcsDom, Entity, TagType};

/// A stylesheet source found in the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StyleSource {
    /// Inline `<style>` element text content.
    Inline(String),
    /// External `<link rel="stylesheet" href="...">` reference. Carries
    /// the `<link>` entity so the loader can attach the loaded sheet as a
    /// component on it (CSSOM §6.3 associated CSS style sheet).
    External {
        /// The `href` attribute value (relative or absolute URL).
        href: String,
        /// The entity of the `<link>` element.
        entity: Entity,
    },
}

/// Extract all stylesheet sources from the DOM in document order.
///
/// Collects `<style>` elements (inline CSS) and `<link rel="stylesheet" href="...">`
/// elements (external CSS references).
pub fn extract_style_sources(dom: &EcsDom, document: Entity) -> Vec<StyleSource> {
    let mut sources = Vec::new();
    collect_styles(dom, document, &mut sources);
    sources
}

fn collect_styles(dom: &EcsDom, entity: Entity, sources: &mut Vec<StyleSource>) {
    if let Ok(tag) = dom.world().get::<&TagType>(entity) {
        match tag.0.as_str() {
            "style" => {
                let text = dom.child_text_content(entity).to_scalar().into_owned();
                if !text.is_empty() {
                    sources.push(StyleSource::Inline(text));
                }
                return; // Don't recurse into <style> children.
            }
            "link" => {
                if let Ok(attrs) = dom.world().get::<&Attributes>(entity) {
                    let is_stylesheet = attrs.get("rel").is_some_and(|r| {
                        r.ascii_whitespace_tokens().any(|token| {
                            token
                                .as_scalar()
                                .is_some_and(|s| s.eq_ignore_ascii_case("stylesheet"))
                        })
                    });
                    if is_stylesheet {
                        if let Some(href) = attrs.get("href") {
                            if !href.is_empty() {
                                sources.push(StyleSource::External {
                                    href: href.to_scalar().into_owned(),
                                    entity,
                                });
                            }
                        }
                    }
                }
                return; // <link> is void element, no children.
            }
            _ => {}
        }
    }

    for child in dom.children_iter(entity) {
        collect_styles(dom, child, sources);
    }
}

/// An image source found in the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageSource {
    /// The `src` attribute value (relative or absolute URL).
    pub src: String,
    /// The entity of the `<img>` element in the DOM.
    pub entity: Entity,
}

/// Extract all image sources from the DOM in document order.
///
/// Collects `<img src="...">` elements, skipping those without a `src`
/// attribute or with an empty `src`.
pub fn extract_image_sources(dom: &EcsDom, document: Entity) -> Vec<ImageSource> {
    let mut sources = Vec::new();
    collect_images(dom, document, &mut sources);
    sources
}

fn collect_images(dom: &EcsDom, entity: Entity, sources: &mut Vec<ImageSource>) {
    if let Ok(tag) = dom.world().get::<&TagType>(entity) {
        if tag.0 == "img" {
            if let Ok(attrs) = dom.world().get::<&Attributes>(entity) {
                if let Some(src) = attrs.get("src") {
                    if !src.is_empty() {
                        sources.push(ImageSource {
                            src: src.to_scalar().into_owned(),
                            entity,
                        });
                    }
                }
            }
            return; // <img> is void element, no children.
        }
    }

    for child in dom.children_iter(entity) {
        collect_images(dom, child, sources);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_dom_with_style(css: &str) -> (EcsDom, Entity) {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let head = dom.create_element_ownerless_fixture("head", Attributes::default());
        let _ = dom.append_child(doc, head);
        let style = dom.create_element_ownerless_fixture("style", Attributes::default());
        let text = dom.create_text_ownerless_fixture(css);
        let _ = dom.append_child(style, text);
        let _ = dom.append_child(head, style);
        (dom, doc)
    }

    fn make_dom_with_link(href: &str) -> (EcsDom, Entity) {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let head = dom.create_element_ownerless_fixture("head", Attributes::default());
        let _ = dom.append_child(doc, head);
        let mut attrs = Attributes::default();
        attrs.set("rel", "stylesheet");
        attrs.set("href", href);
        let link = dom.create_element_ownerless_fixture("link", attrs);
        let _ = dom.append_child(head, link);
        (dom, doc)
    }

    #[test]
    fn inline_css_joins_units_before_projection() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let style = dom.create_element_ownerless_fixture("style", Attributes::default());
        assert!(dom.append_child(doc, style));
        for unit in [0xd83d, 0xde00, 0xd800] {
            let text =
                dom.create_text_ownerless_fixture(elidex_plugin::DomString::from_units(vec![unit]));
            assert!(dom.append_child(style, text));
        }
        assert_eq!(
            extract_style_sources(&dom, doc),
            [StyleSource::Inline("😀�".into())]
        );
    }

    #[test]
    fn extract_inline_style() {
        let (dom, doc) = make_dom_with_style("body { color: red; }");
        let sources = extract_style_sources(&dom, doc);
        assert_eq!(
            sources,
            vec![StyleSource::Inline("body { color: red; }".into())]
        );
    }

    #[test]
    fn extract_external_stylesheet() {
        let (dom, doc) = make_dom_with_link("style.css");
        let sources = extract_style_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
        assert!(matches!(&sources[0], StyleSource::External { href, .. } if href == "style.css"));
    }

    #[test]
    fn extract_mixed_styles() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let head = dom.create_element_ownerless_fixture("head", Attributes::default());
        let _ = dom.append_child(doc, head);

        // <link rel="stylesheet" href="a.css">
        let mut attrs = Attributes::default();
        attrs.set("rel", "stylesheet");
        attrs.set("href", "a.css");
        let link = dom.create_element_ownerless_fixture("link", attrs);
        let _ = dom.append_child(head, link);

        // <style>p { margin: 0; }</style>
        let style = dom.create_element_ownerless_fixture("style", Attributes::default());
        let text = dom.create_text_ownerless_fixture("p { margin: 0; }");
        let _ = dom.append_child(style, text);
        let _ = dom.append_child(head, style);

        let sources = extract_style_sources(&dom, doc);
        assert_eq!(sources.len(), 2);
        assert!(
            matches!(&sources[0], StyleSource::External { href, entity } if href == "a.css" && *entity == link)
        );
        assert_eq!(sources[1], StyleSource::Inline("p { margin: 0; }".into()));
    }

    #[test]
    fn empty_style_ignored() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let style = dom.create_element_ownerless_fixture("style", Attributes::default());
        let _ = dom.append_child(doc, style);
        let sources = extract_style_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn link_without_href_ignored() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("rel", "stylesheet");
        let link = dom.create_element_ownerless_fixture("link", attrs);
        let _ = dom.append_child(doc, link);
        let sources = extract_style_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn link_non_stylesheet_ignored() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("rel", "icon");
        attrs.set("href", "favicon.ico");
        let link = dom.create_element_ownerless_fixture("link", attrs);
        let _ = dom.append_child(doc, link);
        let sources = extract_style_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn link_rel_multi_token_stylesheet() {
        // rel="alternate stylesheet" should still be detected.
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("rel", "alternate stylesheet");
        attrs.set("href", "alt.css");
        let link = dom.create_element_ownerless_fixture("link", attrs);
        let _ = dom.append_child(doc, link);
        let sources = extract_style_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
        assert!(
            matches!(&sources[0], StyleSource::External { href, entity } if href == "alt.css" && *entity == link)
        );
    }

    // --- Image source extraction tests ---

    #[test]
    fn extract_img_src() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("src", "photo.png");
        let img = dom.create_element_ownerless_fixture("img", attrs);
        let _ = dom.append_child(doc, img);

        let sources = extract_image_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].src, "photo.png");
        assert_eq!(sources[0].entity, img);
    }

    #[test]
    fn img_without_src_skipped() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let img = dom.create_element_ownerless_fixture("img", Attributes::default());
        let _ = dom.append_child(doc, img);

        let sources = extract_image_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn img_empty_src_skipped() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("src", "");
        let img = dom.create_element_ownerless_fixture("img", attrs);
        let _ = dom.append_child(doc, img);

        let sources = extract_image_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn multiple_images_document_order() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        let _ = dom.append_child(doc, body);

        let mut a1 = Attributes::default();
        a1.set("src", "a.png");
        let img1 = dom.create_element_ownerless_fixture("img", a1);
        let _ = dom.append_child(body, img1);

        let mut a2 = Attributes::default();
        a2.set("src", "b.jpg");
        let img2 = dom.create_element_ownerless_fixture("img", a2);
        let _ = dom.append_child(body, img2);

        let sources = extract_image_sources(&dom, doc);
        assert_eq!(sources.len(), 2);
        assert_eq!(sources[0].src, "a.png");
        assert_eq!(sources[1].src, "b.jpg");
    }

    #[test]
    fn nested_img_in_div() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(doc, div);
        let mut attrs = Attributes::default();
        attrs.set("src", "nested.png");
        let img = dom.create_element_ownerless_fixture("img", attrs);
        let _ = dom.append_child(div, img);

        let sources = extract_image_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].src, "nested.png");
    }

    #[test]
    fn non_img_elements_skipped() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(doc, div);
        let span = dom.create_element_ownerless_fixture("span", Attributes::default());
        let _ = dom.append_child(doc, span);

        let sources = extract_image_sources(&dom, doc);
        assert!(sources.is_empty());
    }
}
