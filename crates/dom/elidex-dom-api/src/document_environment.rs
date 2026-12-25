//! The facts of a Document's environment that its browsing context gives it:
//! the writers and readers of [`TopLevelCreationUrl`].

use elidex_ecs::{EcsDom, Entity, TopLevelCreationUrl};
use url::Url;

/// Give `doc`, the Document of a frame, its top-level creation URL (HTML §7.5.1
/// *create and initialize a Document object* steps 11.7 and 11.9.2).
///
/// Call before the first script of the Document.
pub fn set_top_level_creation_url(dom: &mut EcsDom, doc: Entity, url: Url) {
    let _ = dom.world_mut().insert_one(doc, TopLevelCreationUrl(url));
}

/// The top-level creation URL of the environment of `doc`, whose URL is
/// `document_url`: its [`TopLevelCreationUrl`], or `document_url` for a
/// top-level Document, which has none.
#[must_use]
pub fn top_level_creation_url(dom: &EcsDom, doc: Entity, document_url: &Url) -> Url {
    dom.world()
        .get::<&TopLevelCreationUrl>(doc)
        .map_or_else(|_| document_url.clone(), |c| c.0.clone())
}

#[cfg(test)]
mod tests {
    use elidex_ecs::{AboutBaseUrl, EcsDom, TopLevelCreationUrl};

    use super::*;
    use crate::set_about_base_url;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn a_cloned_document_has_the_about_base_url_only() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        set_about_base_url(&mut dom, doc, url("https://creator.example/dir/page"));
        set_top_level_creation_url(&mut dom, doc, url("https://top.example/"));

        let copy = dom
            .clone_node_shallow(doc, dom.node_document_for_new_nodes(doc))
            .expect("a Document clones");

        assert!(dom.world().get::<&AboutBaseUrl>(copy).is_ok());
        assert!(dom.world().get::<&TopLevelCreationUrl>(copy).is_err());
    }
}
