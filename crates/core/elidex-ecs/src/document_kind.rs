//! DOM §4.5, Document type and content type. HTML §4.12.3 gives a
//! template contents owner the source kind but the default content type.

use crate::{EcsDom, Entity};

/// DOM §4.5, the type of a Document, independent of its MIME type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentKind {
    /// An HTML document.
    Html,
    /// An XML document.
    Xml,
}

/// DOM §4.5, the content type of a Document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentContentType(pub Box<str>);

impl EcsDom {
    /// Read the type recorded at construction, without inferring it from the tree.
    #[must_use]
    pub fn document_kind(&self, document: Entity) -> Option<DocumentKind> {
        self.world()
            .get::<&DocumentKind>(document)
            .ok()
            .map(|kind| *kind)
    }
}
