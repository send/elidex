//! Whether a Document is an error document: the inline content that tells the user
//! why a navigation has no document to load (HTML §7.4.5 *attempt to populate the
//! history entry's document*, step 5.4).

use elidex_plugin::DomString;
use hecs::Entity;

use super::EcsDom;

/// The Document stands for a load that failed. The step that makes such a document
/// sets *saveExtraDocumentState* to false (step 5.4.3), so its history entry takes no
/// state from it. A clone does not copy the marker.
struct ErrorDocument;

impl EcsDom {
    /// Make `document` an error document that says `text`: mark it, and append `text` to
    /// its body as one Text node. The marker comes only with the text.
    ///
    /// # Panics
    ///
    /// Panics if `document` is not alive or has no body.
    pub fn make_error_document(&mut self, document: Entity, text: impl Into<DomString>) {
        debug_assert!(self.is_document_root(document));
        let body = self
            .first_child_with_tag(document, "html")
            .and_then(|html| self.first_child_with_tag(html, "body"))
            .expect("the parser makes a body for every document");
        let owner = self.node_document_for_new_nodes(document);
        let text = self.create_text_with_owner(text, owner);
        let appended = self.append_child(body, text);
        debug_assert!(appended);
        self.world
            .insert_one(document, ErrorDocument)
            .expect("live document");
    }

    /// Whether `document` is an error document.
    #[must_use]
    pub fn is_error_document(&self, document: Entity) -> bool {
        self.world.satisfies::<&ErrorDocument>(document)
    }
}

#[cfg(test)]
mod tests {
    use hecs::Entity;

    use crate::{Attributes, EcsDom, TextContent};

    /// A Document with `<html><body>`, and its body.
    fn document_with_body(dom: &mut EcsDom) -> (Entity, Entity) {
        let document = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(document);
        let html = dom.create_element_with_owner("html", Attributes::default(), owner);
        let body = dom.create_element_with_owner("body", Attributes::default(), owner);
        assert!(dom.append_child(document, html));
        assert!(dom.append_child(html, body));
        (document, body)
    }

    #[test]
    fn an_error_document_has_the_marker_and_one_text_node() {
        let mut dom = EcsDom::new();
        let (other, other_body) = document_with_body(&mut dom);
        let (document, body) = document_with_body(&mut dom);
        assert!(!dom.is_error_document(document));

        dom.make_error_document(document, "a <b>bold</b> &lt;word&gt;");

        assert!(dom.is_error_document(document));
        let children: Vec<_> = dom.children_iter(body).collect();
        let [text] = children[..] else {
            panic!("the body has {} children", children.len());
        };
        assert_eq!(
            dom.world().get::<&TextContent>(text).unwrap().0.as_scalar(),
            Some("a <b>bold</b> &lt;word&gt;")
        );
        assert_eq!(dom.node_document(text), Some(document));

        assert!(!dom.is_error_document(other));
        assert_eq!(dom.children_iter(other_body).count(), 0);
    }
}
