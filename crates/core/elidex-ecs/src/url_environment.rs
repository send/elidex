//! The encoding of a Document (DOM §4.5), and *encoding-parsing a URL* (HTML §2.4.2).
//!
//! A reader that the specification lets *encoding-parse* a URL takes a
//! [`UrlEnvironment`] and gets an [`EncodingParsedUrl`]. A reader that *parses* a URL
//! takes the base URL alone and gets a [`Url`].

use std::borrow::Cow;
use std::sync::Arc;

use encoding_rs::{EncoderResult, Encoding, UTF_8};
use url::Url;

use crate::{EcsDom, Entity};

/// The encoding of a Document (DOM §4.5), a component on it. A Document without one has
/// UTF-8.
///
/// Written by the loader, before anything of the document is parsed as a URL, and copied
/// to a clone of the Document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentEncoding(&'static Encoding);

impl DocumentEncoding {
    /// The encoding that `label` names (Encoding §4.2, *get an encoding*).
    #[must_use]
    pub fn from_label(label: &str) -> Option<Self> {
        Encoding::for_label(label.as_bytes()).map(Self)
    }

    /// The name of the encoding (Encoding §4.2), which `document.characterSet` gives.
    #[must_use]
    pub fn name(self) -> &'static str {
        self.0.name()
    }

    /// The encoding itself.
    #[must_use]
    pub fn encoding(self) -> &'static Encoding {
        self.0
    }
}

impl Default for DocumentEncoding {
    fn default() -> Self {
        Self(UTF_8)
    }
}

impl EcsDom {
    /// The encoding of `document` (DOM §4.5): its [`DocumentEncoding`], or UTF-8 without
    /// one.
    #[must_use]
    pub fn document_encoding(&self, document: Entity) -> DocumentEncoding {
        self.world()
            .get::<&DocumentEncoding>(document)
            .map_or_else(|_| DocumentEncoding::default(), |encoding| *encoding)
    }
}

/// What *encoding-parse a URL* (HTML §2.4.2) takes from the environment: the base URL and
/// the encoding, read at the same step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UrlEnvironment {
    base: Arc<Url>,
    encoding: DocumentEncoding,
}

impl UrlEnvironment {
    /// The environment with this base URL and this encoding.
    #[must_use]
    pub fn new(base: Arc<Url>, encoding: DocumentEncoding) -> Self {
        Self { base, encoding }
    }

    /// The base URL.
    #[must_use]
    pub fn base(&self) -> &Url {
        &self.base
    }

    /// The encoding.
    #[must_use]
    pub fn encoding(&self) -> DocumentEncoding {
        self.encoding
    }

    /// *Encoding-parse* `reference` (HTML §2.4.2, steps 4 and 5).
    ///
    /// The encoding applies to the query of a special URL that is not `ws` or `wss` (URL
    /// §4.4, query state); the URL parser makes that choice.
    ///
    /// # Errors
    /// Returns the URL parser's error for an invalid reference.
    pub fn parse(&self, reference: &str) -> Result<EncodingParsedUrl, url::ParseError> {
        let encoding = self.encoding.0.output_encoding();
        if encoding == UTF_8 {
            return self.base.join(reference).map(EncodingParsedUrl);
        }
        // URL §4.4, basic URL parser, step 3. The parser would skip these characters
        // inside the query and hand over the parts between them one at a time, but the
        // encoder runs once over the whole query.
        let is_removed = |c: char| matches!(c, '\t' | '\n' | '\r');
        let reference = if reference.contains(is_removed) {
            Cow::Owned(reference.replace(is_removed, ""))
        } else {
            Cow::Borrowed(reference)
        };
        Url::options()
            .base_url(Some(&self.base))
            .encoding_override(Some(&|query| encode_query(encoding, query).into()))
            .parse(&reference)
            .map(EncodingParsedUrl)
    }
}

/// A URL that [`UrlEnvironment::parse`] gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncodingParsedUrl(Url);

impl EncodingParsedUrl {
    /// The URL.
    #[must_use]
    pub fn as_url(&self) -> &Url {
        &self.0
    }

    /// The URL, for code that takes every kind of URL.
    #[must_use]
    pub fn into_url(self) -> Url {
        self.0
    }
}

