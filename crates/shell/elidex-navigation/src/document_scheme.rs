//! What the scheme of a URL says about the document of a navigation to it.

/// Where the document of a navigation comes from, decided from the URL's scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentScheme {
    /// From the response to a request.
    Fetched,
    /// A navigation at the top level has no document, and the page stays (HTML
    /// §7.4.2.3.1 *finalize a cross-document navigation*, step 3).
    NoDocument,
    /// An error document says that the scheme is not supported (HTML §7.4.5 *attempt
    /// to create a non-fetch scheme document*, step 4).
    Unsupported,
}

/// Classify the scheme of `url`. This is the only list of the schemes that make no
/// document.
#[must_use]
pub fn document_scheme(url: &url::Url) -> DocumentScheme {
    match url.scheme() {
        "http" | "https" => DocumentScheme::Fetched,
        // Handled externally: "a mechanism that does not affect navigable" (HTML §7.4.5
        // *attempt to create a non-fetch scheme document*, step 3). Nothing is handed to
        // the system (`#11-external-scheme-not-handed-off`).
        "mailto" | "tel" | "sms"
        // Fetch schemes whose documents elidex does not load, a defect against the spec
        // (`#11-top-level-non-http-documents-not-loaded`).
        | "about" | "blob" | "data" | "file" => DocumentScheme::NoDocument,
        _ => DocumentScheme::Unsupported,
    }
}

#[cfg(test)]
mod tests {
    use super::{document_scheme, DocumentScheme};

    #[test]
    fn every_scheme_has_one_outcome() {
        for (expected, urls) in [
            (
                DocumentScheme::Fetched,
                &["http://a.example/", "https://a.example/"][..],
            ),
            (
                DocumentScheme::NoDocument,
                &[
                    "mailto:x@a.example",
                    "tel:1",
                    "sms:1",
                    "about:blank",
                    "blob:https://a.example/7c1a6a3e",
                    "data:text/html,x",
                    "file:///tmp/x.html",
                ],
            ),
            (
                DocumentScheme::Unsupported,
                &["foo:x", "foo://a.example/", "ftp://a.example/"],
            ),
        ] {
            for url in urls {
                let parsed = url::Url::parse(url).unwrap();
                assert_eq!(document_scheme(&parsed), expected, "{url}");
            }
        }
    }
}
