//! The environment in which a URL of an element that the parser made is parsed.

use std::sync::Arc;

use elidex_ecs::{AboutBaseUrl, CreatedBeforeBase, EcsDom, Entity, UrlEnvironment};
use url::Url;

use super::document_base::api_base_url;

/// The base URLs that the style sheets, scripts and images of a parsed document
/// resolve against, for a loader that resolves them after the parse.
///
/// HTML resolves a style sheet and a script while the parser is at its element (§4.2.4.3,
/// §4.12.1.1). An image is resolved in a microtask (§4.8.4.3.5, steps 8 and 14), and the
/// time of its element is what this loader takes for it too. For an element with
/// [`CreatedBeforeBase`] the `<base>` of the document did not exist then, so it takes the
/// fallback base URL (§2.4.3). Every other one takes the API base URL. The encoding of
/// the document is the same for all of them.
pub struct ParserBases {
    fallback: Arc<UrlEnvironment>,
    /// `None` where it is the fallback.
    api: Option<Arc<UrlEnvironment>>,
}

impl ParserBases {
    /// The bases of `document`, whose URL is `document_url`. Call after
    /// [`finish_parsed_document`](super::document_base::finish_parsed_document).
    #[must_use]
    pub fn new(dom: &EcsDom, document: Entity, document_url: &Url) -> Self {
        let about_base_url = dom.world().get::<&AboutBaseUrl>(document).ok();
        let fallback = about_base_url.map_or_else(|| document_url.clone(), |url| url.0.clone());
        let api = api_base_url(dom, document, document_url);
        let encoding = dom.document_encoding(document);
        let environment = |base| Arc::new(UrlEnvironment::new(Arc::new(base), encoding));
        Self {
            api: (api != fallback).then(|| environment(api)),
            fallback: environment(fallback),
        }
    }

    /// The environment of `element`.
    #[must_use]
    pub fn for_element(&self, dom: &EcsDom, element: Entity) -> &Arc<UrlEnvironment> {
        match &self.api {
            Some(api) if dom.world().get::<&CreatedBeforeBase>(element).is_err() => api,
            _ => &self.fallback,
        }
    }
}

#[cfg(test)]
mod tests {
    use elidex_ecs::Attributes;

    use super::super::document_base::finish_parsed_document;
    use super::*;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    fn add(dom: &mut EcsDom, parent: Entity, tag: &str) -> Entity {
        let owner = dom.node_document_for_new_nodes(parent);
        let element = dom.create_element_with_owner(tag, Attributes::default(), owner);
        assert!(dom.append_child(parent, element));
        element
    }

    /// A document with a `div`, a `<base href=b/>` and a `div`, as a parser leaves them.
    fn document(dom: &mut EcsDom) -> (Entity, [Entity; 2]) {
        let doc = dom.create_document_root();
        let html = add(dom, doc, "html");
        let before = add(dom, html, "div");
        let base = add(dom, html, "base");
        assert!(dom.set_attribute(base, "href", "b/").did_set);
        let _ = dom.world_mut().insert_one(before, CreatedBeforeBase);
        (doc, [before, add(dom, html, "div")])
    }

    #[test]
    fn the_mark_of_an_element_gives_its_base() {
        let page = url("https://page.example/dir/page");
        let mut dom = EcsDom::new();
        let (doc, [before, after]) = document(&mut dom);
        finish_parsed_document(&mut dom, doc, None, &page);
        let bases = ParserBases::new(&dom, doc, &page);
        assert_eq!(*bases.for_element(&dom, before).base(), page);
        let after = bases.for_element(&dom, after);
        assert_eq!(after.base().as_str(), "https://page.example/dir/b/");
    }

    #[test]
    fn the_about_base_url_is_the_base_before_the_first_base() {
        let creator = url("https://creator.example/x/y");
        let mut dom = EcsDom::new();
        let (doc, [before, after]) = document(&mut dom);
        let srcdoc = url("about:srcdoc");
        finish_parsed_document(&mut dom, doc, Some(creator.clone()), &srcdoc);
        let bases = ParserBases::new(&dom, doc, &srcdoc);
        assert_eq!(*bases.for_element(&dom, before).base(), creator);
        let after = bases.for_element(&dom, after);
        assert_eq!(after.base().as_str(), "https://creator.example/x/b/");
    }

    #[test]
    fn a_document_without_a_base_has_one_base() {
        let page = url("https://page.example/dir/page");
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let html = add(&mut dom, doc, "html");
        finish_parsed_document(&mut dom, doc, None, &page);
        let bases = ParserBases::new(&dom, doc, &page);
        assert!(bases.api.is_none());
        assert_eq!(*bases.for_element(&dom, html).base(), page);
    }
}