// URL §1.3 percent-encode after encoding, step 7.4. The URL parser
// percent-encodes ordinary bytes, including a literal '#'. Escape only
// the generated reference here so literal '&' and ';' keep their meaning.
fn encode_query(encoding: &'static Encoding, mut query: &str) -> Vec<u8> {
    use std::io::Write;

    let mut encoder = encoding.new_encoder();
    let mut bytes = Vec::new();
    loop {
        bytes.reserve(query.len().max(32));
        let (result, read) =
            encoder.encode_from_utf8_to_vec_without_replacement(query, &mut bytes, true);
        query = &query[read..];
        match result {
            EncoderResult::InputEmpty => break,
            EncoderResult::OutputFull => {}
            EncoderResult::Unmappable(ch) => {
                write!(bytes, "%26%23{}%3B", u32::from(ch)).expect("writing to a Vec");
            }
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(label: &str, reference: &str) -> String {
        let base = Arc::new(Url::parse("https://example.test/dir/page").unwrap());
        let encoding = DocumentEncoding::from_label(label).unwrap();
        let environment = UrlEnvironment::new(base, encoding);
        environment.parse(reference).unwrap().into_url().into()
    }

    #[test]
    fn the_query_takes_the_encoding() {
        for (label, reference, expected) in [
            ("shift_jis", "/?あ", "https://example.test/?%82%A0"),
            ("euc-jp", "?あ", "https://example.test/dir/page?%A4%A2"),
            ("utf-8", "/?あ", "https://example.test/?%E3%81%82"),
            // An absolute reference has a query too.
            ("shift_jis", "http://a.test/?あ", "http://a.test/?%82%A0"),
            // A character that the encoding lacks; the literal ones stay.
            (
                "windows-1252",
                "/?é&あ;",
                "https://example.test/?%E9&%26%2312354%3B;",
            ),
            // The state of the encoder goes on from one character to the next.
            (
                "iso-2022-jp",
                "/?あい",
                "https://example.test/?%1B$B$%22$$%1B(B",
            ),
            // Encoding §4.3: the output encoding of UTF-16 is UTF-8.
            ("utf-16le", "/?あ", "https://example.test/?%E3%81%82"),
        ] {
            assert_eq!(parse(label, reference), expected, "{label} {reference}");
        }
    }

    #[test]
    fn only_the_query_of_a_special_url_takes_the_encoding() {
        for (reference, expected) in [
            (
                "/あ?あ#あ",
                "https://example.test/%E3%81%82?%82%A0#%E3%81%82",
            ),
            ("ws://a.test/?あ", "ws://a.test/?%E3%81%82"),
            ("wss://a.test/?あ", "wss://a.test/?%E3%81%82"),
            ("x://a.test/?あ", "x://a.test/?%E3%81%82"),
        ] {
            assert_eq!(parse("shift_jis", reference), expected, "{reference}");
        }
    }

    #[test]
    fn a_tab_or_newline_does_not_divide_the_query() {
        for label in ["iso-2022-jp", "shift_jis", "utf-8"] {
            let whole = parse(label, "/p?あい");
            for reference in ["/p?あ\tい", "/p?あ\r\nい", "/\n\tp?あい", "\t /p?あい\n"] {
                assert_eq!(parse(label, reference), whole, "{label} {reference:?}");
            }
        }
    }

    #[test]
    fn an_invalid_reference_is_an_error_in_every_encoding() {
        let base = Arc::new(Url::parse("https://example.test/").unwrap());
        for label in ["utf-8", "shift_jis"] {
            let encoding = DocumentEncoding::from_label(label).unwrap();
            let environment = UrlEnvironment::new(Arc::clone(&base), encoding);
            assert!(environment.parse("https://[/").is_err(), "{label}");
        }
    }

    #[test]
    fn a_label_gives_the_name_of_its_encoding() {
        let name = |label| DocumentEncoding::from_label(label).map(DocumentEncoding::name);
        assert_eq!(name(" SJIS "), Some("Shift_JIS"));
        assert_eq!(name("latin1"), Some("windows-1252"));
        assert_eq!(name("no-such-encoding"), None);
        assert_eq!(DocumentEncoding::default().name(), "UTF-8");
    }

    #[test]
    fn a_clone_of_a_document_keeps_its_encoding() {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let encoding = DocumentEncoding::from_label("euc-jp").unwrap();
        let copy_of = |dom: &mut EcsDom, document, deep| {
            let owner = dom.node_document_for_new_nodes(document);
            let copy = if deep {
                dom.clone_subtree(document, &mut Vec::new(), owner)
            } else {
                dom.clone_node_shallow(document, owner)
            };
            copy.expect("a Document clones")
        };
        let plain = copy_of(&mut dom, document, false);
        assert_eq!(dom.document_encoding(plain).name(), "UTF-8");
        dom.world_mut().insert_one(document, encoding).unwrap();
        for deep in [false, true] {
            let copy = copy_of(&mut dom, document, deep);
            assert_eq!(dom.document_encoding(copy), encoding, "deep: {deep}");
        }
    }
}
