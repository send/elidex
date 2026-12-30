//! The facts of a Document's environment that its browsing context gives it:
//! the writers and readers of [`TopLevelCreationUrl`] and
//! [`SrcdocReferrerSource`], and whether that environment is a secure context.

use elidex_ecs::{EcsDom, Entity, SrcdocReferrerSource, TopLevelCreationUrl};
use elidex_plugin::SecurityOrigin;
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

/// Make `url` the referrer source of `doc`, an iframe `srcdoc` document
/// (Referrer Policy §8.3 step 3, "client", steps 2.3 and 2.4).
///
/// Call before the first script of the Document.
pub fn set_srcdoc_referrer_source(dom: &mut EcsDom, doc: Entity, url: Url) {
    let _ = dom.world_mut().insert_one(doc, SrcdocReferrerSource(url));
}

/// The referrer source of `doc`, whose URL is `document_url`, before stripping:
/// its [`SrcdocReferrerSource`], or `document_url` for a document that is not an
/// iframe `srcdoc` document.
///
/// An opaque origin gives no referrer (the same algorithm, step 2.2), which the
/// caller tests first.
#[must_use]
pub fn referrer_source_url(dom: &EcsDom, doc: Entity, document_url: &Url) -> Url {
    dom.world()
        .get::<&SrcdocReferrerSource>(doc)
        .map_or_else(|_| document_url.clone(), |c| c.0.clone())
}

/// Whether the environment of `doc`, whose URL is `document_url`, is a secure
/// context: HTML §8.1.3.5 *Secure contexts* steps 2 and 3, over its top-level
/// creation URL. Step 1, for a worker or worklet global, is the caller's.
#[must_use]
pub fn is_secure_context(dom: &EcsDom, doc: Entity, document_url: &Url) -> bool {
    let top_level = top_level_creation_url(dom, doc, document_url);
    top_level.scheme() != "data" && url_is_potentially_trustworthy(&top_level)
}

/// *Is url potentially trustworthy?* (Secure Contexts §3.2).
#[must_use]
pub fn url_is_potentially_trustworthy(url: &Url) -> bool {
    // Steps 1 and 2.
    if matches!(url.as_str(), "about:blank" | "about:srcdoc") || url.scheme() == "data" {
        return true;
    }
    // Step 3, *Is origin potentially trustworthy?* (§3.1), whose step 6 is the
    // `file` scheme: a `file:` URL has an opaque origin here.
    url.scheme() == "file" || SecurityOrigin::from_url(url).is_potentially_trustworthy()
}

#[cfg(test)]
mod tests {
    use elidex_ecs::{AboutBaseUrl, EcsDom, SrcdocReferrerSource, TopLevelCreationUrl};

    use super::*;
    use crate::finish_parsed_document;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn a_cloned_document_has_the_about_base_url_only() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let creator = url("https://creator.example/dir/page");
        finish_parsed_document(&mut dom, doc, Some(creator), &url("about:srcdoc"));
        set_top_level_creation_url(&mut dom, doc, url("https://top.example/"));
        set_srcdoc_referrer_source(&mut dom, doc, url("https://creator.example/dir/page"));

        let copy = dom
            .clone_node_shallow(doc, dom.node_document_for_new_nodes(doc))
            .expect("a Document clones");

        assert!(dom.world().get::<&AboutBaseUrl>(copy).is_ok());
        assert!(dom.world().get::<&TopLevelCreationUrl>(copy).is_err());
        assert!(dom.world().get::<&SrcdocReferrerSource>(copy).is_err());
    }

    #[test]
    fn a_data_top_level_creation_url_is_no_secure_context() {
        let secure = |top_level: &str| {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            set_top_level_creation_url(&mut dom, doc, url(top_level));
            is_secure_context(&dom, doc, &url("https://frame.example/"))
        };
        assert!(!secure("data:text/html,x"));
        assert!(secure("file:///x"));
    }
}
