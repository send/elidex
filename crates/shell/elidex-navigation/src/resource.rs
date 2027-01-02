//! Extract sub-resource sources from the DOM tree.
//!
//! Walks the DOM in document order to collect `<link rel="stylesheet">`,
//! and `<img>` elements, producing lists of resources to fetch.

use elidex_ecs::{Attributes, EcsDom, ElementNameQuery, Entity};

/// An external stylesheet to fetch and associate with a link (CSSOM §6.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleSource {
    /// Relative or absolute URL.
    pub href: String,
    /// Owner of the associated stylesheet.
    pub entity: Entity,
}

fn has_rel(attrs: &Attributes, keyword: &str) -> bool {
    attrs.get("rel").is_some_and(|rel| {
        rel.ascii_whitespace_tokens().any(|token| {
            token
                .as_scalar()
                .is_some_and(|s| s.eq_ignore_ascii_case(keyword))
        })
    })
}

fn stylesheet_href(dom: &EcsDom, entity: Entity) -> Option<String> {
    let attrs = dom.world().get::<&Attributes>(entity).ok()?;
    let href = attrs.get("href")?;
    (has_rel(&attrs, "stylesheet") && !href.is_empty()).then(|| href.to_scalar().into_owned())
}

impl StyleSource {
    /// HTML §2.5.4. Only an absent attribute selects the missing state.
    pub(crate) fn crossorigin(&self, dom: &EcsDom) -> elidex_script_element::CrossOrigin {
        use elidex_dom_api::element::enumerated_reflect::{
            canonicalize_enumerated_attr, CROSS_ORIGIN_INVALID_DEFAULT,
            CROSS_ORIGIN_MISSING_DEFAULT, CROSS_ORIGIN_VALUES,
        };
        use elidex_script_element::CrossOrigin;

        let Some(raw) = dom.get_attribute(self.entity, "crossorigin") else {
            return CrossOrigin::Missing;
        };
        match canonicalize_enumerated_attr(
            raw.as_scalar(),
            CROSS_ORIGIN_VALUES,
            CROSS_ORIGIN_MISSING_DEFAULT,
            CROSS_ORIGIN_INVALID_DEFAULT,
        ) {
            "use-credentials" => CrossOrigin::UseCredentials,
            _ => CrossOrigin::Anonymous,
        }
    }

    /// HTML §4.6.8.23, fetch setup step 1 and process a linked resource
    /// step 2. Only an enabled HTML link can receive this notification.
    /// Changing the alternate keyword would require another fetch.
    pub(crate) fn notification_alternate(&self, dom: &EcsDom) -> Option<bool> {
        let attrs = dom.world().get::<&Attributes>(self.entity).ok()?;
        (dom.is_html_namespace(self.entity) && attrs.get("disabled").is_none())
            .then(|| has_rel(&attrs, "alternate"))
    }

    pub(crate) fn is_current(&self, dom: &EcsDom, document: Entity, alternate: bool) -> bool {
        dom.is_light_tree_ancestor_or_self(document, self.entity)
            && self.notification_alternate(dom) == Some(alternate)
            && stylesheet_href(dom, self.entity).as_ref() == Some(&self.href)
    }
}

/// Extract external stylesheet links in document order.
pub fn extract_style_sources(dom: &EcsDom, document: Entity) -> Vec<StyleSource> {
    let mut sources = Vec::new();
    collect_styles(dom, document, &mut sources);
    sources
}

fn collect_styles(dom: &EcsDom, entity: Entity, sources: &mut Vec<StyleSource>) {
    if dom.matches_element_name(entity, ElementNameQuery::Html("link")) {
        if let Some(href) = stylesheet_href(dom, entity) {
            sources.push(StyleSource { href, entity });
        }
        return; // <link> is void element, no children.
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
    if dom.matches_element_name(entity, ElementNameQuery::Html("img")) {
        let src = dom.with_attribute(entity, "src", |src| {
            src.filter(|src| !src.is_empty())
                .map(|src| src.to_scalar().into_owned())
        });
        if let Some(src) = src {
            sources.push(ImageSource { src, entity });
        }
        return; // <img> is void element, no children.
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
    fn a_link_in_an_svg_is_no_style_sheet() {
        let html =
            "<svg><link rel=stylesheet href=a.css></link></svg><link rel=stylesheet href=b.css>";
        let result = elidex_html_parser::parse_progressive_str(
            elidex_html_parser::ParseDocumentOptions::PAGE,
            html,
        );
        let sources = extract_style_sources(&result.dom, result.document);
        let found: Vec<_> = sources.iter().map(|source| source.href.as_str()).collect();
        assert_eq!(found, ["b.css"]);
    }

    #[test]
    fn inline_style_needs_no_fetch() {
        let (dom, doc) = make_dom_with_style("body { color: red; }");
        assert!(extract_style_sources(&dom, doc).is_empty());
    }

    #[test]
    fn extract_external_stylesheet() {
        let (dom, doc) = make_dom_with_link("style.css");
        let sources = extract_style_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
        assert!(matches!(&sources[0], StyleSource { href, .. } if href == "style.css"));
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
        assert_eq!(sources.len(), 1);
        assert!(
            matches!(&sources[0], StyleSource { href, entity } if href == "a.css" && *entity == link)
        );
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
            matches!(&sources[0], StyleSource { href, entity } if href == "alt.css" && *entity == link)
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
